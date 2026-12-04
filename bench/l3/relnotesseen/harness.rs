#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-CN harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <strings>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. rs/llvm refuses the `Option<String>` entry param
// of release_notes_view_seen (LGOPTSTR-L1), so run.py fills the @VIEW@ slot with the call on rs/rust and with `skip` on
// rs/llvm (the `W` case runs the pair entry on both).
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
// The owned text result on a lane as bytes (`String` on rs/rust and hand, `PruvOwned<u8>` on rs/llvm; @OUTIMPL@ adds it).
trait Bytes { fn bytes_of(&self) -> &[u8]; }
impl Bytes for String { fn bytes_of(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn hex_b(b: &[u8]) -> String {
    if b.is_empty() { return "-".to_string(); }
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn show_opt(o: Option<String>) -> String { match o { None => "N".to_string(), Some(s) => format!("S{}", hex(&s)) } }

// One case on one lane: `$m` the module. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let flag = |k: usize| t[k] != "0";
        match t[0] {
            "P" => (if $m::release_version_ok(&unhex(t[1])) { "1" } else { "0" }).to_string(),
            "R" => {
                let seen = unhex(t[3]);
                let kind = $m::release_notes_read_kind(flag(1), flag(2), &seen, flag(4));
                let kept = $m::release_notes_read_seen(flag(1), flag(2), &seen, flag(4));
                format!("{}|{}", kind, hex_b(kept.bytes_of()))
            }
            "V" => {
                let (has, seen) = (flag(1), unhex(t[2]));
                let v: String = @VIEW@;
                if v == "skip" { v } else { format!("{}|{}", v, $m::release_notes_view_show(flag(3), flag(4)) as i64) }
            }
            "W" => {
                let (has, seen) = (flag(1), unhex(t[2]));
                format!("{}|{}", show_opt($m::release_notes_view_seen_pair(has, &seen)),
                    $m::release_notes_view_show(flag(3), flag(4)) as i64)
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `n` stored seen values as the settings read sees them: valid x.y.z (1..5 digits), '' (new install), and the misses
// (6 digits, empty part, extra dot, a leading `v`, a trailing new line, full-width digits).
fn seen_values(n: usize) -> Vec<String> {
    (0..n).map(|k| {
        let (a, b, c) = (k % 100, (k * 7) % 1000, (k * 13) % 100000);
        match k % 10 {
            0 | 1 | 2 | 3 => format!("{a}.{b}.{c}"),
            4 => String::new(),
            5 => format!("{a}.{b}.{}", 100000 + c),
            6 => format!("{a}..{c}"),
            7 => format!("{a}.{b}.{c}.1"),
            8 => format!("v{a}.{b}.{c}"),
            _ => if k % 20 == 9 { format!("{a}.{b}.{c}\n") } else { "１.２.３".to_string() },
        }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $vals:expr, $reps:expr, $tag:literal) => {{
        let vals: &'static Vec<String> = $vals;
        let reps: usize = $reps;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("ok_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    for s in vals.iter() { sum += $m::release_version_ok(black_box(s.as_str())) as u64; }
                }
                sum
            })),
            (format!("kind_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..reps {
                    for (k, s) in vals.iter().enumerate() {
                        sum += $m::release_notes_read_kind(black_box(k % 17 != 0), black_box(k % 11 != 0), black_box(s.as_str()),
                            black_box(k % 3 == 0)) as u64;
                    }
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, n: usize) {
    let vals: &'static Vec<String> = Box::leak(Box::new(seen_values(n)));
    let reps = (100_000 / n).max(1);
    // hand and Pruv alternate: ok_hand, ok_pruv, kind_hand, kind_pruv
    let all: Vec<_> = lanes!(hand, vals, reps, "hand").into_iter()
        .zip(lanes!(sol, vals, reps, "pruv")).flat_map(|(h, p)| [h, p]).collect();
    for (name, f) in all.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let calls = reps * n;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}s\",\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <strings>"),
    }
}
