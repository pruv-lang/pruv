#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct CountingAllocator;
static COUNT: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            COUNT.fetch_add(1, Relaxed);
            PEAK.fetch_max(LIVE.fetch_add(layout.size(), Relaxed) + layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut output = String::with_capacity(2 * bytes.len());
    for byte in bytes { write!(output, "{byte:02x}").unwrap(); }
    output
}

fn unhex(token: &str) -> String {
    if token == "-" { return String::new(); }
    String::from_utf8((0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect()).unwrap()
}

trait WireText {
    fn wire(&self) -> String;
}
impl WireText for String {
    fn wire(&self) -> String { hex(self.as_bytes()) }
}

#[cfg(llvm)]
macro_rules! wire {
    (sol, $value:expr) => { hex($value.as_slice()) };
    (hand, $value:expr) => { $value.wire() };
}
#[cfg(not(llvm))]
macro_rules! wire {
    ($lane:ident, $value:expr) => { $value.wire() };
}

struct Args<'a>(std::str::SplitAsciiWhitespace<'a>);
impl Args<'_> {
    fn number(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.number() != 0 }
    fn text(&mut self) -> String { unhex(self.0.next().unwrap()) }
    fn list(&mut self) -> Vec<String> { (0..self.number()).map(|_| self.text()).collect() }
}

macro_rules! wire_codes {
    ($module:ident, $lane:ident) => {
        mod $module {
            use super::$lane::{ActivityKind, EditPathStatus, Means, Mode, Platform, WorkerBoundary};

            pub(super) fn activity(kind: ActivityKind) -> i64 {
                match kind {
                    ActivityKind::Other => 0,
                    ActivityKind::Read => 1,
                    ActivityKind::Search => 2,
                    ActivityKind::List => 3,
                    ActivityKind::Command => 4,
                    ActivityKind::Web => 5,
                    ActivityKind::Edit => 6,
                }
            }

            pub(super) fn edit_path(status: EditPathStatus) -> i64 {
                match status {
                    EditPathStatus::UnknownTool => 0,
                    EditPathStatus::UnknownKey => 1,
                    EditPathStatus::InvalidPath => 2,
                    EditPathStatus::Allowed => 3,
                }
            }

            pub(super) fn mode(code: i64) -> Mode {
                match code {
                    0 => Mode::Research,
                    1 => Mode::Check,
                    2 => Mode::Write,
                    3 => Mode::Generate,
                    _ => panic!("invalid worker mode {code}"),
                }
            }

            pub(super) fn platform(code: i64) -> Platform {
                match code {
                    1 => Platform::Darwin,
                    2 => Platform::Linux,
                    _ => Platform::Other,
                }
            }

            fn means(value: Means) -> i64 {
                match value {
                    Means::EngineRule => 0,
                    Means::Denied => 1,
                    Means::App => 2,
                    Means::Os => 3,
                }
            }

            pub(super) fn boundary(value: WorkerBoundary) -> i64 {
                let digits = [
                    means(value.read_files),
                    means(value.read_shell),
                    means(value.write_files),
                    means(value.write_shell),
                    means(value.shell),
                    value.extra_shell.map_or(0, means),
                    means(value.network_shell),
                    means(value.network_web),
                ];
                digits.into_iter().rev().fold(0, |code, digit| code * 4 + digit)
            }
        }
    };
}

wire_codes!(hand_wire, hand);
#[cfg(not(hand_only))]
wire_codes!(sol_wire, sol);

fn wire_dirs(path: &str, dirs: &[impl AsRef<str>]) -> String {
    let mut encoded = (2 * dirs.len()).to_string();
    let mut cursor = 0;
    for dir in dirs {
        let dir = dir.as_ref();
        let Some(relative_start) = path[cursor..].find(dir) else {
            return String::from("invalid PATH directory");
        };
        let start = cursor + relative_start;
        cursor = start + dir.len();
        write!(encoded, " {start} {cursor}").unwrap();
    }
    encoded
}

macro_rules! answer {
    ($lane:ident, $codes:ident, $line:expr) => {{
        let mut args = Args($line.split_ascii_whitespace());
        match args.0.next().unwrap() {
            "safe_count" => $lane::safe_count(args.flag(), args.number()).to_string(),
            "activity_kind" => $codes::activity($lane::activity_kind(&args.text())).to_string(),
            "tool_title" => wire!($lane, $lane::tool_title(&args.text(), &args.text())),
            "activity_target" => $lane::activity_target(
                &args.text(), &args.text(), &args.text(), &args.text(), &args.text(),
            ).map_or_else(|| String::from("-"), |target| target.wire()),
            "relative_to" => $lane::relative_to(&args.text(), &args.text()).unwrap_or(0).to_string(),
            "same_or_ancestor" => i64::from($lane::same_or_ancestor(&args.text(), &args.text())).to_string(),
            "result_text_join" => match $lane::result_text_join(args.flag(), &args.text(), &args.list()) {
                Some(value) => format!("S{}", value.wire()),
                None => String::from("N"),
            },
            "edit_paths_ok" => {
                let tool = args.text();
                let path = args.text();
                $codes::edit_path($lane::edit_paths_ok(&tool, &args.list(), &path)).to_string()
            }
            "path_dirs" => {
                let path = args.text();
                wire_dirs(&path, &$lane::path_dirs(&path, args.flag()))
            }
            "sandbox_available" => i64::from($lane::sandbox_available(
                $codes::platform(args.number()), args.flag(), args.flag(),
            )).to_string(),
            "worker_boundary" => $codes::boundary($lane::worker_boundary(
                $codes::mode(args.number()), args.flag(), args.flag(),
                args.flag(), args.flag(), args.flag(),
            )).to_string(),
            "worker_prompt" => wire!($lane, $lane::worker_prompt($codes::mode(args.number()),
                &args.text(), &args.text(), &args.text(), &args.text(), &args.text())),
            op => panic!("unknown operation {op}"),
        }
    }};
}

const CELLS: &[&str] = &["tool_title/M", "activity_target/M", "edit_paths_ok/tiny",
    "same_or_ancestor/tiny", "worker_prompt/M"];

fn measure<T>(cell: &str, lane: &str, rounds: usize, mut operation: impl FnMut() -> T) {
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    COUNT.store(0, Relaxed);
    let start = Instant::now();
    for _ in 0..rounds {
        black_box(operation());
    }
    let elapsed = start.elapsed().as_nanos();
    println!("{cell} {lane}: {elapsed} ns/{rounds}, {} allocations, {} peak heap bytes",
        COUNT.load(Relaxed), PEAK.load(Relaxed).saturating_sub(live));
}

macro_rules! perf {
    ($lane:ident, $cell:expr, $rounds:expr) => {{
        let path = format!("/work/{}/file.rs", "한글".repeat(40));
        let pattern = "abc한".repeat(90);
        let task = "작업 지시\n".repeat(80);
        let keys = vec![String::from("file_path"), String::from("content")];
        let lane = stringify!($lane);
        match $cell {
            "tool_title/M" => measure($cell, lane, $rounds,
                || $lane::tool_title(black_box("Read"), black_box(&path))),
            "activity_target/M" => measure($cell, lane, $rounds,
                || $lane::activity_target(black_box("/work"), "", black_box(&pattern), black_box(&path), "")),
            "edit_paths_ok/tiny" => measure($cell, lane, $rounds,
                || $lane::edit_paths_ok(black_box("Write"), black_box(&keys), black_box("/a/f"))),
            "same_or_ancestor/tiny" => measure($cell, lane, $rounds,
                || $lane::same_or_ancestor(black_box("/a"), black_box("/a/f"))),
            "worker_prompt/M" => measure($cell, lane, $rounds,
                || $lane::worker_prompt(black_box($lane::Mode::Write), "[쓰기]\n", "\n<next>\n", "\n<end>",
                    black_box("[App] ko"), black_box(&task))),
            _ => panic!("unknown smoke cell"),
        }
    }};
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "perf") {
        let rounds = args[1].parse().unwrap();
        if args.len() == 4 {
            match args[3].as_str() {
                "hand" => perf!(hand, args[2].as_str(), rounds),
                #[cfg(not(hand_only))]
                "pruv" => perf!(sol, args[2].as_str(), rounds),
                _ => panic!("unknown smoke lane"),
            }
        } else {
            for cell in CELLS {
                perf!(hand, *cell, rounds);
                #[cfg(not(hand_only))]
                perf!(sol, *cell, rounds);
            }
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = answer!(hand, hand_wire, line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", answer!(sol, sol_wire, line));
    }
}
