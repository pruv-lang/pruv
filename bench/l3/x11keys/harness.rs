#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc_zeroed(layout)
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

fn checksum(values: &[i64]) -> u64 {
    values.iter().fold(values.len() as u64, |sum, &n| sum.wrapping_mul(31).wrapping_add(n as u64))
}

// The full output is folded once before timing; the timed loop only folds the ends.
fn ends(values: &[i64]) -> u64 {
    let values = black_box(values);
    let first = values.first().copied().unwrap_or(0);
    let last = values.last().copied().unwrap_or(0);
    (values.len() as u64).wrapping_add(first as u64).wrapping_add(last as u64)
}

fn sample(iterations: u64, digest: u64, mut call: impl FnMut() -> u64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = digest;
    for _ in 0..iterations { sum = sum.wrapping_add(black_box(call())); }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum}", ns as f64 / iterations as f64, allocations as f64 / iterations as f64);
}

macro_rules! perf {
    ($m:ident, $line:expr, $iterations:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        match words.next().unwrap() {
            "keysyms" => {
                let text = decode(words.next().unwrap());
                let text = std::str::from_utf8(&text).unwrap();
                let digest = checksum($m::keysyms(text).as_slice());
                sample($iterations, digest, || ends($m::keysyms(black_box(text)).as_slice()));
            }
            "find_cookie" => {
                let file = decode(words.next().unwrap());
                let display = decode(words.next().unwrap());
                let host = decode(words.next().unwrap());
                let display = std::str::from_utf8(&display).unwrap();
                let host = std::str::from_utf8(&host).unwrap();
                sample($iterations, 0, || {
                    let cookie = $m::find_cookie(black_box(&file), black_box(display), black_box(host));
                    (u64::from(cookie.found) << 48) + ((cookie.start as u64) << 24) + cookie.end as u64
                });
            }
            "free_rows" => {
                let map = decode(words.next().unwrap());
                let (min, max, per) = (number(&mut words), number(&mut words), number(&mut words));
                let digest = checksum($m::free_rows(&map, min, max, per).as_slice());
                sample($iterations, digest, || ends($m::free_rows(black_box(&map),
                    black_box(min), black_box(max), black_box(per)).as_slice()));
            }
            _ => panic!("unknown timing cell"),
        }
    }};
}

fn decode(hex: &str) -> Vec<u8> {
    if hex == "-" { return Vec::new(); }
    (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn csv(values: &[i64]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! answer {
    ($m:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        match words.next().unwrap() {
            "pad" => $m::pad(number(&mut words)).to_string(),
            "to_keysym" => $m::to_keysym(number(&mut words)).to_string(),
            "keysyms" => {
                let text = decode(words.next().unwrap());
                csv($m::keysyms(std::str::from_utf8(&text).unwrap()).as_slice())
            }
            "find_cookie" => {
                let file = decode(words.next().unwrap());
                let display = decode(words.next().unwrap());
                let host = decode(words.next().unwrap());
                let cookie = $m::find_cookie(&file, std::str::from_utf8(&display).unwrap(),
                    std::str::from_utf8(&host).unwrap());
                format!("{},{},{}", u8::from(cookie.found), cookie.start, cookie.end)
            }
            "next_packet" => {
                let buf = decode(words.next().unwrap());
                let ready = number(&mut words) != 0;
                let packet = $m::next_packet(&buf, ready, number(&mut words));
                format!("{},{},{}", u8::from(packet.need_more), packet.total, packet.action)
            }
            "remap_request" => {
                let mut out = [255; 16];
                $m::remap_request(number(&mut words), number(&mut words), &mut out);
                out.iter().map(|byte| format!("{byte:02x}")).collect::<String>()
            }
            "first_column" => {
                let map = decode(words.next().unwrap());
                $m::first_column(&map, number(&mut words), number(&mut words),
                    number(&mut words), number(&mut words)).to_string()
            }
            "free_rows" => {
                let map = decode(words.next().unwrap());
                csv($m::free_rows(&map, number(&mut words), number(&mut words), number(&mut words)).as_slice())
            }
            _ => panic!("unknown operation"),
        }
    }};
}

fn number(words: &mut std::str::SplitAsciiWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn main() {
    use std::io::{self, BufRead};
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 3 {
        let line = io::stdin().lock().lines().next().unwrap().unwrap();
        let iterations: u64 = args[2].parse().unwrap();
        match args[1].as_str() {
            "hand" => perf!(hand, line, iterations),
            #[cfg(not(hand_only))]
            "pruv" => perf!(sol, line, iterations),
            _ => panic!("unknown lane"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let rust = answer!(hand, line);
        #[cfg(hand_only)]
        println!("{rust}");
        #[cfg(not(hand_only))]
        println!("{rust}\t{}", answer!(sol, line));
    }
}
