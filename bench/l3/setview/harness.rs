#![allow(dead_code, unused_variables, unused_parens)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod solution;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn numbers(values: &[i64]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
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
                let code = p::normalize_page(&page, &input.texts());
                hex(match code {
                    0 => &page, 1 => "general", 2 => "mcp-skills", 3 => "data-about", 4 => "remote",
                    _ => panic!("invalid page code {code}"),
                })
            }
            "has_page" => i64::from(p::settings_has_page(&input.text(), &input.texts())).to_string(),
            "target" => i64::from(p::page_target(&input.text())).to_string(),
            "title" | "words" => {
                let (row, web, has_title, key) = (input.text(), input.flag(), input.flag(), input.text());
                if op == "title" { p::title_key(&row, web, has_title, &key) }
                else { p::words_key(&row, web, has_title, &key) }.to_string()
            }
            "filter" => {
                let remote = input.flag();
                let share_available = input.flag();
                let org_allowed = input.flag();
                let web = input.flag();
                let host_dictation = input.flag();
                let host_output_folder = input.flag();
                let host_save_locations = input.flag();
                let notify_host_hidden = input.flag();
                let git_available = input.flag();
                let host_library_available = input.flag();
                let has_migrate = input.flag();
                let participant = input.flag();
                let (pages, rows, modes) = (input.texts(), input.texts(), input.ints());
                let hidden = input.ints().into_iter().map(|v| v == 1).collect::<Vec<_>>();
                numbers(p::search_filter(&pages, &rows, &modes, &hidden, remote, share_available, org_allowed, web, host_dictation, host_output_folder, host_save_locations, notify_host_hidden, git_available, host_library_available, has_migrate, participant).as_slice())
            }
            "match" => i64::from(p::match_all(&input.texts(), &input.text())).to_string(),
            "account" => numbers(p::account_first(&input.texts(), &input.texts(), &input.texts(), &input.texts()).as_slice()),
            "setting" => {
                let id = input.text();
                format!("{}:{}", p::setting_index(&id), i64::from(p::is_setting_id(&id)))
            }
            "fields" => {
                let i = input.int();
                numbers(&[p::setting_scope(i), p::setting_apply(i), p::setting_type(i),
                          p::setting_page(i), p::setting_row(i), p::setting_values(i), p::setting_dynamic(i)])
            }
            _ => panic!("invalid case {op}"),
        };
        assert!(input.0.next().is_none(), "extra case input");
        out
    }};
}

fn time(repeats: u32, mut body: impl FnMut()) -> f64 {
    body();
    let start = Instant::now();
    for _ in 0..repeats { body(); }
    start.elapsed().as_nanos() as f64 / f64::from(repeats)
}

macro_rules! perf {
    ($port:ident, $cell:expr) => {{
        use $port as p;
        match $cell {
            "search_filter-M" => {
                let pages: Vec<String> = ["general", "browser", "git", "speech"].iter().cycle().take(1024).map(|s| s.to_string()).collect();
                let rows: Vec<String> = ["row-theme", "", "row-git-ai", "row-speech-model"].iter().cycle().take(1024).map(|s| s.to_string()).collect();
                let modes = vec![0; 1024];
                let hidden = vec![false; 1024];
                time(200, || {
                    black_box(p::search_filter(black_box(&pages), black_box(&rows), black_box(&modes),
                        black_box(&hidden), true, true, true, true, false, true, true, false, true, false, true, false));
                })
            }
            "match_all-M" | "match_all-L" => {
                let size = if $cell == "match_all-M" { 1024 } else { 131072 };
                let hay = format!("{}계정 setting", "x".repeat(size));
                let words = vec!["계정".to_string(), "setting".to_string()];
                time(100, || { black_box(p::match_all(black_box(&words), black_box(&hay))); })
            }
            "account_first-M" => {
                let rows: Vec<String> = (0..256).map(|i| format!("row-engine{i}")).collect();
                let details: Vec<String> = (0..256).map(|i| if i % 2 == 0 { format!("engine{}", i + 1) } else { String::new() }).collect();
                let words = vec!["accounts".to_string()];
                let known = vec!["account".to_string()];
                time(50, || {
                    black_box(p::account_first(black_box(&rows), black_box(&details), black_box(&words), black_box(&known)));
                })
            }
            "setting_index-M" => time(10000, || { black_box(p::setting_index(black_box("app-actions"))); }),
            _ => panic!("invalid perf cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() > 1 {
        assert_eq!(args[1], "bench");
        let ns = match args[2].as_str() {
            "hand" => perf!(hand, args[3].as_str()),
            #[cfg(not(hand_only))]
            "pruv" => perf!(solution, args[3].as_str()),
            _ => panic!("invalid lane"),
        };
        println!("{ns}");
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
