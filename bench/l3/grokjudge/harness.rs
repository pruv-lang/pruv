#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

// `hand|pruv CASES` compares one lane with the judged rows; `perf ROUNDS` times both lanes;
// `mem CELL hand|pruv` runs one cell once and prints its allocation count and peak heap.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, fs, hint::black_box, process::ExitCode, time::Instant};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn flag(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {word}"),
    }
}

fn decode(word: &str) -> String {
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

// Enum values cross the case file as their variant names; each lane converts with its own types.
macro_rules! lane {
    ($m:ident, $evaluate:ident) => {
        mod $evaluate {
            use super::{decode, flag, $m};

            fn mode(word: &str) -> $m::Mode {
                match word {
                    "research" => $m::Mode::Research,
                    "generate" => $m::Mode::Generate,
                    "write" => $m::Mode::Write,
                    "check" => $m::Mode::Check,
                    _ => panic!("invalid mode {word}"),
                }
            }

            // `M` missing, `N` not text, `T<hex>` text (the host asks `unverifiable`).
            fn raw(word: &str) -> $m::Raw {
                match word {
                    "M" => $m::Raw::Missing,
                    "N" => $m::Raw::NonText,
                    _ => $m::Raw::Text($m::unverifiable(&decode(word.strip_prefix('T').unwrap()))),
                }
            }

            fn tool(t: Option<$m::Tool>) -> &'static str {
                use $m::Tool as T;
                match t {
                    None => "None",
                    Some(T::ReadFile) => "ReadFile",
                    Some(T::ListDir) => "ListDir",
                    Some(T::Grep) => "Grep",
                    Some(T::WebSearch) => "WebSearch",
                    Some(T::WebFetch) => "WebFetch",
                    Some(T::Write) => "Write",
                    Some(T::SearchReplace) => "SearchReplace",
                    Some(T::RunTerminalCommand) => "RunTerminalCommand",
                }
            }

            fn kind(k: $m::Kind) -> &'static str {
                use $m::Kind as K;
                match k {
                    K::Read => "Read",
                    K::Search => "Search",
                    K::List => "List",
                    K::Command => "Command",
                    K::Web => "Web",
                    K::Edit => "Edit",
                    K::Other => "Other",
                }
            }

            fn guard(g: $m::Guard) -> &'static str {
                use $m::Guard as G;
                match g {
                    G::App => "App",
                    G::EngineRule => "EngineRule",
                    G::Open => "Open",
                }
            }

            fn field(f: $m::TargetField) -> &'static str {
                use $m::TargetField as F;
                match f {
                    F::Command => "Command",
                    F::FilePath => "FilePath",
                    F::Path => "Path",
                    F::Pattern => "Pattern",
                    F::Url => "Url",
                    F::Query => "Query",
                }
            }

            fn verdict(v: $m::Verdict) -> &'static str {
                use $m::Verdict as V;
                match v {
                    V::Allow => "Allow",
                    V::TextOnly => "TextOnly",
                    V::Unavailable => "Unavailable",
                    V::TooLong => "TooLong",
                    V::NeedPath => "NeedPath",
                    V::Outside => "Outside",
                    V::CheckRead => "CheckRead",
                    V::CheckWrite => "CheckWrite",
                }
            }

            pub fn eval(fields: &[&str]) -> String {
                match fields {
                    ["T", name] => tool($m::tool_of(&decode(name))).to_string(),
                    ["K", name] => kind($m::activity_kind(&decode(name))).to_string(),
                    ["B", m, web] => {
                        let b = $m::boundary(mode(m), flag(web));
                        [b.read_files, b.read_shell, b.write_files, b.write_shell, b.shell, b.network_shell, b.network_web]
                            .map(guard).join(",")
                    }
                    ["P", path] => u8::from($m::unverifiable(&decode(path))).to_string(),
                    ["A", words @ ..] if words.len() == 6 => {
                        let [command, file, path, pattern, url, query] = std::array::from_fn(|i| decode(words[i]));
                        match $m::acp_target(&command, &file, &path, &pattern, &url, &query) {
                            None => "none".to_string(),
                            Some(t) => format!("{},{}", field(t.field), t.end),
                        }
                    }
                    ["W", file, path] => match $m::write_field(raw(file), raw(path)) {
                        None => "None".to_string(),
                        Some($m::WriteField::FilePath) => "FilePath".to_string(),
                        Some($m::WriteField::Path) => "Path".to_string(),
                    },
                    ["J", m, name, shell, web, truncated, value] => verdict($m::judge(
                        mode(m), $m::tool_of(&decode(name)), flag(shell), flag(web), flag(truncated), raw(value),
                    )).to_string(),
                    ["C", index] => [$m::max_command(), $m::max_failures(), $m::max_failure_text(),
                        $m::acp_target_max()][index.parse::<usize>().unwrap()].to_string(),
                    _ => panic!("invalid case row"),
                }
            }
        }
    };
}

lane!(hand, eval_hand);
lane!(sol, eval_pruv);

fn compare(path: &str, evaluate: fn(&[&str]) -> String) -> ExitCode {
    let data = fs::read_to_string(path).unwrap();
    let mut cases = 0;
    let mut mismatches = 0;
    for (index, line) in data.lines().enumerate() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        let (expected, input) = fields.split_last().unwrap();
        let actual = evaluate(input);
        cases += 1;
        if actual != *expected {
            mismatches += 1;
            if mismatches <= 10 {
                eprintln!("case {} ({}): expected {}, got {}", index + 1, input[0], expected, actual);
            }
        }
    }
    assert!(cases > 0);
    println!("{cases} cases, {mismatches} mismatches");
    ExitCode::from(u8::from(mismatches != 0))
}

const CELLS: [(&str, usize); 6] = [
    ("judge tiny", 1_000_000),
    ("boundary tiny", 1_000_000),
    ("tool_of M", 4096),
    ("acp_target M ASCII", 4096),
    ("acp_target M multibyte", 4096),
    ("unverifiable M", 4096),
];

const TOOLS: [&str; 9] = ["", "read_file", "list_dir", "grep", "web_search", "web_fetch",
    "write", "search_replace", "run_terminal_command"];

macro_rules! cell_fn {
    ($m:ident, $name:ident) => {
        // One timed unit of the cell: `reps` calls (tool_of: `reps` passes over the nine names).
        fn $name(cell: usize, reps: usize, text: &str) {
            match cell {
                0 => for _ in 0..reps {
                    let (mode, tool, shell, web, truncated, raw) = black_box((
                        $m::Mode::Write, Some($m::Tool::Write), false, false, false, $m::Raw::Text(false)));
                    black_box($m::judge(mode, tool, shell, web, truncated, raw));
                },
                1 => for _ in 0..reps {
                    let (mode, web) = black_box(($m::Mode::Research, true));
                    black_box($m::boundary(mode, web));
                },
                2 => for _ in 0..reps {
                    for tool in TOOLS {
                        black_box($m::tool_of(black_box(tool)));
                    }
                },
                3 | 4 => for _ in 0..reps {
                    black_box($m::acp_target(black_box(text), "", "", "", "", ""));
                },
                _ => for _ in 0..reps {
                    black_box($m::unverifiable(black_box(text)));
                },
            }
        }
    };
}

cell_fn!(hand, cell_hand);
cell_fn!(sol, cell_pruv);

fn cell_text(cell: usize) -> String {
    match cell {
        3 => "a".repeat(4096),
        4 => "é한😀".repeat(1024),
        5 => format!("{}%/file", "하위/directory/".repeat(256)),
        _ => String::new(),
    }
}

fn median(mut v: Vec<u128>) -> u128 {
    v.sort();
    v[v.len() / 2]
}

fn smoke(rounds: usize) {
    for (cell, (name, reps)) in CELLS.iter().enumerate() {
        let text = cell_text(cell);
        let time = |f: fn(usize, usize, &str)| {
            let start = Instant::now();
            f(cell, *reps, &text);
            start.elapsed().as_nanos()
        };
        time(cell_hand);
        time(cell_pruv);
        let (mut h, mut p) = (Vec::new(), Vec::new());
        for round in 0..rounds {
            if round % 2 == 0 {
                h.push(time(cell_hand));
                p.push(time(cell_pruv));
            } else {
                p.push(time(cell_pruv));
                h.push(time(cell_hand));
            }
        }
        let (h, p) = (median(h), median(p));
        println!("smoke {name}: {:.3}x Pruv/hand (median ns pruv {p} hand {h}, {rounds} rounds)", p as f64 / h as f64);
    }
}

fn memory(cell: usize, lane: &str) {
    let text = cell_text(cell);
    let run = if lane == "hand" { cell_hand } else { cell_pruv };
    let before = ALLOCS.load(Ordering::Relaxed);
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    run(cell, CELLS[cell].1, &text);
    let allocs = ALLOCS.load(Ordering::Relaxed) - before;
    let peak = PEAK.load(Ordering::Relaxed) - base;
    println!("{} {allocs} {peak}", CELLS[cell].0.replace(' ', "_"));
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().collect();
    match args.as_slice() {
        [_, lane, path] if lane == "hand" => compare(path, eval_hand::eval),
        [_, lane, path] if lane == "pruv" => compare(path, eval_pruv::eval),
        [_, lane, rounds] if lane == "perf" => {
            smoke(rounds.parse().unwrap());
            ExitCode::SUCCESS
        }
        [_, mode, cell, lane] if mode == "mem" => {
            memory(cell.parse().unwrap(), lane);
            ExitCode::SUCCESS
        }
        _ => panic!("expected hand/pruv CASES, perf ROUNDS or mem CELL LANE"),
    }
}
