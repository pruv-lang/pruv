#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

fn number<T: std::str::FromStr>(tokens: &mut SplitWhitespace<'_>) -> T {
    tokens.next().unwrap().parse().ok().unwrap()
}

fn boolean(tokens: &mut SplitWhitespace<'_>) -> bool {
    number::<u8>(tokens) != 0
}

fn bit(value: bool) -> u8 { u8::from(value) }

macro_rules! state {
    ($module:ident, $tag:expr) => {
        match $tag {
            0 => $module::State::Progress,
            1 => $module::State::Done,
            2 => $module::State::Failed,
            3 => $module::State::Cancelled,
            4 => $module::State::Limit,
            tag => panic!("unknown state {tag}"),
        }
    };
}

fn sol_entries(entries: &[hand::Entry]) -> Vec<sol::Entry> {
    entries.iter().map(|e| sol::Entry {
        state: state!(sol, e.state as u8), received: e.received, total: e.total,
    }).collect()
}

fn states(tokens: &mut SplitWhitespace<'_>) -> Vec<hand::State> {
    (0..number(tokens)).map(|_| state!(hand, number::<u8>(tokens))).collect()
}

fn sol_states(states: &[hand::State]) -> Vec<sol::State> {
    states.iter().map(|&s| state!(sol, s as u8)).collect()
}

// The one shape difference (LMAPQY-G3): Pruv holds `present` + `states` where the hand holds an Option.
fn sol_lists(lists: &[hand::List]) -> Vec<sol::List> {
    lists.iter().map(|l| sol::List {
        retired: l.retired, matches: l.matches, present: l.states.is_some(),
        states: sol_states(l.states.as_deref().unwrap_or_default()),
    }).collect()
}

fn positions(selected: Vec<usize>) -> String { format!("{selected:?}").replace(' ', "") }

fn check_line(line: &str) -> (String, String) {
    let mut tokens = line.split_whitespace();
    let op = tokens.next().unwrap();
    macro_rules! both {
        ($name:ident $(, $arg:expr)*) => {{
            (format!("{:?}", hand::$name($($arg),*)), format!("{:?}", sol::$name($($arg),*)))
        }};
    }
    macro_rules! flags {
        ($name:ident $(, $arg:expr)*) => {{
            (bit(hand::$name($($arg),*)).to_string(), bit(sol::$name($($arg),*)).to_string())
        }};
    }
    let output = match op {
        "L" => (
            format!("{} {} {}", hand::file_max(), hand::request_max(), hand::request_files()),
            format!("{} {} {}", sol::file_max(), sol::request_max(), sol::request_files()),
        ),
        "O" => {
            let (a, b) = (number(&mut tokens), number(&mut tokens));
            flags!(over_limit, a, b)
        }
        "B" => {
            let entries: Vec<_> = (0..number(&mut tokens)).map(|_| {
                let state = state!(hand, number::<u8>(&mut tokens));
                let received = number(&mut tokens);
                let total = tokens.next().unwrap().parse().ok();
                hand::Entry { state, received, total }
            }).collect();
            (hand::request_bytes(&entries).to_string(), sol::request_bytes(&sol_entries(&entries)).to_string())
        }
        "C" => {
            let others = states(&mut tokens);
            (bit(hand::file_count_refused(&others)).to_string(),
             bit(sol::file_count_refused(&sol_states(&others))).to_string())
        }
        "A" => {
            let list = states(&mut tokens);
            (bit(hand::any_running(&list)).to_string(), bit(sol::any_running(&sol_states(&list))).to_string())
        }
        "D" | "R" => {
            let lists: Vec<_> = (0..number(&mut tokens)).map(|_| {
                let retired = boolean(&mut tokens);
                let matches = boolean(&mut tokens);
                let states = boolean(&mut tokens).then(|| states(&mut tokens));
                hand::List { retired, matches, states }
            }).collect();
            if op == "D" {
                (positions(hand::droppable_lists(&lists)), positions(sol::droppable_lists(&sol_lists(&lists))))
            } else {
                (positions(hand::retire_keys(&lists)), positions(sol::retire_keys(&sol_lists(&lists))))
            }
        }
        "d" => {
            let (a, b) = (boolean(&mut tokens), boolean(&mut tokens));
            flags!(drop_list, a, b)
        }
        "r" => {
            let (a, b) = (boolean(&mut tokens), boolean(&mut tokens));
            flags!(retire_key, a, b)
        }
        "S" => {
            let tag = number::<u8>(&mut tokens);
            let total = boolean(&mut tokens);
            let path = boolean(&mut tokens);
            (
                format!("{:?}", hand::download_line(state!(hand, tag), total, path)),
                format!("{:?}", sol::download_line(state!(sol, tag), total, path)),
            )
        }
        "F" => {
            let (empty, running) = (boolean(&mut tokens), boolean(&mut tokens));
            both!(list_tail, empty, running)
        }
        "W" => {
            let (wait, now, deadline, running) = (
                number(&mut tokens), number(&mut tokens), number(&mut tokens), boolean(&mut tokens)
            );
            flags!(wait_more, wait, now, deadline, running)
        }
        _ => panic!("unknown case {op}"),
    };
    assert!(tokens.next().is_none());
    output
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(bytes: usize) {
    ALLOCS.fetch_add(1, Relaxed);
    PEAK.fetch_max(LIVE.fetch_add(bytes, Relaxed) + bytes, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc(layout);
        if !pointer.is_null() { allocated(layout.size()); }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(pointer, layout);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        let result = System.realloc(pointer, layout, bytes);
        if !result.is_null() {
            if bytes > layout.size() {
                allocated(bytes - layout.size());
            } else {
                ALLOCS.fetch_add(1, Relaxed);
                LIVE.fetch_sub(layout.size() - bytes, Relaxed);
            }
        }
        result
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> u64) {
    let mut times = Vec::with_capacity(rounds);
    let mut allocations = Vec::with_capacity(rounds);
    let mut heaps = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        let baseline = LIVE.load(Relaxed);
        PEAK.store(baseline, Relaxed);
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for index in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(index))));
        }
        let ns = start.elapsed().as_nanos();
        allocations.push(ALLOCS.load(Relaxed));
        heaps.push(PEAK.load(Relaxed) - baseline);
        times.push(ns);
    }
    times.sort_unstable();
    allocations.sort_unstable();
    println!("{} {} {} {}", times[rounds / 2], allocations[rounds / 2],
        heaps.into_iter().max().unwrap(), checksum);
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    match (cell, lane) {
        ("over_limit", "hand") => measure(rounds, 2_000_000, |i| {
            u64::from(hand::over_limit(104_857_590 + (i % 20) as u64, 209_715_200))
        }),
        ("over_limit", "pruv") => measure(rounds, 2_000_000, |i| {
            u64::from(sol::over_limit(104_857_590 + (i % 20) as u64, 209_715_200))
        }),
        ("request_bytes", "hand") => {
            let entries: Vec<_> = (0..1_000_000).map(|i| hand::Entry {
                state: state!(hand, i % 5), received: i as u64, total: Some(2 * i as u64),
            }).collect();
            measure(rounds, 4, |_| hand::request_bytes(black_box(&entries)));
        }
        ("request_bytes", "pruv") => {
            let entries: Vec<_> = (0..1_000_000).map(|i| sol::Entry {
                state: state!(sol, i % 5), received: i as u64, total: Some(2 * i as u64),
            }).collect();
            measure(rounds, 4, |_| sol::request_bytes(black_box(&entries)));
        }
        ("file_count_refused", "hand") => {
            let mut entries = vec![hand::State::Failed; 1024];
            for i in (0..1024).step_by(52) { entries[i] = hand::State::Done; }
            measure(rounds, 1000, |_| u64::from(hand::file_count_refused(black_box(&entries))));
        }
        ("file_count_refused", "pruv") => {
            let mut entries = vec![sol::State::Failed; 1024];
            for i in (0..1024).step_by(52) { entries[i] = sol::State::Done; }
            measure(rounds, 1000, |_| u64::from(sol::file_count_refused(black_box(&entries))));
        }
        ("droppable_lists", "hand") => {
            let lists: Vec<_> = (0..100_000).map(|i| hand::List {
                retired: i % 3 != 0,
                matches: false,
                states: Some(vec![state!(hand, i % 5); 2]),
            }).collect();
            measure(rounds, 10, |_| {
                black_box(hand::droppable_lists(black_box(&lists))).len() as u64
            });
        }
        ("droppable_lists", "pruv") => {
            let lists: Vec<_> = (0..100_000).map(|i| sol::List {
                retired: i % 3 != 0,
                matches: false,
                present: true,
                states: vec![state!(sol, i % 5); 2],
            }).collect();
            measure(rounds, 10, |_| {
                black_box(sol::droppable_lists(black_box(&lists))).len() as u64
            });
        }
        _ => panic!("unknown perf cell/lane {cell}/{lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check_line(&line.unwrap());
                println!("{}\t{}", hand, pruv);
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
