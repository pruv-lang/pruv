#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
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
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { System.dealloc(ptr, layout) }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn number(s: &str) -> i64 { s.parse().unwrap() }
fn decode(s: &str) -> String {
    if s == "-" || s == "!" { return String::new(); }
    let bytes = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(2 * bytes.len());
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn rows(s: &str) -> impl Iterator<Item = Vec<&str>> {
    s.split(',').filter(|row| *row != "-").map(|row| row.split(':').collect())
}

#[derive(Default)]
struct Parts {
    types: Vec<i64>,
    texts: Vec<String>,
    synthetic: Vec<i64>,
    ignored: Vec<i64>,
}

impl Parts {
    fn parse(s: &str) -> Self {
        let mut parts = Self::default();
        for w in rows(s) {
            parts.types.push(number(w[0]));
            parts.texts.push(decode(w[1]));
            parts.synthetic.push(number(w[2]));
            parts.ignored.push(number(w[3]));
        }
        parts
    }
}

#[derive(Default)]
struct Messages {
    roles: Vec<i64>,
    summary: Vec<i64>,
    providers: Vec<String>,
    models: Vec<String>,
    ends: Vec<i64>,
}

impl Messages {
    fn parse(s: &str) -> Self {
        let mut messages = Self::default();
        for w in rows(s) {
            messages.roles.push(number(w[0]));
            messages.summary.push(number(w[1]));
            messages.providers.push(decode(w[2]));
            messages.models.push(decode(w[3]));
            messages.ends.push(number(w[4]));
        }
        messages
    }
}

macro_rules! fold {
    ($lane:ident, $m:expr, $p:expr) => {
        $lane::fold(&$m.roles, &$m.summary, &$m.providers, &$m.models, &$m.ends,
            &$p.types, &$p.texts, &$p.synthetic, &$p.ignored)
    };
}

macro_rules! text_of {
    ($lane:ident, $p:expr, $lo:expr, $hi:expr, $skip:expr) => {
        $lane::text_of(&$p.types, &$p.texts, &$p.synthetic, &$p.ignored, $lo, $hi, $skip)
    };
}

fn show_fold(kinds: &[i64], msgs: &[i64], counts: &[i64], texts: &[impl Bytes], model: i64) -> String {
    assert_eq!((kinds.len(), msgs.len(), counts.len()), (texts.len(), texts.len(), texts.len()));
    let mut encoded = model.to_string();
    for i in 0..kinds.len() {
        write!(encoded, ",{}:{}:{}:{}", kinds[i], msgs[i], counts[i], hex(texts[i].bytes())).unwrap();
    }
    encoded
}

macro_rules! encode_fold {
    ($out:ident) => { show_fold($out.kinds.as_slice(), $out.msgs.as_slice(), $out.counts.as_slice(), $out.texts.as_slice(), $out.model) };
}

fn case(line: &str) -> String {
    let w: Vec<_> = line.split(' ').collect();
    let boolean = |b| if b { "T" } else { "F" };
    match w[0] {
        "W" => format!("{}\t{}", hand::open_window_ms(), sol::open_window_ms()),
        "O" => {
            let (updated, now) = (number(w[1]), number(w[2]));
            format!("{}\t{}", boolean(hand::maybe_open(updated, now)), boolean(sol::maybe_open(updated, now)))
        }
        "K" => {
            let win = w[1] == "1";
            let folder = decode(if win { w[3] } else { w[2] });
            format!("{}\t{}", hex(hand::folder_key(&folder, win).bytes()), hex(sol::folder_key(&folder, win).bytes()))
        }
        "C" => {
            let title = decode(w[1]);
            format!("{}\t{}", hex(hand::clean_title(&title).bytes()), hex(sol::clean_title(&title).bytes()))
        }
        "B" => {
            let text = decode(w[1]);
            format!("{}\t{}", boolean(hand::is_blank(&text)), boolean(sol::is_blank(&text)))
        }
        "T" => {
            let parts = Parts::parse(w[4]);
            let (lo, hi, skip) = (number(w[2]), number(w[3]), w[1] == "1");
            format!("{}\t{}", hex(text_of!(hand, parts, lo, hi, skip).bytes()),
                hex(text_of!(sol, parts, lo, hi, skip).bytes()))
        }
        "F" => {
            let messages = Messages::parse(w[1]);
            let parts = Parts::parse(w[2]);
            let hand = fold!(hand, messages, parts);
            let pruv = fold!(sol, messages, parts);
            format!("{}\t{}", encode_fold!(hand), encode_fold!(pruv))
        }
        _ => panic!("unknown case {line}"),
    }
}

fn measure(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> usize, pruv: impl Fn() -> usize) {
    let lanes: [&dyn Fn() -> usize; 2] = [&hand, &pruv];
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocations = [0, 0];
    for run in lanes { black_box(run()); }
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let before = ALLOCS.load(Relaxed);
            let start = Instant::now();
            let mut checksum = 0usize;
            for _ in 0..calls { checksum = checksum.wrapping_add(black_box(lanes[lane]())); }
            times[lane].push(start.elapsed().as_nanos());
            allocations[lane] += ALLOCS.load(Relaxed) - before;
            black_box(checksum);
        }
    }
    for samples in &mut times { samples.sort_unstable(); }
    assert_eq!(hand(), pruv(), "{name} checksum");
    println!("{name} ({calls} calls) hand {} ns / {} allocs, Pruv {} ns / {} allocs",
        times[0][rounds / 2], allocations[0] / rounds as u64, times[1][rounds / 2], allocations[1] / rounds as u64);
}

fn perf(rounds: usize, cell: &str) {
    let count = if cell == "M" { 32 } else { 4096 };
    let parts = Parts {
        types: (0..count).map(|i| if i % 5 == 0 { 2 } else { 1 }).collect(),
        texts: vec!["  내용 😀\n".repeat(4); count],
        synthetic: vec![0; count],
        ignored: vec![0; count],
    };
    let hi = count as i64;
    measure("text_of", rounds, if cell == "M" { 10_000 } else { 250 },
        || black_box(text_of!(hand, black_box(&parts), 0, hi, false)).bytes().len(),
        || black_box(text_of!(sol, black_box(&parts), 0, hi, false)).bytes().len());
    measure("folder_key tiny", rounds, if cell == "M" { 10_000 } else { 1_000_000 },
        || black_box(hand::folder_key(black_box("c:/dev/lair//"), true)).bytes().len(),
        || black_box(sol::folder_key(black_box("c:/dev/lair//"), true)).bytes().len());
    if cell == "L" {
        let messages = Messages {
            roles: (0..count).map(|i| (i % 2 + 1) as i64).collect(),
            summary: vec![0; count],
            providers: vec!["provider".to_owned(); count],
            models: vec!["model".to_owned(); count],
            ends: (1..=hi).collect(),
        };
        measure("fold", rounds, 250,
            || black_box(fold!(hand, black_box(&messages), black_box(&parts))).kinds.len(),
            || black_box(fold!(sol, black_box(&messages), black_box(&parts))).kinds.len());
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}", case(line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases FILE | perf ROUNDS M|L"),
    }
}
