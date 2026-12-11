#![allow(dead_code, unused_imports)]
// LMAP-CH / LMAP-XX harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; one file serves rs/rust and rs/llvm (a Pruv
// `String` result is `PruvText` on llvm, K14G2-S1: `.as_str().to_string()`). Encodings as judge.mjs: text hex (`-`
// empty), bool 0 / 1, a level `none` / `view` / `change`, a text list is item hex joined by `,`.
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

// the two lanes have their own `AdminLevel` types
macro_rules! level_fn {
    ($name:ident, $m:ident) => {
        fn $name(l: Option<$m::AdminLevel>) -> (u64, &'static str) {
            match l {
                None => (0, "none"),
                Some($m::AdminLevel::View) => (1, "view"),
                Some($m::AdminLevel::Change) => (2, "change"),
            }
        }
    };
}
level_fn!(hand_level, hand);
level_fn!(sol_level, sol);

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }

// C | R name | D name | H name
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => {
            let hand_ch: Vec<String> = hand::remote_request_channels().iter().map(|s| hx(s.as_bytes())).collect();
            let sol_ch: Vec<String> = sol::remote_request_channels().iter().map(|s| hx(s.as_str().as_bytes())).collect();
            let hand_dr: Vec<String> = hand::door_actions().iter().map(|s| hx(s.as_bytes())).collect();
            let sol_dr: Vec<String> = sol::door_actions().iter().map(|s| hx(s.as_str().as_bytes())).collect();
            (format!("{}|{}|{}|{}|{}", hx(hand::remote_app_command_reply().as_bytes()), hand_ch.join(","), hand_ch.len(),
                     hand_dr.join(","), hand_dr.len()),
             format!("{}|{}|{}|{}|{}", hx(sol::remote_app_command_reply().as_str().to_string().as_bytes()), sol_ch.join(","),
                     sol_ch.len(), sol_dr.join(","), sol_dr.len()))
        }
        "R" => { let n = unhex(w[1]); ((hand::is_remote_request_channel(&n) as u8).to_string(), (sol::is_remote_request_channel(&n) as u8).to_string()) }
        "D" => { let n = unhex(w[1]); ((hand::is_door_action(&n) as u8).to_string(), (sol::is_door_action(&n) as u8).to_string()) }
        "H" => { let n = unhex(w[1]); (hand_level(hand::host_admin_level(&n)).1.to_string(), sol_level(sol::host_admin_level(&n)).1.to_string()) }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// the names a gate sees: every table entry, near misses one byte off (changed, dropped, added), prefix-only, empty,
// inherited keys; `n` names drawn from that pool
fn names(n: usize) -> Vec<String> {
    let mut pool: Vec<String> = Vec::new();
    let mut base: Vec<String> = hand::remote_request_channels();
    base.extend(hand::door_actions());
    base.extend(["status", "audit-list", "tailscale-serve-state", "person-remove-project", "cli-install", "people-list",
                 "invite-revoke", "oidc-set"].iter().map(|s| s.to_string()));
    for b in &base {
        pool.push(b.clone());
        let mut v = b.clone().into_bytes();
        let k = v.len() - 1;
        v[k] ^= 1;
        pool.push(String::from_utf8(v).unwrap());
        pool.push(b[..b.len() - 1].to_string());
        pool.push(format!("{b}x"));
    }
    for s in ["remote:", "internal:", "device.", "remote.", "", "toString", "__proto__", "constructor", "hasOwnProperty",
              "valueOf", "REMOTE:LOGS", "person-"] {
        pool.push(s.to_string());
    }
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| pool[(xs(&mut s) % pool.len() as u64) as usize].clone()).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// M: 100 names (1000 passes per round); L: 100,000 names (one pass per round)
fn perf(rounds: usize, cell: &str, only: Option<&str>) {
    let (n, reps) = if cell == "M" { (100usize, 1000usize) } else { (100_000usize, 1usize) };
    let ns = names(n);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("chan_hand", Box::new(|| (0..reps).map(|_| ns.iter().map(|x| hand::is_remote_request_channel(black_box(x)) as u64).sum::<u64>()).sum())),
        ("chan_pruv", Box::new(|| (0..reps).map(|_| ns.iter().map(|x| sol::is_remote_request_channel(black_box(x)) as u64).sum::<u64>()).sum())),
        ("admin_hand", Box::new(|| (0..reps).map(|_| ns.iter().map(|x| hand_level(hand::host_admin_level(black_box(x))).0).sum::<u64>()).sum())),
        ("admin_pruv", Box::new(|| (0..reps).map(|_| ns.iter().map(|x| sol_level(sol::host_admin_level(black_box(x))).0).sum::<u64>()).sum())),
    ];
    // `rss <lane> <cell>`: run that lane once and leave (run.py reads the process max RSS)
    if let Some(name) = only {
        black_box((lanes.iter().find(|l| l.0 == name).unwrap().1)());
        return;
    }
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
        "perf" => perf(args[2].parse().unwrap(), &args[3], None),
        "rss" => perf(0, &args[3], Some(&args[2])),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L> | rss <lane> <M|L>"),
    }
}
