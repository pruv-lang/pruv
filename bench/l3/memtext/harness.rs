#![allow(dead_code, unused_imports)]
// LMAP-R harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (a "wait" stub on rs/llvm, L-LG11), the hand Rust is @HAND@.
// Each answer is `N` (None) or `S` + the UTF-8 hex of the string, the same form judge.mjs prints.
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

fn show(o: Option<String>) -> String {
    match o {
        None => "N".into(),
        Some(s) => { let mut t = String::from("S"); for b in s.bytes() { t.push_str(&format!("{b:02x}")); } t }
    }
}

fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let x = unhex(w[1]);
    match w[0] {
        "S" => { let t = unhex(w[2]); format!("{}|{}", show(hand::section_of(&x, &t)), show(sol::section_of(&x, &t))) }
        "M" => format!("{}|{}", show(hand::normalize_memory_text(&x)), show(sol::normalize_memory_text(&x))),
        "P" => format!("{}|{}", show(hand::last_plan_block(&x)), show(sol::last_plan_block(&x))),
        "E" => format!("{}|{}", show(hand::exec_token(&x)), show(sol::exec_token(&x))),
        _ => panic!("bad case {line}"),
    }
}

// Deterministic inputs of about n bytes for each piece.
fn perf_inputs(n: usize) -> (String, String, String, Vec<String>) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut next = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    // A memory file: headings of levels 1-3, the wanted section near the middle, CRLF / LF lines.
    let mut doc = String::new();
    let mut i = 0;
    let mut placed = false;
    while doc.len() < n {
        let r = next();
        if !placed && doc.len() >= n / 4 {
            doc.push_str("## Wanted Rules ##");
            placed = true;
        } else if r % 9 == 0 {
            doc.push_str(&format!("{} Part {}", "#".repeat((r % 3) as usize + 1), i));
        } else {
            doc.push_str("  - keep the build green and the notes short\t");
        }
        doc.push_str(if r & 8 == 0 { "\r\n" } else { "\n" });
        i += 1;
    }
    // Memory text: words, whitespace runs with line breaks, controls, U+2028.
    let mut mem = String::new();
    while mem.len() < n {
        let r = next();
        mem.push_str(match r % 8 { 0 => " \r\n  ", 1 => "\u{2028}", 2 => "\u{0007}", 3 => "\u{0085}", 4 => "\t", _ => "remember the plan" });
    }
    // A reply with plan blocks, some blank.
    let mut reply = String::new();
    while reply.len() < n {
        let r = next();
        reply.push_str(match r % 5 { 0 => "<plan>  \n </plan>", 1 => "<plan>\n1. read\n2. write\n</plan>", 2 => "<pla", _ => "some prose here. " });
    }
    // Exec paths of 40-80 bytes, total about n bytes.
    let mut paths = Vec::new();
    let mut total = 0;
    while total < n {
        let r = next();
        let p = match r % 4 {
            0 => format!("/opt/Lair Preview/bin/lair-{}", r % 1000),
            1 => format!("/usr/local/lib/lair/app-{}/lair", r % 1000),
            2 => format!("/home/me/Apps/lair(beta)/{}/lair", r % 1000),
            _ => format!("/home/me/$HOME/lair-{}", r % 1000),
        };
        total += p.len();
        paths.push(p);
    }
    (doc, mem, reply, paths)
}

fn len_of(o: Option<String>) -> u64 { o.map_or(0, |s| s.len() as u64 + 1) }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let (doc, mem, reply, paths) = perf_inputs(n);
    let lanes: [(&str, &dyn Fn() -> u64); 8] = [
        ("section_hand", &|| len_of(hand::section_of(black_box(&doc), black_box(" wanted RULES ")))),
        ("section_pruv", &|| len_of(sol::section_of(black_box(&doc), black_box(" wanted RULES ")))),
        ("normalize_hand", &|| len_of(hand::normalize_memory_text(black_box(&mem)))),
        ("normalize_pruv", &|| len_of(sol::normalize_memory_text(black_box(&mem)))),
        ("plan_hand", &|| len_of(hand::last_plan_block(black_box(&reply)))),
        ("plan_pruv", &|| len_of(sol::last_plan_block(black_box(&reply)))),
        ("exec_hand", &|| paths.iter().map(|p| len_of(hand::exec_token(black_box(p)))).sum()),
        ("exec_pruv", &|| paths.iter().map(|p| len_of(sol::exec_token(black_box(p)))).sum()),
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
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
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
