#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(token: &str) -> String {
    if token == "-" {
        return String::new();
    }
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn u8s(&self) -> &[u8] { self.as_slice() } }

fn hex(text: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(2 * text.len());
    for byte in text.iter() {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut fields = $line.split_ascii_whitespace();
        let result = match fields.next().unwrap() {
            "I" => $lane::request_id_shape(fields.next().unwrap()),
            "T" => {
                let kind = fields.next().unwrap().parse().unwrap();
                let [a, b, c, d, prefix] = std::array::from_fn(|_| decode(fields.next().unwrap()));
                $lane::delivery_text(kind, &a, &b, &c, &d, &prefix)
            }
            tag => panic!("unknown case {tag}"),
        };
        assert!(fields.next().is_none());
        hex(result.u8s())
    }};
}

fn measure(name: &str, lane: &str, rounds: usize, calls: usize, mut batch: impl FnMut() -> u64) {
    black_box(batch());
    let mut times = Vec::with_capacity(rounds);
    let before = ALLOCS.load(Ordering::Relaxed);
    let mut check = 0;
    for _ in 0..rounds {
        let start = Instant::now();
        check = black_box(batch());
        times.push(start.elapsed().as_nanos());
    }
    let allocations = ALLOCS.load(Ordering::Relaxed) - before;
    times.sort_unstable();
    let median = times[rounds / 2];
    let per_call = median as f64 / calls as f64;
    let allocs_per_round = allocations as f64 / rounds as f64;
    println!("{{\"name\":\"{name}\",\"lane\":\"{lane}\",\"median_ns\":{median},\"per_call_ns\":{per_call},\"allocs_per_round\":{allocs_per_round},\"check\":{check}}}");
}

fn fold_output(check: u64, output: impl Bytes) -> u64 {
    let bytes = black_box(output.u8s());
    check.wrapping_mul(31).wrapping_add(bytes.len() as u64)
        .wrapping_mul(31).wrapping_add(u64::from(bytes[bytes.len() / 2]))
        .wrapping_mul(31).wrapping_add(u64::from(bytes[bytes.len() - 1]))
}

macro_rules! measure_lanes {
    ($name:expr, $rounds:expr, $calls:expr, |$lane:ident| $batch:expr) => {
        measure($name, "hand", $rounds, $calls, { use crate::hand as $lane; $batch });
        #[cfg(not(hand_only))]
        measure($name, "pruv", $rounds, $calls, { use crate::sol as $lane; $batch });
    };
}

fn perf(rounds: usize, cell: &str) {
    match cell {
        "M" => {
            let events: Vec<_> = (0..100_000).map(|i| {
                let kind = i % 5;
                let id = format!("event-{i}");
                let prefix = if i % 2 == 0 { "  상태  " } else { "" };
                let (b, c, d) = match kind {
                    0 => ("tick-id", "", ""),
                    1 => ("completed", "제목", "delegation excerpt"),
                    2 => ("nested-id", "done", ""),
                    3 => ("", "text/plain", "webhook body"),
                    _ => ("", "", "{\"message\":\"연결\"}"),
                };
                (kind, id, b, c, d, prefix)
            }).collect();
            measure_lanes!("delivery_text", rounds, events.len(), |lane| || {
                black_box(&events).iter().fold(0, |check, (kind, a, b, c, d, prefix)| {
                    fold_output(check, lane::delivery_text(*kind, a, b, c, d, prefix))
                })
            });
            let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
            let calls = 10_000;
            measure_lanes!("request_id_shape", rounds, calls, |lane| || {
                (0..calls).fold(0, |check, _| {
                    fold_output(check, lane::request_id_shape(black_box(digest)))
                })
            });
        }
        "L" => {
            let body = "é😀abcd".repeat(10_000);
            let calls = 256;
            measure_lanes!("delivery_text", rounds, calls, |lane| || {
                (0..calls).fold(0, |check, _| {
                    fold_output(check, lane::delivery_text(3, "", "", "text/plain", black_box(&body), ""))
                })
            });
        }
        _ => panic!("expected M or L"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                #[cfg(hand_only)]
                println!("{}", case!(hand, line));
                #[cfg(not(hand_only))]
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL"),
    }
}
