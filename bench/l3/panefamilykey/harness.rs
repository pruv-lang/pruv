#[path = "hand/panefamilykey.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn hex(s: &str) -> String {
    if s.is_empty() { return "-".into(); }
    let mut encoded = String::new();
    for b in s.bytes() { write!(encoded, "{b:02x}").unwrap(); }
    encoded
}

fn text(input: &mut SplitWhitespace<'_>) -> String {
    let word = input.next().unwrap();
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn int(input: &mut SplitWhitespace<'_>) -> i64 {
    input.next().unwrap().parse().unwrap()
}

fn column<T>(input: &mut SplitWhitespace<'_>, read: fn(&mut SplitWhitespace<'_>) -> T) -> Vec<T> {
    (0..int(input)).map(|_| read(input)).collect()
}

// stderr: ns per call, allocations per call, peak heap above the starting level (bytes)
fn timed<T>(repeats: usize, mut f: impl FnMut() -> T) -> T {
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let allocs = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 1..repeats { black_box(f()); }
    let value = black_box(f());
    if repeats > 0 {
        let ns = start.elapsed().as_secs_f64() * 1e9 / repeats as f64;
        let per_call = (ALLOCS.load(Ordering::Relaxed) - allocs) as f64 / repeats as f64;
        let peak = PEAK.load(Ordering::Relaxed) - live;
        eprintln!("{ns} {per_call} {peak}");
    }
    value
}

// the packet's columns (kind 1 split, 2 leaf, else broken; left, right, dir, size, leaf) as the Node list
macro_rules! nodes {
    ($lane:ident, $input:ident) => {{
        let kind = column(&mut $input, int);
        let left = column(&mut $input, int);
        let right = column(&mut $input, int);
        let mut dir = column(&mut $input, text);
        let mut size = column(&mut $input, text);
        let mut leaf = column(&mut $input, text);
        let nodes: Vec<$lane::Node> = (0..kind.len()).map(|i| $lane::Node {
            kind: match kind[i] { 1 => $lane::NodeKind::Split, 2 => $lane::NodeKind::Leaf, _ => $lane::NodeKind::Broken },
            text: std::mem::take(&mut leaf[i]),
            dir: std::mem::take(&mut dir[i]),
            size: std::mem::take(&mut size[i]),
            a: left[i] as usize,
            b: right[i] as usize,
        }).collect();
        nodes
    }};
}

macro_rules! dispatch {
    ($lane:ident, $input:ident, $repeats:ident, $op:ident) => {{
        match $op {
            "constants" => format!("{} {} {} {} {} {} {} {}",
                hex(&$lane::storage_key()), hex(&$lane::last_chosen_key()), $lane::sets_max(), $lane::import_max(),
                $lane::name_max(), $lane::record_max(), hex(&$lane::default_ko()), hex(&$lane::default_en())),
            "clean" => {
                let name = text(&mut $input);
                hex(timed($repeats, || $lane::clean_set_name(black_box(&name))).as_str())
            }
            "legacy" => {
                let name = text(&mut $input);
                timed($repeats, || $lane::legacy_auto(black_box(&name))).map_or_else(|| "none".into(), |n| n.to_string())
            }
            "identity" => {
                let id = text(&mut $input);
                let copy = int(&mut $input) != 0;
                let name = text(&mut $input);
                let layout_ok = int(&mut $input) != 0;
                let word = $input.next().unwrap();
                let auto: Option<u64> = if word == "none" { None } else { Some(word.parse().unwrap()) };
                let root = int(&mut $input) as usize;
                let nodes = nodes!($lane, $input);
                timed($repeats, || $lane::set_identity(black_box(&id), copy, &name, layout_ok, auto, &nodes, root))
                    .map_or_else(|| "none".into(), |key| hex(&key))
            }
            _ => panic!("unknown operation: {}", $op),
        }
    }};
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let repeats = args.next().map_or(0, |n| n.parse().unwrap());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = line.split_whitespace();
        let op = input.next().unwrap();
        let result = match lane.as_str() {
            "hand" => dispatch!(hand, input, repeats, op),
            #[cfg(not(hand_only))]
            "pruv" => dispatch!(solution, input, repeats, op),
            _ => panic!("unknown lane: {}", lane),
        };
        assert!(input.next().is_none());
        println!("{result}");
    }
}
