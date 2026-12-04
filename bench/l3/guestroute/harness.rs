#![allow(dead_code, unused_imports)]
// LMAP-CL harness: `cases <file>` prints `<hand route> <hand perm> <pruv route> <pruv perm>` per channel line (hex of
// the UTF-8 bytes, `-` = empty); `tables` prints the two constant tables from the count / at fns of both lanes;
// `perf <rounds> <M|L>` times guest_event_route on both lanes. The compiled Pruv module and hand Rust are the SOL /
// HAND path slots; the OUTIMPL slot adds the rs/llvm result type.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }

fn case(line: &str) -> String {
    let c = unhex(line);
    format!("{} {} {} {}", hand::guest_event_route(&c), hand::guest_event_permission_first(&c) as u8,
            sol::guest_event_route(&c), sol::guest_event_permission_first(&c) as u8)
}

// `<forward list> <library list>` per lane, hex entries joined by ','
fn tables() {
    let h1: Vec<String> = (0..hand::forward_to_window_count()).map(|i| hx(hand::forward_to_window_at(i).text())).collect();
    let h2: Vec<String> = (0..hand::remote_library_event_count()).map(|i| hx(hand::remote_library_event_at(i).text())).collect();
    let p1: Vec<String> = (0..sol::forward_to_window_count()).map(|i| hx(sol::forward_to_window_at(i).text())).collect();
    let p2: Vec<String> = (0..sol::remote_library_event_count()).map(|i| hx(sol::remote_library_event_at(i).text())).collect();
    println!("hand {} {}", h1.join(","), h2.join(","));
    println!("pruv {} {}", p1.join(","), p2.join(","));
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// every name of every branch, near misses (one byte changed / dropped / added, case), prefix-only, empty
const NAMES: [&str; 22] = [
    "lair:attention", "remote:attention-count", "remote:speech-status", "lair:app-command", "remote:hello",
    "remote:permission", "remote:devices-changed", "remote:restarting", "lair:browser-downloads-changed",
    "lair:browser-history-changed", "lair:browser-bookmarks-changed", "lair:changed", "lair:error",
    "lair:draft-changed", "lair:notes-changed", "lair:boards-changed", "lair:file-changed", "lair:workspace-changed",
    "lair:coedit", "lair:comments-changed", "lair:remote-event", "remote:attention",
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

fn perf(rounds: usize, cell: &str) {
    let (chs, reps) = if cell == "M" { (channels(100), 2000usize) } else { (channels(100_000), 2usize) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("route_hand", Box::new(|| (0..reps).map(|_| {
            black_box(&chs).iter().map(|x| hand::guest_event_route(x) as u64).sum::<u64>()
        }).sum())),
        ("route_pruv", Box::new(|| (0..reps).map(|_| {
            black_box(&chs).iter().map(|x| sol::guest_event_route(x) as u64).sum::<u64>()
        }).sum())),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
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
        _ => panic!("usage: cases <file> | tables | perf <rounds> <M|L>"),
    }
}
