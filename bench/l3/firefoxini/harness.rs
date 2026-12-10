#[path = "hand/firefoxini.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(bytes: u64) {
    PEAK.fetch_max(LIVE.fetch_add(bytes, Relaxed) + bytes, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grow(layout.size() as u64);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grow(size as u64);
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;


fn hex(text: &str) -> String {
    let text = std::str::from_utf8(text.as_bytes()).unwrap();
    if text.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

// the two ports' records have the same fields; the rows are built only here
trait Row {
    fn row(&self) -> (&str, &str, bool);
}
impl Row for hand::Profile {
    fn row(&self) -> (&str, &str, bool) { (&self.id, &self.name, self.relative) }
}
#[cfg(not(hand_only))]
impl Row for pruv::Profile {
    fn row(&self) -> (&str, &str, bool) { (&self.id, &self.name, self.relative) }
}

fn cases<T: Row>(call: fn(&str) -> Vec<T>) {
    for wire in io::stdin().lock().lines() {
        let wire = wire.unwrap();
        let bytes = if wire == "-" {
            Vec::new()
        } else {
            assert_eq!(wire.len() % 2, 0);
            (0..wire.len()).step_by(2)
                .map(|i| u8::from_str_radix(&wire[i..i + 2], 16).unwrap()).collect()
        };
        let text = std::str::from_utf8(&bytes).unwrap();
        let mut output = String::new();
        for profile in call(text) {
            let (id, name, relative) = profile.row();
            if !output.is_empty() { output.push(','); }
            write!(output, "{}:{}:{}", hex(id), hex(name), relative as u8).unwrap();
        }
        println!("{output}");
    }
}

fn input(cell: &str) -> String {
    let (profiles, installs) = match cell {
        "M" => (3, 1),
        "L" => (200, 5),
        _ => panic!("unknown timing cell"),
    };
    let mut text = String::new();
    for i in 0..profiles {
        writeln!(text, "[Profile{i}]\nPath=Profiles/{i}.한\nName=Profile {i}\nIsRelative=1").unwrap();
    }
    for i in 0..installs {
        writeln!(text, "[Install{i}]\nDefault=Profiles/{}.한", profiles - 1 - i).unwrap();
    }
    text
}

fn digest<T: Row>(output: &[T]) -> u64 {
    output.iter().fold(0_u64, |h, p| {
        let (id, name, relative) = p.row();
        h.wrapping_mul(31).wrapping_add((id.len() * 64 + name.len() * 2 + relative as usize) as u64)
    })
}

fn perf<T: Row>(call: fn(&str) -> Vec<T>, cell: &str, iterations: u64) {
    let text = input(cell);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = 0_u64;
    for _ in 0..iterations {
        let output = black_box(call(black_box(text.as_str())));
        sum = sum.wrapping_add(black_box(digest(&output)));
    }
    let elapsed = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum}", elapsed as f64 / iterations as f64, allocations as f64 / iterations as f64);
}

fn mem<T: Row>(call: fn(&str) -> Vec<T>, cell: &str) {
    let text = input(cell);
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    black_box(digest(&black_box(call(black_box(text.as_str())))));
    println!("{}", PEAK.load(Relaxed) - base);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" if args.len() == 2 => cases(hand::firefox_profiles),
        "hand" => perf(hand::firefox_profiles, &args[2], args[3].parse().unwrap()),
        "mem" if args[2] == "hand" => mem(hand::firefox_profiles, &args[3]),
        #[cfg(not(hand_only))]
        "mem" => mem(pruv::firefox_profiles, &args[3]),
        #[cfg(not(hand_only))]
        "pruv" if args.len() == 2 => cases(pruv::firefox_profiles),
        #[cfg(not(hand_only))]
        "pruv" => perf(pruv::firefox_profiles, &args[2], args[3].parse().unwrap()),
        _ => panic!("unknown lane"),
    }
}
