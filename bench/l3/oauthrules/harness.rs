#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn u8s(&self) -> &[u8] { self.as_slice() } }

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    macro_rules! both {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hand::$entry($($arg),*), sol::$entry($($arg),*))
        };
    }
    macro_rules! both_text {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hex(hand::$entry($($arg),*).u8s()), hex(sol::$entry($($arg),*).u8s()))
        };
    }
    match w[0] {
        "P" => both_text!(canonical_resource(&string(w[1]), &string(w[2]), &string(w[3]), &string(w[4]))),
        "L" => both!(is_loopback_http(flag(w[1]), &string(w[2]))),
        "S" => both!(secure_verdict(flag(w[1]), flag(w[2]), flag(w[3]), flag(w[4]), flag(w[5]))),
        "E" => both!(endpoint_verdict(flag(w[1]), flag(w[2]), flag(w[3]))),
        "H" => {
            let (header, name) = (string(w[1]), string(w[2]));
            let a = hand::challenge_param(&header, &name);
            let b = sol::challenge_param(&header, &name);
            format!("{},{},{}|{},{},{}", a.found, a.start, a.len, b.found, b.start, b.len)
        }
        "U" => both_text!(protected_url(&string(w[1]), &string(w[2]), &string(w[3]), number(w[4]))),
        "V" => both_text!(auth_meta_url(&string(w[1]), &string(w[2]), number(w[3]))),
        "I" => both!(issuer_same(&string(w[1]), &string(w[2]))),
        "M" => both!(meta_verdict(flag(w[1]), flag(w[2]), flag(w[3]), flag(w[4]), flag(w[5]), flag(w[6]), flag(w[7]), flag(w[8]), flag(w[9]), flag(w[10]))),
        "D" => both!(discover_verdict(flag(w[1]), flag(w[2]), flag(w[3]), flag(w[4]))),
        "W" => both!(scope_words(&string(w[1]))),
        "O" => both!(scope_source(number(w[1]), flag(w[2]))),
        "R" => both!(authorize_reserved(&string(w[1]))),
        "T" => both_text!(set_pair(&string(w[1]), &string(w[2]), &string(w[3]))),
        "Q" => both_text!(authorize_query(&string(w[1]), &string(w[2]), &string(w[3]), &string(w[4]), &string(w[5]), flag(w[6]), &string(w[7]), &string(w[8]), &string(w[9]))),
        _ => panic!("unknown case {}", w[0]),
    }
}

fn measure(name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    let start_allocations = ALLOCATIONS.load(Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(call()); }
        samples.push(start.elapsed().as_nanos());
    }
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - start_allocations;
    samples.sort_unstable();
    let median = samples[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"calls\":{calls},\"median_ns\":{median},\"allocations\":{allocations},\"check\":{sum}}}");
}

fn perf(rounds: usize) {
    // M cells (LMAPJE-P1 / LMAPKR-P1): a 4 MiB header with the needle last, 500 extras, a long slash tail, one tiny verdict.
    let header = format!("{}scope=\"read write\"", "Bearer x=y, ".repeat(300_000));
    let extra: String = (0..500).map(|i| format!("p{i}=v{i}")).collect::<Vec<_>>().join("&");
    let path = format!("/{}{}", "seg/".repeat(200_000), "////");
    let query: String = (0..2000).map(|i| format!("k{i}=v{i}")).collect::<Vec<_>>().join("&");
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("challenge_param_M_", stringify!($module)), rounds, 20, || $module::challenge_param(black_box(&header), black_box("scope")).len);
            measure(concat!("authorize_query_M_", stringify!($module)), rounds, 20, || $module::authorize_query(black_box("a=b"), "cid", "http://127.0.0.1:1/cb", "chal", "st", true, "r w", "https://m.example/mcp", black_box(&extra)).u8s().len() as i64);
            measure(concat!("canonical_resource_M_", stringify!($module)), rounds, 20, || $module::canonical_resource("https:", "m.example", black_box(&path), "").u8s().len() as i64);
            measure(concat!("set_pair_M_", stringify!($module)), rounds, 20, || $module::set_pair(black_box(&query), "k1000", "x").u8s().len() as i64);
            measure(concat!("secure_verdict_tiny_", stringify!($module)), rounds, 2_000_000, || $module::secure_verdict(black_box(true), true, false, false, true));
        };
    }
    lanes!(hand);
    lanes!(sol);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds>"),
    }
}
