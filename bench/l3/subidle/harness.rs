#![allow(dead_code, unused_imports, unused_variables)]
// `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes; `mem <M|L> <lane name>`
// runs one lane once so the runner can read the max RSS of that process.
// The C case calls child_wait on both back ends. The D case uses the field entries. Rows name the enum variants and are
// converted to the hand / Pruv types only here: waits / queue `A,B`, delegations `Status:Origin`, turns `Plan:Status`
// (`-` = empty list, or no origin / no plan).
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
// The owned text result on a lane as bytes (`String` on rs/rust and hand, `PruvText` on rs/llvm; @OUTIMPL@ adds it).
trait Bytes { fn bytes_of(&self) -> &[u8]; }
impl Bytes for String { fn bytes_of(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn hex_b(b: &[u8]) -> String {
    if b.is_empty() { return "-".to_string(); }
    b.iter().map(|b| format!("{b:02x}")).collect()
}
// `a,b,c` or `-` (empty)
fn list(t: &str) -> impl Iterator<Item = &str> {
    t.split(',').filter(move |_| t != "-" && !t.is_empty())
}
// `N` (None) or `S<hex>`
fn title(t: &str) -> Option<String> {
    if t == "N" { None } else { Some(unhex(&t[1..])) }
}

macro_rules! rows {
    ($m:ident, $waits:ident, $queue:ident, $delegs:ident, $turns:ident, $case:ident) => {
        fn $waits(t: &str) -> Vec<$m::Wait> {
            use $m::WaitState as W;
            list(t).map(|w| $m::Wait { state: match w { "Waiting" => W::Waiting, "Returned" => W::Returned, "Closed" => W::Closed,
                _ => panic!("wait {w}") } }).collect()
        }
        fn $queue(t: &str) -> Vec<$m::Queued> {
            use $m::QueueState as Q;
            list(t).map(|w| $m::Queued { state: match w { "Pending" => Q::Pending, "Held" => Q::Held, "Waiting" => Q::Waiting,
                _ => panic!("queue {w}") } }).collect()
        }
        fn $delegs(t: &str) -> Vec<$m::Deleg> {
            use $m::{DelegStatus as S, Origin as O};
            list(t).map(|w| {
                let (s, o) = w.split_once(':').unwrap();
                let status = match s { "Running" => S::Running, "Completed" => S::Completed, "Failed" => S::Failed,
                    "Timeout" => S::Timeout, "Stopped" => S::Stopped, "Interrupted" => S::Interrupted,
                    "Unknown" => S::Unknown, _ => panic!("status {s}") };
                let origin = match o { "-" => None, "Tool" => Some(O::Tool), "Direct" => Some(O::Direct),
                    _ => panic!("origin {o}") };
                $m::Deleg { status, origin }
            }).collect()
        }
        fn $turns(t: &str) -> Vec<$m::TurnRow> {
            use $m::{PlanStatus as P, TurnStatus as T};
            list(t).map(|w| {
                let (p, s) = w.split_once(':').unwrap();
                let plan = match p { "-" => None, "Pending" => Some(P::Pending), "Approved" => Some(P::Approved),
                    "Dismissed" => Some(P::Dismissed), "Superseded" => Some(P::Superseded), _ => panic!("plan {p}") };
                let status = match s { "Running" => T::Running, "WaitingApproval" => T::WaitingApproval,
                    "Stopping" => T::Stopping, "Completed" => T::Completed, "Failed" => T::Failed,
                    "Interrupted" => T::Interrupted, "Unknown" => T::Unknown, _ => panic!("turn {s}") };
                $m::TurnRow { plan, status }
            }).collect()
        }
        // One case on one lane. Output forms as judge.mjs.
        fn $case(line: &str) -> String {
            let t: Vec<&str> = line.split(' ').collect();
            let flag = |k: usize| t[k] != "0";
            match t[0] {
                "L" => $m::running_limit_of(if flag(1) { Some(t[2].parse().unwrap()) } else { None }).to_string(),
                "Q" => ($m::has_open_question(flag(1), t[2].parse().unwrap()) as i64).to_string(),
                "W" => ($m::has_open_wait(&$waits(t[1])) as i64).to_string(),
                "I" => ($m::is_idle(flag(1), t[2].parse().unwrap(), &$waits(t[3]), &$queue(t[4]), &$delegs(t[5]),
                    &$turns(t[6]), flag(7), flag(8)) as i64).to_string(),
                "C" => {
                    let (parent, ttl) = (unhex(t[1]), title(t[2]));
                    let w = $m::child_wait(&parent, &ttl);
                    format!("{}|{}|{}", hex_b(w.session_id.bytes_of()), hex_b(w.title.bytes_of()), w.children as i64)
                }
                "D" => {
                    let (parent, ttl) = (unhex(t[1]), title(t[2]));
                    format!("{}|{}|{}", hex_b($m::child_wait_session_id(&parent).bytes_of()),
                        hex_b($m::child_wait_title(&parent, &ttl).bytes_of()), $m::child_wait_children() as i64)
                }
                p => panic!("bad case {p}"),
            }
        }
    };
}
rows!(hand, waits_hand, queue_hand, delegs_hand, turns_hand, case_hand);
rows!(sol, waits_sol, queue_sol, delegs_sol, turns_sol, case_sol);

// ---------------------------------------------------------------- perf
// is_idle: one idle session shape (every loop scans to the end), M 50 turns / 20 queue / 20 delegations, L 2,000 / 500 / 500.
// child_wait: titles 0..200 bytes (ASCII words, some edge spaces, some non-ASCII), 10% blank (whitespace only).
// The rows of one idle session as text; each lane parses them once, outside the timed loop.
fn idle_shape(turns: usize, queue: usize, deleg: usize) -> [String; 4] {
    const STATUS: [&str; 7] = ["Running", "Completed", "Failed", "Timeout", "Stopped", "Interrupted", "Unknown"];
    const PLAN: [&str; 3] = ["Approved", "Dismissed", "Superseded"];
    const TURN: [&str; 6] = ["Completed", "Failed", "Interrupted", "Running", "Stopping", "Unknown"];
    let join = |v: Vec<String>| v.join(",");
    [
        "Returned,Closed,Returned".to_string(),
        join((0..queue).map(|_| "Held".to_string()).collect()),
        join((0..deleg).map(|k| if k % 3 == 0 { "Running:Direct".to_string() } else {
            format!("{}:{}", STATUS[1 + k % 6], ["-", "Tool", "Direct"][k % 3]) }).collect()),
        join((0..turns).map(|k| format!("{}:{}", if k % 4 == 0 { PLAN[k % 3] } else { "-" }, TURN[k % 6])).collect()),
    ]
}

fn titles(n: usize) -> Vec<Option<String>> {
    (0..n).map(|k| {
        if k % 10 == 9 { return Some([" ", "\t \u{3000}", "", "\u{feff}\n"][k / 10 % 4].to_string()); }
        if k % 37 == 5 { return None; }
        let len = (k * 7919) % 201;
        let mut s = String::new();
        if k % 5 == 0 { s.push_str("  "); }
        while s.len() < len { s.push_str(if k % 3 == 0 { "하위 대화 " } else { "sub task " }); }
        while s.len() > len { s.pop(); }
        if k % 7 == 0 { s.push('\u{a0}'); }
        Some(s)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($name:ident, $m:ident, $waits:ident, $queue:ident, $delegs:ident, $turns:ident) => {
        fn $name(only: &str, shape: &[String; 4], icalls: usize, tl: &'static Vec<Option<String>>, tag: &str)
            -> Vec<(String, usize, Box<dyn Fn() -> u64>)> {
            let mut v: Vec<(String, usize, Box<dyn Fn() -> u64>)> = Vec::new();
            let idle = format!("idle_{tag}");
            if only.is_empty() || only == idle {
                let (w, q) = ($waits(&shape[0]), $queue(&shape[1]));
                let (d, t) = ($delegs(&shape[2]), $turns(&shape[3]));
                v.push((idle, icalls, Box::new(move || {
                    let mut sum = 0u64;
                    for k in 0..icalls {
                        sum += $m::is_idle(black_box(false), black_box(0), &w, &q, &d, &t,
                            black_box(k % 1000 == 999), black_box(false)) as u64;
                    }
                    sum
                })));
            }
            let cwait = format!("cwait_{tag}");
            if only.is_empty() || only == cwait {
                v.push((cwait, tl.len(), Box::new(move || {
                    let mut sum = 0u64;
                    for t in tl.iter() {
                        sum += $m::child_wait_title(black_box("sess-0123456789abcdef"), t).bytes_of().len() as u64;
                    }
                    sum
                })));
            }
            v
        }
    };
}
lanes!(lanes_hand, hand, waits_hand, queue_hand, delegs_hand, turns_hand);
lanes!(lanes_sol, sol, waits_sol, queue_sol, delegs_sol, turns_sol);

/// `only` is empty for every lane, or one lane name for a memory run.
fn perf(rounds: usize, cell: &str, only: &str) {
    let (shape, icalls, tcalls) = match cell {
        "M" => (idle_shape(50, 20, 20), 10_000, 10_000),
        "L" => (idle_shape(2_000, 500, 500), 100_000, 1_000_000),
        _ => panic!("cell M or L"),
    };
    let tl: &'static Vec<Option<String>> = Box::leak(Box::new(titles(tcalls)));
    // hand and Pruv alternate: idle_hand, idle_pruv, cwait_hand, cwait_pruv
    let mut all: Vec<_> = lanes_hand(only, &shape, icalls, tl, "hand");
    all.extend(lanes_sol(only, &shape, icalls, tl, "pruv"));
    all.sort_by_key(|(name, ..)| (!name.starts_with("idle"), name.ends_with("pruv")));
    for (name, calls, f) in all.iter() {
        black_box(f());
        let mut times = Vec::with_capacity(rounds);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let peak = PEAK.load(Ordering::Relaxed) - base;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{allocs},\"peak_bytes\":{peak},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case_hand(line), case_sol(line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], ""),
        "mem" => perf(1, &args[2], &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L> | mem <M|L> <lane>"),
    }
}
