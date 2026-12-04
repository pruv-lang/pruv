#![allow(dead_code, unused_imports)]
// LMAP-Z harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (on rs/llvm: root.pruv without the two Vec<String> entries) and @TXT@ (those two
// entries: the same file on rs/rust, a stub on rs/llvm where they wait, so TXT_WAIT is true and their fields print
// `Swait` / `Mwait`). The hand Rust is @HAND@. Texts are hex UTF-8 (`-` is the empty text).
#[path = "@SOL@"] mod sol;
#[path = "@TXT@"] mod txt;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const TXT_WAIT: bool = @TXTWAIT@;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
// An owned Pruv text result: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py adds that impl).
trait Out { fn text(self) -> String; }
impl Out for String { fn text(self) -> String { self } }
@OUTIMPL@
fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn list(v: &[String]) -> String { v.iter().map(|w| hx(w)).collect::<Vec<_>>().join(",") }

// The report driver's joined text and ends back into R<- | v/u/r>; also checks the short-out refusal.
fn report(joined: &str, out: &[i64]) -> String {
    assert!(out[0] == 0 || out[0] == 1, "report flag {}", out[0]);
    if out[0] == 0 {
        assert!(joined.is_empty() && out[1] + out[2] + out[3] == 0);
        return "R-".into();
    }
    let mut at = 4usize;
    let mut prev = 0usize;
    let mut fields = vec![];
    for f in 0..3 {
        let mut items = vec![];
        for _ in 0..out[1 + f] {
            let e = out[at] as usize;
            items.push(joined[prev..e].to_string());
            prev = e;
            at += 1;
        }
        fields.push(list(&items));
    }
    assert_eq!(prev, joined.len());
    format!("R{}/{}/{}", fields[0], fields[1], fields[2])
}

fn split(t: &str, body: String, sugg: Option<Vec<String>>, rep: (String, Vec<i64>), mem: Option<Vec<String>>) -> String {
    let s = match sugg { Some(v) => format!("S{}", list(&v)), None => "Swait".into() };
    let m = match mem { Some(v) => format!("M{}", list(&v)), None => "Mwait".into() };
    let _ = t;
    format!("B{} {} {} {}", hx(&body), s, report(&rep.0, &rep.1), m)
}

// V hex s     visibleReply(t, s == 1)
// D hex       visibleReply(t)
// S hex       splitReply(t)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[1]);
    match w[0] {
        "V" => format!("{}\t{}", hx(&hand::visible_reply(&t, w[2] == "1")), hx(&sol::visible_reply(&t, w[2] == "1").text())),
        "D" => format!("{}\t{}", hx(&hand::visible_reply_default(&t)), hx(&sol::visible_reply_default(&t).text())),
        "S" => {
            let mut ho = vec![0i64; 22];
            let hj = hand::split_reply_report(&t, &mut ho);
            let h = split(&t, hand::split_reply_body(&t), Some(hand::split_reply_suggestions(&t)), (hj, ho),
                          Some(hand::split_reply_memory(&t)));
            let mut po = vec![0i64; 22];
            let pj = sol::split_reply_report(&t, &mut po).text();
            let (ps, pm) = if TXT_WAIT { (None, None) } else { (Some(txt::split_reply_suggestions(&t)), Some(txt::split_reply_memory(&t))) };
            let p = split(&t, sol::split_reply_body(&t).text(), ps, (pj, po), pm);
            format!("{h}\t{p}")
        }
        _ => panic!("bad case {line}"),
    }
}

// The short-out refusal of the report driver (out[0] = -1), the same in both lanes.
fn short_out() {
    let t = "a\n<<<LAIR_REPORT>>>\n확인함: x";
    for n in [1usize, 21] {
        let mut h = vec![0i64; n];
        let mut p = vec![0i64; n];
        assert!(hand::split_reply_report(t, &mut h).is_empty() && h[0] == -1);
        assert!(sol::split_reply_report(t, &mut p).len() == 0 && p[0] == -1);
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const BODY: [&str; 10] = ["이 변경은 설정 화면의 저장 단추를 고친다.", "The build now passes on both lanes.", "- 첫째 항목",
    "1. numbered item", "```rust", "fn main() {}", "```", "<plan>", "</plan>", "보고: 파일 세 개를 바꿨다."];
const TAIL: [&str; 12] = ["<<<LAIR_REPORT>>>", "확인함: cargo test 통과", "- 확인 못 함: 화면 확인", "남은 일: 합치기",
    "<<<LAIR_NEXT>>>", "다음 묶음 진행해", "\"README 고쳐 줘\"", "<<<LAIR_MEMORY>>>", "프로젝트: 보고는 한국어로",
    "**Verified**: `run.py` ok", "<<<LAIR_NE", "<<<"];

// n replies of 8..40 body lines and a block tail; the streaming cell reads each reply cut at 8 points (the live view).
fn inputs(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut v = vec![];
    for _ in 0..n {
        let r = xs(&mut s);
        let mut t = String::new();
        for _ in 0..(8 + r % 33) {
            t.push_str(BODY[(xs(&mut s) % 10) as usize]);
            t.push('\n');
        }
        for _ in 0..(r >> 8) % 9 {
            t.push_str(TAIL[(xs(&mut s) % 12) as usize]);
            t.push('\n');
        }
        v.push(t);
    }
    v
}

fn cut(t: &str, k: usize) -> &str {
    let mut c = t.len() * k / 8;
    while !t.is_char_boundary(c) { c -= 1; }
    &t[..c]
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("stream_hand", Box::new(|| (0..n * 8).map(|i| hand::visible_reply(black_box(cut(&it[i / 8], i % 8 + 1)), true).len() as u64).sum())),
        ("stream_pruv", Box::new(|| (0..n * 8).map(|i| sol::visible_reply(black_box(cut(&it[i / 8], i % 8 + 1)), true).len() as u64).sum())),
        ("split_hand", Box::new(|| (0..n).map(|i| {
            let mut o = [0i64; 22];
            (hand::split_reply_body(black_box(&it[i])).len() + hand::split_reply_report(&it[i], &mut o).len()) as u64 + o[0] as u64
        }).sum())),
        ("split_pruv", Box::new(|| (0..n).map(|i| {
            let mut o = [0i64; 22];
            (sol::split_reply_body(black_box(&it[i])).len() + sol::split_reply_report(&it[i], &mut o).len()) as u64 + o[0] as u64
        }).sum())),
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
            short_out();
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
