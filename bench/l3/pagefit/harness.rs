#![allow(dead_code, unused_imports)]
// `<runner> hand|pruv <cases>` compares one lane with the judge's expected words; `<runner> perf <rounds>` times both.
// A case line is `entry arg.. => want words`. Texts are `x` + hex of the UTF-8 bytes, lists are comma joined (`-` empty).
// One file serves rs/rust and rs/llvm (a Pruv `String` result is `PruvText` on llvm, K14G2-S1: `.as_str().to_string()`).
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Debug;
use std::hint::black_box;
use std::str::FromStr;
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

fn number<T: FromStr>(value: &str) -> T where T::Err: Debug {
    value.parse().unwrap()
}

fn text(value: &str) -> String {
    let hex = value.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hexed(value: &str) -> String {
    let mut out = String::from("x");
    for byte in value.bytes() { out.push_str(&format!("{byte:02x}")); }
    out
}

fn list<T>(value: &str, decode: impl FnMut(&str) -> T) -> Vec<T> {
    if value == "-" { Vec::new() } else { value.split(',').map(decode).collect() }
}

fn bit(value: bool) -> String { u8::from(value).to_string() }

fn maybe(value: Option<usize>) -> String { value.map_or("-".to_string(), |v| v.to_string()) }

// The two lanes have their own enum types, so the dispatcher is expanded once per lane.
macro_rules! side {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::*;
            use crate::$m as m;

            fn kind(value: &str) -> Option<m::Kind> {
                Some(match value {
                    "-" => return None,
                    "notes" => m::Kind::Notes,
                    "boards" => m::Kind::Boards,
                    "sessions" => m::Kind::Sessions,
                    "pane-sets" => m::Kind::PaneSets,
                    "folder" => m::Kind::Folder,
                    "skills" => m::Kind::Skills,
                    "mcp" => m::Kind::Mcp,
                    "themes" => m::Kind::Themes,
                    other => panic!("unknown kind {other}"),
                })
            }

            pub fn run(w: &[&str]) -> String {
                match w[0] {
                    "cut_end" => m::cut_end(&text(w[1]), number(w[2])).to_string(),
                    "shown" => hexed(m::shown(&text(w[1]), number(w[2])).as_str()),
                    "shown_tail" => hexed(m::shown_tail(&text(w[1]), number(w[2])).as_str()),
                    "shown_reason" => hexed(m::shown_reason(&text(w[1]), &text(w[2]), number(w[3])).as_str()),
                    "page_offset" => maybe(m::page_offset(w[1] == "1", w[2] == "1", number(w[3]))),
                    "paged_data" => match m::paged_data(&list(w[1], number), number(w[2]), number(w[3])) {
                        m::Paged::Null => "null".to_string(),
                        m::Paged::Page(start, end, next) => format!("page {start} {end} {}", maybe(next)),
                    },
                    "progress_ms" => m::progress_ms().to_string(),
                    "ai_inline_list_bytes" => m::ai_inline_list_bytes().to_string(),
                    "ai_single_item_bytes" => m::ai_single_item_bytes().to_string(),
                    "ai_page_max_items" => m::ai_page_max_items().to_string(),
                    "candidate_ttl_ms" => m::candidate_ttl_ms().to_string(),
                    "ai_folder_head_bytes" => m::ai_folder_head_bytes().to_string(),
                    "screen_command_data_max_bytes" => m::screen_command_data_max_bytes().to_string(),
                    "ai_result_bytes" => m::ai_result_bytes().to_string(),
                    "safe_offset" => m::safe_offset(w[1] == "1", number(w[2])).to_string(),
                    "fit_page" => {
                        let page = m::fit_page(&list(w[1], number), number(w[2]), number(w[3]), w[4] == "1", number(w[5]));
                        format!("{} {} {} {}", if page.slim { "slim" } else { "full" }, page.start, page.end, maybe(page.next))
                    }
                    "fits_inline" => bit(m::fits_inline(&list(w[1], number))),
                    "default_path_kept" => bit(m::default_path_kept(&text(w[1]), &text(w[2]))),
                    "folder_paths_kept" => bit(m::folder_paths_kept(number(w[1]))),
                    "preview_keep" => match m::preview_keep(w[1] == "1", w[2] == "1", &list(w[3], number)) {
                        m::Keep::Absent => "absent",
                        m::Keep::Inline => "inline",
                        m::Keep::Listed => "listed",
                    }.to_string(),
                    "preview_side" => bit(m::preview_side(number(w[1]), number(w[2]), number(w[3]), number(w[4]))),
                    "preview_continue" => bit(m::preview_continue(w[1] == "1", if w[2] == "-" { None } else { Some(number(w[2])) })),
                    "peer_check" => {
                        let features: Vec<String> = list(w[2], text);
                        match m::peer_check(w[1] == "1", &features, kind(w[3]), w[4] == "1", w[5] == "1") {
                            m::Peer::Ok => "ok",
                            m::Peer::Offline => "offline",
                            m::Peer::Outdated => "outdated",
                            m::Peer::Denied => "denied",
                        }.to_string()
                    }
                    "error_code" => match m::error_code(&text(w[1]), &text(w[2]), &text(w[3]), &text(w[4])) {
                        m::TransferError::Failed => "failed",
                        m::TransferError::PeerOffline => "peer-offline",
                        m::TransferError::PeerOutdated => "peer-outdated",
                        m::TransferError::Denied => "denied",
                        m::TransferError::TooLarge => "too-large",
                        m::TransferError::UndoBlocked => "undo-blocked",
                    }.to_string(),
                    "progress_action" => match m::progress_action(w[1] == "1", number(w[2]), number(w[3]), w[4] == "1") {
                        m::Progress::Ignore => "ignore".to_string(),
                        m::Progress::SendNow => "send".to_string(),
                        m::Progress::QueueOnly => "queue".to_string(),
                        m::Progress::Delay(ms) => format!("delay {ms}"),
                    },
                    entry => panic!("unknown entry {entry}"),
                }
            }
        }
    };
}
side!(hand_side, hand);
side!(sol_side, sol);

fn cases(hand: bool, path: &str) -> bool {
    let mut count = 0;
    let mut failures = 0;
    for line in std::fs::read_to_string(path).unwrap().lines() {
        count += 1;
        let (input, want) = line.split_once(" => ").unwrap();
        let w: Vec<_> = input.split(' ').collect();
        let got = if hand { hand_side::run(&w) } else { sol_side::run(&w) };
        if got != want {
            failures += 1;
            if failures <= 4 {
                println!("case {count} ({}): expected {want:.200}, got {got:.200}", w[0]);
            }
        }
    }
    println!("{count} cases, {failures} mismatches");
    failures == 0
}

fn smoke<A, B>(rounds: usize, cell: &str, iterations: usize, mut by_hand: impl FnMut() -> A, mut by_pruv: impl FnMut() -> B) {
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64; 2];
    let mut peaks = [0u64; 2];
    for round in 0..rounds {
        for order in 0..2 {
            let side = (round + order) % 2;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let live0 = LIVE.load(Ordering::Relaxed);
            PEAK.store(live0, Ordering::Relaxed);
            let start = Instant::now();
            for _ in 0..iterations {
                if side == 0 { black_box(by_hand()); } else { black_box(by_pruv()); }
            }
            times[side].push(start.elapsed().as_secs_f64() * 1e9 / iterations as f64);
            allocs[side] = (ALLOCS.load(Ordering::Relaxed) - a0) / iterations as u64;
            peaks[side] = peaks[side].max(PEAK.load(Ordering::Relaxed) - live0);
        }
    }
    for side in &mut times { side.sort_by(|a, b| a.total_cmp(b)); }
    let (h, p) = (times[0][rounds / 2], times[1][rounds / 2]);
    println!("smoke {cell}: hand {h:.1} ns, Pruv {p:.1} ns, ratio {:.3}; allocs/call {}/{}; peak bytes {}/{}",
        p / h, allocs[0], allocs[1], peaks[0], peaks[1]);
}

fn perf(rounds: usize) {
    let sizes: Vec<u64> = vec![1; 10_000];
    let medium: Vec<u64> = vec![3; 74];
    let text = "a".repeat(1024 * 1024);
    let max = text.len();
    // The paging budget fits 1,500 two-byte costs, followed by one failed check.
    smoke(rounds, "paged_data L (1,501 examined / 10,000)", 500,
        || hand::paged_data(black_box(&sizes), black_box(0), black_box(0)),
        || sol::paged_data(black_box(&sizes), black_box(0), black_box(0)));
    smoke(rounds, "fit_page L (1,000 examined / 10,000)", 500,
        || hand::fit_page(black_box(&sizes), black_box(0), black_box(0), black_box(true), black_box(3802)),
        || sol::fit_page(black_box(&sizes), black_box(0), black_box(0), black_box(true), black_box(3802)));
    smoke(rounds, "shown L (1 MiB)", 25,
        || hand::shown(black_box(&text), black_box(max)),
        || sol::shown(black_box(&text), black_box(max)));
    smoke(rounds, "fits_inline M (74 examined)", 5_000,
        || hand::fits_inline(black_box(&medium)),
        || sol::fits_inline(black_box(&medium)));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "perf" { perf(number(&args[2])); }
    else if !cases(args[1] == "hand", &args[2]) { std::process::exit(1); }
}
