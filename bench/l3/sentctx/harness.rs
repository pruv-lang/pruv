#![allow(dead_code, unused_imports)]
// LMAP-EN harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Texts are `x` + UTF-8 hex (run.py `harness_line`).
//   P engine has_resume resume present print0 print1 print2 <binding0>                    -> pick_blocks mask
//   R engine has_resume resume present print0 print1 print2 <binding0> <binding1> compact rec thread
//     -> the host below (one per lane), printing slot 'a' in judge.mjs's format
//   <binding> = has_binding has_bound bound fork rewind has_field stored_has stored0 stored1 stored2
// The host keeps the pending entry (turn 't1') and the binding object; the module decides (README.md "Entries").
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
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

#[derive(Clone)]
struct Binding { has: bool, has_bound: bool, bound: String, fork: bool, rewind: bool, has_field: bool, stored_has: i64,
                 stored: Vec<String> }

fn binding(w: &[&str]) -> Binding {
    Binding { has: w[0] == "1", has_bound: w[1] == "1", bound: unhex(w[2]), fork: w[3] == "1", rewind: w[4] == "1",
              has_field: w[5] == "1", stored_has: w[6].parse().unwrap(), stored: w[7..10].iter().map(|s| unhex(s)).collect() }
}

fn slot(b: &Binding) -> String {
    if !b.has { return "_".into(); }
    if !b.has_field { return "N".into(); }
    let v: Vec<String> = (0..3).map(|i| if b.stored_has & (1 << i) != 0 { b.stored[i].clone() } else { "-".into() }).collect();
    format!("S{}", v.join(","))
}

macro_rules! host {
    ($m:ident, $w:expr) => {{
        let w: &[&str] = $w;
        let engine: i64 = w[1].parse().unwrap();
        let has_resume = w[2] == "1";
        let resume = unhex(w[3]);
        let present: i64 = w[4].parse().unwrap();
        let prints: Vec<String> = w[5..8].iter().map(|s| unhex(s)).collect();
        let b0 = binding(&w[8..18]);
        let mask = $m::pick_blocks(engine, &resume, has_resume, b0.has, &b0.bound, b0.has_bound, b0.fork, b0.rewind,
                                   &b0.stored, b0.stored_has, &prints, present);
        if w[0] == "P" {
            mask.to_string()
        } else {
            let mut b1 = binding(&w[18..28]);
            let compact: i64 = w[28].parse().unwrap();
            let rec = w[29] == "1";
            let thread = unhex(w[30]);
            if compact != 0 && b1.has && $m::compact_drops(b1.has_field) {
                b1.has_field = false;
                b1.stored_has = 0;
            }
            if $m::record_applies(!rec, compact == 1, b1.has, &b1.bound, b1.has_bound, &thread) {
                let kept = $m::record_kept((mask >> 3) & 7, mask & 7, &resume, has_resume, &thread);
                b1.has_field = kept != 0;
                b1.stored_has = kept;
                b1.stored = prints.clone();
            }
            slot(&b1)
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", host!(hand, &w), host!(sol, &w))
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn hexs(s: &mut u64, n: usize) -> String {
    (0..n).map(|_| char::from(b"0123456789abcdef"[(xs(s) % 16) as usize])).collect()
}

struct Call { engine: i64, resume: String, bound: String, stored: Vec<String>, stored_has: i64, prints: Vec<String>,
              present: i64, pending: i64, sent: i64, thread: String }

// calls over 1000 shapes: claude / codex mostly, resumed threads of 36 to 64 bytes bound to the same thread 3 in 4,
// stored prints equal to the new print 2 in 3 (16-char sha256 prefixes)
fn calls() -> Vec<Call> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..1000).map(|_| {
        let tl = 36 + (xs(&mut s) % 29) as usize;
        let resume = hexs(&mut s, tl);
        let bound = if xs(&mut s) % 4 != 0 { resume.clone() } else { hexs(&mut s, tl) };
        let prints: Vec<String> = (0..3).map(|_| hexs(&mut s, 16)).collect();
        let stored: Vec<String> = prints.iter().map(|p| if xs(&mut s) % 3 != 0 { p.clone() } else { hexs(&mut s, 16) }).collect();
        let thread = if xs(&mut s) % 2 == 0 { resume.clone() } else { hexs(&mut s, tl) };
        Call { engine: [1, 2, 1, 2, 0][(xs(&mut s) % 5) as usize], resume, bound, stored, stored_has: (xs(&mut s) % 8) as i64,
               prints, present: (xs(&mut s) % 8) as i64, pending: (xs(&mut s) % 8) as i64, sent: (xs(&mut s) % 8) as i64,
               thread }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let cs = calls();
    let c = &cs;
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("pick_hand", Box::new(move || (0..n).map(|k| { let x = &c[k % 1000];
            hand::pick_blocks(x.engine, black_box(&x.resume), true, true, &x.bound, true, false, false, &x.stored, x.stored_has,
                              &x.prints, x.present) as u64 }).sum())),
        ("pick_pruv", Box::new(move || (0..n).map(|k| { let x = &c[k % 1000];
            sol::pick_blocks(x.engine, black_box(&x.resume), true, true, &x.bound, true, false, false, &x.stored, x.stored_has,
                             &x.prints, x.present) as u64 }).sum())),
        ("kept_hand", Box::new(move || (0..n).map(|k| { let x = &c[k % 1000];
            hand::record_kept(x.pending, x.sent, black_box(&x.resume), true, &x.thread) as u64 }).sum())),
        ("kept_pruv", Box::new(move || (0..n).map(|k| { let x = &c[k % 1000];
            sol::record_kept(x.pending, x.sent, black_box(&x.resume), true, &x.thread) as u64 }).sum())),
    ];
    // rounds interleave the lanes (one timed call of each per round), so no lane gets a fixed position
    for (_, f) in lanes.iter() {
        black_box(f());
    }
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); lanes.len()];
    let mut allocs = vec![0u64; lanes.len()];
    let mut checks = vec![0u64; lanes.len()];
    for r in 0..rounds {
        for k in 0..lanes.len() {
            let x = (k + r) % lanes.len();
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            checks[x] = black_box((lanes[x].1)());
            times[x].push(t.elapsed().as_nanos());
            allocs[x] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for (x, (name, _)) in lanes.iter().enumerate() {
        let m = median(times[x].clone());
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"check\":{}}}",
            m as f64 / n as f64, allocs[x] / rounds as u64, checks[x]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <calls>"),
    }
}
