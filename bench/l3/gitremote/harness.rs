#![allow(dead_code, unused_imports)]
// LMAP-AC harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// @SOL@ is the compiled Pruv module, @HAND@ the hand Rust. String results are String on rs/rust and
// pruv_owned::PruvOwned<u8> on rs/llvm (@LLVMSTR@ adds that impl); Option<String> results are std on both.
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

trait Str { fn s(self) -> String; }
impl Str for String { fn s(self) -> String { self } }
@LLVMSTR@

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn tx(s: &str) -> String { format!("x{}", s.bytes().map(|c| format!("{c:02x}")).collect::<String>()) }
fn opt(r: Option<String>) -> String { match r { None => "-".to_string(), Some(s) => tx(&s) } }

// R reasonText   C classify (code,reason)   P parseRemoteUrl (host,owner,repo)   E repoParts (host,owner,name)
// S stripUserInfo   B branchSlug; every text is `x` + hex
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[1]);
    let t = t.as_str();
    match w[0] {
        "R" => format!("{}\t{}", tx(&hand::reason_text(t)), tx(&sol::reason_text(t).s())),
        "C" => format!("{},{}\t{},{}", hand::classify_kind(t), tx(&hand::classify_reason(t)),
                       sol::classify_kind(t), tx(&sol::classify_reason(t).s())),
        "P" => format!("{},{},{}\t{},{},{}", opt(hand::parse_remote_url_host(t)), opt(hand::parse_remote_url_owner(t)),
                       opt(hand::parse_remote_url_repo(t)), opt(sol::parse_remote_url_host(t)),
                       opt(sol::parse_remote_url_owner(t)), opt(sol::parse_remote_url_repo(t))),
        "E" => format!("{},{},{}\t{},{},{}", opt(hand::repo_parts_host(t)), opt(hand::repo_parts_owner(t)),
                       opt(hand::repo_parts_name(t)), opt(sol::repo_parts_host(t)), opt(sol::repo_parts_owner(t)),
                       opt(sol::repo_parts_name(t))),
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
fn olen(r: Option<String>) -> u64 { r.map(|s| s.len() as u64 + 1).unwrap_or(0) }

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("classify_hand", Box::new(|| it.errs.iter().map(|t| hand::classify_kind(black_box(t)) as u64 + hand::classify_reason(black_box(t)).len() as u64).sum())),
        ("classify_pruv", Box::new(|| it.errs.iter().map(|t| sol::classify_kind(black_box(t)) as u64 + sol::classify_reason(black_box(t)).s().len() as u64).sum())),
        ("remote_hand", Box::new(|| it.remotes.iter().map(|t| olen(hand::parse_remote_url_repo(black_box(t))) + hand::strip_user_info(black_box(t)).len() as u64).sum())),
        ("remote_pruv", Box::new(|| it.remotes.iter().map(|t| olen(sol::parse_remote_url_repo(black_box(t))) + sol::strip_user_info(black_box(t)).s().len() as u64).sum())),
        ("slug_hand", Box::new(|| it.titles.iter().map(|t| hand::branch_slug(black_box(t)).len() as u64).sum())),
        ("slug_pruv", Box::new(|| it.titles.iter().map(|t| sol::branch_slug(black_box(t)).s().len() as u64).sum())),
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
