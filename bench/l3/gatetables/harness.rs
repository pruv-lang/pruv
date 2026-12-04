#![allow(dead_code, unused_imports)]
// LMAP-CH harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result type
// (`PruvOwned<u8>`). Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1, a text list is item hex joined by `,`.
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
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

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
            let hand_ch: Vec<String> = (0..hand::remote_request_channel_count()).map(|i| hx(hand::remote_request_channel_at(i).as_bytes())).collect();
            let sol_ch: Vec<String> = (0..sol::remote_request_channel_count()).map(|i| hx(sol::remote_request_channel_at(i).text())).collect();
            let hand_dr: Vec<String> = (0..hand::door_action_count()).map(|i| hx(hand::door_action_at(i).as_bytes())).collect();
            let sol_dr: Vec<String> = (0..sol::door_action_count()).map(|i| hx(sol::door_action_at(i).text())).collect();
            (format!("{}|{}|{}|{}|{}", hx(hand::remote_app_command_reply().as_bytes()), hand_ch.join(","),
                     hand::remote_request_channel_count(), hand_dr.join(","), hand::door_action_count()),
             format!("{}|{}|{}|{}|{}", hx(sol::remote_app_command_reply().text()), sol_ch.join(","),
                     sol::remote_request_channel_count(), sol_dr.join(","), sol::door_action_count()))
        }
        "R" => { let n = unhex(w[1]); ((hand::is_remote_request_channel(&n) as u8).to_string(), (sol::is_remote_request_channel(&n) as u8).to_string()) }
        "D" => { let n = unhex(w[1]); ((hand::is_door_action(&n) as u8).to_string(), (sol::is_door_action(&n) as u8).to_string()) }
        "H" => { let n = unhex(w[1]); (hand::host_admin_level(&n).to_string(), sol::host_admin_level(&n).to_string()) }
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
    let mut base: Vec<String> = (0..hand::remote_request_channel_count()).map(hand::remote_request_channel_at).collect();
    base.extend((0..hand::door_action_count()).map(hand::door_action_at));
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
fn perf(rounds: usize, cell: &str) {
    let (n, reps) = if cell == "M" { (100usize, 1000usize) } else { (100_000usize, 1usize) };
    let ns = names(n);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("chan_hand", Box::new(|| (0..reps).map(|_| ns.iter().map(|x| hand::is_remote_request_channel(black_box(x)) as u64).sum::<u64>()).sum())),
        ("chan_pruv", Box::new(|| (0..reps).map(|_| ns.iter().map(|x| sol::is_remote_request_channel(black_box(x)) as u64).sum::<u64>()).sum())),
        ("admin_hand", Box::new(|| (0..reps).map(|_| ns.iter().map(|x| hand::host_admin_level(black_box(x)) as u64).sum::<u64>()).sum())),
        ("admin_pruv", Box::new(|| (0..reps).map(|_| ns.iter().map(|x| sol::host_admin_level(black_box(x)) as u64).sum::<u64>()).sum())),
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
