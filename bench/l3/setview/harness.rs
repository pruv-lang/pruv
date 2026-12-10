#![allow(dead_code, unused_variables, unused_parens)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

// Allocation count and peak heap of one measured call (Rust allocator only).
struct Counting;
static ON: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if ON.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if ON.load(Ordering::Relaxed) {
            let _ = LIVE.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| Some(v.saturating_sub(l.size())));
        }
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn numbers(values: &[usize]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
}

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn text(&mut self) -> String {
        let word = self.word();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|at| u8::from_str_radix(&word[at..at + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn texts(&mut self) -> Vec<String> {
        let n = self.int();
        (0..n).map(|_| self.text()).collect()
    }
    fn ints(&mut self) -> Vec<i64> {
        let word = self.word();
        if word == "-" { return Vec::new(); }
        word.split(',').map(|v| v.parse().unwrap()).collect()
    }
}

macro_rules! dispatch {
    ($port:ident, $line:expr) => {{
        use $port as p;
        let mut input = Input($line.split_whitespace());
        let op = input.0.next().unwrap();
        let out = match op {
            "normalize" => {
                let page = input.text();
                format!("{:?}", p::normalize_page(&page, &input.texts()))
            }
            "has_page" => i64::from(p::settings_has_page(&input.text(), &input.texts())).to_string(),
            "target" => i64::from(p::page_target(&input.text())).to_string(),
            "title" | "words" => {
                let (row, web, has_title, key) = (input.text(), input.flag(), input.flag(), input.text());
                if op == "title" { format!("{:?}", p::title_key(&row, web, has_title, &key)) }
                else { format!("{:?}", p::words_key(&row, web, has_title, &key)) }
            }
            "filter" => {
                let flags = p::Flags {
                    remote: input.flag(),
                    share_available: input.flag(),
                    org_allowed: input.flag(),
                    web: input.flag(),
                    host_dictation: input.flag(),
                    host_output_folder: input.flag(),
                    host_save_locations: input.flag(),
                    notify_host_hidden: input.flag(),
                    git_available: input.flag(),
                    host_library_available: input.flag(),
                    has_migrate: input.flag(),
                    participant: input.flag(),
                };
                let (pages, rows, modes, hidden) = (input.texts(), input.texts(), input.ints(), input.ints());
                assert!(pages.len() == rows.len() && pages.len() == modes.len() && pages.len() == hidden.len());
                let items: Vec<p::Item> = pages.into_iter().zip(rows).zip(modes.into_iter().zip(hidden))
                    .map(|((page, row), (mode, hidden))| p::Item {
                        page, row, hidden: hidden == 1,
                        mode: match mode { 0 => p::Mode::Any, 1 => p::Mode::Local, 2 => p::Mode::Remote, _ => panic!("invalid mode") },
                    }).collect();
                numbers(&p::search_filter(&items, flags))
            }
            "match" => i64::from(p::match_all(&input.texts(), &input.text())).to_string(),
            "account" => {
                let (rows, details) = (input.texts(), input.texts());
                assert_eq!(rows.len(), details.len());
                let found: Vec<p::Found> = rows.into_iter().zip(details)
                    .map(|(row, detail)| p::Found { row, detail }).collect();
                numbers(&p::account_first(&found, &input.texts(), &input.texts()))
            }
            "setting" => {
                let id = input.text();
                format!("{:?}:{}", p::setting_index(&id), i64::from(p::is_setting_id(&id)))
            }
            "fields" => {
                let i = input.int() as usize;
                let row = p::setting_row(i).as_str().to_string();
                format!("{:?},{:?},{:?},{:?},{},{:?},{:?}", p::setting_scope(i), p::setting_apply(i), p::setting_type(i),
                        p::setting_page(i), if row.is_empty() { "-" } else { &row }, p::setting_values(i), p::setting_dynamic(i))
            }
            _ => panic!("invalid case {op}"),
        };
        assert!(input.0.next().is_none(), "extra case input");
        out
    }};
}

/// (ns per call, allocations of one call, peak heap bytes of one call)
fn time(repeats: u32, mut body: impl FnMut()) -> (f64, usize, usize) {
    body();
    ON.store(true, Ordering::Relaxed);
    body();
    ON.store(false, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..repeats { body(); }
    let ns = start.elapsed().as_nanos() as f64 / f64::from(repeats);
    (ns, ALLOCS.load(Ordering::Relaxed), PEAK.load(Ordering::Relaxed))
}

macro_rules! perf {
    ($port:ident, $cell:expr) => {{
        use $port as p;
        match $cell {
            "search_filter-M" => {
                let items: Vec<p::Item> = (0..1024).map(|i| p::Item {
                    page: ["general", "browser", "git", "speech"][i % 4].to_string(),
                    row: ["row-theme", "", "row-git-ai", "row-speech-model"][i % 4].to_string(),
                    mode: p::Mode::Any,
                    hidden: false,
                }).collect();
                let flags = p::Flags {
                    remote: true, share_available: true, org_allowed: true, web: true, host_dictation: false,
                    host_output_folder: true, host_save_locations: true, notify_host_hidden: false, git_available: true,
                    host_library_available: false, has_migrate: true, participant: false,
                };
                time(2000, || { black_box(p::search_filter(black_box(&items), black_box(flags))); })
            }
            "match_all-M" | "match_all-L" => {
                let size = if $cell == "match_all-M" { 1024 } else { 131072 };
                let hay = format!("{}계정 setting", "x".repeat(size));
                let words = vec!["계정".to_string(), "setting".to_string()];
                time(if size == 1024 { 5000 } else { 100 }, || { black_box(p::match_all(black_box(&words), black_box(&hay))); })
            }
            "account_first-M" => {
                let found: Vec<p::Found> = (0..256).map(|i| p::Found {
                    row: format!("row-engine{i}"),
                    detail: if i % 2 == 0 { format!("engine{}", i + 1) } else { String::new() },
                }).collect();
                let words = vec!["accounts".to_string()];
                let known = vec!["account".to_string()];
                time(100, || {
                    black_box(p::account_first(black_box(&found), black_box(&words), black_box(&known)));
                })
            }
            "setting_index-M" => time(200000, || { black_box(p::setting_index(black_box("app-actions"))); }),
            _ => panic!("invalid perf cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() > 1 {
        assert_eq!(args[1], "bench");
        let (ns, allocs, peak) = match args[2].as_str() {
            "hand" => perf!(hand, args[3].as_str()),
            #[cfg(not(hand_only))]
            "pruv" => perf!(solution, args[3].as_str()),
            _ => panic!("invalid lane"),
        };
        println!("{ns} {allocs} {peak}");
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = dispatch!(hand, line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", dispatch!(solution, line));
    }
}
