#![allow(dead_code)]
#[cfg(hand_lane)]
#[path = "@HAND@"]
mod api;
#[cfg(not(hand_lane))]
#[path = "@SOL@"]
mod api;

#[cfg(pruv_llvm)]
use api::pruv_elements::{Approval, PruvOption, TurnFacts, TurnStatus, WatchFacts, WatchLists};
#[cfg(pruv_llvm)]
use api::{pruv_owned::{PruvOwned, PruvText}, Block, MicState, Phase, TapAction, WatchStep};
#[cfg(not(pruv_llvm))]
use api::*;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

#[cfg(count_alloc)]
mod allocation {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    static CALLS: AtomicUsize = AtomicUsize::new(0);
    pub fn calls() -> usize { CALLS.load(Relaxed) }

    struct Counter;
    #[global_allocator]
    static ALLOCATOR: Counter = Counter;

    unsafe impl GlobalAlloc for Counter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.alloc(layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.realloc(ptr, layout, size) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }
}

#[cfg(pruv_llvm)]
fn native_text(text: String) -> PruvText { PruvOwned::from_str(&text) }
#[cfg(not(pruv_llvm))]
fn native_text(text: String) -> String { text }

#[cfg(pruv_llvm)]
fn native_vec<T: api::pruv_owned::PruvElement>(values: Vec<T>) -> PruvOwned<T> {
    let mut out = PruvOwned::with_capacity(values.len().max(1));
    for value in values { out.push(value); }
    out
}
#[cfg(not(pruv_llvm))]
fn native_vec<T>(values: Vec<T>) -> Vec<T> { values }

#[cfg(pruv_llvm)]
fn native_option<T>(value: Option<T>) -> PruvOption<T> {
    match value { Some(v) => PruvOption::Some(v), None => PruvOption::None }
}
#[cfg(not(pruv_llvm))]
fn native_option<T>(value: Option<T>) -> Option<T> { value }

fn text(token: &str) -> String {
    let hex = token.strip_prefix('s').unwrap();
    let bytes = hex.as_bytes().chunks_exact(2).map(|pair|
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn phase(token: &str) -> Phase {
    match token {
        "off" => Phase::Off,
        "listening" => Phase::Listening,
        "holding" => Phase::Holding,
        "sending" => Phase::Sending,
        "reading" => Phase::Reading,
        _ => panic!("invalid phase {token}"),
    }
}

fn status(token: &str) -> Option<TurnStatus> {
    Some(match token {
        "absent" => return None,
        "active" => TurnStatus::Active,
        "waiting-approval" => TurnStatus::WaitingApproval,
        "completed" => TurnStatus::Completed,
        "failed" => TurnStatus::Failed,
        "interrupted" => TurnStatus::Interrupted,
        "unknown" => TurnStatus::Unknown,
        _ => panic!("invalid turn status {token}"),
    })
}

fn block_out(block: Option<Block>) -> String {
    match block {
        None => "None",
        Some(Block::Incomplete) => "Incomplete",
        Some(Block::Repeated) => "Repeated",
        Some(Block::CardHeld) => "CardHeld",
        Some(Block::AttachHeld) => "AttachHeld",
    }.into()
}

fn mic_out(state: MicState) -> String {
    match state {
        MicState::Off => "off",
        MicState::Listening => "listening",
        MicState::Muted => "muted",
        MicState::Reading => "reading",
    }.into()
}

fn tap_out(action: TapAction) -> String {
    match action {
        TapAction::Ignore => "Ignore",
        TapAction::StopReading => "StopReading",
        TapAction::OpenMic => "OpenMic",
        TapAction::FinishUtterance => "FinishUtterance",
        TapAction::HoldAndMute => "HoldAndMute",
        TapAction::Mute => "Mute",
    }.into()
}

fn watch_out(step: WatchStep) -> String {
    match step {
        WatchStep::NoChange => "NoChange".into(),
        WatchStep::Wait => "Wait".into(),
        WatchStep::Missing(left_ms) => format!("Missing:{left_ms}"),
        WatchStep::Fail => "Fail".into(),
        WatchStep::Read => "Read".into(),
        WatchStep::Notice(index) => format!("Notice:{index}"),
        WatchStep::NoticeWaiting => "NoticeWaiting".into(),
    }
}

type Case = Box<dyn Fn(usize) -> (String, f64)>;

fn case<T: 'static>(invoke: impl Fn() -> T + 'static, show: impl Fn(T) -> String + 'static) -> Case {
    Box::new(move |iterations| {
        if iterations == 0 { return (show(invoke()), 0.0); }
        let start = Instant::now();
        for _ in 0..iterations {
            black_box(invoke());
        }
        (String::new(), start.elapsed().as_secs_f64())
    })
}

fn parse(line: &str) -> Case {
    let mut fields = line.split('\t');
    let op = fields.next().unwrap();
    let mut next = || fields.next().unwrap();
    match op {
        "repeated_m" | "repeated_l" => {
            let s = text(next());
            case(move || api::repeated(black_box(&s)), |value| u8::from(value).to_string())
        }
        "auto_block" => {
            let (complete, s, card, attach) = (next() == "1", text(next()), next() == "1", next() == "1");
            case(move || api::auto_block(black_box(complete), black_box(&s), black_box(card), black_box(attach)), block_out)
        }
        "mic_state" => {
            let (phase, muted) = (phase(next()), next() == "1");
            case(move || api::mic_state(black_box(phase), black_box(muted)), mic_out)
        }
        "tap_step" => {
            let (phase, muted, speaking) = (phase(next()), next() == "1", next() == "1");
            case(move || api::tap_step(black_box(phase), black_box(muted), black_box(speaking)), tap_out)
        }
        "watch_step" => {
            let (active, status, queued, reading) = (next() == "1", status(next()), next() == "1", next() == "1");
            let elapsed_ms = next().parse().unwrap();
            let (unknown_steer, fallback_noticed) = (next() == "1", next() == "1");
            let turn = native_option(status.map(|status| TurnFacts { status, unknown_steer, fallback_noticed }));
            let facts = WatchFacts { active, queued, reading, elapsed_ms, turn };
            let count: usize = next().parse().unwrap();
            let approvals = native_vec((0..count).map(|_| Approval {
                id: native_text(text(next())), pending: next() == "1",
            }).collect());
            let noticed = native_vec(fields.map(|token| native_text(text(token))).collect());
            let lists = WatchLists { approvals, noticed };
            case(move || {
                #[cfg(pruv_llvm)]
                let facts_arg = &facts;
                #[cfg(not(pruv_llvm))]
                let facts_arg = facts;
                api::watch_step(black_box(facts_arg), black_box(&lists))
            }, watch_out)
        }
        _ => panic!("invalid operation {op}"),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap();
    let stdin = io::stdin();
    let lines = stdin.lock().lines().map(|line| parse(&line.unwrap()));
    if mode == "cases" {
        for input in lines { println!("{}", input(0).0); }
    } else {
        assert_eq!(mode, "perf");
        let iterations = args.next().unwrap().parse::<usize>().unwrap();
        let inputs: Vec<_> = lines.collect();
        #[cfg(count_alloc)]
        let before = allocation::calls();
        let elapsed: f64 = inputs.iter().map(|input| input(iterations).1).sum();
        #[cfg(count_alloc)]
        let calls = allocation::calls() - before;
        #[cfg(not(count_alloc))]
        println!("{:.6}", elapsed * 1e9 / (iterations * inputs.len()) as f64);
        #[cfg(count_alloc)]
        {
            black_box(elapsed);
            println!("{calls}");
        }
    }
}
