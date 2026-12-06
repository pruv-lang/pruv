#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const ENGINE_IDS: [&str; 10] = [
    "codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor",
];

trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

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

fn codes(field: &str) -> Vec<i64> {
    if field == "-" {
        return Vec::new();
    }
    field.split(',').map(|x| x.parse().unwrap()).collect()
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

fn select(values: &[String], indexes: &[i64]) -> Vec<String> {
    indexes.iter().map(|&i| values[i as usize].clone()).collect()
}

macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<_> = $line.split_whitespace().collect();
        assert_eq!(t.len(), 16);
        let flag = |i: usize| t[i] == "1";
        let temporary = codes(t[4]);
        let session_ids = texts(t[5]);
        let row_paths = texts(t[6]);
        let attention = texts(t[7]);
        let mut status = texts(t[8]);
        let mut shared = texts(t[9]);
        let temp_paths = texts(t[10]);
        let resources = texts(t[11]);
        let resource_flags = codes(t[12]);
        let enabled = codes(t[13]);
        let installs = codes(t[14]);
        let sandbox = codes(t[15]);
        let gate = $m::gate_code(flag(0), flag(1));
        let hidden_selected = (gate & 2 != 0) as u8;
        let mut sessions = "N".to_string();
        let attention_ids: Vec<_> = (0..attention.len()).map(|i| i.to_string()).collect();
        let mut kept_attention = list(&attention_ids);
        if gate & 1 != 0 {
            let kept = $m::row_keep(&temporary);
            let kept = kept.ints();
            sessions = list(select(&session_ids, &kept));
            let hidden: Vec<_> = session_ids.iter().zip(&temporary)
                .filter(|(_, flag)| **flag != 0).map(|(id, _)| id.clone()).collect();
            kept_attention = list(select(&attention_ids, $m::attention_keep(&attention, &hidden).ints()));
            if !hidden.is_empty() {
                shared.extend(select(&row_paths, &kept));
                let temp_only = select(&temp_paths, $m::temp_only_paths(&shared, &temp_paths).ints());
                if !temp_only.is_empty() {
                    status = select(&status, $m::status_keep(&status, &temp_only).ints());
                }
            }
        }
        let kept_resources = list(select(&resources, $m::row_keep(&resource_flags).ints()));
        let first_null = (!flag(2) || $m::first_request_hidden(flag(3))) as u8;
        let phone = list(ENGINE_IDS.iter().enumerate()
            .filter(|(i, _)| $m::phone_engine_keep(enabled[*i] != 0, installs[*i] != 0))
            .map(|(_, id)| *id));
        let selection = [if hidden_selected == 1 { "0" } else { "1" }; 8].join(",");
        let sandbox_left = sandbox.iter().map(|&value| {
            if value != 0 && !$m::strip_sandbox(value != 0) { "1" } else { "0" }
        }).collect::<Vec<_>>().join(",");
        format!("{sessions}|{kept_attention}|{}|{kept_resources}|{first_null}|{hidden_selected}|{hidden_selected}|{selection}|{phone}|{sandbox_left}", list(&status))
    }};
}

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn measure(name: &str, cell: &str, rounds: usize, calls: usize, mut call: impl FnMut(usize) -> u64) {
    black_box(call(0));
    let mut times = Vec::with_capacity(rounds);
    let mut check = 0u64;
    let start_allocs = ALLOCS.load(Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        check = 0;
        for i in 0..calls {
            check = check.wrapping_add(black_box(call(i)));
        }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - start_allocs) / rounds as u64;
    times.sort_unstable();
    let ns = times[rounds / 2];
    println!(r#"{{"lane":"{name}","n":"{cell}","median_ns":{ns},"per_call_ns":{:.2},"calls":{calls},"allocs_per_round":{allocs},"check":{check}}}"#, ns as f64 / calls as f64);
}

fn perf(rounds: usize, cell: &str) {
    assert!(rounds > 0);
    match cell {
        "M" => {
            let flags: Vec<i64> = (0..1_000).map(|i| (i % 3 == 0) as i64).collect();
            measure("row_keep_hand", cell, rounds, 1000, |_| hand::row_keep(black_box(&flags)).len() as u64);
            measure("row_keep_pruv", cell, rounds, 1000, |_| sol::row_keep(black_box(&flags)).ints().len() as u64);
        }
        "L" => {
            let paths: Vec<_> = (0..100_000).map(|i| format!("/프로젝트/{i}")).collect();
            let keys: Vec<_> = paths.iter().step_by(2).cloned().collect();
            measure("temp_only_paths_hand", cell, rounds, 10, |_| hand::temp_only_paths(black_box(&keys), black_box(&paths)).len() as u64);
            measure("temp_only_paths_pruv", cell, rounds, 10, |_| sol::temp_only_paths(black_box(&keys), black_box(&paths)).ints().len() as u64);
            measure("status_keep_hand", cell, rounds, 10, |_| hand::status_keep(black_box(&paths), black_box(&keys)).len() as u64);
            measure("status_keep_pruv", cell, rounds, 10, |_| sol::status_keep(black_box(&paths), black_box(&keys)).ints().len() as u64);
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
        _ => panic!("usage: cases FILE | perf ROUNDS CELL"),
    }
}
