#![allow(dead_code, unused_imports)]
// LMAP-A harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn opt(o: Option<i64>) -> String { o.map_or("none".to_string(), |v| v.to_string()) }

fn kind_hand(k: hand::DocKind) -> &'static str {
    use hand::DocKind::*;
    match k { Pdf => "pdf", Docx => "docx", Xlsx => "xlsx", Csv => "csv", Text => "text", Image => "image", Unknown => "unknown", Unsupported => "unsupported" }
}
fn kind_sol(k: sol::DocKind) -> &'static str {
    use sol::DocKind::*;
    match k { Pdf => "pdf", Docx => "docx", Xlsx => "xlsx", Csv => "csv", Text => "text", Image => "image", Unknown => "unknown", Unsupported => "unsupported" }
}

fn session(first: i64, out: &[i64]) -> String {
    if first == -2 { return "none".into(); }
    if first == -3 { return "bad".into(); }
    let acts: Vec<String> = out.chunks(2).map(|p| match p[0] {
        0 => format!("S{}", p[1]), 1 => format!("F{}", p[1]), 2 => "H".into(), _ => "P".into() }).collect();
    format!("{} {}", first, acts.join(","))
}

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
            let (fw, b) = (w[1] == "1", w[2].parse::<i64>().unwrap());
            format!("{}|{}", hand::audio_ctx(fw, b), sol::audio_ctx(fw, b))
        }
        "K" => {
            let name = if w.len() > 1 { unhex(w[1]) } else { String::new() };
            format!("{}|{}", kind_hand(hand::kind_of(&name)), kind_sol(sol::kind_of(&name)))
        }
        "D" => {
            let n: Vec<i64> = w[1..].iter().map(|x| x.parse().unwrap()).collect();
            let (count, def, cancel, m) = (n[0], n[1], n[2], n[3] as usize);
            let (code, shift, comp, at) = (&n[4..4 + m], &n[4 + m..4 + 2 * m], &n[4 + 2 * m..4 + 3 * m], &n[4 + 3 * m..4 + 4 * m]);
            let mut oh = vec![0i64; 2 * m];
            let mut op = vec![0i64; 2 * m];
            let fh = hand::dialog_session_test(count, def, cancel, code, shift, comp, at, &mut oh);
            let fp = sol::dialog_session_test(count, def, cancel, code, shift, comp, at, &mut op);
            format!("{}|{}", session(fh, &oh), session(fp, &op))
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

fn perf(rounds: usize, n: usize) {
    let names = perf_names(n);
    let (c, s, p, a) = dialog_events(n);
    let lanes: [(&str, &dyn Fn() -> u64); 6] = [
        ("kind_hand", &|| names.iter().map(|x| hand::kind_of(black_box(x)) as u64).sum()),
        ("kind_pruv", &|| names.iter().map(|x| sol::kind_of(black_box(x)) as u64).sum()),
        ("guest_audio_hand", &|| (0..n as i64).map(|i| {
            hand::guest_page_number_of(black_box(Some(i * 4099 - 7))).unwrap_or(0) as u64 + hand::audio_ctx(black_box(i & 1 == 0), black_box(i * 97)) as u64 }).sum()),
        ("guest_audio_pruv", &|| (0..n as i64).map(|i| {
            sol::guest_page_number_of(black_box(Some(i * 4099 - 7))).unwrap_or(0) as u64 + sol::audio_ctx(black_box(i & 1 == 0), black_box(i * 97)) as u64 }).sum()),
        ("dialog_hand", &|| { let mut o = vec![0i64; 2 * n];
            hand::dialog_session_test(black_box(5), 1, 4, &c, &s, &p, &a, &mut o) as u64 + o[2 * n - 2] as u64 }),
        ("dialog_pruv", &|| { let mut o = vec![0i64; 2 * n];
            sol::dialog_session_test(black_box(5), 1, 4, &c, &s, &p, &a, &mut o) as u64 + o[2 * n - 2] as u64 }),
    ];
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
    }
}

// Tab/Enter/Escape traffic that never answers until the last event (Escape), so every step runs the key rule.
fn dialog_events(n: usize) -> (Vec<i64>, Vec<i64>, Vec<i64>, Vec<i64>) {
    let mut c = vec![1i64; n];
    let s: Vec<i64> = (0..n as i64).map(|i| i & 1).collect();
    let p = vec![0i64; n];
    let a: Vec<i64> = (0..n as i64).map(|i| (i % 6) - 1).collect();
    for i in 0..n { if i % 3 == 0 { c[i] = 4; } if i % 5 == 0 && a[i] >= 0 { c[i] = 2; } }
    c[n - 1] = 0;
    (c, s, p, a)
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
