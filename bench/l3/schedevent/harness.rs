#![allow(dead_code, unused_imports)]
// LMAP-CK harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times hand and Pruv
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots. The host part lives here: it reads
// the schedule record (JS truthiness) into the entry params and rebuilds `{event, pending}` from the kind code.
// @PRUV_OPT@ is the Pruv call for the `Option<String>` entry: on rs/rust the entry itself, on rs/llvm (LGOPTSTR-L1:
// the module without that entry) the (has, text) pair entry. Case encodings as judge.mjs.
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

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn b(x: bool) -> u8 { x as u8 }

// the host rebuild of `{event, pending}` (events are the judge's `{id}` objects)
fn rebuild(kind: i64) -> String {
    match kind {
        0 => "null".into(),
        1 => r#"{"event":{"id":"p0"},"pending":true}"#.into(),
        2 => r#"{"event":{"id":"L"},"pending":false}"#.into(),
        k => format!("BAD{k}"),
    }
}

fn pruv_opt(local: bool, watch: bool, o: &Option<String>, f: i64, s: i64) -> bool { @PRUV_OPT@ }

// R repeat github pending latest | F local watch state result failSeq seenFailSeq
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "R" => {
            let rg = w[1] == "github";
            let hg = w[2] == "G";
            let items: Vec<&str> = if w[3] == "-" { vec![] } else { w[3].split(',').collect() };
            let (pc, ft, hl) = (items.len() as i64, items.first() == Some(&"E"), w[4] == "E");
            let h = hand::schedule_run_event_kind(rg, hg, pc, ft, hl);
            let p = sol::schedule_run_event_kind(rg, hg, pc, ft, hl);
            format!("{}\t{}", rebuild(h), rebuild(p))
        }
        "F" => {
            let (l, wa) = (w[1] == "1", w[2] == "1");
            let o: Option<String> = if w[3] == "U" || w[4] == "U" { None } else { Some(unhex(w[4])) };
            let seq = |x: &str| if x == "U" { 0 } else { x.parse::<i64>().unwrap() };
            let (f, s) = (seq(w[5]), seq(w[6]));
            let (has, text) = (o.is_some(), o.as_deref().unwrap_or(""));
            let h = format!("{}{}", b(hand::schedule_failure_unseen(l, wa, &o, f, s)),
                            b(hand::schedule_failure_unseen_pair(l, wa, has, text, f, s)));
            let p = format!("{}{}", b(pruv_opt(l, wa, &o, f, s)), b(sol::schedule_failure_unseen_pair(l, wa, has, text, f, s)));
            format!("{h}\t{p}")
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

struct Sched { rg: bool, hg: bool, pc: i64, ft: bool, hl: bool, local: bool, watch: bool, res: Option<String>, f: i64, s: i64 }

// schedules covering each branch: repeat github or not, github present or not, pending empty / truthy / falsy first,
// latest or not; local / watch / plain; results of each failure word, near misses ('fai', 'failed', 'Timeout',
// 'unobservabl', 'ok'), '' and absent; seqs equal / above / below
fn scheds(count: usize) -> Vec<Sched> {
    let mut st: u64 = 0x9E3779B97F4A7C15;
    let words: [Option<&str>; 11] = [Some("fail"), Some("timeout"), Some("unobservable"), Some("ok"), Some("fai"),
        Some("failed"), Some("Timeout"), Some("unobservabl"), Some(""), None, Some("success")];
    let mut v = Vec::with_capacity(count);
    for _ in 0..count {
        let r = xs(&mut st);
        let base = (r >> 40) as i64 % 1000;
        v.push(Sched {
            rg: r % 4 != 0, hg: (r >> 2) % 5 != 0, pc: ((r >> 5) % 4) as i64, ft: (r >> 8) % 4 != 0, hl: (r >> 10) % 3 != 0,
            local: (r >> 12) % 3 == 0, watch: (r >> 14) % 4 == 0,
            res: words[((r >> 16) % words.len() as u64) as usize].map(|x| x.to_string()),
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
        ("kind_hand", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| hand::schedule_run_event_kind(black_box(x.rg), x.hg, x.pc, x.ft, x.hl) as u64).sum::<u64>()).sum())),
        ("kind_pruv", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| sol::schedule_run_event_kind(black_box(x.rg), x.hg, x.pc, x.ft, x.hl) as u64).sum::<u64>()).sum())),
        ("opt_hand", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| hand::schedule_failure_unseen(black_box(x.local), x.watch, black_box(&x.res), x.f, x.s) as u64).sum::<u64>()).sum())),
        ("opt_pruv", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| pruv_opt(black_box(x.local), x.watch, black_box(&x.res), x.f, x.s) as u64).sum::<u64>()).sum())),
        ("pair_hand", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| hand::schedule_failure_unseen_pair(black_box(x.local), x.watch, x.res.is_some(), black_box(x.res.as_deref().unwrap_or("")), x.f, x.s) as u64).sum::<u64>()).sum())),
        ("pair_pruv", Box::new(|| (0..reps).map(|_| ss.iter().map(|x| sol::schedule_failure_unseen_pair(black_box(x.local), x.watch, x.res.is_some(), black_box(x.res.as_deref().unwrap_or("")), x.f, x.s) as u64).sum::<u64>()).sum())),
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
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
