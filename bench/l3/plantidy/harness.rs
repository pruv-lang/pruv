#![allow(dead_code, unused_imports)]
// LMAP-AW / LMAP-ADD harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <lane>` times
// one lane. The case packets are turned into each lane's records here. `--cfg g1_cut` (rs/llvm) leaves out the two
// plan entries.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let c = CUR.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(c, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CUR.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if n >= l.size() {
            let c = CUR.fetch_add((n - l.size()) as u64, Ordering::Relaxed) + (n - l.size()) as u64;
            PEAK.fetch_max(c, Ordering::Relaxed);
        } else {
            CUR.fetch_sub((l.size() - n) as u64, Ordering::Relaxed);
        }
        System.realloc(p, l, n)
    }
}
extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }
#[global_allocator]
static A: Counting = Counting;

// A count list on a lane: the (key, count) pairs for the cases, the length and total count for perf (no copies).
trait CountView { fn counts(&self) -> Vec<(String, usize)>; fn stats(&self) -> (u64, u64); }
macro_rules! count_view {
    ($m:ident) => {
        impl CountView for Vec<$m::ProjectCount> {
            fn counts(&self) -> Vec<(String, usize)> { self.iter().map(|p| (p.project_key.clone(), p.count)).collect() }
            fn stats(&self) -> (u64, u64) { (self.len() as u64, self.iter().map(|p| p.count as u64).sum()) }
        }
    };
}
count_view!(hand);
count_view!(sol);

// The two plan entries on a lane (`fit`, `codex_plan`): the case packet in, the judge form out.
macro_rules! plan_fns {
    ($m:ident) => {
        // a plan -> the judge form (`N` when there is none); a status prints as its code, -1 when absent
        fn show(plan: Option<crate::$m::LastPlan>, with_codes: bool) -> String {
            let Some(plan) = plan else { return "N0,0".to_string(); };
            let parts: Vec<String> = plan.items.iter().map(|i| {
                let code = match i.status {
                    None => -1,
                    Some(crate::$m::PlanStatus::Pending) => 0,
                    Some(crate::$m::PlanStatus::InProgress) => 1,
                    Some(crate::$m::PlanStatus::Completed) => 2,
                };
                if with_codes { format!("{}:{}", crate::hex(&i.text), code) } else { crate::hex(&i.text) }
            }).collect();
            format!("S{}|{}", plan.more, parts.join(","))
        }
        pub fn fit_case(texts: Vec<String>, codes: Vec<i64>) -> String {
            assert_eq!(texts.len(), codes.len());
            let entries: Vec<crate::$m::LastPlanItem> = texts.into_iter().zip(codes).map(|(text, code)| {
                let status = match code {
                    -1 => None,
                    0 => Some(crate::$m::PlanStatus::Pending),
                    1 => Some(crate::$m::PlanStatus::InProgress),
                    2 => Some(crate::$m::PlanStatus::Completed),
                    c => panic!("bad status code {c}"),
                };
                crate::$m::LastPlanItem { text, status }
            }).collect();
            show(crate::$m::fit(&entries), true)
        }
        pub fn codex_case(text: &str) -> String { show(crate::$m::codex_plan(text), false) }
        // one perf call: `more` and the kept text bytes
        pub fn codex_sum(text: &str) -> u64 {
            match crate::$m::codex_plan(text) {
                Some(p) => p.more as u64 + p.items.iter().map(|i| i.text.len() as u64).sum::<u64>(),
                None => 0,
            }
        }
    };
}
mod hand_plan { plan_fns!(hand); }
#[cfg(not(g1_cut))]
mod sol_plan { plan_fns!(sol); }
// LMAPPLAN204-G1: rs/llvm builds root.pruv without `fit` / `codex_plan`, so those cells wait
#[cfg(g1_cut)]
mod sol_plan {
    pub fn fit_case(_: Vec<String>, _: Vec<i64>) -> String { "wait".to_string() }
    pub fn codex_case(_: &str) -> String { "wait".to_string() }
    pub fn codex_sum(_: &str) -> u64 { panic!("codex cells wait on rs/llvm (LMAPPLAN204-G1)") }
}

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

// A text as the case writes it: `-` or chunks `<hex>*<count>` joined by `,`, each chunk repeated count times.
fn text_of(t: &str) -> String {
    let mut s = String::new();
    if t == "-" { return s; }
    for chunk in t.split(',') {
        let (h, k) = chunk.split_once('*').unwrap();
        let piece = unhex(h);
        for _ in 0..k.parse::<usize>().unwrap() { s.push_str(&piece); }
    }
    s
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn ints(&mut self) -> Vec<i64> { let n = self.int(); (0..n).map(|_| self.int()).collect() }
    fn bools(&mut self) -> Vec<bool> { let n = self.int(); (0..n).map(|_| self.int() != 0).collect() }
    fn texts(&mut self) -> Vec<String> { let n = self.int(); (0..n).map(|_| text_of(self.next())).collect() }
}

fn show_ints(v: &[i64]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

// One case on one lane: `$m` the module, `$p` its plan entries. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $p:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "L" => format!("{},{},{}", $m::last_plan_items(), $m::last_plan_text(), $m::last_tab_limit()),
            "F" => {
                let texts = t.texts();
                let codes = t.ints();
                $p::fit_case(texts, codes)
            }
            "X" => $p::codex_case(&text_of(t.next())),
            "T" => {
                let ids = t.texts();
                let bl = t.bools();
                let has = t.int() != 0;
                let last = unhex(t.next());
                assert_eq!(ids.len(), bl.len());
                let tabs: Vec<$m::TidyInput> = ids.into_iter().zip(bl).map(|(id, blocked)| $m::TidyInput { id, blocked }).collect();
                let last_tab_id: Option<String> = if has { Some(last) } else { None };
                $m::plan_tidy(&tabs, &last_tab_id).iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
            }
            "P" => {
                let keys = t.texts();
                $m::count_by_project(&keys).counts().iter().map(|(k, c)| format!("{}:{}", hex(k), c)).collect::<Vec<_>>().join(",")
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// A Codex plan text of about `bytes`: numbered and bulleted lines, CRLF ends, indent, Hangul and an emoji, every
// ninth line past the 200-unit cut.
fn plan_text(bytes: usize) -> String {
    let lines = ["1. Run the unit tests for the tab store", "  - fix 탭 정리 순서 ✅ in preview-browser.ts\r",
        "* check the 🚀 release notes", "12.\tupdate docs/notes/browser-cowork.md", "", "plain line without a marker",
        "-no-space marker stays", "   \t  ", ""];
    let long = "Step: ".to_string() + &"long words 가나다 ".repeat(20);
    let mut s = String::with_capacity(bytes + 512);
    let mut k = 0;
    while s.len() < bytes {
        if k % 9 == 8 { s.push_str(&long); } else { s.push_str(lines[k % 9]); }
        s.push('\n');
        k += 1;
    }
    s
}
// `n` closed tabs over `p` project keys (`/Users/me/Projects/app-<j>` in a stride order)
fn closed(n: usize, p: usize) -> Vec<String> {
    (0..n).map(|k| format!("/Users/me/Projects/app-{}", (k * 7919) % p)).collect()
}
// `n` tabs: ids `tab-<k>`, one in four blocked, the last-used id somewhere in the middle
fn tidy_tabs(n: usize) -> (Vec<String>, Vec<bool>, String) {
    ((0..n).map(|k| format!("tab-{k}")).collect(), (0..n).map(|k| k % 4 == 1).collect(), format!("tab-{}", n / 2))
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// one perf lane: (name, calls per round, the round)
type Lane = (String, usize, Box<dyn Fn() -> u64>);

macro_rules! lanes {
    ($m:ident, $p:ident, $cell:expr, $tag:literal) => {{
        let cell: &'static str = $cell;
        let f: &[&str] = &cell.split(':').collect::<Vec<_>>();
        let mut v: Vec<Lane> = Vec::new();
        match f[0] {
            "codex" => {
                let bytes: usize = f[1].parse().unwrap();
                let txt: &'static String = Box::leak(Box::new(plan_text(bytes)));
                let reps = (8_388_608 / bytes).max(1);
                v.push((format!("codex_{}", $tag), reps, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps {
                        sum += $p::codex_sum(black_box(txt.as_str()));
                    }
                    sum
                })));
            }
            "count" => {
                let (n, p): (usize, usize) = (f[1].parse().unwrap(), f[2].parse().unwrap());
                let keys: &'static Vec<String> = Box::leak(Box::new(closed(n, p)));
                let reps = (100_000 / n).max(1);
                v.push((format!("count_{}", $tag), reps, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps {
                        let (len, total) = $m::count_by_project(black_box(keys)).stats();
                        sum += len + total;
                    }
                    sum
                })));
            }
            "tidy" => {
                let n: usize = f[1].parse().unwrap();
                let (ids, bl, last) = tidy_tabs(n);
                let tabs: Vec<$m::TidyInput> = ids.into_iter().zip(bl).map(|(id, blocked)| $m::TidyInput { id, blocked }).collect();
                let tabs: &'static Vec<$m::TidyInput> = Box::leak(Box::new(tabs));
                let last: &'static Option<String> = Box::leak(Box::new(Some(last)));
                let reps = (100_000 / n).max(1);
                v.push((format!("tidy_{}", $tag), reps, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps {
                        let r = $m::plan_tidy(black_box(tabs), black_box(last));
                        sum += r.len() as u64 + r.last().copied().unwrap_or(0) as u64;
                    }
                    sum
                })));
            }
            c => panic!("bad cell {c}"),
        }
        v
    }};
}

// One lane per process (`lane` = hand | pruv) so RSS is per lane; the run.py alternates the two.
fn perf(rounds: usize, cell: &str, lane: &str) {
    let cell: &'static str = Box::leak(cell.to_string().into_boxed_str());
    let all = if lane == "hand" { lanes!(hand, hand_plan, cell, "hand") } else { lanes!(sol, sol_plan, cell, "pruv") };
    for (name, calls, f) in all.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut peak = 0u64;
        let mut sum = 0;
        for _ in 0..rounds {
            let base = CUR.load(Ordering::Relaxed);
            PEAK.store(base, Ordering::Relaxed);
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
            peak = peak.max(PEAK.load(Ordering::Relaxed) - base);
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"peak_heap_bytes\":{peak},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
    println!("{{\"lane\":\"rss_{lane}\",\"n\":\"{cell}\",\"max_rss_raw\":{}}}", max_rss_raw());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, hand_plan, line), case!(sol, sol_plan, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <hand|pruv>"),
    }
}
