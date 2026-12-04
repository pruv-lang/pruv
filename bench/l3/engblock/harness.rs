#![allow(dead_code, unused_imports)]
// LMAP-DU harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes, hand and
// Pruv alternating round by round. The compiled Pruv module and the hand Rust are the two `#[path]` mods. All results
// are i64, so no result slot differs between rs/rust and rs/llvm; `&Vec<..>` passes as both params.
// Line formats (texts hex UTF-8, `-` the empty text):
//   L <engine> <has_reported> <reported>
//   B <engine> <install_only> <explicit_unusable> <state> <app_login> <has_reported> <reported>
//   R <engine> <runs> <turns> <delegs> <attempts>
//       runs     `-` or `<turn id>.<has_turn>.<start>.<end>.<default>` joined by `/`
//       turns    `-` or `<id>:<engine>` joined by `/`
//       delegs   `-` or `<found>.<engine>.<start>.<end>` joined by `/`
//       attempts `-` or `<status>:<engine>` joined by `/`
// The host picks the login command string from the source code (the reported text, the agent's from agents.ts,
// `codex login`, `claude`, the id) and prints the verdict as judge.mjs does.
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

const IDS: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
// AGENTS[id].loginCommand, Lair 74dc1179 src/backend/acp/agents.ts (opencode .. cursor), host data
const AGENT_LOGIN: [&str; 6] = ["opencode auth login", "kiro-cli login", "qwen", "gemini", "copilot login", "cursor-agent login"];

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{:02x}", b)).collect()
}
fn num(t: &str) -> i64 { t.parse().unwrap() }

// the host: the command text from the source code
fn command(source: i64, engine: i64, reported: &str) -> String {
    match source {
        0 => reported.to_string(),
        1 => AGENT_LOGIN[(engine - 4) as usize].to_string(),
        2 => "codex login".to_string(),
        3 => "claude".to_string(),
        4 => IDS[engine as usize].to_string(),
        s => panic!("bad source {s}"),
    }
}

struct RIn { rid: Vec<String>, rhas: Vec<i64>, rs: Vec<i64>, re: Vec<i64>, rdef: Vec<i64>, tid: Vec<String>, teng: Vec<i64>,
             dfound: Vec<i64>, deng: Vec<i64>, ds: Vec<i64>, de: Vec<i64>, astat: Vec<i64>, aeng: Vec<i64> }
fn parse_r(t: &[&str]) -> RIn {
    let mut x = RIn { rid: vec![], rhas: vec![], rs: vec![], re: vec![], rdef: vec![], tid: vec![], teng: vec![], dfound: vec![],
                      deng: vec![], ds: vec![], de: vec![], astat: vec![], aeng: vec![] };
    let split = |s: &str| -> Vec<String> { if s == "-" { vec![] } else { s.split('/').map(|y| y.to_string()).collect() } };
    for r in split(t[0]) {
        let f: Vec<&str> = r.split('.').collect();
        x.rid.push(unhex(f[0])); x.rhas.push(num(f[1])); x.rs.push(num(f[2])); x.re.push(num(f[3])); x.rdef.push(num(f[4]));
    }
    for r in split(t[1]) {
        let (a, b) = r.split_once(':').unwrap();
        x.tid.push(unhex(a)); x.teng.push(num(b));
    }
    for r in split(t[2]) {
        let f: Vec<&str> = r.split('.').collect();
        x.dfound.push(num(f[0])); x.deng.push(num(f[1])); x.ds.push(num(f[2])); x.de.push(num(f[3]));
    }
    for r in split(t[3]) {
        let (a, b) = r.split_once(':').unwrap();
        x.astat.push(num(a)); x.aeng.push(num(b));
    }
    x
}

macro_rules! count {
    ($m:ident, $e:expr, $x:expr) => {{
        let x: &RIn = $x;
        $m::engine_run_count($e, &x.rid, &x.rhas, &x.rs, &x.re, &x.tid, &x.teng, &x.rdef, &x.dfound, &x.deng, &x.ds, &x.de,
                             &x.astat, &x.aeng)
    }};
}

// One case on one lane (`$m` the module). Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let engine = num(t[1]);
        match t[0] {
            "L" => {
                let rep = unhex(t[3]);
                hex(&command($m::login_command_source(engine, num(t[2])), engine, &rep))
            }
            "B" => {
                let v = $m::engine_block(engine, num(t[2]), num(t[3]), num(t[4]), num(t[5]));
                if v == 5 {
                    let rep = unhex(t[7]);
                    format!("5:{}", hex(&command($m::login_command_source(engine, num(t[6])), engine, &rep)))
                } else {
                    v.to_string()
                }
            }
            "R" => count!($m, engine, &parse_r(&t[2..])).to_string(),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// engine_run_count: n turns in sessions of 100 turns, one run per session whose turn id is the session's last turn (so
// every turn of the session is compared), n / 100 runs; plus n / 100 delegations, half with 4 write attempts (the
// running one last), half found without write. Engine 4 on every other run and delegation.
fn perf_r(n: usize) -> RIn {
    let mut x = RIn { rid: vec![], rhas: vec![], rs: vec![], re: vec![], rdef: vec![], tid: vec![], teng: vec![], dfound: vec![],
                      deng: vec![], ds: vec![], de: vec![], astat: vec![], aeng: vec![] };
    let sessions = (n / 100).max(1);
    for s in 0..sessions {
        let start = x.tid.len() as i64;
        for k in 0..100 {
            x.tid.push(format!("turn-{:06}-{:03}", s, k));
            x.teng.push(if k == 99 { (4 * (s % 2)) as i64 } else { 1 });
        }
        x.rid.push(format!("turn-{:06}-{:03}", s, 99));
        x.rhas.push(1); x.rs.push(start); x.re.push(start + 100); x.rdef.push(0);
        let a0 = x.astat.len() as i64;
        if s % 2 == 0 {
            for k in 0..4 { x.astat.push(if k == 3 { 0 } else { 1 }); x.aeng.push(4); }
            x.dfound.push(2);
        } else {
            x.dfound.push(1);
        }
        x.deng.push(4); x.ds.push(a0); x.de.push(x.astat.len() as i64);
    }
    x
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let x: &'static RIn = Box::leak(Box::new(perf_r(n)));
    let reps = (100_000 / n).max(1);
    let lanes: [Box<dyn Fn() -> u64>; 2] = [
        Box::new(move || { let mut s = 0u64; for _ in 0..reps { s += count!(hand, black_box(4), x) as u64; } s }),
        Box::new(move || { let mut s = 0u64; for _ in 0..reps { s += count!(sol, black_box(4), x) as u64; } s }),
    ];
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
        println!("{{\"lane\":\"run_count_{tag}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{reps},\"allocs_per_round\":{},\"check\":{}}}",
            m as f64 / reps as f64, allocs[k] / rounds as u64, sums[k]);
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
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
