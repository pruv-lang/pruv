#![allow(dead_code, unused_imports, unused_variables)]
// LMAP-XP / LMAP-ADR harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods with the same type names. Optional records go to
// the hand as `Option<&T>` and to Pruv as `&Option<T>` (`by!`). The packet codes live only here. The host part (copying the winning stamp that `Since` names) is the same for both lanes.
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

// `~` is '', else hex of UTF-8
fn unhex(t: &str) -> String {
    if t == "~" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String {
    if s.is_empty() { return "~".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
// `0,2,1` or `-` (empty)
fn codes(t: &str) -> Vec<i64> {
    if t == "-" { return Vec::new(); }
    t.split(',').map(|x| x.parse().unwrap()).collect()
}
// `hex,~,hex` or `E` (empty list)
fn texts(t: &str) -> Vec<String> {
    if t == "E" { return Vec::new(); }
    t.split(',').map(unhex).collect()
}
// packet code -> enum, in the TS union order
macro_rules! pick {
    ($c:expr, $($i:literal => $v:expr),*) => { match $c { $($i => $v,)* x => panic!("code {x}") } };
}
// an optional record as each lane's entry takes it
macro_rules! by {
    (hand, $x:expr) => { $x.as_ref() };
    (sol, $x:expr) => { &$x };
}
macro_rules! types {
    ($name:ident, $m:ident) => {
        mod $name {
            use crate::$m as m;
            pub fn turn(c: i64) -> Option<m::TurnStatus> {
                use m::TurnStatus as T;
                pick!(c, 0 => Some(T::Running), 1 => Some(T::WaitingApproval), 2 => Some(T::Stopping), 3 => Some(T::Completed),
                    4 => Some(T::Failed), 5 => Some(T::Interrupted), 6 => Some(T::Unknown), 7 => None)
            }
            pub fn queue(c: i64) -> m::QueueState {
                use m::QueueState as T;
                pick!(c, 0 => T::Pending, 1 => T::Held, 2 => T::Waiting)
            }
            pub fn comp(c: i64) -> m::CompStatus {
                use m::CompStatus as T;
                pick!(c, 0 => T::Running, 1 => T::Completed, 2 => T::Failed, 3 => T::Interrupted, 4 => T::Unknown)
            }
            pub fn deleg(c: i64) -> m::DelegStatus {
                use m::DelegStatus as T;
                pick!(c, 0 => T::Running, 1 => T::Completed, 2 => T::Failed, 3 => T::Timeout, 4 => T::Stopped,
                    5 => T::Interrupted, 6 => T::Unknown)
            }
            pub fn mode(c: i64) -> m::DelegMode {
                use m::DelegMode as T;
                pick!(c, 0 => T::Research, 1 => T::Generate, 2 => T::Command, 3 => T::Write, 4 => T::Check)
            }
            pub fn attn(c: i64) -> m::AttnKind {
                use m::AttnKind as T;
                pick!(c, 0 => T::Approval, 1 => T::Question, 2 => T::Failed, 3 => T::Unknown, 4 => T::Held, 5 => T::Result,
                    6 => T::Delegation, 7 => T::Plan, 8 => T::Checks, 9 => T::Schedule, 10 => T::Sync, 11 => T::Budget,
                    12 => T::BrowserWait)
            }
            // `T0` / `C<j>` / `D<j>` and the stamp the host copies
            pub fn since(w: Option<m::Since>, last: &Option<m::LastTurn>, cs: &[m::Comp], ds: &[m::Deleg]) -> String {
                match w {
                    None => "N".to_string(),
                    Some(m::Since::LastTurn) => format!("T0:{}", super::hex(&last.as_ref().unwrap().created_at)),
                    Some(m::Since::Compaction(j)) => format!("C{j}:{}", super::hex(&cs[j].created_at)),
                    Some(m::Since::Delegation(j)) => format!("D{j}:{}", super::hex(&ds[j].created_at)),
                }
            }
        }
    };
}
types!(hand_t, hand);
types!(sol_t, sol);

// One case on one lane: `$m` the module, `$t` its decoders. Output form as judge.mjs.
macro_rules! case {
    ($m:ident, $t:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let flag = |k: usize| t[k] != "0";
        assert_eq!(t[0], "S");
        let queue: Vec<$m::QueueState> = codes(t[1]).iter().map(|&x| $t::queue(x)).collect();
        let (cst, ckd, cat) = (codes(t[2]), codes(t[3]), texts(t[4]));
        let comps: Vec<$m::Comp> = cat.into_iter().enumerate()
            .map(|(k, at)| $m::Comp { status: $t::comp(cst[k]), summary: ckd[k] == 1, created_at: at }).collect();
        let (dst, dmd, dat) = (codes(t[5]), codes(t[6]), texts(t[7]));
        let delegs: Vec<$m::Deleg> = dat.into_iter().enumerate()
            .map(|(k, at)| $m::Deleg { status: $t::deleg(dst[k]), mode: $t::mode(dmd[k]), created_at: at }).collect();
        let last: Option<$m::LastTurn> = $t::turn(t[8].parse().unwrap()).map(|status|
            $m::LastTurn { status, created_at: unhex(t[9]), async_questions: t[17].parse().unwrap() });
        let (ak, ac) = (codes(t[10]), codes(t[11]));
        let attn: Vec<$m::Attn> = ak.iter().zip(&ac).map(|(&k, &c)| $m::Attn { kind: $t::attn(k), conflict: c == 1 }).collect();
        // 0 = no chat folder, 1 = not made, 2 = made
        let folder: Option<$m::ChatFolder> = match t[12] {
            "0" => None,
            made => Some($m::ChatFolder { made: made == "2", path: unhex(t[13]) }),
        };
        let proj = unhex(t[14]);
        let n = $m::row_counts(&queue, &comps, &delegs);
        let w = $m::working_since(by!($m, last), &comps, &delegs);
        let f = $m::row_flags(&attn, by!($m, folder), &proj, flag(15), flag(16), by!($m, last), flag(18));
        format!("{}|{}|{}|{}|{}|{}|{}|{}{}{}{}{}", n.queued, n.held, n.compacting as u8, n.summarizing as u8, n.delegating,
            n.delegating_commands, $t::since(w, &last, &comps, &delegs), f.unread as u8, f.asking as u8, f.chat_folder as u8,
            f.parent as u8, f.open_question as u8)
    }};
}

// ---------------------------------------------------------------- perf
// since: n/2 compactions + n/2 delegations, 2 of 3 running, ISO stamps that share a 14-byte prefix (one compare is
// ~15-24 bytes). flags: n attention items with no question and no unread kind (the walk reaches the end), a made chat
// folder equal to the project path. counts: n queue items and the since lists. M n = 1,000, L n = 100,000.
struct Shape<Q, C, D, A> { queue: Vec<Q>, comps: Vec<C>, delegs: Vec<D>, attn: Vec<A> }

fn stamp(k: usize) -> String {
    let x = (k * 7919) % 86_400_000;
    format!("2026-12-05T{:02}:{:02}:{:02}.{:03}Z", x / 3_600_000, x / 60_000 % 60, x / 1000 % 60, x % 1000)
}

macro_rules! shape {
    ($m:ident, $t:ident, $n:expr) => {{
        let n: usize = $n;
        let h = n / 2;
        Box::leak(Box::new(Shape {
            queue: (0..n).map(|k| $t::queue([1, 0, 2][k % 3])).collect::<Vec<_>>(),
            comps: (0..h).map(|k| $m::Comp { status: $t::comp(if k % 3 == 2 { 1 + (k as i64 % 4) } else { 0 }),
                summary: k % 5 == 0, created_at: stamp(k) }).collect::<Vec<_>>(),
            delegs: (0..h).map(|k| $m::Deleg { status: $t::deleg(if k % 3 == 1 { 1 + (k as i64 % 6) } else { 0 }),
                mode: $t::mode((k % 5) as i64), created_at: stamp(k + h) }).collect::<Vec<_>>(),
            attn: (0..n).map(|k| $m::Attn { kind: $t::attn([0, 4, 6, 7, 8, 9, 10, 11, 12][k % 9]), conflict: false })
                .collect::<Vec<_>>(),
        }))
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $t:ident, $n:expr, $calls:expr, $tag:literal) => {{
        let s = &*shape!($m, $t, $n);
        let calls: usize = $calls;
        let turn = |status, at: &str, q| Some($m::LastTurn { status, created_at: at.to_string(), async_questions: q });
        let lasts = [turn($m::TurnStatus::Running, "2026-12-05T23:59:59.999Z", 0),
            turn($m::TurnStatus::Completed, "2026-12-05T23:59:59.999Z", 0)];
        let asked = turn($m::TurnStatus::Completed, "2026-12-05T23:59:59.999Z", 1);
        let folder = Some($m::ChatFolder { made: true, path: "/Users/someone/Projects/app".to_string() });
        let v: Vec<(String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("since_{}", $tag), calls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    sum += match $m::working_since(black_box(by!($m, lasts[k % 2])), &s.comps, &s.delegs) {
                        None => 0,
                        Some($m::Since::LastTurn) => 1,
                        Some($m::Since::Compaction(j)) => 1 + j as u64 + (1 << 32),
                        Some($m::Since::Delegation(j)) => 1 + j as u64 + (2 << 32),
                    };
                }
                sum
            })),
            (format!("flags_{}", $tag), calls, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    let f = $m::row_flags(&s.attn, black_box(by!($m, folder)), black_box("/Users/someone/Projects/app"),
                        black_box(true), black_box(k % 2 == 0), black_box(by!($m, asked)), black_box(false));
                    sum += f.unread as u64 + 2 * f.asking as u64 + 4 * f.chat_folder as u64 + 8 * f.parent as u64
                        + 16 * f.open_question as u64;
                }
                sum
            })),
            (format!("counts_{}", $tag), calls, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..calls {
                    let n = $m::row_counts(black_box(&s.queue), &s.comps, &s.delegs);
                    sum += (n.queued + 3 * n.held + 5 * n.delegating + 7 * n.delegating_commands) as u64
                        + n.compacting as u64 + 2 * n.summarizing as u64;
                }
                sum
            })),
        ];
        v
    }};
}

// one pass of one lane in its own process, so run.py can read its max RSS
fn mem(cell: &str, lane: &str) {
    let (n, calls) = size(cell);
    let all: Vec<_> = if lane.ends_with("_hand") { lanes!(hand, hand_t, n, calls, "hand") } else { lanes!(sol, sol_t, n, calls, "pruv") };
    let f = &all.iter().find(|l| l.0 == lane).unwrap().2;
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(f());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
}

fn size(cell: &str) -> (usize, usize) {
    match cell {
        "M" => (1_000, 1_000),
        "L" => (100_000, 10),
        _ => panic!("cell M or L"),
    }
}

fn perf(rounds: usize, cell: &str) {
    let (n, calls) = size(cell);
    // hand and Pruv alternate per cell
    let all: Vec<_> = lanes!(hand, hand_t, n, calls, "hand").into_iter()
        .zip(lanes!(sol, sol_t, n, calls, "pruv")).flat_map(|(h, p)| [h, p]).collect();
    for (name, calls, f) in all.iter() {
        black_box(f());
        let mut times = Vec::with_capacity(rounds);
        let live = LIVE.load(Ordering::Relaxed);
        PEAK.store(live, Ordering::Relaxed);
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let peak = PEAK.load(Ordering::Relaxed) - live;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.2},\"calls\":{calls},\"allocs_per_round\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, hand_t, line), case!(sol, sol_t, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        "mem" => mem(&args[2], &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
