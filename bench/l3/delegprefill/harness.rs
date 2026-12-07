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

macro_rules! wire_enum {
    ($ty:ident, $($variant:ident => $name:literal),+) => {
        impl Wire for $ty {
            fn read(w: &mut Words<'_>) -> Self {
                match w.next().unwrap() {
                    $($name => Self::$variant,)+
                    other => panic!("invalid {}: {other}", stringify!($ty)),
                }
            }
            fn write(&self, out: &mut Vec<String>) {
                out.push(match self { $(Self::$variant => $name,)+ }.into());
            }
        }
    };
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
wire_int!(i64, usize);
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
impl<T: Wire> Wire for Option<T> {
    fn read(w: &mut Words<'_>) -> Self { bool::read(w).then(|| T::read(w)) }
    fn write(&self, out: &mut Vec<String>) {
        self.is_some().write(out);
        if let Some(value) = self { value.write(out); }
    }
}
impl<T: Wire> Wire for Vec<T> {
    fn read(w: &mut Words<'_>) -> Self { (0..usize::read(w)).map(|_| T::read(w)).collect() }
    fn write(&self, out: &mut Vec<String>) {
        self.len().write(out);
        for value in self { value.write(out); }
    }
}

wire_enum!(WorkerMode, Research => "research", Generate => "generate", Write => "write", Check => "check");
wire_enum!(DelegMode, Research => "research", Generate => "generate", Write => "write", Check => "check", Command => "command");
wire_enum!(Role, Research => "research", Design => "design", Implement => "implement", Verify => "verify", Review => "review", Chores => "chores", Debate => "debate", Docs => "docs", Translate => "translate");
wire_enum!(ResolvedBy, Target => "target", Role => "role", ModeRole => "mode-role", Auto => "auto", Setting => "setting");
wire_enum!(OpenBlock, Participant => "participant", InputClosed => "input-closed", NoChat => "no-chat", Temporary => "temporary");
wire_enum!(EngineState, Checking => "checking", Ready => "ready", Missing => "missing", UnsupportedVersion => "unsupported-version", LoginRequired => "login-required", UsageLimit => "usage-limit", Unknown => "unknown");

wire_record!(Target, engine, model, effort, account, speed);
wire_record!(Requested, mode, role, target, folder, timeout);
wire_record!(Direct, task, mode, role, target, folder, timeout);
wire_record!(StoredDelegation, task, mode, directory, engine, model, effort, speed, account_id, timeout_minutes, resolved_by, requested, direct);
wire_record!(Prefill, task, mode, role, target, folder, timeout, from_run);
wire_record!(BlockFacts, participant, input_open, has_chat, temporary);
wire_record!(Install, action_update, waiting);
wire_record!(EngineFacts, worker, state, install);
wire_record!(AccountModels, id, models);
wire_record!(ModeChange, target, timeout);

enum Case {
    Timeout(WorkerMode), Prefill(StoredDelegation), Block(BlockFacts), Engine(EngineFacts),
    Models(Option<String>, Vec<AccountModels>, Vec<String>), Change(Target, bool, bool, WorkerMode),
}
enum Output {
    Timeout(i64), Prefill(Prefill), Block(Option<OpenBlock>), Engine(bool),
    Models(Vec<String>), Change(ModeChange),
}

impl Case {
    fn read(line: &str) -> Self {
        let mut w = line.split_whitespace();
        let case = match w.next().unwrap() {
            "timeout_default" => Self::Timeout(Wire::read(&mut w)),
            "prefill_of" => Self::Prefill(Wire::read(&mut w)),
            "open_block" => Self::Block(Wire::read(&mut w)),
            "engine_ready" => Self::Engine(Wire::read(&mut w)),
            "models_of" => Self::Models(Wire::read(&mut w), Wire::read(&mut w), Wire::read(&mut w)),
            "mode_changed" => Self::Change(Wire::read(&mut w), Wire::read(&mut w), Wire::read(&mut w), Wire::read(&mut w)),
            name => panic!("invalid entry: {name}"),
        };
        assert!(w.next().is_none(), "trailing case tokens");
        case
    }

    fn hand(&self) -> Output {
        match self {
            Self::Timeout(mode) => Output::Timeout(timeout_default(*mode)),
            Self::Prefill(item) => Output::Prefill(prefill_of(item)),
            Self::Block(facts) => Output::Block(open_block(facts)),
            Self::Engine(facts) => Output::Engine(engine_ready(facts)),
            Self::Models(account, accounts, models) => Output::Models(models_of(account.as_deref(), accounts, models)),
            Self::Change(target, supported, touched, mode) =>
                Output::Change(mode_changed(target, *supported, *touched, *mode)),
        }
    }
}

impl Output {
    fn line(&self) -> String {
        let mut out = Vec::new();
        match self {
            Self::Timeout(v) => v.write(&mut out),
            Self::Prefill(v) => v.write(&mut out),
            Self::Block(v) => v.write(&mut out),
            Self::Engine(v) => v.write(&mut out),
            Self::Models(v) => v.write(&mut out),
            Self::Change(v) => v.write(&mut out),
        }
        out.join(" ")
    }
}

// Each lane times only its own calls on inputs already in its own types (built before the timed region), and keeps
// the lane's own result (no conversion back to the hand types inside the timed loop).
fn perf<T>(inputs: &[T], rounds: usize, call: fn(&T)) {
    let mut times = Vec::with_capacity(rounds);
    let base = CUR.load(Relaxed);
    PEAK.store(base, Relaxed);
    ALLOCS.store(0, Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for input in inputs {
            call(black_box(input));
        }
        times.push(start.elapsed().as_nanos());
    }
    times.sort_unstable();
    println!("{{\"median_ns\":{},\"allocs_per_round\":{},\"peak_heap_bytes\":{},\"max_rss_raw\":{}}}",
        times[rounds / 2], ALLOCS.load(Relaxed) as f64 / rounds as f64,
        PEAK.load(Relaxed) - base, max_rss_raw());
}

#[cfg(not(hand_only))]
fn perf_pruv(cases: &[Case], rounds: usize) {
    let inputs: Vec<pruv::Input> = cases.iter().map(pruv::input).collect();
    perf(&inputs, rounds, pruv::call);
}

#[cfg(hand_only)]
fn perf_pruv(cases: &[Case], rounds: usize) {
    perf(cases, rounds, |case| { black_box(case.hand()); })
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
        "perf" => {
            let rounds = args[3].parse().unwrap();
            if args[4] == "hand" { perf(&cases, rounds, |case| { black_box(case.hand()); }) } else { perf_pruv(&cases, rounds) }
        }
        mode => panic!("invalid harness mode: {mode}"),
    }
}
