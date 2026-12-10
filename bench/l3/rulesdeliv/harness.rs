#![allow(dead_code, unused_imports)]
// LMAP-YV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <lane> <n>` runs one lane
// (`pending|key|info`_`hand|pruv`) once warm and once timed. The compiled Pruv module is @SOL@, the hand Rust @HAND@;
// one file serves rs/rust and rs/llvm (a String result is read with `.as_str()`).
// Line formats (text `x<hex>`, so the empty text is `x`; an optional value is `-`):
//   L <has_binding> <thread_id> <last_turn_id> <turns>
//   N <delivery> <has_binding> <thread_id> <last_turn_id> <turns>
//   P <delivery> <has_binding> <thread_id> <last_turn_id> <turns> <current_version>
//   K|I <language> <app_actions> <memory> <web> <guides> <codex>
// turns: `-` or `<id>:<status c|f|o>:<narration 0|1|->:<version>` joined by `,`.
// delivery: system | thread-start | prefix | resume-inject (the judge's runner maps anything else to system).
// Output: L / N `0|1`; P `1|0|u`; K the key hex; I `<omitted>|<base key hex or ->|<b|n>` (the judge's form).
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(live, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn ounhex(h: &str) -> Option<String> { if h == "-" { None } else { Some(unhex(h)) } }
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn flag(w: &str) -> bool { w == "1" }
fn oflag(w: &str) -> Option<bool> { if w == "-" { None } else { Some(w == "1") } }
fn b(v: bool) -> String { (v as u8).to_string() }
fn pending(r: Option<bool>) -> String { match r { Some(v) => b(v), None => "u".into() } }
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(s: &mut u64) -> String {
    let (a, b) = (xs(s), xs(s));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}
const POOL: usize = 256;

// the same host code for both lanes, over each module's own types
macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::*;
            use super::$m::{Binding, Delivery, Language, Omitted, Sections, Status, Turn};

            fn delivery(w: &str) -> Delivery {
                match w {
                    "thread-start" => Delivery::ThreadStart,
                    "prefix" => Delivery::Prefix,
                    "resume-inject" => Delivery::ResumeInject,
                    _ => Delivery::System,
                }
            }
            fn turns(h: &str) -> Vec<Turn> {
                if h == "-" { return vec![]; }
                h.split(',').map(|item| {
                    let w: Vec<&str> = item.split(':').collect();
                    let status = match w[1] { "c" => Status::Completed, "f" => Status::Failed, _ => Status::Other };
                    Turn { id: unhex(w[0]), status, narration: oflag(w[2]), version: ounhex(w[3]) }
                }).collect()
            }
            fn binding(has: &str, thread: &str, last: &str) -> Option<Binding> {
                if flag(has) { Some(Binding { thread_id: ounhex(thread), last_turn_id: ounhex(last) }) } else { None }
            }
            fn info(r: Option<Omitted>, l: Language, aa: bool, codex: bool) -> String {
                match r {
                    None => "-|-|n".into(),
                    Some(o) => {
                        let omitted = match (o.memory, o.web) {
                            (false, false) => "-", (true, false) => "memory", (false, true) => "web", (true, true) => "memory+web",
                        };
                        format!("{omitted}|{}|b", hx($m::base_key(l, aa, codex).as_str().as_bytes()))
                    }
                }
            }

            pub fn case(w: &[&str]) -> String {
                match w[0] {
                    "L" => b($m::last_request_delivered(&binding(w[1], w[2], w[3]), &turns(w[4]))),
                    "N" => b($m::narration_delivered(delivery(w[1]), &binding(w[2], w[3], w[4]), &turns(w[5]))),
                    "P" => pending($m::app_rules_pending(delivery(w[1]), &binding(w[2], w[3], w[4]), &turns(w[5]), &unhex(w[6]))),
                    "K" | "I" => {
                        let l = if w[1] == "ko" { Language::Ko } else { Language::En };
                        let aa = flag(w[2]);
                        let s = Sections { memory: oflag(w[3]), web: oflag(w[4]), guides: oflag(w[5]), codex: flag(w[6]) };
                        if w[0] == "K" {
                            hx($m::rules_key(l, aa, s).as_str().as_bytes())
                        } else {
                            info($m::info_base(aa, s), l, aa, s.codex)
                        }
                    }
                    _ => panic!("bad case"),
                }
            }

            // one pending call: 0..200 UUID turns, the last turn at a random position or missing, version match /
            // mismatch / absent
            struct Call { d: Delivery, binding: Option<Binding>, turns: Vec<Turn>, cur: String }

            fn pool() -> Vec<Call> {
                let mut s: u64 = 0x9E3779B97F4A7C15;
                let cur = "0123456789ab".to_string();
                let mut calls = Vec::new();
                for _ in 0..POOL {
                    let r = xs(&mut s);
                    let n = (r % 201) as usize;
                    let mut t: Vec<Turn> = Vec::with_capacity(n);
                    for _ in 0..n {
                        let q = xs(&mut s);
                        let id = uuid(&mut s);
                        let status = match q % 3 { 0 => Status::Completed, 1 => Status::Failed, _ => Status::Other };
                        let narration = match (q >> 4) % 3 { 0 => None, 1 => Some(false), _ => Some(true) };
                        let version = match (q >> 8) % 3 { 0 => Some(cur.clone()), 1 => Some("ba9876543210".to_string()), _ => None };
                        t.push(Turn { id, status, narration, version });
                    }
                    // the last turn: a random recorded turn, or an id that is not there
                    let last = if n > 0 && (r >> 16) % 8 != 0 {
                        let k = ((r >> 20) as usize) % n;
                        // pin the found turn to a delivering record half the time so every branch runs
                        if (r >> 28) % 2 == 0 {
                            t[k].status = Status::Completed;
                            t[k].narration = Some(true);
                            t[k].version = Some(cur.clone());
                        }
                        t[k].id.clone()
                    } else {
                        uuid(&mut s)
                    };
                    let thread = if (r >> 36) % 16 == 0 { None } else { Some(uuid(&mut s)) };
                    let binding = if (r >> 32) % 16 != 0 { Some(Binding { thread_id: thread, last_turn_id: Some(last) }) } else { None };
                    let d = if (r >> 40) % 2 == 0 { Delivery::Prefix } else { Delivery::ResumeInject };
                    calls.push(Call { d, binding, turns: t, cur: cur.clone() });
                }
                calls
            }

            fn keys() -> Vec<(Language, bool, Sections)> {
                let tri = |v: usize| match v % 3 { 0 => None, 1 => Some(false), _ => Some(true) };
                (0..108).map(|i| {
                    let l = if i % 2 == 0 { Language::Ko } else { Language::En };
                    let s = Sections { memory: tri(i / 4), web: tri(i / 12), guides: tri(i / 36), codex: (i / 2) % 2 == 0 };
                    (l, (i / 2) % 2 == 1 || i % 5 == 0, s)
                }).collect()
            }

            pub fn perf(cell: &str, n: usize) -> (u128, usize, usize, u64) {
                let calls = if cell == "pending" { pool() } else { vec![] };
                let keys = keys();
                let pass = || -> u64 {
                    let mut sum = 0u64;
                    for i in 0..n {
                        sum += match cell {
                            "pending" => {
                                let c = black_box(&calls[i % POOL]);
                                match $m::app_rules_pending(c.d, &c.binding, &c.turns, &c.cur) { Some(v) => 1 + v as u64, None => 0 }
                            }
                            "key" => {
                                let (l, aa, s) = *black_box(&keys[i % 108]);
                                $m::rules_key(l, aa, s).as_str().len() as u64
                            }
                            "info" => {
                                let (_, aa, s) = *black_box(&keys[i % 108]);
                                match $m::info_base(aa, s) { Some(o) => 1 + o.memory as u64 * 2 + o.web as u64 * 4, None => 0 }
                            }
                            _ => panic!("bad cell"),
                        };
                    }
                    sum
                };
                black_box(pass());
                let (a0, live) = (ALLOCS.load(Relaxed), LIVE.load(Relaxed));
                PEAK.store(live, Relaxed);
                let t = Instant::now();
                let sum = black_box(pass());
                let ns = t.elapsed().as_nanos();
                (ns, ALLOCS.load(Relaxed) - a0, PEAK.load(Relaxed) - live, sum)
            }
        }
    };
}
lane!(on_hand, hand);
lane!(on_pruv, sol);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                let w: Vec<&str> = line.split(' ').collect();
                println!("{}\t{}", on_hand::case(&w), on_pruv::case(&w));
            }
        }
        "perf" => {
            let (cell, who) = args[2].split_once('_').unwrap();
            let n = args[3].parse().unwrap();
            let (ns, allocs, peak, check) = if who == "hand" { on_hand::perf(cell, n) } else { on_pruv::perf(cell, n) };
            println!("{{\"ns\":{ns},\"allocs\":{allocs},\"peak_heap\":{peak},\"check\":{check}}}");
        }
        _ => panic!("usage: cases <file> | perf <cell>_<hand|pruv> <n>"),
    }
}
