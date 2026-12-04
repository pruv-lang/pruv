#![allow(dead_code, unused_imports)]
// LMAP-DF harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls>` times both lanes, hand
// and Pruv alternating round by round. The compiled Pruv module and the hand Rust are the two `#[path]` mods. A `String`
// result is a `String` on rs/rust and a `PruvOwned<u8>` on rs/llvm, so run.py fills the OUTIMPL slot with the llvm impl.
// Line formats (texts hex UTF-8, `-` the empty text, `~` an absent option); outputs as judge.mjs:
//   C                               tables                -> ids | retired ids | labels | 14 mode block keys
//   T <copied 0|1> <imported 0|1>   copied_turn           -> 0|1
//   S <engine> <account|~>          thread_slot           -> hex
//   Z <engine>                      summarizes_thread     -> 0|1
//   M <mode> <tool|~> <kind>        mode_block_key        -> <key name>|<tool param hex, or ~ when the key takes none>
//   O <language> <id>               origin_label          -> hex
//   R <language> <name>             retired_label         -> hex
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

trait Text { fn utf8(&self) -> &[u8]; }
impl Text for String { fn utf8(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn opt(t: &str) -> Option<String> { if t == "~" { None } else { Some(unhex(t)) } }
fn text(b: &[u8]) -> String { String::from_utf8(b.to_vec()).unwrap() }

// One case on one lane (`$m` the module).
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        match t[0] {
            "C" => {
                let ids: Vec<String> = (0..$m::engine_count()).map(|k| text($m::engine_id(k).utf8())).collect();
                assert_eq!($m::retired_engine_count(), 0);
                let labels: Vec<String> = (0..$m::engine_count()).map(|k| text($m::engine_label(k).utf8())).collect();
                let keys: Vec<String> = (0..14).map(|k| text($m::mode_block_key_name(k).utf8())).collect();
                format!("{}||{}|{}", ids.join(","), labels.join(","), keys.join(","))
            }
            "T" => ($m::copied_turn(t[1] == "1", t[2] == "1") as i64).to_string(),
            "S" => {
                let account = opt(t[2]);
                hex($m::thread_slot(t[1].parse().unwrap(), &account).utf8())
            }
            "Z" => ($m::summarizes_thread(t[1].parse().unwrap()) as i64).to_string(),
            "M" => {
                let tool = opt(t[2]);
                let key = $m::mode_block_key(t[1].parse().unwrap(), &tool, t[3].parse().unwrap());
                // host: a tool key takes { tool: redact(tool) } when the tool is non-empty, else { tool: '' }
                let param = if key % 7 != 0 {
                    "~".to_string()
                } else {
                    match &tool { Some(s) if !s.is_empty() => hex(format!("<{s}>").as_bytes()), _ => String::new() }
                };
                format!("{}|{}", text($m::mode_block_key_name(key).utf8()), param)
            }
            "O" => hex($m::origin_label(&unhex(t[2]), t[1].parse().unwrap()).utf8()),
            "R" => hex($m::retired_label(&unhex(t[2]), t[1].parse().unwrap()).utf8()),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// origin ids: every engine id, LAIR_ORIGIN, the placeholder 'none', and unknown ids (case / prefix near misses, other
// engines, longer names); both languages alternate
fn perf_ids() -> Vec<(String, i64)> {
    let pool = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor", "lair",
                "none", "Codex", "gpt", "cursor-agent", "", "geminI", "claude-code", "lair2", "aider", "openai", "Lair",
                "copilot-chat", "q"];
    let mut s: u64 = 0x9e3779b97f4a7c15;
    (0..1024).map(|k| {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        (pool[(s % pool.len() as u64) as usize].to_string(), (k % 2) as i64)
    }).collect()
}
// thread slots: every engine with none / '' / a default-style account id / a short name
fn perf_slots() -> Vec<(i64, Option<String>)> {
    let accounts = [None, Some(String::new()), Some("acc_0b5c1d0c4a557dc4".to_string()), Some("work".to_string())];
    (0..1024).map(|k| ((k % 10) as i64, accounts[(k / 10) % accounts.len()].clone())).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lane {
    ($m:ident, $kind:expr, $ids:expr, $slots:expr, $calls:expr) => {{
        let ids: &'static Vec<(String, i64)> = $ids;
        let slots: &'static Vec<(i64, Option<String>)> = $slots;
        let calls: usize = $calls;
        let f: Box<dyn Fn() -> u64> = if $kind == "origin_label" {
            Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    let (id, lang) = &ids[k & 1023];
                    sum += $m::origin_label(black_box(id.as_str()), *lang).utf8().len() as u64;
                }
                sum
            })
        } else {
            Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    let (e, a) = &slots[k & 1023];
                    sum += $m::thread_slot(black_box(*e), black_box(a)).utf8().len() as u64;
                }
                sum
            })
        };
        f
    }};
}

fn perf(rounds: usize, calls: usize) {
    let ids: &'static Vec<(String, i64)> = Box::leak(Box::new(perf_ids()));
    let slots: &'static Vec<(i64, Option<String>)> = Box::leak(Box::new(perf_slots()));
    for kind in ["origin_label", "thread_slot"] {
        let lanes = [lane!(hand, kind, ids, slots, calls), lane!(sol, kind, ids, slots, calls)];
        let (mut times, mut allocs, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2], [0u64; 2]);
        for f in lanes.iter() { black_box(f()); }
        // alternate: even rounds hand first, odd rounds Pruv first
        for r in 0..rounds {
            for j in 0..2 {
                let k = if r % 2 == 0 { j } else { 1 - j };
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[k] = black_box(lanes[k]());
                times[k].push(t.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for (k, tag) in [(0, "hand"), (1, "pruv")] {
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{calls},\"median_ns\":{m},\"per_call_ns\":{:.2},\"allocs_per_round\":{},\"check\":{}}}",
                m as f64 / calls as f64, allocs[k] / rounds as u64, sums[k]);
        }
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
        _ => panic!("usage: cases <file> | perf <rounds> <calls>"),
    }
}
