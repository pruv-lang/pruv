#![allow(dead_code, unused_imports)]
// LMAP-A / LMAP-AAC harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@.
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

fn opt(o: Option<u64>) -> String { o.map_or("none".to_string(), |v| v.to_string()) }

fn kind_hand(k: hand::DocKind) -> &'static str {
    use hand::DocKind::*;
    match k { Pdf => "pdf", Docx => "docx", Xlsx => "xlsx", Csv => "csv", Text => "text", Image => "image", Unknown => "unknown", Unsupported => "unsupported" }
}
fn kind_sol(k: sol::DocKind) -> &'static str {
    use sol::DocKind::*;
    match k { Pdf => "pdf", Docx => "docx", Xlsx => "xlsx", Csv => "csv", Text => "text", Image => "image", Unknown => "unknown", Unsupported => "unsupported" }
}

// The test packet becomes events here: code 0 Escape, 1 Tab, 2 Enter, 3 Space, 4 other key, 5 click; at -1 is None.
macro_rules! dialog {
    ($events:ident, $session:ident, $m:ident) => {
        fn $events(n: &[i64], m: usize) -> Vec<$m::Event> {
            use $m::Input::*;
            const INPUT: [$m::Input; 6] = [Escape, Tab, Enter, Space, Other, Click];
            (0..m).map(|j| $m::Event { input: INPUT[n[j] as usize], shift: n[m + j] != 0, composing: n[2 * m + j] != 0,
                at: usize::try_from(n[3 * m + j]).ok() }).collect()
        }
        fn $session(count: usize, default_id: i64, cancel_id: i64, events: Vec<$m::Event>) -> String {
            use $m::KeyAction::*;
            let first = $m::first_focus(count, default_id).map_or(-1, |i| i as i64);
            let acts: Vec<String> = $m::dialog_session(count, default_id, cancel_id, &events).iter().map(|a| match *a {
                Sent(i) => format!("S{i}"), Focus(i) => format!("F{i}"), Held => "H".into(), Pass => "P".into() }).collect();
            format!("{first} {}", acts.join(","))
        }
    };
}
dialog!(events_hand, session_hand, hand);
dialog!(events_sol, session_sol, sol);

fn unhex(s: &str) -> String {
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "G" => {
            let v = if w[1] == "1" { Some(w[2].parse::<i64>().unwrap()) } else { None };
            format!("{}|{}", opt(hand::guest_page_number_of(v)), opt(sol::guest_page_number_of(v)))
        }
        "A" => {
            let (fw, b) = (w[1] == "1", w[2].parse::<usize>().unwrap());
            format!("{}|{}", hand::audio_ctx(fw, b), sol::audio_ctx(fw, b))
        }
        "K" => {
            let name = if w.len() > 1 { unhex(w[1]) } else { String::new() };
            format!("{}|{}", kind_hand(hand::kind_of(&name)), kind_sol(sol::kind_of(&name)))
        }
        "D" => {
            let n: Vec<i64> = w[1..].iter().map(|x| x.parse().unwrap()).collect();
            let (count, def, cancel, m) = (n[0] as usize, n[1], n[2], n[3] as usize);
            format!("{}|{}", session_hand(count, def, cancel, events_hand(&n[4..], m)),
                session_sol(count, def, cancel, events_sol(&n[4..], m)))
        }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic names for perf: path prefix, stem, and an extension drawn from all tables plus misses, mixed case.
fn perf_names(n: usize) -> Vec<String> {
    const EXT: [&str; 24] = ["pdf", "DOCX", "xlsx", "tsv", "Png", "tiff", "md", "json", "svg", "rs", "SQL", "ps1",
        "zip", "epub", "key", "pages", "exe", "", "tar.gz", "Markdown", "jsonl", "unknownext", "hwpx", "c"];
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|i| {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        let e = EXT[(s % EXT.len() as u64) as usize];
        let dir = if s & 64 == 0 { "C:\\Users\\me\\Docs\\" } else { "/home/me/work/" };
        if e.is_empty() { format!("{dir}file{i}") } else { format!("{dir}file{i}.{e}") }
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// One round of the two scalar guards per i, and one dialog session of n events per round.
fn perf(rounds: usize, n: usize) {
    let names = perf_names(n);
    let packet = dialog_events(n);
    let (eh, es) = (events_hand(&packet, n), events_sol(&packet, n));
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("kind_hand", &|| names.iter().map(|x| hand::kind_of(black_box(x)) as u64).sum()),
        ("kind_pruv", &|| names.iter().map(|x| sol::kind_of(black_box(x)) as u64).sum()),
        ("guest_audio_hand", &|| (0..n as i64).map(|i| {
            hand::guest_page_number_of(black_box(Some(i * 4099 - 7))).unwrap_or(0) + hand::audio_ctx(black_box(i & 1 == 0), black_box(i as usize * 97)) }).sum()),
        ("guest_audio_pruv", &|| (0..n as i64).map(|i| {
            sol::guest_page_number_of(black_box(Some(i * 4099 - 7))).unwrap_or(0) + sol::audio_ctx(black_box(i & 1 == 0), black_box(i as usize * 97)) }).sum()),
        ("dialog_hand", &|| { let acts = hand::dialog_session(black_box(5), 1, 4, black_box(&eh));
            let last = match acts[n - 1] { hand::KeyAction::Sent(i) => i as u64, _ => 0 };
            black_box(&acts).len() as u64 + last }),
        ("dialog_pruv", &|| { let acts = sol::dialog_session(black_box(5), 1, 4, black_box(&es));
            let last = match acts[n - 1] { sol::KeyAction::Sent(i) => i as u64, _ => 0 };
            black_box(&acts).len() as u64 + last }),
    ];
    // Allocation count and peak heap of one round per lane, then the timed rounds alternate hand and Pruv.
    let heap: Vec<(u64, u64)> = lanes.iter().map(|(_, f)| {
        black_box(f());
        let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
        PEAK.store(live, Ordering::Relaxed);
        black_box(f());
        (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live)
    }).collect();
    for pair in 0..lanes.len() / 2 {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0, 0];
        for _ in 0..rounds {
            for side in 0..2 {
                let t = Instant::now();
                sums[side] = black_box((lanes[2 * pair + side].1)());
                times[side].push(t.elapsed().as_nanos());
            }
        }
        for side in 0..2 {
            let (name, (allocs, peak)) = (lanes[2 * pair + side].0, heap[2 * pair + side]);
            let m = median(std::mem::take(&mut times[side]));
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"peak\":{peak},\"check\":{}}}",
                m as f64 / n as f64, sums[side]);
        }
    }
}

// Tab/Enter/other traffic that never answers until the last event (Escape), so every step runs the key rule.
// Same packet layout as a case line: n codes, n shifts, n composing flags, n positions.
fn dialog_events(n: usize) -> Vec<i64> {
    let mut v = vec![0i64; 4 * n];
    for i in 0..n {
        let at = (i % 6) as i64 - 1;
        v[i] = if i % 5 == 0 && at >= 0 { 2 } else if i % 3 == 0 { 4 } else { 1 };
        v[n + i] = (i & 1) as i64;
        v[3 * n + i] = at;
    }
    v[n - 1] = 0;
    v
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
