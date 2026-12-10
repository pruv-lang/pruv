#![allow(dead_code, unused_imports)]
// LMAP-DF harness (LMAP-AAF: enums decoded here only; peak heap): `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls>` times both lanes, hand
// and Pruv alternating round by round. The compiled Pruv module and the hand Rust are the two `#[path]` mods. A `String`
// result is a `String` on rs/rust and a `PruvText` on rs/llvm, so run.py fills the OUTIMPL slot with the llvm impl.
// Line formats (texts hex UTF-8, `-` the empty text, `~` an absent option); outputs as judge.mjs:
//   C                               tables                -> ids | retired ids | labels | 14 mode block keys
// <engine> is the ENGINE_IDS position, <language> 0 = ko / 1 = en, <mode> 0 = research / 1 = plan, <kind> -1 = None else
// the BlockKind position; this file turns them into the enums.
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
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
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

// The harness-boundary decoding of the case codes into one lane's enums (`$m` the module).
macro_rules! decoders {
    ($m:ident, $name:ident) => {
        mod $name {
            use super::$m::{BlockKind, Engine, Language, Mode, ModeBlockKey};
            pub fn engine(k: usize) -> Engine {
                match k {
                    0 => Engine::Codex, 1 => Engine::Claude, 2 => Engine::Agy, 3 => Engine::Grok, 4 => Engine::Opencode,
                    5 => Engine::Kiro, 6 => Engine::Qwen, 7 => Engine::Gemini, 8 => Engine::Copilot, 9 => Engine::Cursor,
                    _ => panic!("bad engine {k}"),
                }
            }
            pub fn language(k: usize) -> Language {
                match k { 0 => Language::Ko, 1 => Language::En, _ => panic!("bad language {k}") }
            }
            pub fn mode(k: usize) -> Mode {
                match k { 0 => Mode::Research, 1 => Mode::Plan, _ => panic!("bad mode {k}") }
            }
            pub fn kind(k: i32) -> Option<BlockKind> {
                match k {
                    -1 => None, 0 => Some(BlockKind::CheckDelegation), 1 => Some(BlockKind::WriteDelegation),
                    2 => Some(BlockKind::CommandDelegation), 3 => Some(BlockKind::FileChange),
                    4 => Some(BlockKind::CommandRun), 5 => Some(BlockKind::McpTool), _ => panic!("bad kind {k}"),
                }
            }
            // MODE_BLOCK_KEYS order: research then plan, tool then the kinds
            pub fn key(k: usize) -> ModeBlockKey {
                use ModeBlockKey::*;
                match k {
                    0 => ResearchTool, 1 => ResearchCheckDelegation, 2 => ResearchWriteDelegation,
                    3 => ResearchCommandDelegation, 4 => ResearchFileChange, 5 => ResearchCommandRun,
                    6 => ResearchMcpTool, 7 => PlanTool, 8 => PlanCheckDelegation, 9 => PlanWriteDelegation,
                    10 => PlanCommandDelegation, 11 => PlanFileChange, 12 => PlanCommandRun, 13 => PlanMcpTool,
                    _ => panic!("bad key {k}"),
                }
            }
        }
    };
}
decoders!(hand, hand_codes);
decoders!(sol, sol_codes);

// One case on one lane (`$m` the module, `$d` its decoders). `engine_id` / `engine_label` are private in root.pruv, so
// the C case reads them through the public entries: thread_slot without an account and origin_label.
macro_rules! case {
    ($m:ident, $d:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let num = |k: usize| -> usize { t[k].parse().unwrap() };
        match t[0] {
            "C" => {
                let ids: Vec<String> = (0..10).map(|k| text($m::thread_slot($d::engine(k), &None).utf8())).collect();
                assert!($m::retired_index(&None).is_none());
                let retired: Vec<&str> = ids.iter().filter(|i| $m::retired_index(&Some(i.to_string())).is_some())
                    .map(|i| i.as_str()).collect();
                let labels: Vec<String> = ids.iter()
                    .map(|i| text($m::origin_label(i, $d::language(1)).utf8())).collect();
                let keys: Vec<String> = (0..14).map(|k| $m::mode_block_key_name($d::key(k)).to_string()).collect();
                format!("{}|{}|{}|{}", ids.join(","), retired.join(","), labels.join(","), keys.join(","))
            }
            "T" => ($m::copied_turn(t[1] == "1", t[2] == "1") as u8).to_string(),
            "S" => {
                let account = opt(t[2]);
                hex($m::thread_slot($d::engine(num(1)), &account).utf8())
            }
            "Z" => ($m::summarizes_thread($d::engine(num(1))) as u8).to_string(),
            "M" => {
                let tool = opt(t[2]);
                let key = $m::mode_block_key($d::mode(num(1)), &tool, $d::kind(t[3].parse().unwrap()));
                // host: a tool key takes { tool: redact(tool) } when the tool is non-empty, else { tool: '' }
                let takes_tool = matches!(key, $m::ModeBlockKey::ResearchTool | $m::ModeBlockKey::PlanTool);
                let param = if !takes_tool {
                    "~".to_string()
                } else {
                    match &tool { Some(s) if !s.is_empty() => hex(format!("<{s}>").as_bytes()), _ => String::new() }
                };
                format!("{}|{}", $m::mode_block_key_name(key), param)
            }
            "O" => hex($m::origin_label(&unhex(t[2]), $d::language(num(1))).utf8()),
            "R" => {
                let name = unhex(t[2]);
                let out = hex($m::retired_label(&name, $d::language(num(1))).utf8());
                // RETIRED_ENGINE_IDS is empty: no name is retired
                if $m::retired_index(&Some(name)).is_some() { format!("{out}!retired") } else { out }
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// origin ids: every engine id, LAIR_ORIGIN, the placeholder 'none', and unknown ids (case / prefix near misses, other
// engines, longer names); both languages alternate
fn perf_ids() -> Vec<(String, usize)> {
    let pool = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor", "lair",
                "none", "Codex", "gpt", "cursor-agent", "", "geminI", "claude-code", "lair2", "aider", "openai", "Lair",
                "copilot-chat", "q"];
    let mut s: u64 = 0x9e3779b97f4a7c15;
    (0..1024).map(|k| {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        (pool[(s % pool.len() as u64) as usize].to_string(), k % 2)
    }).collect()
}
// thread slots: every engine with none / '' / a default-style account id / a short name
fn perf_slots() -> Vec<(usize, Option<String>)> {
    let accounts = [None, Some(String::new()), Some("acc_0b5c1d0c4a557dc4".to_string()), Some("work".to_string())];
    (0..1024).map(|k| (k % 10, accounts[(k / 10) % accounts.len()].clone())).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// Both lanes get their data with their own enums, built once before timing.
macro_rules! lane {
    ($m:ident, $d:ident, $kind:expr, $calls:expr) => {{
        let calls: usize = $calls;
        let f: Box<dyn Fn() -> u64> = if $kind == "origin_label" {
            let ids = perf_ids();
            Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    let (id, lang) = &ids[k & 1023];
                    sum += $m::origin_label(black_box(id.as_str()), $d::language(*lang)).utf8().len() as u64;
                }
                sum
            })
        } else {
            let slots = perf_slots();
            Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    let (e, a) = &slots[k & 1023];
                    sum += $m::thread_slot($d::engine(black_box(*e)), black_box(a)).utf8().len() as u64;
                }
                sum
            })
        };
        f
    }};
}

fn perf(rounds: usize, calls: usize) {
    for kind in ["origin_label", "thread_slot"] {
        let lanes = [lane!(hand, hand_codes, kind, calls), lane!(sol, sol_codes, kind, calls)];
        let (mut times, mut allocs, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2], [0u64; 2]);
        let mut peaks = [0u64; 2];
        for f in lanes.iter() { black_box(f()); }
        // alternate: even rounds hand first, odd rounds Pruv first
        for r in 0..rounds {
            for j in 0..2 {
                let k = if r % 2 == 0 { j } else { 1 - j };
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let live = LIVE.load(Ordering::Relaxed);
                PEAK.store(live, Ordering::Relaxed);
                let t = Instant::now();
                sums[k] = black_box(lanes[k]());
                times[k].push(t.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
                peaks[k] = peaks[k].max(PEAK.load(Ordering::Relaxed) - live);
            }
        }
        for (k, tag) in [(0, "hand"), (1, "pruv")] {
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{kind}_{tag}\",\"n\":{calls},\"median_ns\":{m},\"per_call_ns\":{:.2},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}",
                m as f64 / calls as f64, allocs[k] / rounds as u64, peaks[k], sums[k]);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, hand_codes, line), case!(sol, sol_codes, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <calls>"),
    }
}
