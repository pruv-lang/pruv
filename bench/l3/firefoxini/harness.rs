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

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;


fn hex(text: &str) -> String {
    if text.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn slice(text: &str, first: i64, last: i64) -> &str {
    assert!(0 <= first && first <= last && last <= text.len() as i64);
    let (first, last) = (first as usize, last as usize);
    assert!(text.is_char_boundary(first) && text.is_char_boundary(last));
    &text[first..last]
}

trait Groups {
    fn groups(&self) -> &[i64];
}

impl Groups for Vec<i64> {
    fn groups(&self) -> &[i64] { self.as_slice() }
}

#[cfg(all(not(hand_only), llvm))]
impl Groups for pruv::pruv_owned::PruvOwned<i64> {
    fn groups(&self) -> &[i64] { self.as_slice() }
}

fn cases<T: Groups>(call: fn(&str) -> T) {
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
        let result = call(text);
        let result = result.groups();
        assert_eq!(result.len() % 5, 0);
        let mut output = String::new();
        for group in result.chunks_exact(5) {
            let path = slice(text, group[0], group[1]);
            let name = slice(text, group[2], group[3]);
            assert!(group[4] == 0 || group[4] == 1);
            if !output.is_empty() { output.push(','); }
            write!(output, "{}:{}:{}", hex(path), hex(name), group[4]).unwrap();
        }
        println!("{output}");
    }
}

fn perf<T: Groups>(call: fn(&str) -> T, cell: &str, iterations: u64) {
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
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = 0_u64;
    for _ in 0..iterations {
        let output = black_box(call(black_box(text.as_str())));
        let digest = output.groups().iter().fold(0_u64, |h, &n| h.wrapping_mul(31).wrapping_add(n as u64));
        sum = sum.wrapping_add(black_box(digest));
    }
    let elapsed = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum}", elapsed as f64 / iterations as f64, allocations as f64 / iterations as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" if args.len() == 2 => cases(hand::firefox_profiles),
        "hand" => perf(hand::firefox_profiles, &args[2], args[3].parse().unwrap()),
        #[cfg(not(hand_only))]
        "pruv" if args.len() == 2 => cases(pruv::firefox_profiles),
        #[cfg(not(hand_only))]
        "pruv" => perf(pruv::firefox_profiles, &args[2], args[3].parse().unwrap()),
        _ => panic!("unknown lane"),
    }
}
