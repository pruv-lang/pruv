#![allow(dead_code, unused_imports)]
// LMAP-AAO harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes, hand and
// Pruv alternating round by round; `mem <n> <hand|pruv>` prints allocations and peak heap bytes of one pass. The compiled
// Pruv module and the hand Rust are the two `#[path]` mods. The wire carries numbers; each lane maps them to its types.
// Line formats (texts hex UTF-8, `-` the empty text):
//   L <engine> <has_reported> <reported>
//   B <engine> <install_only> <explicit_unusable> <state> <app_login> <has_reported> <reported>
//   R <engine> <runs> <turns> <delegs> <attempts>
//       runs     `-` or `<turn id>.<has_turn>.<start>.<end>.<default>` joined by `/`
//       turns    `-` or `<id>:<engine>` joined by `/`
//       delegs   `-` or `<found>.<engine>.<start>.<end>` joined by `/`
//       attempts `-` or `<status>:<engine>` joined by `/`
// The host picks the login command string from the LoginSource (the reported text, the agent's from agents.ts,
// `codex login`, `claude`, the id) and prints the verdict as judge.mjs does.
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

const IDS: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
// AGENTS[id].loginCommand, Lair dc75b4738 src/backend/acp/agents.ts (opencode .. cursor), host data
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

// The wire form of one engineRunCount input, mapped to each lane's records.
#[derive(Default)]
struct Wire { runs: Vec<(String, bool, usize, usize, i64)>, turns: Vec<(String, i64)>, delegs: Vec<(i64, i64, usize, usize)>, attempts: Vec<(i64, i64)> }
fn parse_r(t: &[&str]) -> Wire {
    let mut x = Wire::default();
    let split = |s: &str| -> Vec<String> { if s == "-" { vec![] } else { s.split('/').map(|y| y.to_string()).collect() } };
    let at = |s: &str| -> usize { s.parse().unwrap() };
    for r in split(t[0]) {
        let f: Vec<&str> = r.split('.').collect();
        x.runs.push((unhex(f[0]), num(f[1]) != 0, at(f[2]), at(f[3]), num(f[4])));
    }
    for r in split(t[1]) {
        let (a, b) = r.split_once(':').unwrap();
        x.turns.push((unhex(a), num(b)));
    }
    for r in split(t[2]) {
        let f: Vec<&str> = r.split('.').collect();
        x.delegs.push((num(f[0]), num(f[1]), at(f[2]), at(f[3])));
    }
    for r in split(t[3]) {
        let (a, b) = r.split_once(':').unwrap();
        x.attempts.push((num(a), num(b)));
    }
    x
}

// engine_run_count: n turns in sessions of 100 turns, one run per session whose turn id is the session's last turn (so
// every turn of the session is compared), n / 100 runs; plus n / 100 delegations, half with 4 write attempts (the
// running one last), half found without write. Engine 4 on every other run and delegation.
fn perf_r(n: usize) -> Wire {
    let mut x = Wire::default();
    for s in 0..(n / 100).max(1) {
        let start = x.turns.len();
        for k in 0..100 {
            x.turns.push((format!("turn-{:06}-{:03}", s, k), if k == 99 { (4 * (s % 2)) as i64 } else { 1 }));
        }
        x.runs.push((format!("turn-{:06}-{:03}", s, 99), true, start, start + 100, 0));
        let a0 = x.attempts.len();
        if s % 2 == 0 {
            for k in 0..4 { x.attempts.push((if k == 3 { 0 } else { 1 }, 4)); }
        }
        x.delegs.push((if s % 2 == 0 { 2 } else { 1 }, 4, a0, x.attempts.len()));
    }
    x
}

// One lane: the type mapping, one case line, the engineRunCount input and call.
macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::*;
            use super::$m as port;
            use port::{AttemptStatus as S, Block, Engine, EngineState as E, Found, LoginSource};

            fn engine(k: i64) -> Option<Engine> {
                if k < 0 { return None; }
                Some([Engine::Codex, Engine::Claude, Engine::Agy, Engine::Grok, Engine::Opencode, Engine::Kiro, Engine::Qwen,
                      Engine::Gemini, Engine::Copilot, Engine::Cursor][k as usize])
            }
            fn state(k: i64) -> E {
                [E::Checking, E::Ready, E::Missing, E::UnsupportedVersion, E::LoginRequired, E::UsageLimit, E::Unknown][k as usize]
            }
            fn status(k: i64) -> S {
                [S::Running, S::Completed, S::Failed, S::Timeout, S::Stopped, S::Interrupted, S::Unknown, S::Preparing][k as usize]
            }
            pub struct Input { runs: Vec<port::Run>, turns: Vec<port::Turn>, delegations: Vec<port::Delegation>, attempts: Vec<port::Attempt> }
            pub fn input(w: &Wire) -> Input {
                Input {
                    runs: w.runs.iter().map(|r| port::Run { turn_id: r.0.clone(), has_turn: r.1, turn_start: r.2, turn_end: r.3,
                                                            default_engine: engine(r.4) }).collect(),
                    turns: w.turns.iter().map(|t| port::Turn { id: t.0.clone(), engine: engine(t.1) }).collect(),
                    delegations: w.delegs.iter().map(|d| port::Delegation {
                        found: [Found::Missing, Found::Plain, Found::Write][d.0 as usize], engine: engine(d.1),
                        attempt_start: d.2, attempt_end: d.3 }).collect(),
                    attempts: w.attempts.iter().map(|a| port::Attempt { status: status(a.0), engine: engine(a.1) }).collect(),
                }
            }
            pub fn count(k: i64, x: &Input) -> usize {
                port::engine_run_count(engine(k).unwrap(), &x.runs, &x.turns, &x.delegations, &x.attempts)
            }
            fn command(k: i64, has_reported: bool, reported: &str) -> String {
                match port::login_command_source(engine(k).unwrap(), has_reported) {
                    LoginSource::Reported => reported.to_string(),
                    LoginSource::Agent => AGENT_LOGIN[(k - 4) as usize].to_string(),
                    LoginSource::CodexLogin => "codex login".to_string(),
                    LoginSource::Claude => "claude".to_string(),
                    LoginSource::Id => IDS[k as usize].to_string(),
                }
            }
            // Output forms as judge.mjs.
            pub fn case(line: &str) -> String {
                let t: Vec<&str> = line.split(' ').collect();
                let k = num(t[1]);
                match t[0] {
                    "L" => hex(&command(k, num(t[2]) != 0, &unhex(t[3]))),
                    "B" => match port::engine_block(engine(k).unwrap(), num(t[2]) != 0, num(t[3]) != 0, state(num(t[4])), num(t[5]) != 0) {
                        Block::Installing => "0".to_string(),
                        Block::Detail => "1".to_string(),
                        Block::Missing => "2".to_string(),
                        Block::LoginGrok => "3".to_string(),
                        Block::LoginInApp => "4".to_string(),
                        Block::LoginTerminal => format!("5:{}", hex(&command(k, num(t[6]) != 0, &unhex(t[7])))),
                    },
                    "R" => count(k, &input(&parse_r(&t[2..]))).to_string(),
                    p => panic!("bad case {p}"),
                }
            }
        }
    };
}
lane!(hand_lane, hand);
lane!(pruv_lane, sol);

// ---------------------------------------------------------------- perf
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let w = perf_r(n);
    let h: &'static hand_lane::Input = Box::leak(Box::new(hand_lane::input(&w)));
    let p: &'static pruv_lane::Input = Box::leak(Box::new(pruv_lane::input(&w)));
    let reps = (100_000 / n).max(1);
    let lanes: [Box<dyn Fn() -> u64>; 2] = [
        Box::new(move || { let mut s = 0u64; for _ in 0..reps { s += hand_lane::count(black_box(4), black_box(h)) as u64; } s }),
        Box::new(move || { let mut s = 0u64; for _ in 0..reps { s += pruv_lane::count(black_box(4), black_box(p)) as u64; } s }),
    ];
    let (mut times, mut sums) = ([Vec::new(), Vec::new()], [0u64; 2]);
    for f in lanes.iter() { black_box(f()); }
    // alternate: even rounds hand first, odd rounds Pruv first
    for r in 0..rounds {
        for j in 0..2 {
            let k = if r % 2 == 0 { j } else { 1 - j };
            let t = Instant::now();
            sums[k] = black_box(lanes[k]());
            times[k].push(t.elapsed().as_nanos());
        }
    }
    assert_eq!(sums[0], sums[1], "lanes disagree");
    println!("{} {}", median(times[0].clone()), median(times[1].clone()));
}

// allocations and peak heap bytes of one pass (the input is built before the count starts)
fn mem(n: usize, which: &str) {
    let w = perf_r(n);
    macro_rules! pass {
        ($lane:ident) => {{
            let x = $lane::input(&w);
            let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
            PEAK.store(live, Ordering::Relaxed);
            for _ in 0..(100_000 / n).max(1) { black_box($lane::count(black_box(4), black_box(&x))); }
            println!("{} {}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
        }};
    }
    if which == "hand" { pass!(hand_lane) } else { pass!(pruv_lane) }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", hand_lane::case(line), pruv_lane::case(line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <hand|pruv>"),
    }
}
