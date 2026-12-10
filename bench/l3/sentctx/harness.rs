#![allow(dead_code, unused_imports)]
// LMAP-EN / LMAP-AAV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls>` times both
// lanes; `mem <calls> <lane>` counts one run's allocations and peak heap. The compiled Pruv module is @SOL@, the hand
// Rust is @HAND@. Words: <t> is `x` + UTF-8 hex, <o> is <t> or `-` (absent); the engine is its string (<t>).
//   P <engine> <resume o> <print0 o> <print1 o> <print2 o> <binding0>               -> send | pending << 3 | skipped << 6
//   R <engine> <resume o> <print0 o> <print1 o> <print2 o> <binding0> <binding1> compact rec <thread t>
//     -> the host below (one per lane), printing slot 'a' in judge.mjs's format
//   <binding> = has thread<o> fork rewind has_sent sent0<o> sent1<o> sent2<o>
// The packed numbers exist only here. The host keeps the pending entry (turn 't1') and the binding object; the module
// decides (README.md "Entries").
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
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn opt(w: &str) -> Option<String> { if w == "-" { None } else { Some(unhex(w)) } }

macro_rules! host {
    ($m:ident, $name:ident) => {
        mod $name {
            use super::{opt, unhex, $m};

            pub fn engine(s: &str) -> Option<$m::Engine> {
                use $m::Engine as E;
                match s {
                    "codex" => Some(E::Codex), "claude" => Some(E::Claude), "agy" => Some(E::Agy), "grok" => Some(E::Grok),
                    "opencode" => Some(E::Opencode), "kiro" => Some(E::Kiro), "qwen" => Some(E::Qwen),
                    "gemini" => Some(E::Gemini), "copilot" => Some(E::Copilot), "cursor" => Some(E::Cursor), _ => None,
                }
            }

            fn prints(w: &[&str]) -> $m::Prints { $m::Prints { memory: opt(w[0]), rules: opt(w[1]), output: opt(w[2]) } }

            fn binding(w: &[&str]) -> Option<$m::Binding> {
                if w[0] != "1" { return None; }
                Some($m::Binding { thread_id: opt(w[1]), fork: w[2] == "1", rewind: w[3] == "1",
                                   sent: if w[4] == "1" { Some(prints(&w[5..8])) } else { None } })
            }

            fn slot(b: &Option<$m::Binding>) -> String {
                let Some(b) = b else { return "_".into() };
                let Some(s) = &b.sent else { return "N".into() };
                let v: Vec<&str> = [&s.memory, &s.rules, &s.output].iter().map(|x| x.as_deref().unwrap_or("-")).collect();
                // a control character in a value would split the output line: written as `\<code>` (judge.mjs does the same)
                let text: String = v.join(",").chars()
                    .map(|c| if (c as u32) < 32 { format!("\\{}", c as u32) } else { c.to_string() }).collect();
                format!("S{text}")
            }

            pub fn case(w: &[&str]) -> String {
                let engine = engine(&unhex(w[1]));
                let resume = opt(w[2]);
                let now = prints(&w[3..6]);
                let b0 = binding(&w[6..14]);
                let pick = $m::pick_blocks(engine, &resume, &b0, &now);
                if w[0] == "P" {
                    let send = [pick.send.memory, pick.send.rules, pick.send.output];
                    let pending = [&pick.pending.memory, &pick.pending.rules, &pick.pending.output];
                    let given = [&now.memory, &now.rules, &now.output];
                    let mut mask = if pick.skipped { 64 } else { 0 };
                    for i in 0..3 {
                        if send[i] { mask |= 1 << i; }
                        if pending[i].is_some() {
                            if pending[i] != given[i] { return "BADPRINT".into(); }
                            mask |= 8 << i;
                        }
                    }
                    return mask.to_string();
                }
                let mut b1 = binding(&w[14..22]);
                let compact: i64 = w[22].parse().unwrap();
                let rec = w[23] == "1";
                let thread = unhex(w[24]);
                if compact != 0 && $m::compact_drops(&b1) {
                    if let Some(b) = &mut b1 { b.sent = None; }
                }
                let waiting = if rec { None } else { Some($m::Waiting { pick, resume, compacted: compact == 1 }) };
                let bound = b1.as_ref().and_then(|b| b.thread_id.clone());
                if let Some(kept) = $m::record_completed(&waiting, &bound, &thread) {
                    let any = kept.memory.is_some() || kept.rules.is_some() || kept.output.is_some();
                    b1.as_mut().expect("a bound thread has a binding").sent = if any { Some(kept) } else { None };
                }
                slot(&b1)
            }
        }
    };
}
host!(hand, on_hand);
host!(sol, on_sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", on_hand::case(&w), on_sol::case(&w))
}

// ---------------------------------------------------------------- perf (smoke)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn hexs(s: &mut u64, n: usize) -> String {
    (0..n).map(|_| char::from(b"0123456789abcdef"[(xs(s) % 16) as usize])).collect()
}

struct Shape { engine: &'static str, resume: String, bound: String, stored: Vec<String>, stored_has: u64, prints: Vec<String>,
               present: u64, pending: u64, sent: u64, thread: String }

// 1000 shapes: claude / codex mostly, resumed threads of 36 to 64 bytes bound to the same thread 3 in 4, stored prints
// equal to the new print 2 in 3 (16-char sha256 prefixes)
fn shapes() -> Vec<Shape> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..1000).map(|_| {
        let tl = 36 + (xs(&mut s) % 29) as usize;
        let resume = hexs(&mut s, tl);
        let bound = if xs(&mut s) % 4 != 0 { resume.clone() } else { hexs(&mut s, tl) };
        let prints: Vec<String> = (0..3).map(|_| hexs(&mut s, 16)).collect();
        let stored: Vec<String> = prints.iter().map(|p| if xs(&mut s) % 3 != 0 { p.clone() } else { hexs(&mut s, 16) }).collect();
        let thread = if xs(&mut s) % 2 == 0 { resume.clone() } else { hexs(&mut s, tl) };
        Shape { engine: ["claude", "codex", "claude", "codex", "grok"][(xs(&mut s) % 5) as usize], resume, bound, stored,
                stored_has: xs(&mut s) % 8, prints, present: xs(&mut s) % 8, pending: xs(&mut s) % 8, sent: xs(&mut s) % 8,
                thread }
    }).collect()
}

type Lane = Box<dyn Fn() -> u64>;

macro_rules! lanes_of {
    ($m:ident, $host:ident, $name:ident) => {
        fn $name(n: usize) -> (Lane, Lane) {
            let pick: Vec<_> = shapes().into_iter().map(|x| {
                let key = |mask: u64, v: &[String], i: usize| if mask & (1 << i) != 0 { Some(v[i].clone()) } else { None };
                let stored = $m::Prints { memory: key(x.stored_has, &x.stored, 0), rules: key(x.stored_has, &x.stored, 1),
                                          output: key(x.stored_has, &x.stored, 2) };
                let now = $m::Prints { memory: key(x.present, &x.prints, 0), rules: key(x.present, &x.prints, 1),
                                       output: key(x.present, &x.prints, 2) };
                let binding = Some($m::Binding { thread_id: Some(x.bound.clone()), fork: false, rewind: false, sent: Some(stored) });
                ($host::engine(x.engine), Some(x.resume.clone()), binding, now)
            }).collect();
            let record: Vec<_> = shapes().into_iter().map(|x| {
                let key = |i: usize| if x.pending & (1 << i) != 0 { Some(x.prints[i].clone()) } else { None };
                let pending = $m::Prints { memory: key(0), rules: key(1), output: key(2) };
                let send = $m::BlockSet { memory: x.sent & 1 != 0, rules: x.sent & 2 != 0, output: x.sent & 4 != 0 };
                let waiting = Some($m::Waiting { pick: $m::ContextPick { send, pending, skipped: false },
                                                 resume: Some(x.resume.clone()), compacted: false });
                (waiting, Some(x.thread.clone()), x.thread.clone())
            }).collect();
            let size = |p: &$m::Prints| -> u64 {
                [&p.memory, &p.rules, &p.output].iter().map(|v| v.as_ref().map_or(0, |t| 1 + t.len() as u64)).sum()
            };
            (Box::new(move || (0..n).map(|k| { let x = &pick[k % 1000];
                 let r = $m::pick_blocks(x.0, black_box(&x.1), &x.2, &x.3);
                 size(&r.pending) + r.send.memory as u64 + 2 * r.send.rules as u64 + 4 * r.send.output as u64
                     + 8 * r.skipped as u64 }).sum()),
             Box::new(move || (0..n).map(|k| { let x = &record[k % 1000];
                 $m::record_completed(black_box(&x.0), &x.1, &x.2).map_or(0, |p| 1 + size(&p)) }).sum()))
        }
    };
}
lanes_of!(hand, on_hand, lanes_hand);
lanes_of!(sol, on_sol, lanes_sol);

fn lanes(n: usize) -> Vec<(&'static str, Lane)> {
    let (ph, rh) = lanes_hand(n);
    let (ps, rs) = lanes_sol(n);
    vec![("pick_hand", ph), ("pick_pruv", ps), ("record_hand", rh), ("record_pruv", rs)]
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let lanes = lanes(n);
    // rounds interleave the lanes (one timed call of each per round), so no lane gets a fixed position
    for (_, f) in lanes.iter() {
        black_box(f());
    }
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); lanes.len()];
    let mut checks = vec![0u64; lanes.len()];
    for r in 0..rounds {
        for k in 0..lanes.len() {
            let x = (k + r) % lanes.len();
            let t = Instant::now();
            checks[x] = black_box((lanes[x].1)());
            times[x].push(t.elapsed().as_nanos());
        }
    }
    for (x, (name, _)) in lanes.iter().enumerate() {
        let m = median(times[x].clone());
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"check\":{}}}",
            m as f64 / n as f64, checks[x]);
    }
}

fn mem(n: usize, lane: &str) {
    let lanes = lanes(n);
    let run = &lanes.iter().find(|l| l.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <calls> | mem <calls> <lane>"),
    }
}
