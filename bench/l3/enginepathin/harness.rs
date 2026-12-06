#[path = "hand/enginepathin.rs"]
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

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn unhex(wire: &str) -> String {
    if wire == "-" { return String::new(); }
    assert_eq!(wire.len() % 2, 0);
    let bytes = (0..wire.len()).step_by(2)
        .map(|i| u8::from_str_radix(&wire[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! cases {
    ($p:ident, $bytes:ident) => {
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            let mut fields = line.split_whitespace();
            let op = fields.next().unwrap();
            macro_rules! int { () => { fields.next().unwrap().parse::<i64>().unwrap() }; }
            macro_rules! text { () => { unhex(fields.next().unwrap()) }; }
            let result = match op {
                "version_span" => {
                    let span = $p::version_span(&text!());
                    let span = span.as_slice();
                    format!("{} {} {}", span[0], span[1], span[2])
                }
                "version_cmp" => $p::version_cmp(&text!(), &text!()).to_string(),
                "version_too_old" => u8::from($p::version_too_old(&text!(), &text!())).to_string(),
                "name_mark_ok" => u8::from($p::name_mark_ok(int!(), &text!())).to_string(),
                "folder_warn" => u8::from($p::folder_warn(&text!())).to_string(),
                "probe_verdict" => $p::probe_verdict(int!() != 0, int!(), &text!(), &text!(), &text!()).to_string(),
                "path_text" => hex($p::path_text(int!(), &text!(), &text!(), &text!(), &text!(),
                    &text!(), &text!()).$bytes()),
                _ => panic!("unknown case operation"),
            };
            assert!(fields.next().is_none());
            println!("{result}");
        }
    };
}

fn sample(iterations: u64, mut call: impl FnMut() -> u64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = 0_u64;
    for _ in 0..iterations { sum = sum.wrapping_add(black_box(call())); }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum}", ns as f64 / iterations as f64, allocations as f64 / iterations as f64);
}

fn checksum(seed: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(seed, |sum, &byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)))
}

macro_rules! perf {
    ($p:ident, $bytes:ident, $cell:expr, $iterations:expr) => {
        match $cell {
            "version-L" => {
                let decoy = "1.2 3.4 v5.6.7 ";
                let text = decoy.repeat(65_536 / decoy.len()) + "1.2.3-beta.1";
                sample($iterations, || {
                    let span = $p::version_span(black_box(text.as_str()));
                    let span = span.as_slice();
                    span.iter().fold(0_u64, |sum, &n| sum.wrapping_mul(31).wrapping_add(n as u64))
                });
            }
            "path-M" => {
                let vars = ["name", "path", "version", "minimum", "env", "cause"]
                    .map(|field| field.to_owned() + &"한😀x".repeat(128));
                sample($iterations, || {
                    let [name, path, version, minimum, env, cause] = black_box(&vars);
                    let mut digest = 0;
                    for reason in 0..12 {
                        let output = $p::path_text(black_box(reason), name, path, version, minimum, env, cause);
                        digest = checksum(digest, output.$bytes());
                    }
                    digest
                });
            }
            "cmp-tiny" => sample($iterations, || {
                $p::version_cmp(black_box("1.2.3"), black_box("1.2.0")) as u64
            }),
            _ => panic!("unknown timing cell"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" if args.len() == 2 => cases!(hand, as_bytes),
        "hand" => perf!(hand, as_bytes, args[2].as_str(), args[3].parse().unwrap()),
        #[cfg(all(not(hand_only), not(llvm)))]
        "pruv" if args.len() == 2 => cases!(pruv, as_bytes),
        #[cfg(all(not(hand_only), not(llvm)))]
        "pruv" => perf!(pruv, as_bytes, args[2].as_str(), args[3].parse().unwrap()),
        // LLVM returns an owned byte buffer for Pruv String.
        #[cfg(all(not(hand_only), llvm))]
        "pruv" if args.len() == 2 => cases!(pruv, as_slice),
        #[cfg(all(not(hand_only), llvm))]
        "pruv" => perf!(pruv, as_slice, args[2].as_str(), args[3].parse().unwrap()),
        _ => panic!("unknown lane"),
    }
}
