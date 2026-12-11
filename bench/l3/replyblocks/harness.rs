#![allow(dead_code, unused_imports)]
// LMAP-ADQ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// `mem <n> <lane>` prints one pass's allocations and peak heap. The compiled Pruv module is @SOL@, the hand Rust @HAND@. Texts are hex UTF-8 (`-` is the empty text).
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
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
// An owned Pruv text result: String on rs/rust, PruvText on rs/llvm (run.py adds that impl).
trait Out { fn text(self) -> String; }
impl Out for String { fn text(self) -> String { self } }
@OUTIMPL@
fn hx(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn list(v: &[String]) -> String { v.iter().map(|w| hx(w)).collect::<Vec<_>>().join(",") }

// splitReply's result as B<body> S<items> R<- | v/u/r> M<items>.
fn split_line(body: &str, sugg: &[String], report: Option<[&[String]; 3]>, mem: &[String]) -> String {
    let r = match report {
        None => "R-".to_string(),
        Some([v, u, m]) => format!("R{}/{}/{}", list(v), list(u), list(m)),
    };
    format!("B{} S{} {} M{}", hx(body), list(sugg), r, list(mem))
}

// V hex s     visibleReply(t, s == 1)
// D hex       visibleReply(t)
// S hex       splitReply(t)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[1]);
    match w[0] {
        "V" => format!("{}\t{}", hx(&hand::visible_reply(&t, w[2] == "1")), hx(&sol::visible_reply(&t, w[2] == "1").text())),
        "D" => format!("{}\t{}", hx(&hand::visible_reply(&t, false)), hx(&sol::visible_reply(&t, false).text())),
        "S" => {
            let h = hand::split_reply(&t);
            let p = sol::split_reply(&t);
            let hr = h.report.as_ref().map(|r| [&r.verified[..], &r.unverified[..], &r.remaining[..]]);
            let pr = p.report.as_ref().map(|r| [&r.verified[..], &r.unverified[..], &r.remaining[..]]);
            format!("{}\t{}", split_line(&h.body, &h.suggestions, hr, &h.memory), split_line(&p.body, &p.suggestions, pr, &p.memory))
        }
        _ => panic!("bad case {line}"),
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

fn lanes<'a>(it: &'a [String], n: usize) -> Vec<(&'static str, Box<dyn Fn() -> u64 + 'a>)> {
    vec![
        ("stream_hand", Box::new(move || (0..n * 8).map(|i| hand::visible_reply(black_box(cut(&it[i / 8], i % 8 + 1)), true).len() as u64).sum())),
        ("stream_pruv", Box::new(move || (0..n * 8).map(|i| sol::visible_reply(black_box(cut(&it[i / 8], i % 8 + 1)), true).len() as u64).sum())),
        ("split_hand", Box::new(move || (0..n).map(|i| {
            let r = hand::split_reply(black_box(&it[i]));
            (r.body.len() + r.suggestions.len() + r.memory.len() + r.report.as_ref().map_or(0, |x| 1 + x.verified.len() + x.unverified.len() + x.remaining.len())) as u64
        }).sum())),
        ("split_pruv", Box::new(move || (0..n).map(|i| {
            let r = sol::split_reply(black_box(&it[i]));
            (r.body.len() + r.suggestions.len() + r.memory.len() + r.report.as_ref().map_or(0, |x| 1 + x.verified.len() + x.unverified.len() + x.remaining.len())) as u64
        }).sum())),
    ]
}

// allocations and peak heap of one pass of one lane (run.py reads the process max RSS).
fn mem(n: usize, lane: &str) {
    let it = inputs(n);
    let all = lanes(&it, n);
    let f = &all.iter().find(|l| l.0 == lane).unwrap().1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(f());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    for (name, f) in lanes(&it, n).iter() {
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
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
