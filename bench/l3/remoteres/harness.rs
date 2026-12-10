#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

fn texts(field: &str) -> Vec<String> {
    if field == "-" {
        return Vec::new();
    }
    field.split(',').map(|s| {
        if s == "~" {
            return String::new();
        }
        let bytes = (0..s.len()).step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }).collect()
}

fn bools(field: &str) -> Vec<bool> {
    if field == "-" {
        return Vec::new();
    }
    field.split(',').map(|x| x == "1").collect()
}

fn list(values: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    let encoded: Vec<String> = values.into_iter().map(|value| {
        let s = value.as_ref();
        if s.is_empty() {
            "~".to_string()
        } else {
            s.bytes().map(|b| format!("{b:02x}")).collect()
        }
    }).collect();
    if encoded.is_empty() { "-".to_string() } else { encoded.join(",") }
}

fn select(values: &[String], indexes: &[usize]) -> Vec<String> {
    indexes.iter().map(|&i| values[i].clone()).collect()
}

macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<_> = $line.split_whitespace().collect();
        assert_eq!(t.len(), 17);
        let flag = |i: usize| t[i] == "1";
        let temporary = bools(t[4]);
        let session_ids = texts(t[5]);
        let row_paths = texts(t[6]);
        let attention = texts(t[7]);
        let mut status = texts(t[8]);
        let mut shared = texts(t[9]);
        let temp_paths = texts(t[10]);
        let resources = texts(t[11]);
        let resource_flags = bools(t[12]);
        let enabled = bools(t[13]);
        let installs = bools(t[14]);
        let sandbox: Vec<&str> = t[15].split(',').collect();
        let engine_ids = texts(t[16]);
        let (has_list, hidden_selected) = match $m::gate(flag(0), flag(1)) {
            $m::Gate::Skip => (false, false),
            $m::Gate::ListOnly => (true, false),
            $m::Gate::SelectionOnly => (false, true),
            $m::Gate::Both => (true, true),
        };
        let mut sessions = "N".to_string();
        let attention_ids: Vec<_> = (0..attention.len()).map(|i| i.to_string()).collect();
        let mut kept_attention = list(&attention_ids);
        if has_list {
            let kept = $m::row_keep(&temporary);
            sessions = list(select(&session_ids, &kept));
            let hidden: Vec<_> = session_ids.iter().zip(&temporary)
                .filter(|(_, flag)| **flag).map(|(id, _)| id.clone()).collect();
            kept_attention = list(select(&attention_ids, &$m::attention_keep(&attention, &hidden)));
            if !hidden.is_empty() {
                shared.extend(select(&row_paths, &kept));
                let temp_only = select(&temp_paths, &$m::temp_only_paths(&shared, &temp_paths));
                if !temp_only.is_empty() {
                    status = select(&status, &$m::status_keep(&status, &temp_only));
                }
            }
        }
        let kept_resources = list(select(&resources, &$m::row_keep(&resource_flags)));
        let first_null = (!flag(2) || $m::first_request_hidden(flag(3))) as u8;
        let phone = list(engine_ids.iter().enumerate()
            .filter(|(i, _)| $m::phone_engine_keep(enabled[*i], installs[*i]))
            .map(|(_, id)| id));
        let selected = hidden_selected as u8;
        let selection = [if hidden_selected { "0" } else { "1" }; 8].join(",");
        let mut left = Vec::new();
        let mut stripped = Vec::new();
        for name in &sandbox {
            let value = || match *name {
                "Absent" => $m::Sandbox::Absent,
                "Plain" => $m::Sandbox::Plain,
                "Commands" => $m::Sandbox::Commands,
                other => panic!("sandbox {other}"),
            };
            let strip = $m::strip_sandbox(value());
            left.push(if *name == "Commands" && !strip { "1" } else { "0" });
            stripped.push(if strip { "1" } else { "0" });
        }
        format!("{sessions}|{kept_attention}|{}|{kept_resources}|{first_null}|{selected}|{selected}|{selection}|{phone}|{}|{}", list(&status), left.join(","), stripped.join(","))
    }};
}

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(layout.size() as u64, Ordering::Relaxed) + layout.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

// `mem` runs one lane alone (ONLY), so that run.py can read the max RSS of that process.
static ONLY: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn measure(name: &str, cell: &str, rounds: usize, calls: usize, mut call: impl FnMut(usize) -> u64) {
    if ONLY.get().is_some_and(|only| only != name) {
        return;
    }
    black_box(call(0));
    let mut times = Vec::with_capacity(rounds);
    let mut check = 0u64;
    let start_allocs = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        check = 0;
        for i in 0..calls {
            check = check.wrapping_add(black_box(call(i)));
        }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - start_allocs) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    times.sort_unstable();
    let ns = times[rounds / 2];
    println!(r#"{{"lane":"{name}","n":"{cell}","median_ns":{ns},"per_call_ns":{:.2},"calls":{calls},"allocs_per_round":{allocs},"peak_heap":{peak},"check":{check}}}"#, ns as f64 / calls as f64);
}

fn perf(rounds: usize, cell: &str) {
    assert!(rounds > 0);
    match cell {
        "M" => {
            let flags: Vec<bool> = (0..1_000).map(|i| i % 3 == 0).collect();
            measure("row_keep_hand", cell, rounds, 1000, |_| hand::row_keep(black_box(&flags)).len() as u64);
            measure("row_keep_pruv", cell, rounds, 1000, |_| sol::row_keep(black_box(&flags)).len() as u64);
        }
        "L" => {
            let paths: Vec<_> = (0..100_000).map(|i| format!("/프로젝트/{i}")).collect();
            let keys: Vec<_> = paths.iter().step_by(2).cloned().collect();
            measure("temp_only_paths_hand", cell, rounds, 10, |_| hand::temp_only_paths(black_box(&keys), black_box(&paths)).len() as u64);
            measure("temp_only_paths_pruv", cell, rounds, 10, |_| sol::temp_only_paths(black_box(&keys), black_box(&paths)).len() as u64);
            measure("status_keep_hand", cell, rounds, 10, |_| hand::status_keep(black_box(&paths), black_box(&keys)).len() as u64);
            measure("status_keep_pruv", cell, rounds, 10, |_| sol::status_keep(black_box(&paths), black_box(&keys)).len() as u64);
        }
        "tiny" => {
            measure("phone_engine_keep_hand", cell, rounds, 100_000, |i| hand::phone_engine_keep(black_box(i % 2 == 0), black_box(i % 3 == 0)) as u64);
            measure("phone_engine_keep_pruv", cell, rounds, 100_000, |i| sol::phone_engine_keep(black_box(i % 2 == 0), black_box(i % 3 == 0)) as u64);
        }
        _ => panic!("cell M, L or tiny"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        "mem" => {
            ONLY.set(args[3].clone()).unwrap();
            perf(1, &args[2]);
        }
        _ => panic!("usage: cases FILE | perf ROUNDS CELL | mem CELL LANE"),
    }
}
