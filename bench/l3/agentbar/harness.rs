#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

#[cfg(not(pruv_llvm))]
mod port {
    pub use super::sol::{AgentRun, Clock, NowFacts, OpFacts, TabFacts, clock, done_op, now_op, op_label_for};
    use super::sol;

    pub fn opt<T>(value: Option<T>) -> Option<T> { value }
    pub fn text(value: &str) -> String { value.into() }
    pub fn run_id(run: &AgentRun) -> &str { &run.turn_id }

    pub fn agent_work(tab: TabFacts, prev: Option<AgentRun>, now: i64)
        -> (Option<AgentRun>, i64, u32)
    {
        let has_prev = prev.is_some();
        let previous = prev.unwrap_or_else(|| AgentRun {
            turn_id: String::new(), start: 0, seqs: Vec::new(),
        });
        let out = sol::agent_work(tab, previous, has_prev, now);
        (out.run, out.start, out.steps)
    }
}

#[cfg(pruv_llvm)]
mod port {
    pub use super::sol::{Clock, clock, done_op, now_op, op_label_for};
    pub use super::sol::pruv_elements::{AgentRun, NowFacts, OpFacts, TabFacts};
    use super::sol::{self, pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvText}};

    pub fn opt<T>(value: Option<T>) -> PruvOption<T> {
        match value {
            Some(value) => PruvOption::Some(value),
            None => PruvOption::None,
        }
    }
    pub fn text(value: &str) -> PruvText { PruvOwned::from_str(value) }
    pub fn run_id(run: &AgentRun) -> &str { std::str::from_utf8(run.turn_id.as_slice()).unwrap() }

    pub fn agent_work(tab: TabFacts, prev: Option<AgentRun>, now: i64)
        -> (Option<AgentRun>, i64, u32)
    {
        let has_prev = prev.is_some();
        let previous = prev.unwrap_or_else(|| AgentRun {
            turn_id: PruvOwned::from_str(""), start: 0, seqs: PruvOwned::from_slice(&[]),
        });
        let out = sol::agent_work(tab, previous, has_prev, now);
        let run = match out.run {
            PruvOption::Some(run) => Some(run),
            PruvOption::None => None,
        };
        (run, out.start, out.steps)
    }
}

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Allocator;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        System.dealloc(pointer, layout);
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(pointer, layout, size)
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;

fn flag(field: &str) -> bool {
    match field {
        "0" => false,
        "1" => true,
        _ => panic!("invalid boolean {field}"),
    }
}

fn optional<T: std::str::FromStr>(field: &str) -> Option<T>
where T::Err: std::fmt::Debug {
    (field != "-").then(|| field.parse().unwrap())
}

fn op_text(hex: &str) -> String {
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! opt {
    (hand, $value:expr) => { $value };
    (port, $value:expr) => { port::opt($value) };
}

macro_rules! text {
    (hand, $value:expr) => { String::from($value) };
    (port, $value:expr) => { port::text($value) };
}

macro_rules! run_id {
    (hand, $run:expr) => { &$run.turn_id };
    (port, $run:expr) => { port::run_id(&$run) };
}

macro_rules! facts {
    ($m:ident, $fields:expr) => {{
        let [session, handoff, user_turn, takeover, active, turn, listed, id, start,
             _, op_match, at, seq, op_step, now_match, now_step] = $fields;
        $m::TabFacts {
            has_session: flag(session), handoff: flag(handoff), user_turn: flag(user_turn),
            takeover: flag(takeover), agent_active: flag(active), has_turn: flag(turn),
            listed_active: flag(listed), turn_id: text!($m, id), turn_start: opt!($m, optional(start)),
            op: opt!($m, (op_match != "-").then(|| $m::OpFacts {
                matches_session: flag(op_match), at: at.parse().unwrap(), seq: seq.parse().unwrap(),
                has_step: op_step != "-", step: optional(op_step).unwrap_or(0),
            })),
            now: opt!($m, (now_match != "-").then(|| $m::NowFacts {
                matches_session: flag(now_match), has_step: now_step != "-",
                step: optional(now_step).unwrap_or(0),
            })),
        }
    }};
}

macro_rules! work_step {
    (hand, $tab:expr, $prev:expr, $now:expr) => {
        match hand::agent_work($tab, $prev, $now) {
            hand::WorkStep::Off => (None, 0, 0),
            hand::WorkStep::On(start, steps, run) => (Some(run), start, steps),
        }
    };
    (port, $tab:expr, $prev:expr, $now:expr) => {
        port::agent_work($tab, $prev, $now)
    };
}

macro_rules! work_line {
    ($m:ident, $prev:ident, $fields:expr, $now:expr) => {{
        let (run, start, steps) = work_step!($m, facts!($m, $fields), $prev.take(), $now);
        match run {
            None => String::from("Off"),
            Some(run) => {
                use std::fmt::Write as _;
                let mut out = format!("{start},{steps},{},{}", run_id!($m, run), run.start);
                for seq in run.seqs.as_slice() {
                    write!(out, ",{seq}").unwrap();
                }
                $prev = Some(run);
                out
            }
        }
    }};
}

macro_rules! clock_line {
    ($m:ident, $now:expr, $start:expr) => {
        match $m::clock($now, $start) {
            $m::Clock::Seconds(s) => format!("S,{s}"),
            $m::Clock::Minutes(m, s) => format!("M,{m},{s}"),
        }
    };
}

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let (mut h_run, mut p_run) = (None, None);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split('\t');
        let (hand, pruv) = match fields.next().unwrap() {
            "R" => {
                h_run = None;
                p_run = None;
                continue;
            }
            "D" => {
                let op = op_text(fields.next().unwrap());
                (format!("{:?}", hand::done_op(&op)), format!("{:?}", port::done_op(&op)))
            }
            "L" => {
                let op = op_text(fields.next().unwrap());
                let matches = flag(fields.next().unwrap());
                (format!("{:?}", hand::op_label_for(&op, matches)),
                 format!("{:?}", port::op_label_for(&op, matches)))
            }
            "N" => {
                let op = op_text(fields.next().unwrap());
                (format!("{:?}", hand::now_op(&op)), format!("{:?}", port::now_op(&op)))
            }
            "C" => {
                let now = fields.next().unwrap().parse().unwrap();
                let start = fields.next().unwrap().parse().unwrap();
                (clock_line!(hand, now, start), clock_line!(port, now, start))
            }
            "W" => {
                let fields: [&str; 16] = fields.collect::<Vec<_>>().try_into().unwrap();
                let now = fields[9].parse().unwrap();
                (work_line!(hand, h_run, fields, now), work_line!(port, p_run, fields, now))
            }
            op => panic!("unknown case {op}"),
        };
        writeln!(out, "{hand}\t{pruv}").unwrap();
    }
}

const OPS: [&str; 19] = [
    "click", "type", "fill", "press", "hover", "scroll", "drag", "upload", "navigate",
    "open", "read", "screenshot", "console", "network", "evaluate", "resize", "dialog", "", "읽기",
];

macro_rules! sample {
    ($m:ident, $cell:expr, $sum:ident) => {{
        match $cell {
            "done_op" => for i in 0..100_000 {
                $sum += black_box($m::done_op(black_box(OPS[i % OPS.len()]))) as i64;
            },
            "now_op" => for i in 0..100_000 {
                $sum += black_box($m::now_op(black_box(OPS[i % OPS.len()]))) as i64;
            },
            "clock" => for i in 0..200 {
                $sum += match black_box($m::clock(black_box(i * 999), 1000)) {
                    $m::Clock::Seconds(s) => s,
                    $m::Clock::Minutes(m, s) => m * 60 + s,
                };
            },
            "agent_work" => for length in [1, 10, 50, 100, 200] {
                let mut previous = None;
                for i in 0..length {
                    let now = i * 1000;
                    let facts = $m::TabFacts {
                        has_session: true, handoff: false, user_turn: false, takeover: false,
                        agent_active: false, has_turn: true, listed_active: true,
                        turn_id: text!($m, "turn"), turn_start: opt!($m, Some(0)),
                        op: opt!($m, Some($m::OpFacts {
                            matches_session: true, at: now, seq: i,
                            has_step: false, step: 0,
                        })),
                        now: opt!($m, None),
                    };
                    let (run, start, steps) = black_box(work_step!($m, black_box(facts), previous, now));
                    if let Some(run) = &run {
                        $sum += start + i64::from(steps) + run.seqs.len() as i64;
                    }
                    previous = run;
                }
            },
            _ => panic!("unknown perf cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode] if mode == "cases" => cases(),
        [_, mode, cell, lane, rounds] if mode == "perf" => {
            let rounds: usize = rounds.parse().unwrap();
            let mut sum = 0;
            ALLOCS.store(0, Relaxed);
            let start = Instant::now();
            for _ in 0..rounds {
                match lane.as_str() {
                    "hand" => sample!(hand, cell.as_str(), sum),
                    "pruv" => sample!(port, cell.as_str(), sum),
                    _ => panic!("unknown perf lane"),
                }
            }
            println!("{} {} {}", start.elapsed().as_nanos(), ALLOCS.load(Relaxed), black_box(sum));
        }
        _ => panic!("expected cases or perf CELL LANE ROUNDS"),
    }
}
