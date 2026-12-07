#![allow(dead_code)]
#[cfg(not(hand_only))]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
#[cfg(not(hand_only))]
mod pruv {
    @SOLGLUE@
}

use hand::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let c = CUR.fetch_add(l.size() as u64, Relaxed) + l.size() as u64;
        PEAK.fetch_max(c, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CUR.fetch_sub(l.size() as u64, Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        if n >= l.size() {
            let c = CUR.fetch_add((n - l.size()) as u64, Relaxed) + (n - l.size()) as u64;
            PEAK.fetch_max(c, Relaxed);
        } else {
            CUR.fetch_sub((l.size() - n) as u64, Relaxed);
        }
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }


type Words<'a> = std::str::SplitWhitespace<'a>;

trait Wire: Sized {
    fn read(w: &mut Words<'_>) -> Self;
    fn write(&self, out: &mut Vec<String>);
}

macro_rules! wire_record {
    ($ty:ident, $($field:ident),+) => {
        impl Wire for $ty {
            fn read(w: &mut Words<'_>) -> Self {
                Self { $($field: Wire::read(w),)+ }
            }
            fn write(&self, out: &mut Vec<String>) {
                $(self.$field.write(out);)+
            }
        }
    };
}
macro_rules! wire_int {
    ($($ty:ty),+) => {$(
        impl Wire for $ty {
            fn read(w: &mut Words<'_>) -> Self { w.next().unwrap().parse().unwrap() }
            fn write(&self, out: &mut Vec<String>) { out.push(self.to_string()); }
        }
    )+};
}
wire_int!(usize);
impl Wire for bool {
    fn read(w: &mut Words<'_>) -> Self {
        match w.next().unwrap() { "0" => false, "1" => true, other => panic!("invalid bool: {other}") }
    }
    fn write(&self, out: &mut Vec<String>) { out.push(if *self { "1" } else { "0" }.into()); }
}
impl Wire for String {
    fn read(w: &mut Words<'_>) -> Self {
        let s = w.next().unwrap().trim_start_matches('x');
        let bytes = (0..s.len()).step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn write(&self, out: &mut Vec<String>) {
        use std::fmt::Write;
        let mut s = String::from("x");
        for b in self.bytes() { write!(s, "{b:02x}").unwrap(); }
        out.push(s);
    }
}
impl<T: Wire> Wire for Vec<T> {
    fn read(w: &mut Words<'_>) -> Self { (0..usize::read(w)).map(|_| T::read(w)).collect() }
    fn write(&self, out: &mut Vec<String>) {
        self.len().write(out);
        for value in self { value.write(out); }
    }
}

wire_record!(Draft, key, name, text, version);
wire_record!(LiveEd, abs, name, dirty);

enum Case {
    Path(String, String, bool, bool),
    Move(Vec<Draft>, String, String, bool, bool),
    Paths(Vec<String>, Vec<LiveEd>),
    Files(Vec<Draft>, Vec<LiveEd>),
    Live(Vec<String>, String, bool),
}

enum Output {
    Bool(bool),
    Drafts(Vec<Draft>),
    Strings(Vec<String>),
}

impl Case {
    fn read(line: &str) -> Self {
        let mut words = line.split_whitespace();
        let w = &mut words;
        let case = match w.next().unwrap() {
            "path_within" => Self::Path(Wire::read(w), Wire::read(w), Wire::read(w), Wire::read(w)),
            "move_drafts" => Self::Move(Wire::read(w), Wire::read(w), Wire::read(w), Wire::read(w), Wire::read(w)),
            "unsaved_paths" => Self::Paths(Wire::read(w), Wire::read(w)),
            "unsaved_files" => Self::Files(Wire::read(w), Wire::read(w)),
            "live_editor_on" => Self::Live(Wire::read(w), Wire::read(w), Wire::read(w)),
            op => panic!("unknown entry: {op}"),
        };
        assert!(w.next().is_none());
        case
    }

    fn hand(&self) -> Output {
        match self {
            Self::Path(a, b, dir, linux) => Output::Bool(path_within(a, b, *dir, *linux)),
            Self::Move(rows, from, to, dir, linux) =>
                Output::Drafts(move_drafts(rows.clone(), from, to, *dir, *linux)),
            Self::Paths(keys, lives) => Output::Strings(unsaved_paths(keys.clone(), lives.clone())),
            Self::Files(rows, lives) => Output::Strings(unsaved_files(rows.clone(), lives.clone())),
            Self::Live(lives, abs, linux) => Output::Bool(live_editor_on(lives.clone(), abs, *linux)),
        }
    }
}

impl Output {
    fn line(&self) -> String {
        let mut words = Vec::new();
        match self {
            Self::Bool(value) => value.write(&mut words),
            Self::Drafts(value) => value.write(&mut words),
            Self::Strings(value) => value.write(&mut words),
        }
        words.join(" ")
    }
}

fn perf(cases: &[Case], rounds: usize, evaluate: fn(&Case) -> Output) {
    let mut times = Vec::with_capacity(rounds);
    let base = CUR.load(Relaxed);
    PEAK.store(base, Relaxed);
    ALLOCS.store(0, Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for case in cases {
            black_box(evaluate(black_box(case)));
        }
        times.push(start.elapsed().as_nanos());
    }
    times.sort_unstable();
    println!("{{\"median_ns\":{},\"allocs_per_round\":{},\"peak_heap_bytes\":{},\"max_rss_raw\":{}}}",
        times[rounds / 2], ALLOCS.load(Relaxed) as f64 / rounds as f64,
        PEAK.load(Relaxed) - base, max_rss_raw());
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read_to_string(&args[2]).unwrap();
    let cases: Vec<_> = input.lines().map(Case::read).collect();
    #[cfg(hand_only)]
    let evaluate = Case::hand;
    #[cfg(not(hand_only))]
    let evaluate = pruv::evaluate;
    match args[1].as_str() {
        "cases" => for case in &cases {
            println!("{}\t{}", case.hand().line(), evaluate(case).line());
        },
        "perf" => perf(&cases, args[3].parse().unwrap(), if args[4] == "hand" { Case::hand } else { evaluate }),
        mode => panic!("invalid harness mode: {mode}"),
    }
}
