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
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(size: u64) {
    let live = LIVE.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(live, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        grow(layout.size() as u64);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        grow(size as u64);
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
impl Bytes for sol::pruv_owned::PruvText { fn u8s(&self) -> &[u8] { self.as_slice() } }

fn hex(text: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(2 * text.len());
    for byte in text.iter() {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

// the case row keeps `kind a b c d prefix`; the Event value is built only here
macro_rules! event {
    ($lane:ident, $kind:expr, $a:expr, $b:expr, $c:expr, $d:expr) => {{
        let (a, b, c, d): (String, String, String, String) = ($a, $b, $c, $d);
        match $kind {
            0 => $lane::Event::Tick(a, b),
            1 => $lane::Event::Delegation(a, b, c, d),
            2 => $lane::Event::Task(a, b, c),
            3 => $lane::Event::Webhook(c, d),
            4 => $lane::Event::Connector(a, d),
            kind => panic!("unknown kind {kind}"),
        }
    }};
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut fields = $line.split_ascii_whitespace();
        let result = match fields.next().unwrap() {
            "I" => $lane::request_id_shape(fields.next().unwrap()),
            "T" => {
                let kind: u8 = fields.next().unwrap().parse().unwrap();
                let [a, b, c, d, prefix] = std::array::from_fn(|_| decode(fields.next().unwrap()));
                $lane::delivery_text(&event!($lane, kind, a, b, c, d), &prefix)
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
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let mut check = 0;
    for _ in 0..rounds {
        let start = Instant::now();
        check = black_box(batch());
        times.push(start.elapsed().as_nanos());
    }
    let allocations = ALLOCS.load(Ordering::Relaxed) - before;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    times.sort_unstable();
    let median = times[rounds / 2];
    let per_call = median as f64 / calls as f64;
    let allocs_per_round = allocations as f64 / rounds as f64;
    println!("{{\"name\":\"{name}\",\"lane\":\"{lane}\",\"median_ns\":{median},\"per_call_ns\":{per_call},\"allocs_per_round\":{allocs_per_round},\"peak\":{peak},\"check\":{check}}}");
}

fn fold_output(check: u64, output: impl Bytes) -> u64 {
    let bytes = black_box(output.u8s());
    check.wrapping_mul(31).wrapping_add(bytes.len() as u64)
        .wrapping_mul(31).wrapping_add(u64::from(bytes[bytes.len() / 2]))
        .wrapping_mul(31).wrapping_add(u64::from(bytes[bytes.len() - 1]))
}

// 100,000 mixed events with their prefixes
macro_rules! mixed {
    ($lane:ident) => {
        (0..100_000).map(|i| {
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
            (event!($lane, kind, id, b.to_string(), c.to_string(), d.to_string()), prefix)
        }).collect::<Vec<_>>()
    };
}

// `only` (hand | pruv) runs one lane, for the max RSS of that lane alone
macro_rules! lanes {
    ($only:expr, $label:expr, $lane:ident, $rounds:expr, $cell:expr) => {
        if $only.map_or(true, |o: &str| o == $label) {
            match $cell {
                "M" => {
                    let events = mixed!($lane);
                    measure("delivery_text", $label, $rounds, events.len(), || {
                        black_box(&events).iter().fold(0, |check, (event, prefix)| {
                            fold_output(check, $lane::delivery_text(event, prefix))
                        })
                    });
                    let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
                    let calls = 10_000;
                    measure("request_id_shape", $label, $rounds, calls, || {
                        (0..calls).fold(0, |check, _| fold_output(check, $lane::request_id_shape(black_box(digest))))
                    });
                }
                "L" => {
                    let body = "é😀abcd".repeat(10_000);
                    let event = event!($lane, 3, String::new(), String::new(), "text/plain".to_string(), body);
                    let calls = 256;
                    measure("delivery_text", $label, $rounds, calls, || {
                        (0..calls).fold(0, |check, _| fold_output(check, $lane::delivery_text(black_box(&event), "")))
                    });
                }
                _ => panic!("expected M or L"),
            }
        }
    };
}

fn perf(rounds: usize, cell: &str, only: Option<&str>) {
    lanes!(only, "hand", hand, rounds, cell);
    #[cfg(not(hand_only))]
    lanes!(only, "pruv", sol, rounds, cell);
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
        "perf" => perf(args[2].parse().unwrap(), &args[3], args.get(4).map(String::as_str)),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL [hand|pruv]"),
    }
}
