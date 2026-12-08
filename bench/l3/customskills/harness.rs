#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::time::Instant;

fn decode(s: &str) -> String {
    if s == "-" { return String::new(); }
    let bytes = (0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(s: &str) -> String {
    use std::fmt::Write;
    if s.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn flag(fields: &mut SplitWhitespace<'_>) -> bool {
    fields.next().unwrap() == "1"
}

fn string(fields: &mut SplitWhitespace<'_>) -> String {
    decode(fields.next().unwrap())
}

fn copy_args(fields: &mut SplitWhitespace<'_>) -> (String, String, bool, bool) {
    (string(fields), string(fields), flag(fields), flag(fields))
}

fn bits(a: bool, b: bool, c: bool) -> String {
    format!("{} {} {}", u8::from(a), u8::from(b), u8::from(c))
}

macro_rules! lane {
    ($module:ident, $run:ident, $perf:ident, $rows:ident, $field:ident, $path_text:ident) => {
        fn $run(line: &str) -> String {
            use $module::*;
            let mut words = line.split_whitespace();
            macro_rules! copy {
                ($args:expr) => {{
                    let (path, hash, dev, ino) = $args;
                    copy_ok(utf16_len(&path), &hash, dev, ino)
                }};
            }
            match words.next().unwrap() {
                "folder" => u8::from(folder_name_ok(&string(&mut words))).to_string(),
                "copy" => {
                    let c = copy!(copy_args(&mut words));
                    bits(c.valid, c.keep_dev, c.keep_ino)
                }
                "record" => {
                    let id = string(&mut words);
                    let folder = string(&mut words);
                    let global = flag(&mut words);
                    let project = utf16_len(&string(&mut words));
                    let display = utf16_len(&string(&mut words));
                    let enabled = flag(&mut words);
                    let disabled = flag(&mut words);
                    let date = flag(&mut words);
                    let claude = copy!(copy_args(&mut words));
                    let codex = copy!(copy_args(&mut words));
                    let facts = RecordFacts { global, project, display, enabled, date,
                        claude: claude.valid, codex: codex.valid };
                    if !matches!(record_ok(&id, &folder, facts), Verdict::Keep) { return "0".into(); }
                    let engines = engines_of(claude.valid, codex.valid) as u8;
                    let key = utf16_len(&string(&mut words));
                    let path = utf16_len(&string(&mut words));
                    let optional = optional_fields(key, path);
                    let mut out = format!("1 {} {} {} {} {} {} {}", u8::from(global), engines, u8::from(enabled_of(disabled)),
                        bits(claude.valid, claude.keep_dev, claude.keep_ino),
                        bits(codex.valid, codex.keep_dev, codex.keep_ino),
                        u8::from(optional.key), u8::from(optional.path));
                    let mut index = 0;
                    while words.clone().next().is_some() {
                        let valid_id = flag(&mut words);
                        let args = copy_args(&mut words);
                        if account_eligible(global, claude.valid, index, valid_id) {
                            let entry = copy!(args);
                            if entry.valid {
                                use std::fmt::Write;
                                write!(out, " {index} {}", bits(entry.valid, entry.keep_dev, entry.keep_ino)).unwrap();
                            }
                        }
                        index += 1;
                    }
                    out
                }
                "front" => {
                    let result = frontmatter(&string(&mut words), &string(&mut words));
                    format!("{} {}", encode(&result.display), encode(&result.key))
                }
                "limit" => u8::from(metadata_limit_code(words.next().unwrap().parse().unwrap())).to_string(),
                "within" => u8::from(within_project(flag(&mut words), flag(&mut words))).to_string(),
                "path" => {
                    let claude = flag(&mut words);
                    let root = string(&mut words);
                    let folder = string(&mut words);
                    format!("{} {}", encode($path_text(&project_dir(claude, &root))), encode($path_text(&dest_for_engine(claude, &root, &folder))))
                }
                "summary" => {
                    use std::fmt::Write;
                    let include = flag(&mut words);
                    let mut rows = $rows::with_capacity(words.clone().count() / 2);
                    while words.clone().next().is_some() {
                        rows.push(SummaryRow { global: flag(&mut words), $field: flag(&mut words) });
                    }
                    let kept = summarize_keep(&rows, include);
                    let mut out = kept.len().to_string();
                    for i in kept.as_slice() { write!(out, " {i}").unwrap(); }
                    out
                }
                op => panic!("invalid opcode {op}"),
            }
        }

        fn $perf(cell: &str) -> f64 {
            use $module::*;
            let begin;
            let calls;
            match cell {
                "folder-tiny" => {
                    calls = 250_000;
                    begin = Instant::now();
                    for i in 0..calls {
                        black_box(folder_name_ok(black_box(if i % 2 == 0 { "a-plugin" } else { "bad/name" })));
                    }
                }
                "copy-tiny" => {
                    let hash = "Ab".repeat(32);
                    calls = 250_000;
                    begin = Instant::now();
                    for i in 0..calls {
                        black_box(copy_ok(black_box(21), black_box(&hash), black_box(i % 2 == 0), black_box(true)));
                    }
                }
                "record-M" => {
                    let id = "deadbeef-0123-4567-89ab-deadbeef1234";
                    calls = 10_000;
                    let records: Vec<_> = (0..calls).map(|i| RecordFacts { global: i % 3 == 0,
                        project: 12, display: if i % 4 == 0 { 201 } else { 31 },
                        enabled: true, date: true, claude: true, codex: i % 3 == 1 }).collect();
                    begin = Instant::now();
                    for row in records {
                        black_box(record_ok(black_box(id), black_box("some-skill"), black_box(row)));
                    }
                }
                "front-M" | "front-L" => {
                    let width = if cell == "front-M" { 38 } else { 1024 };
                    let md = format!("---\nname: test # comment\n{}", format!("description: {}\n", "x".repeat(width)).repeat(78));
                    calls = if cell == "front-M" { 1800 } else { 150 };
                    begin = Instant::now();
                    for _ in 0..calls { black_box(frontmatter(black_box(&md), black_box("fallback"))); }
                }
                "summary-L" => {
                    let mut rows = $rows::with_capacity(10_000);
                    for i in 0..10_000 {
                        rows.push(SummaryRow { global: i % 3 == 0, $field: i % 5 == 0 });
                    }
                    calls = 150;
                    begin = Instant::now();
                    for _ in 0..calls { black_box(summarize_keep(black_box(&rows), black_box(true))); }
                }
                _ => panic!("unknown cell {cell}"),
            }
            begin.elapsed().as_secs_f64() * 1e9 / calls as f64
        }
    };
}

fn rust_text(s: &str) -> &str { s }

#[cfg(all(not(hand_only), llvm))]
fn llvm_text(s: &PruvText) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }

lane!(hand, run_hand, perf_hand, Vec, matches, rust_text);
#[cfg(all(not(hand_only), not(llvm)))]
lane!(sol, run_sol, perf_sol, Vec, project_matches, rust_text);
#[cfg(all(not(hand_only), llvm))]
use sol::pruv_owned::{PruvOwned, PruvText};
#[cfg(all(not(hand_only), llvm))]
lane!(sol, run_sol, perf_sol, PruvOwned, project_matches, llvm_text);

fn main() {
    if let Some(cell) = std::env::args().nth(1) {
        #[cfg(hand_only)]
        let elapsed = perf_hand(&cell);
        #[cfg(not(hand_only))]
        let elapsed = perf_sol(&cell);
        println!("{elapsed:.6}");
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        #[cfg(not(hand_only))]
        println!("{}|{}", run_hand(&line), run_sol(&line));
        #[cfg(hand_only)]
        println!("{}", run_hand(&line));
    }
}
