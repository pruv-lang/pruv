#![allow(dead_code, unused_imports)]
// LMAP-BJ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm
// result type (`PruvOwned<u8>`). Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1.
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
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".into() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }

macro_rules! frame {
    ($m:ident, $t:expr, $r:expr) => {{
        let st = $m::report_frame_state($t, $r);
        if st != 0 {
            format!("{}|{}|-|-|-|-", st, hx($m::report_frame_body($t, $r).text()))
        } else {
            format!("{}|{}|{}|{}|{}|{}", st, hx($m::report_frame_body($t, $r).text()), hx($m::report_frame_json($t, $r).text()),
                    hx($m::report_frame_before($t, $r).text()), hx($m::report_frame_tail($t, $r).text()),
                    hx($m::report_frame_kept($t, $r).text()))
        }
    }};
}
macro_rules! consts {
    ($m:ident) => {
        format!("{}|{}|{}|{}|{}|{}|{}|{}|{}|{}", hx($m::report_marker().text()), hx($m::report_version().text()),
                hx($m::report_end().text()), $m::report_limit_block(), $m::report_limit_raw(), $m::report_limit_summary(),
                $m::report_limit_missing_items(), $m::report_limit_missing_chars(), $m::report_limit_evidence_items(),
                $m::report_limit_evidence_chars())
    };
}

// P text runid | S raw | K value max | O s | E status | J end state has outcome missing | C
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "P" => { let (t, r) = (unhex(w[1]), unhex(w[2])); (frame!(hand, &t, &r), frame!(sol, &t, &r)) }
        "S" => { let t = unhex(w[1]); (hx(hand::strip_fence(&t).text()), hx(sol::strip_fence(&t).text())) }
        "K" => {
            let (t, m) = (unhex(w[1]), w[2].parse::<i64>().unwrap());
            (format!("{}|{}", hx(hand::clip_text(&t, m).text()), hand::clip_cut(&t, m) as u8),
             format!("{}|{}", hx(sol::clip_text(&t, m).text()), sol::clip_cut(&t, m) as u8))
        }
        "O" => { let t = unhex(w[1]); (hand::report_outcome_code(&t).to_string(), sol::report_outcome_code(&t).to_string()) }
        "E" => { let s: i64 = w[1].parse().unwrap(); (hand::run_end_of(s).to_string(), sol::run_end_of(s).to_string()) }
        "J" => {
            let v: Vec<i64> = w[1..].iter().map(|x| x.parse().unwrap()).collect();
            let has = v[2] != 0;
            (format!("{}|{}", hand::judge_run_outcome(v[0], v[1], has, v[3], v[4]), hand::judge_run_contract_met(v[0], v[1], has, v[3], v[4]) as u8),
             format!("{}|{}", sol::judge_run_outcome(v[0], v[1], has, v[3], v[4]), sol::judge_run_contract_met(v[0], v[1], has, v[3], v[4]) as u8))
        }
        "C" => (consts!(hand), consts!(sol)),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// a worker reply of about `n` bytes: prose lines (ASCII, some Hangul) then the report block near the end in a ```json
// fence, its end marker and a short tail
fn perf_reply(n: usize, run_id: &str) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let block = format!("<<<LAIR_REPORT v1 {run_id}>>>\n```json\n{{\"outcome\":\"done\",\"summary\":\"checked 12 files, 3 notes\",\"missing\":[],\"evidence\":[\"a.ts:12\",\"b.ts:40\"]}}\n```\n<<<END_LAIR_REPORT>>>\n");
    let mut t = String::with_capacity(n + 512);
    t.push_str("  \n");
    while t.len() + block.len() + 40 < n {
        let w = ["the ", "report ", "결과 ", "file ", "<<<", "LAIR ", "v1 ", "\n"][(xs(&mut s) % 8) as usize];
        t.push_str(w);
    }
    t.push_str(&block);
    t.push_str("done.\n  ");
    t
}

// a reply whose candidate is 16,001 UTF-16 units (over REPORT_LIMITS.raw): unstructured after the count
fn perf_over(run_id: &str) -> String {
    let mut t = format!("intro\n<<<LAIR_REPORT v1 {run_id}>>>\n");
    let base = t.len();
    while t.len() - base < 16000 - 1 { t.push('x'); }
    t.push_str("ab");
    t.push_str("<<<END_LAIR_REPORT>>>");
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let run_id = "1787058448-16231";
    let (reply, reps_frame, runs) = if cell == "M" { (perf_reply(4096, run_id), 256usize, 1usize) } else { (perf_reply(1 << 20, run_id), 1, 10000) };
    let over = perf_over(run_id);
    let reps_judge = if cell == "M" { 4096 } else { 1 };
    // judge inputs: every (end, state, has, outcome, missing) mix, cycled to `runs`
    let mut s: u64 = 0xD1B54A32D192ED03;
    let jin: Vec<[i64; 5]> = (0..runs).map(|_| {
        let r = xs(&mut s);
        [(r % 7) as i64, ((r >> 3) % 4) as i64, ((r >> 5) % 2) as i64, ((r >> 6) % 3) as i64, ((r >> 8) % 3) as i64]
    }).collect();
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("frame_hand", Box::new(|| (0..reps_frame).map(|_| {
            let t = black_box(&reply);
            hand::report_frame_state(t, run_id) as u64 + hand::report_frame_json(t, run_id).len() as u64 + hand::report_frame_kept(t, run_id).len() as u64
        }).sum())),
        ("frame_pruv", Box::new(|| (0..reps_frame).map(|_| {
            let t = black_box(&reply);
            sol::report_frame_state(t, run_id) as u64 + sol::report_frame_json(t, run_id).text().len() as u64 + sol::report_frame_kept(t, run_id).text().len() as u64
        }).sum())),
        ("over_hand", Box::new(|| (0..reps_frame.max(16)).map(|_| {
            let t = black_box(&over);
            hand::report_frame_state(t, run_id) as u64 + hand::report_frame_body(t, run_id).len() as u64
        }).sum())),
        ("over_pruv", Box::new(|| (0..reps_frame.max(16)).map(|_| {
            let t = black_box(&over);
            sol::report_frame_state(t, run_id) as u64 + sol::report_frame_body(t, run_id).text().len() as u64
        }).sum())),
        ("judge_hand", Box::new(|| (0..reps_judge).map(|_| jin.iter().map(|v| {
            let v = black_box(v);
            hand::judge_run_outcome(v[0], v[1], v[2] != 0, v[3], v[4]) as u64 + hand::judge_run_contract_met(v[0], v[1], v[2] != 0, v[3], v[4]) as u64
        }).sum::<u64>()).sum())),
        ("judge_pruv", Box::new(|| (0..reps_judge).map(|_| jin.iter().map(|v| {
            let v = black_box(v);
            sol::judge_run_outcome(v[0], v[1], v[2] != 0, v[3], v[4]) as u64 + sol::judge_run_contract_met(v[0], v[1], v[2] != 0, v[3], v[4]) as u64
        }).sum::<u64>()).sum())),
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
