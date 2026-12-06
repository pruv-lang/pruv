#![allow(dead_code, unused_imports)]
// Cases print the hand and Pruv outputs as hex. Perf emits JSON rows.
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
fn grow(n: u64) { let live = LIVE.fetch_add(n, Ordering::Relaxed) + n; PEAK.fetch_max(live, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size() as u64); System.alloc(l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        grow(size as u64);
        System.realloc(p, l, size)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".into() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }

macro_rules! dispatch {
    ($lane:ident, $name:expr, $args:expr) => {{
        let mut words = $args;
        match $name {
            "report_marker" => hx($lane::report_marker().text()),
            "report_version" => hx($lane::report_version().text()),
            "report_end" => hx($lane::report_end().text()),
            "group_digits" => hx($lane::group_digits(words.next().unwrap().parse::<i64>().unwrap()).text()),
            "contract_text" => hx($lane::contract_text(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "report_text" => hx($lane::report_text(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "receive_text" => hx($lane::receive_text(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_text" => hx($lane::rules_text(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_name" => hx($lane::rules_name(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_frequency" => hx($lane::rules_frequency(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "ability_text" => hx($lane::ability_text(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "ability_mode_name" => hx($lane::ability_mode_name(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "refuse_text" => hx($lane::refuse_text(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "tool_text" => hx($lane::tool_text(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "followup_text" => hx($lane::followup_text(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "contract_scope_line" => hx($lane::contract_scope_line(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "contract_shell_line" => hx($lane::contract_shell_line(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "contract_finish_shell" => hx($lane::contract_finish_shell(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "contract_report_example" => hx($lane::contract_report_example(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "report_line" => hx($lane::report_line(&unhex(&words.next().unwrap()[1..]), &unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "report_missing" => hx($lane::report_missing(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "receive_still_running" => hx($lane::receive_still_running(&unhex(&words.next().unwrap()[1..]), &unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_review_rounds_meaning" => hx($lane::rules_review_rounds_meaning(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_main_applies" => hx($lane::rules_main_applies(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_receive_how" => hx($lane::rules_receive_how(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_followup_how" => hx($lane::rules_followup_how(words.next().unwrap().parse::<i64>().unwrap(), &unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_auto" => hx($lane::rules_auto(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "rules_role_target" => hx($lane::rules_role_target(&unhex(&words.next().unwrap()[1..]), &unhex(&words.next().unwrap()[1..]), &unhex(&words.next().unwrap()[1..])).text()),
            "rules_more" => hx($lane::rules_more(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "ability_line" => hx($lane::ability_line(&unhex(&words.next().unwrap()[1..]), &unhex(&words.next().unwrap()[1..]), &unhex(&words.next().unwrap()[1..]), &unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "refuse_bad_done" => hx($lane::refuse_bad_done(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "refuse_bad_returns" => hx($lane::refuse_bad_returns(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "refuse_role_off" => hx($lane::refuse_role_off(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "refuse_role_main" => hx($lane::refuse_role_main(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "refuse_no_target" => hx($lane::refuse_no_target(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "refuse_followup_superseded" => hx($lane::refuse_followup_superseded(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "refuse_chain_limit" => hx($lane::refuse_chain_limit(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "followup_outcome" => hx($lane::followup_outcome(&unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "followup_baseline" => hx($lane::followup_baseline(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap() == "b1", words.next().unwrap().parse::<i64>().unwrap()).text()),
            "followup_chain_line" => hx($lane::followup_chain_line(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap(), &unhex(&words.next().unwrap()[1..]), words.next().unwrap().parse::<i64>().unwrap()).text()),
            "followup_remaining" => hx($lane::followup_remaining(words.next().unwrap().parse::<i64>().unwrap(), words.next().unwrap().parse::<i64>().unwrap()).text()),
            _ => panic!("unknown entry {}", $name),
        }
    }};
}

fn cases(file: &str) {
    for line in std::fs::read_to_string(file).unwrap().lines() {
        let mut words = line.split(' ');
        let name = words.next().unwrap();
        println!("{}\t{}", dispatch!(hand, name, words.clone()), dispatch!(sol, name, words));
    }
}

macro_rules! time_cell {
    ($lane:ident, $cell:expr, $rounds:expr, $count:expr, $call:expr) => {{
        let mut samples = Vec::with_capacity($rounds);
        let mut allocations = 0;
        let mut check = 0;
        PEAK.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
        let live0 = LIVE.load(Ordering::Relaxed);
        for _ in 0..$rounds {
            let before = ALLOCS.load(Ordering::Relaxed);
            let start = Instant::now();
            let mut bytes = 0;
            for _ in 0..$count {
                let result = $call;
                bytes += black_box(result.text()).len();
            }
            let elapsed = start.elapsed().as_nanos();
            allocations += ALLOCS.load(Ordering::Relaxed) - before;
            samples.push(elapsed);
            check = bytes;
        }
        samples.sort_unstable();
        println!(
            "{{\"lane\":\"{}_{}\",\"median_ns\":{},\"allocs_per_round\":{},\"peak_heap_bytes\":{},\"check\":{}}}",
            $cell, stringify!($lane), samples[$rounds / 2], allocations / $rounds as u64, PEAK.load(Ordering::Relaxed) - live0, check
        );
    }};
}

macro_rules! perf_lane {
    ($lane:ident, $cell:expr, $rounds:expr) => {{
        let arg = "worker-job".repeat(10);
        let text = arg.as_str();
        match $cell {
            "finish" => time_cell!($lane, $cell, $rounds, 10_000,
                $lane::contract_finish_shell(black_box(30_000), black_box(1))),
            "ability" => time_cell!($lane, $cell, $rounds, 10_000,
                $lane::ability_line(black_box(text), black_box(text), black_box(text), black_box(text), black_box(1))),
            "group" => time_cell!($lane, $cell, $rounds, 10_000,
                $lane::group_digits(black_box(-1_234_567))),
            "lookup" => time_cell!($lane, $cell, $rounds, 10_000,
                $lane::contract_text(black_box(4), black_box(1))),
            _ => panic!("unknown perf cell {}", $cell),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => {
            let rounds: usize = args[2].parse().unwrap();
            assert!(rounds > 0);
            let cell = args[3].as_str();
            perf_lane!(hand, cell, rounds);
            perf_lane!(sol, cell, rounds);
        }
        command => panic!("unknown command {command}"),
    }
}
