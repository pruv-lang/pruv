#![allow(dead_code, unused_imports)]
// LMAP-CL / XY / ADT harness: `cases <file>` prints `<hand route> <hand perm> <pruv route> <pruv perm>` per channel line
// (hex of the UTF-8 bytes, `-` = empty; a route is the word below, `none` for None); `tables` prints the
// three constant tables from the Vec fns of both lanes; `perf <rounds> <M|L>` times guest_event_route on both lanes;
// `mem <M|L> <lane>` runs one lane once and prints its allocations and peak heap. The
// compiled Pruv module and hand Rust are the SOL / HAND path slots; one file serves rs/rust and rs/llvm (a Pruv
// `String` result is `PruvText` on llvm, K14G2-S1: `.as_str().to_string()`).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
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

// the two lanes have their own `Route` types: (number for the perf checksum, word for the judge)
macro_rules! route_fn {
    ($name:ident, $m:ident) => {
        fn $name(r: Option<$m::Route>) -> (u64, &'static str) {
            match r {
                None => (0, "none"),
                Some($m::Route::Attention) => (1, "attention"),
                Some($m::Route::AttentionCount) => (2, "attention-count"),
                Some($m::Route::SpeechStatus) => (3, "speech-status"),
                Some($m::Route::AppCommand) => (4, "app-command"),
                Some($m::Route::ThemeChanged) => (5, "theme-changed"),
                Some($m::Route::RemoteEvent) => (6, "remote-event"),
                Some($m::Route::RemoteLibraryEvent) => (7, "remote-library-event"),
                Some($m::Route::ForwardToWindow) => (8, "forward-to-window"),
            }
        }
    };
}
route_fn!(hand_route, hand);
route_fn!(sol_route, sol);

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }

fn case(line: &str) -> String {
    let c = unhex(line);
    format!("{} {} {} {}", hand_route(hand::guest_event_route(&c)).1, hand::guest_event_permission_first(&c) as u8,
            sol_route(sol::guest_event_route(&c)).1, sol::guest_event_permission_first(&c) as u8)
}

// `<forward list> <library list> <chrome list>` per lane, hex entries joined by ','
fn tables() {
    macro_rules! list { ($f:expr) => { $f.iter().map(|x| hx(x.as_str().as_bytes())).collect::<Vec<_>>().join(",") } }
    println!("hand {} {} {}", list!(hand::forward_to_window()), list!(hand::remote_library_events()), list!(hand::chrome_events()));
    println!("pruv {} {} {}", list!(sol::forward_to_window()), list!(sol::remote_library_events()), list!(sol::chrome_events()));
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// every name of every branch, near misses (one byte changed / dropped / added, case), prefix-only, empty
const NAMES: [&str; 24] = [
    "lair:attention", "remote:attention-count", "remote:speech-status", "lair:app-command", "remote:hello",
    "remote:permission", "remote:devices-changed", "remote:restarting", "lair:browser-downloads-changed",
    "lair:browser-history-changed", "lair:browser-bookmarks-changed", "lair:changed", "lair:error",
    "lair:draft-changed", "lair:notes-changed", "lair:boards-changed", "lair:file-changed", "lair:workspace-changed",
    "lair:coedit", "lair:comments-changed", "lair:remote-event", "remote:attention", "remote:theme-changed",
    "lair:browser-detected",
];
const MISSES: [&str; 10] = [
    "", "remote:", "lair:", "lair:changes", "Lair:changed", "remote:permissions", "lair:coedi", "remote:hello ",
    "lair:browser-history-change", "x",
];

fn channels(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let r = xs(&mut s) as usize;
        v.push(if i % 4 == 3 { MISSES[r % MISSES.len()] } else { NAMES[r % NAMES.len()] }.to_string());
    }
    v
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn cell_input(cell: &str) -> (Vec<String>, usize) {
    if cell == "M" { (channels(100), 2000) } else { (channels(100_000), 2) }
}

fn lanes<'a>(chs: &'a [String], reps: usize) -> Vec<(&'static str, Box<dyn Fn() -> u64 + 'a>)> {
    vec![
        ("route_hand", Box::new(move || (0..reps).map(|_| {
            black_box(chs).iter().map(|x| hand_route(hand::guest_event_route(x)).0).sum::<u64>()
        }).sum())),
        ("route_pruv", Box::new(move || (0..reps).map(|_| {
            black_box(chs).iter().map(|x| sol_route(sol::guest_event_route(x)).0).sum::<u64>()
        }).sum())),
    ]
}

// one run of one lane: its allocations and peak heap (run.py reads the max RSS of this process)
fn mem(cell: &str, lane: &str) {
    let (chs, reps) = cell_input(cell);
    let all = lanes(&chs, reps);
    let f = &all.iter().find(|x| x.0 == lane).unwrap().1;
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let live0 = LIVE.load(Ordering::Relaxed);
    PEAK.store(live0, Ordering::Relaxed);
    black_box(f());
    let (al, peak) = (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live0);
    println!("{{\"allocs\":{al},\"peak_heap\":{peak}}}");
}

fn perf(rounds: usize, cell: &str) {
    let (chs, reps) = cell_input(cell);
    let lanes = lanes(&chs, reps);
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut peaks = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let live0 = LIVE.load(Ordering::Relaxed);
                PEAK.store(live0, Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
                peaks[j] = peaks[j].max(PEAK.load(Ordering::Relaxed) - live0);
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"peak_bytes\":{},\"check\":{sum}}}", peaks[j]);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "tables" => tables(),
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        "mem" => mem(&args[2], &args[3]),
        _ => panic!("usage: cases <file> | tables | perf <rounds> <M|L> | mem <M|L> <lane>"),
    }
}
