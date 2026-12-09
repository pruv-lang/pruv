#![allow(dead_code, unused_imports)]
// LMAP-CK / LMAP-XO harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times hand
// and Pruv (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots. The host part lives
// here: it reads the schedule record (JS truthiness) into the entry params, maps the result string to `RunResult` and
// rebuilds `{event, pending}` from `RunEvent`. Case encodings as judge.mjs.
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
        let size = l.size() as u64;
        PEAK.fetch_max(LIVE.fetch_add(size, Ordering::Relaxed) + size, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn b(x: bool) -> u8 { x as u8 }

macro_rules! host {
    ($lane:ident, $event:ident, $result:ident) => {
        // the host rebuild of `{event, pending}` (events are the judge's `{id}` objects)
        fn $event(event: Option<$lane::RunEvent>) -> String {
            match event {
                None => "null".into(),
                Some($lane::RunEvent::Pending) => r#"{"event":{"id":"p0"},"pending":true}"#.into(),
                Some($lane::RunEvent::Latest) => r#"{"event":{"id":"L"},"pending":false}"#.into(),
            }
        }
        // the host mapping of `localState.lastResult`
        fn $result(text: &str) -> $lane::RunResult {
            match text {
                "ok" => $lane::RunResult::Okay,
                "empty" => $lane::RunResult::Empty,
                "fail" => $lane::RunResult::Fail,
                "timeout" => $lane::RunResult::Timeout,
                _ => $lane::RunResult::Other,
            }
        }
    };
}
host!(hand, hand_event, hand_result);
host!(sol, sol_event, sol_result);

// R repeat github pending latest | F local script state result failSeq seenFailSeq
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "R" => {
            let rg = w[1] == "github";
            let hg = w[2] == "G";
            let first = w[3].split(',').next() == Some("E");
            let latest = w[4] == "E";
            let h = hand_event(hand::schedule_run_event(rg, hg, first, latest));
            let p = sol_event(sol::schedule_run_event(rg, hg, first, latest));
            format!("{h}\t{p}")
        }
        "F" => {
            let (local, script) = (w[1] == "1", w[2] == "1");
            let text: Option<String> = if w[3] == "U" || w[4] == "U" { None } else { Some(unhex(w[4])) };
            let seq = |x: &str| if x == "U" { 0 } else { x.parse::<i64>().unwrap() };
            let (f, s) = (seq(w[5]), seq(w[6]));
            let h = hand::schedule_failure_unseen(local, script, text.as_deref().map(hand_result), f, s);
            let p = sol::schedule_failure_unseen(local, script, text.as_deref().map(sol_result), f, s);
            format!("{}\t{}", b(h), b(p))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

struct Sched { rg: bool, hg: bool, first: bool, latest: bool, local: bool, script: bool,
               hand_res: Option<hand::RunResult>, sol_res: Option<sol::RunResult>, f: i64, s: i64 }

// schedules covering each branch: repeat github or not, github present or not, first pending truthy or not, latest or
// not; local / script / plain; each result variant and absent; seqs equal / above / below
fn scheds(count: usize) -> Vec<Sched> {
    let mut st: u64 = 0x9E3779B97F4A7C15;
    let words: [Option<&str>; 8] = [Some("fail"), Some("timeout"), Some("ok"), Some("empty"), Some("unobservable"),
        Some(""), None, Some("fail")];
    let mut v = Vec::with_capacity(count);
    for _ in 0..count {
        let r = xs(&mut st);
        let base = (r >> 40) as i64 % 1000;
        let word = words[((r >> 16) % words.len() as u64) as usize];
        v.push(Sched {
            rg: r % 4 != 0, hg: (r >> 2) % 5 != 0, first: (r >> 8) % 2 != 0, latest: (r >> 10) % 3 != 0,
            local: (r >> 12) % 3 == 0, script: (r >> 14) % 4 == 0,
            hand_res: word.map(hand_result), sol_res: word.map(sol_result),
            f: base + ((r >> 24) % 3) as i64 - 1, s: base,
        });
    }
    v
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (count, reps) = if cell == "M" { (100usize, 1000usize) } else { (100_000usize, 1usize) };
    let ss = scheds(count);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("event_hand", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| match hand::schedule_run_event(black_box(x.rg), x.hg, x.first, x.latest) { None => 0u64, Some(hand::RunEvent::Pending) => 1, Some(hand::RunEvent::Latest) => 2 }).sum::<u64>()).sum())),
        ("event_pruv", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| match sol::schedule_run_event(black_box(x.rg), x.hg, x.first, x.latest) { None => 0u64, Some(sol::RunEvent::Pending) => 1, Some(sol::RunEvent::Latest) => 2 }).sum::<u64>()).sum())),
        ("opt_hand", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| hand::schedule_failure_unseen(black_box(x.local), x.script, black_box(x.hand_res), x.f, x.s) as u64).sum::<u64>()).sum())),
        ("opt_pruv", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| sol::schedule_failure_unseen(black_box(x.local), x.script, black_box(x.sol_res), x.f, x.s) as u64).sum::<u64>()).sum())),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        let mut peaks = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let live = LIVE.load(Ordering::Relaxed);
                PEAK.store(live, Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                let ns = t.elapsed().as_nanos();
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
                peaks[j] = peaks[j].max(PEAK.load(Ordering::Relaxed) - live);
                times[j].push(ns);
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
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
