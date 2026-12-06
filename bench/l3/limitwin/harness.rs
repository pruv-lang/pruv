#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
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

fn sample(iterations: u64, initial: u64, mut call: impl FnMut() -> u64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let mut sum = initial;
    for _ in 0..iterations {
        sum = sum.wrapping_add(black_box(call()));
    }
    let ns = start.elapsed().as_nanos();
    let allocations = ALLOCS.load(Relaxed) - before;
    println!("{} {} {sum}", ns as f64 / iterations as f64, allocations as f64 / iterations as f64);
}

fn digest(values: &[i64]) -> u64 {
    values.iter().fold(values.len() as u64, |sum, &n| sum.wrapping_mul(31).wrapping_add(n as u64))
}

fn decode(hex: &str) -> String {
    if hex == "-" { return String::new(); }
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn list<T>(text: &str, parse: impl Fn(&str) -> T) -> Vec<T> {
    if text == "-" { return Vec::new(); }
    text.split(',').map(parse).collect()
}

fn number(text: &str) -> i64 { text.parse().unwrap() }
fn boolean(text: &str) -> bool { number(text) != 0 }
fn timestamp(text: &str) -> Option<i64> { (text != "-").then(|| number(text)) }
fn csv(numbers: &[i64]) -> String {
    if numbers.is_empty() { return "-".into(); }
    numbers.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! evaluate {
    ($lane:ident, $line:expr) => {{
        let words: Vec<_> = $line.split_ascii_whitespace().collect();
        let n = |at: usize| number(words[at]);
        let b = |at: usize| boolean(words[at]);
        let t = |at: usize| timestamp(words[at]);
        match words[0] {
            "order" => $lane::window_order_index(&decode(words[1])).to_string(),
            "label" => {
                let result = $lane::window_label_code(b(1), n(2), b(3));
                csv(&[result.code, result.n])
            }
            "level" => $lane::limit_level(n(1)).to_string(),
            "passed" => i64::from($lane::passed(t(1), n(2))).to_string(),
            "stale" => i64::from($lane::window_stale(t(1), n(2))).to_string(),
            "text" => $lane::window_text_code(b(1), t(2), t(3), n(4), b(5)).to_string(),
            "sort" => csv($lane::sorted_windows(&list(words[1], number), &list(words[2], boolean), &list(words[3], number)).as_slice()),
            "subscription" => i64::from($lane::subscription(&decode(words[1]))).to_string(),
            "top" => $lane::top_window(&list(words[1], boolean), &list(words[2], boolean), &list(words[3], number)).to_string(),
            "usage" => {
                let result = $lane::read_usage(n(1), n(2), n(3), n(4), n(5), n(6), n(7));
                csv(&[result.status, result.input, result.output, result.cached])
            }
            "version" => match $lane::parse_version(&decode(words[1])) {
                Some(v) => csv(&[v.major, v.minor, v.patch]),
                None => "-".into(),
            },
            "older" => {
                let version = $lane::Version { major: n(1), minor: n(2), patch: n(3) };
                let minimum = $lane::Version { major: n(4), minor: n(5), patch: n(6) };
                i64::from($lane::version_older(version, minimum)).to_string()
            }
            "minimum" => {
                let v = $lane::minimum_version();
                csv(&[v.major, v.minor, v.patch])
            }
            _ => panic!("unknown operation {}", words[0]),
        }
    }};
}

macro_rules! perf {
    ($lane:ident, $line:expr, $iterations:expr) => {{
        let words: Vec<_> = $line.split_ascii_whitespace().collect();
        match words[0] {
            "sort" => {
                let (ids, scoped, ranks) = (list(words[1], number), list(words[2], boolean), list(words[3], number));
                let initial = digest($lane::sorted_windows(&ids, &scoped, &ranks).as_slice());
                sample($iterations, initial, || {
                    let out = $lane::sorted_windows(black_box(&ids), black_box(&scoped), black_box(&ranks));
                    let out = black_box(out.as_slice());
                    out.len() as u64 + *out.first().unwrap() as u64 + *out.last().unwrap() as u64
                });
            }
            "top" => {
                let (passed, scoped, used) = (list(words[1], boolean), list(words[2], boolean), list(words[3], number));
                sample($iterations, 0, || $lane::top_window(black_box(&passed), black_box(&scoped), black_box(&used)) as u64);
            }
            "version" => {
                let text = decode(words[1]);
                sample($iterations, 0, || match $lane::parse_version(black_box(&text)) {
                    Some(v) => digest(&[v.major, v.minor, v.patch]),
                    None => 0,
                });
            }
            _ => panic!("unknown timing cell"),
        }
    }};
}

fn main() {
    let mut lines = io::stdin().lock().lines();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        let line = lines.next().unwrap().unwrap();
        let iterations = args[1].parse().unwrap();
        match args[0].as_str() {
            "hand" => perf!(hand, line, iterations),
            #[cfg(not(hand_only))]
            "pruv" => perf!(sol, line, iterations),
            _ => panic!("unknown lane"),
        }
        return;
    }
    for line in lines {
        let line = line.unwrap();
        let hand = evaluate!(hand, line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}\t{}", evaluate!(sol, line));
    }
}
