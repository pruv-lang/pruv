#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(p, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn number<'a>(words: &mut impl Iterator<Item = &'a str>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn encode<T: Bytes>(value: T) -> String {
    let value = value.bytes();
    if value.is_empty() {
        return "-".to_owned();
    }
    let digits = b"0123456789abcdef";
    let mut out = String::with_capacity(value.len() * 2);
    for &byte in value {
        out.push(digits[(byte >> 4) as usize] as char);
        out.push(digits[(byte & 15) as usize] as char);
    }
    out
}

fn integer(value: i64) -> String {
    value.to_string()
}

/// Returns "hand|pruv" (or only hand under hand_only) for one case line.
fn run(line: &str) -> String {
    let mut words = line.split_whitespace();
    let kind = words.next().unwrap();
    macro_rules! both {
        ($format:ident, $call:ident($($arg:expr),* $(,)?)) => {{
            let h = $format(hand::$call($($arg),*));
            #[cfg(hand_only)]
            let result = h;
            #[cfg(not(hand_only))]
            let result = {
                let p = $format(pruv::$call($($arg),*));
                format!("{h}|{p}")
            };
            result
        }};
    }
    match kind {
        "K" => match number(&mut words) {
            0 => both!(integer, scan_max_urls()),
            1 => both!(integer, sample_models()),
            2 => both!(integer, name_host_max()),
            index => panic!("bad constant index {index}"),
        },
        "U" | "M" | "Z" => {
            let text = decode(words.next().unwrap());
            let max = number(&mut words);
            match kind {
                "U" => both!(encode, dedupe_urls(&text, max)),
                "M" => both!(encode, sample_text(&text, max)),
                "Z" => both!(encode, scan_sample(&text, max)),
                _ => unreachable!(),
            }
        }
        "R" => {
            let [host, path, port] = std::array::from_fn(|_| decode(words.next().unwrap()));
            both!(integer, product_of(&host, &path, &port))
        }
        "F" => {
            let [has, down] = std::array::from_fn(|_| number(&mut words));
            both!(integer, failed_flags(has != 0, down != 0))
        }
        "N" => {
            let host = decode(words.next().unwrap());
            let taken = decode(words.next().unwrap());
            both!(encode, default_name(&host, &taken))
        }
        _ => panic!("bad case kind {kind}"),
    }
}

fn cases() {
    for line in io::stdin().lock().lines() {
        println!("{}", run(&line.unwrap()));
    }
}

fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        black_box(f());
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - before)
}

#[cfg(not(hand_only))]
fn perf(cell: &str, rounds: usize, reps: usize) {
    use std::fmt::Write;

    let mut lines = String::new();
    let host = "localhost:11434";
    let mut taken = String::new();
    let ring = [
        ("LOCALHOST", "/", "11434"),
        ("127.0.0.1", "/", "5000"),
        ("[::1]", "/", "1234"),
        ("::1", "/", "8080"),
        ("localhost", "/api", "11434"),
        ("example.org", "/", "5000"),
        ("localhost", "/", "05000"),
    ];
    let (batches, calls_per_batch) = match cell {
        "dedupe_urls_L" => {
            for i in 0..20_000 {
                if i % 16 == 15 {
                    lines.push_str("0\n");
                } else {
                    writeln!(lines, "1http://localhost:{}", 11434 + i % 16).unwrap();
                }
            }
            assert!(hand::dedupe_urls(&lines, 16).bytes() == pruv::dedupe_urls(&lines, 16).bytes());
            (1, 1)
        }
        "default_name_L" => {
            taken.push_str("local · localhost:11434");
            for n in 2..=800 {
                write!(taken, "\nlocal · localhost:11434 {n}").unwrap();
            }
            assert!(hand::default_name(host, &taken).bytes() == pruv::default_name(host, &taken).bytes());
            (1, 1)
        }
        "product_of_tiny" => {
            for &(host, path, port) in &ring {
                assert_eq!(
                    hand::product_of(host, path, port),
                    pruv::product_of(host, path, port),
                );
            }
            (reps * 100, ring.len())
        }
        _ => panic!("bad perf cell {cell}"),
    };
    let calls = (batches * calls_per_batch) as f64;

    macro_rules! lane_run {
        ($lane:ident) => {
            match cell {
                "dedupe_urls_L" => measure(batches, || {
                    let (text, max) = black_box((lines.as_str(), 16));
                    $lane::dedupe_urls(text, max)
                }),
                "default_name_L" => measure(batches, || {
                    let (host, taken) = black_box((host, taken.as_str()));
                    $lane::default_name(host, taken)
                }),
                "product_of_tiny" => measure(batches, || {
                    let mut sum = 0;
                    for &(host, path, port) in black_box(&ring) {
                        sum += $lane::product_of(host, path, port);
                    }
                    sum
                }),
                _ => unreachable!(),
            }
        };
    }
    for round in 0..rounds {
        let (h, p);
        if round % 2 == 0 {
            h = lane_run!(hand);
            p = lane_run!(pruv);
        } else {
            p = lane_run!(pruv);
            h = lane_run!(hand);
        }
        for (lane, (ns, allocs)) in [("hand", h), ("pruv", p)] {
            println!("{cell} {lane} {} {}", ns as f64 / calls, allocs as f64 / calls);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => cases(),
        #[cfg(not(hand_only))]
        Some("perf") => perf(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases | perf <cell> <rounds> <reps>"),
    }
}
