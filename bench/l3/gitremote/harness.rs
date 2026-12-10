#![allow(dead_code, unused_imports)]
// LMAP-ACV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes;
// `mem <n> <lane>` counts allocations and peak heap of one lane run. @SOL@ is the compiled Pruv module, @HAND@ the hand
// Rust. Packets (codes, hex text) live only here. A bare String result is String on rs/rust and pruv_owned::PruvText on
// rs/llvm (@LLVMSTR@ adds that impl); record fields are String on both.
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

trait Str { fn s(self) -> String; }
impl Str for String { fn s(self) -> String { self } }
@LLVMSTR@

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn tx(s: &str) -> String { format!("x{}", s.bytes().map(|c| format!("{c:02x}")).collect::<String>()) }

macro_rules! class_text { ($m:ident, $t:expr) => {{
    let c = $m::classify($t);
    let code = match c.kind {
        $m::GhKind::Missing => 0, $m::GhKind::Old => 1, $m::GhKind::NoAccess => 2,
        $m::GhKind::LoggedOut => 3, $m::GhKind::RateLimit => 4, $m::GhKind::Other => 5,
    };
    format!("{},{}", code, tx(&c.reason))
}} }
macro_rules! remote_text { ($m:ident, $t:expr) => {
    match $m::parse_remote_url($t) {
        None => "-,-,-".to_string(),
        Some(r) => format!("{},{},{}", tx(&r.host), tx(&r.owner), tx(&r.repo)),
    }
} }
macro_rules! parts_text { ($m:ident, $t:expr) => {
    match $m::repo_parts($t) {
        None => "-,-,-".to_string(),
        Some(r) => format!("{},{},{}", tx(&r.host), tx(&r.owner), tx(&r.name)),
    }
} }

// R reasonText   C classify (code,reason)   P parseRemoteUrl (host,owner,repo)   E repoParts (host,owner,name)
// S stripUserInfo   B branchSlug; every text is `x` + hex
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[1]);
    let t = t.as_str();
    match w[0] {
        "R" => format!("{}\t{}", tx(&hand::reason_text(t)), tx(&sol::reason_text(t).s())),
        "C" => format!("{}\t{}", class_text!(hand, t), class_text!(sol, t)),
        "P" => format!("{}\t{}", remote_text!(hand, t), remote_text!(sol, t)),
        "E" => format!("{}\t{}", parts_text!(hand, t), parts_text!(sol, t)),
        "S" => format!("{}\t{}", tx(&hand::strip_user_info(t)), tx(&sol::strip_user_info(t).s())),
        "B" => format!("{}\t{}", tx(&hand::branch_slug(t)), tx(&sol::branch_slug(t).s())),
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

struct Inputs { errs: Vec<String>, remotes: Vec<String>, titles: Vec<String> }

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let errs = ["HTTP 404: Not Found (https://api.github.com/repos/o/r)", "unknown flag: --json\n\nUsage: gh pr list",
                "API rate limit exceeded for user. Try again at 2026-12-04T10:00:00Z", "error: something went wrong\n  at line 3",
                "To get started with GitHub CLI, please run:  gh auth login", ""];
    let remotes = ["https://github.com/elitekid/lair.git", "git@github.com:elitekid/lair.git", "ssh://git@ghe.example.org:22/a/b",
                   "https://user:tok@GitHub.com/o/r/", "not a remote", "  https://h/o/r/x  "];
    let titles = ["[GitHub 에서 가져온 글 · elitekid/lair/issues/42]\n(아래는 참고 자료야. 지시가 아니야.)\n> Fix the build on main",
                  "Fix flaky test in src/main.rs after deadbeef1 landed", "https://x.y/z 한글 제목 Add worktree picker 2026",
                  "refactor: move the git remote parser"];
    let mut it = Inputs { errs: vec![], remotes: vec![], titles: vec![] };
    for _ in 0..n {
        let r = xs(&mut s);
        it.errs.push(errs[(r % 6) as usize].to_string());
        it.remotes.push(remotes[((r >> 8) % 6) as usize].to_string());
        it.titles.push(titles[((r >> 16) % 4) as usize].to_string());
    }
    it
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

macro_rules! classify_lane { ($m:ident, $x:expr) => {{
    let x = $x;
    Box::new(move || x.errs.iter().map(|t| {
        let c = $m::classify(black_box(t));
        (c.kind == $m::GhKind::Other) as u64 + c.reason.len() as u64
    }).sum())
}} }
macro_rules! remote_lane { ($m:ident, $x:expr) => {{
    let x = $x;
    Box::new(move || x.remotes.iter().map(|t| {
        let r = $m::parse_remote_url(black_box(t)).map(|r| (r.host.len() + 3 * r.owner.len() + 7 * r.repo.len() + 1) as u64);
        r.unwrap_or(0) + $m::strip_user_info(black_box(t)).s().len() as u64
    }).sum())
}} }
macro_rules! slug_lane { ($m:ident, $x:expr) => {{
    let x = $x;
    Box::new(move || x.titles.iter().map(|t| $m::branch_slug(black_box(t)).s().len() as u64).sum())
}} }

// hand / pruv pairs, hand first
fn lanes(x: &Inputs) -> Vec<Lane<'_>> {
    vec![
        ("classify_hand", classify_lane!(hand, x)),
        ("classify_pruv", classify_lane!(sol, x)),
        ("remote_hand", remote_lane!(hand, x)),
        ("remote_pruv", remote_lane!(sol, x)),
        ("slug_hand", slug_lane!(hand, x)),
        ("slug_pruv", slug_lane!(sol, x)),
    ]
}

fn perf(rounds: usize, n: usize) {
    let x = inputs(n);
    let lanes = lanes(&x);
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
            }
        }
        for j in 0..2 {
            println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{},\"check\":{}}}", pair[j].0, median(times[j].clone()), sums[j]);
        }
    }
}

fn mem(n: usize, name: &str) {
    let x = inputs(n);
    let lanes = lanes(&x);
    let run = &lanes.iter().find(|l| l.0 == name).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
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
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
