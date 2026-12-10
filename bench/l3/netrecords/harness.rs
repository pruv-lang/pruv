#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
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

// Case lines are tab separated; small codes stand for enums only here.
fn number(value: &str) -> usize { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn bit(value: bool) -> u8 { value as u8 }
// `-` is empty; else `+`-joined parts, each `hex` or `hex*count`.
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let mut out = String::new();
    for part in value.split('+') {
        let (hex, times) = match part.split_once('*') { Some((h, n)) => (h, number(n)), None => (part, 1) };
        let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        let text = String::from_utf8(bytes).unwrap();
        for _ in 0..times { out.push_str(&text); }
    }
    out
}
fn list(value: &str) -> Vec<&str> {
    if value == "-" { Vec::new() } else { value.split(',').collect() }
}
fn csv(list: &[usize]) -> String {
    if list.is_empty() { return "-".to_string(); }
    list.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

macro_rules! conv {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m as m;
            pub fn headers(value: &str) -> Vec<m::Header> {
                if value == "-" { return Vec::new(); }
                value.split(';').map(|pair| {
                    let (n, v) = pair.split_once(':').unwrap();
                    m::Header { name: super::string(n), value: super::string(v) }
                }).collect()
            }
            pub fn rows(value: &str) -> Vec<m::DocRow> {
                super::list(value).iter().map(|r| {
                    let b = r.as_bytes();
                    m::DocRow { main: b[0] == b'1', is_doc: b[1] == b'1', loader_eq: b[2] == b'1' }
                }).collect()
            }
            pub fn editable(code: &str) -> m::Editable {
                match code { "1" => m::Editable::Richtext, "2" => m::Editable::Plaintext, _ => m::Editable::Other }
            }
            pub fn props(value: &str) -> Vec<m::Prop> {
                super::list(value).iter().map(|p| {
                    let w: Vec<&str> = p.split(':').collect();
                    let kind = match w[0] { "0" => m::PropKind::Editable, "1" => m::PropKind::Focusable, _ => m::PropKind::Other };
                    m::Prop { kind, editable: editable(w[1]), is_true: w[2] == "1" }
                }).collect()
            }
            pub fn event(code: &str) -> m::NetEvent {
                match code {
                    "0" => m::NetEvent::FrameNavigated, "1" => m::NetEvent::RequestWillBeSent, "2" => m::NetEvent::ResponseReceived,
                    "3" => m::NetEvent::DataReceived, "4" => m::NetEvent::LoadingFinished, "5" => m::NetEvent::LoadingFailed,
                    _ => m::NetEvent::Other,
                }
            }
            pub fn step(s: m::NetStep) -> u8 {
                match s {
                    m::NetStep::Nothing => 0, m::NetStep::MainFrame => 1, m::NetStep::MainFrameLoader => 2, m::NetStep::Redirect => 3,
                    m::NetStep::NewRecord => 4, m::NetStep::Response => 5, m::NetStep::Data => 6, m::NetStep::Finished => 7,
                    m::NetStep::FailedCanceled => 8, m::NetStep::FailedText => 9, m::NetStep::FailedGeneric => 10,
                }
            }
            pub fn pick(p: m::EditPick) -> String {
                format!("{}{}{}", super::bit(p.editor), super::bit(p.richtext), super::bit(p.focusable))
            }
        }
    };
}
conv!(conv_hand, hand);
conv!(conv_sol, sol);

macro_rules! case_out {
    ($m:ident, $cv:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        match w[0] {
            "S" => $m::slice_end(&string(w[1]), number(w[2])).to_string(),
            "P" => bit($m::post_cut(&string(w[1]))).to_string(),
            "O" => bit($m::over_net_limit(&string(w[1]))).to_string(),
            "N" => bit($m::secret_header_name(&string(w[1]))).to_string(),
            "A" => bit($m::address_header_name(&string(w[1]))).to_string(),
            "K" => match $m::clip_step(&string(w[1]), &string(w[2]), number(w[3])) {
                $m::ClipStep::Empty => "0", $m::ClipStep::Keep => "1", $m::ClipStep::Recut => "2",
            }.to_string(),
            "D" => match $m::header_step(&string(w[1]), &string(w[2])) {
                $m::HeaderStep::Blank => "0", $m::HeaderStep::Secret => "1", $m::HeaderStep::Address => "2", $m::HeaderStep::Plain => "3",
            }.to_string(),
            "T" => $m::header_bytes(&$cv::headers(w[1])).to_string(),
            "W" => {
                let v: Vec<usize> = w[1..7].iter().map(|x| number(x)).collect();
                $m::net_weight($m::Sizes { url: v[0], post: v[1], failure: v[2], mime: v[3] }, v[4], v[5]).to_string()
            }
            "B" => $m::bytes_after(number(w[1]), number(w[2]), number(w[3])).to_string(),
            "R" => {
                let weights: Vec<usize> = list(w[1]).iter().map(|x| number(x)).collect();
                match $m::ring_evict(&weights, number(w[2])) { Some(k) => k.to_string(), None => "none".to_string() }
            }
            "C" => { let out = $m::confirm_pick(flag(w[1]), &$cv::rows(w[2])); csv(&out) }
            "M" => bit($m::is_main(flag(w[1]), flag(w[2]))).to_string(),
            "V" => {
                let f = $m::EventFacts {
                    has_id: flag(w[2]), has_existing: flag(w[3]), redirect: flag(w[4]), url_is_text: flag(w[5]), frame_main: flag(w[6]),
                    loader_is_text: flag(w[7]), data_ok: flag(w[8]), canceled: flag(w[9]), error_text: flag(w[10]),
                };
                $cv::step($m::net_event_verdict($cv::event(w[1]), f)).to_string()
            }
            "E" => $cv::pick($m::edit_candidate($cv::editable(w[1]), flag(w[2]))),
            "X" => $cv::pick($m::edit_scan(&$cv::props(w[1]))),
            _ => panic!("unknown case {}", w[0]),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    format!("{}|{}", case_out!(hand, conv_hand, &w), case_out!(sol, conv_sol, &w))
}

fn time(name: &str, rounds: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::with_capacity(rounds);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let mut sum = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        sum = black_box(f());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    times.sort_unstable();
    println!("{{\"lane\":\"{name}\",\"median_ns\":{},\"allocs\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}", times[rounds / 2]);
}

// L: a 201-entry ring whose weights sum just past 1 MiB (a few oldest records drop; deep: about half), 1 MiB texts;
// M: net_weight over 100k scalar rows, confirm_pick over 200 records, header_bytes over 60 headers;
// tiny: the edit_candidate loop (smoke only).
macro_rules! perf_lane {
    ($m:ident, $lane:expr, $rounds:expr, $cell:expr) => {{
        let rounds = $rounds;
        let ring: Vec<usize> = (0..201).map(|i| 5200 + (i * 7) % 90).collect();
        let bytes: usize = ring.iter().sum();
        match $cell {
            "ring_evict_L" | "ring_evict_deep_L" => {
                let (calls, total) = if $cell == "ring_evict_L" { (200_000, bytes) } else { (100_000, bytes * 2) };
                time($lane, rounds, &|| (0..calls).map(|_| $m::ring_evict(black_box(&ring), black_box(total)).unwrap() as u64).sum());
            }
            "net_weight_M" => time($lane, rounds, &|| {
                let mut sum = 0u64;
                for _ in 0..20 {
                    for i in 0..100_000usize {
                        let s = $m::Sizes { url: black_box(i % 2048), post: black_box(i % 97), failure: black_box(i % 5), mime: black_box(i % 31) };
                        sum += $m::net_weight(s, black_box(i % 700), black_box(i % 400)) as u64;
                    }
                }
                sum
            }),
            "confirm_pick_M" => {
                let rows: Vec<$m::DocRow> = (0..200).map(|i| $m::DocRow { main: i % 3 != 0, is_doc: i % 5 != 0, loader_eq: i % 7 != 0 }).collect();
                time($lane, rounds, &|| (0..50_000).map(|_| {
                    let out = $m::confirm_pick(black_box(true), black_box(&rows));
                    (out.len() + out[3]) as u64
                }).sum());
            }
            "slice_end_L" => {
                let texts: Vec<String> = (0..64).map(|i| match i % 4 {
                    0 => "GET /api/v1/items?id=42&q=caf\u{e9} ".repeat(120),
                    1 => "https://example.com/\u{4e2d}\u{6587}/path?x=1".repeat(100),
                    2 => "Accept: text/html,application/xhtml+xml ".repeat(90),
                    _ => "\u{1f600}ok ".repeat(900),
                }).collect();
                time($lane, rounds, &|| {
                    let mut sum = 0u64;
                    for _ in 0..10 {
                        for t in &texts { sum += ($m::slice_end(black_box(t), 2048) + $m::slice_end(black_box(t), 1000) + $m::slice_end(black_box(t), 100)) as u64; }
                    }
                    sum
                });
            }
            "edit_candidate_tiny" => time($lane, rounds, &|| (0..2_000_000).map(|_| {
                let a = $m::edit_candidate(black_box($m::Editable::Richtext), black_box(true));
                let b = $m::edit_candidate(black_box($m::Editable::Plaintext), black_box(false));
                a.richtext as u64 + a.editor as u64 + b.editor as u64
            }).sum()),
            "over_net_limit_L" => {
                let text = "ab\u{e9}\u{4e2d}\u{1f600} ".repeat((1 << 20) / 12);
                time($lane, rounds, &|| (0..8).map(|_| $m::over_net_limit(black_box(&text)) as u64 + 1).sum());
            }
            "header_bytes_M" => {
                let headers: Vec<$m::Header> = (0..60).map(|i| $m::Header { name: format!("x-header-{i}"), value: "v".repeat(i * 7 % 200) }).collect();
                time($lane, rounds, &|| (0..100_000).map(|_| $m::header_bytes(black_box(&headers)) as u64).sum());
            }
            c => panic!("bad cell {c}"),
        }
    }};
}

fn perf(rounds: usize, cell: &str, lane: &str) {
    match lane {
        "hand" => perf_lane!(hand, "hand", rounds, cell),
        "pruv" => perf_lane!(sol, "pruv", rounds, cell),
        _ => panic!("bad lane {lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases | perf <rounds> <cell> <hand|pruv>"),
    }
}
