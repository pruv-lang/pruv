#![allow(dead_code, clippy::ptr_arg)]
// `cases <file>` prints `<hand>\t<pruv>` per case; `perf <rounds> <cell> [hand|pruv]` times both lanes (or runs one
// alone, for its max RSS). The case lines carry codes and column lists; they become enums and records here only.
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::{fs, hint::black_box, time::Instant};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size(), Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn decode(hex: &str) -> String {
    if hex == "-" { return String::new(); }
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn encode(s: &str) -> String {
    use std::fmt::Write;
    if s.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(2 * s.len());
    for b in s.bytes() { write!(&mut out, "{b:02x}").unwrap(); }
    out
}
fn as_bool(s: &str) -> bool { s == "1" }
fn as_int(s: &str) -> usize { s.parse().unwrap() }
fn list<T>(s: &str, parse: fn(&str) -> T) -> Vec<T> {
    if s == "_" { return Vec::new(); }
    s.split(',').map(parse).collect()
}
fn span(s: &str, lo: usize, hi: usize) -> &str { &s[lo..hi] }

trait TextOutput {
    fn as_text(&self) -> &str;
}
impl TextOutput for String {
    fn as_text(&self) -> &str { self }
}
#[cfg(llvm_lane)]
impl TextOutput for sol::pruv_owned::PruvText {
    fn as_text(&self) -> &str { std::str::from_utf8(self.as_slice()).unwrap() }
}

// Each lane has its own copy of the types, so the conversions are macros.
macro_rules! title {
    ($m:ident, $s:expr) => {{
        let s: &str = $s;
        let r: $m::TitleRange = $m::title_range(s);
        let mut out = span(s, r.start, r.end).to_owned();
        if r.ellipsis { out.push('…'); }
        encode(&out)
    }};
}
macro_rules! command {
    ($m:ident, $s:expr) => {{
        let s: &str = $s;
        let r: $m::CommandTitle = $m::command_title(s);
        let mut out = span(s, r.title.start, r.title.end).to_owned();
        if r.title.ellipsis { out.push('…'); }
        format!("{},{}", encode(&out), u8::from(r.cut))
    }};
}
macro_rules! why {
    ($m:ident, $reason:expr, $next:expr) => {{
        let (reason, next): (&str, &str) = ($reason, $next);
        let r = $m::why_range(reason, next);
        let s = match r.source { $m::WhySource::Reason => reason, $m::WhySource::Next => next };
        encode(span(s, r.start, r.end))
    }};
}
macro_rules! class_code {
    ($m:ident, $v:expr) => {{
        match $v {
            $m::ToolClass::Generic => 0, $m::ToolClass::Shell => 1, $m::ToolClass::Read => 2, $m::ToolClass::Search => 3,
            $m::ToolClass::List => 4, $m::ToolClass::FileChange => 5, $m::ToolClass::Notebook => 6, $m::ToolClass::Web => 7,
            $m::ToolClass::Agent => 8, $m::ToolClass::Plan => 9,
        }.to_string()
    }};
}
macro_rules! field_code {
    ($m:ident, $v:expr) => {{
        match $v {
            None => 0, Some($m::FileField::File) => 1, Some($m::FileField::Notebook) => 2,
            Some($m::FileField::Path) => 3, Some($m::FileField::ResultPath) => 4,
        }.to_string()
    }};
}
macro_rules! result_items {
    ($m:ident, $kinds:expr, $values:expr) => {{
        list($kinds, as_int).into_iter().zip(list($values, decode)).map(|(kind, value)| $m::ResultItem {
            kind: match kind { 0 => $m::ItemKind::Absent, 1 => $m::ItemKind::Text, 2 => $m::ItemKind::Type, n => panic!("kind {n}") },
            value,
        }).collect::<Vec<_>>()
    }};
}
// Four header texts per hunk, all lines in one list, and each hunk's exclusive end in it.
macro_rules! hunk_list {
    ($m:ident, $headers:expr, $lines:expr, $ends:expr) => {{
        let headers = list($headers, decode);
        let lines = list($lines, decode);
        let mut lo = 0;
        list($ends, as_int).into_iter().enumerate().map(|(h, end)| {
            let hunk = $m::Hunk {
                old_start: headers[4 * h].clone(), old_lines: headers[4 * h + 1].clone(),
                new_start: headers[4 * h + 2].clone(), new_lines: headers[4 * h + 3].clone(),
                lines: lines[lo..end].to_vec(),
            };
            lo = end;
            hunk
        }).collect::<Vec<_>>()
    }};
}
// (part code, edit index) pairs in order.
macro_rules! part_codes {
    ($m:ident, $parts:expr) => {{
        let out: Vec<String> = $parts.iter().map(|p| {
            let code = match p.code {
                $m::PartCode::Path => 0, $m::PartCode::WriteLabel => 1, $m::PartCode::Plus => 2, $m::PartCode::EditLabel => 3,
                $m::PartCode::AllMatches => 4, $m::PartCode::Minus => 5, $m::PartCode::Separator => 6,
                $m::PartCode::EditNumber => 7, $m::PartCode::NotebookLabel => 8, $m::PartCode::CellId => 9,
                $m::PartCode::Json => 10, $m::PartCode::DefaultNotebook => 11,
            };
            format!("{code},{}", p.index)
        }).collect();
        if out.is_empty() { "_".to_string() } else { out.join(",") }
    }};
}

macro_rules! call {
    ($lane:ident, $entry:expr, $args:expr) => {{
        let a = $args;
        match $entry {
            "title_limit" => $lane::title_limit().to_string(),
            "detail_limit" => $lane::detail_limit().to_string(),
            "error_limit" => $lane::error_limit().to_string(),
            "image_limit" => $lane::image_limit().to_string(),
            "query_end" => encode(span(&decode(a[0]), 0, $lane::query_end(&decode(a[0])))),
            "head_len" => encode(span(&decode(a[0]), 0, $lane::head_len(&decode(a[0])))),
            "tail_start" => { let s = decode(a[0]); encode(span(&s, $lane::tail_start(&decode(a[0])), s.len())) },
            "first_line_end" => $lane::first_line_end(&decode(a[0]), as_int(a[1]), as_int(a[2])).to_string(),
            "title_range" => title!($lane, &decode(a[0])),
            "command_title" => command!($lane, &decode(a[0])),
            "why_range" => why!($lane, &decode(a[0]), &decode(a[1])),
            "tool_class" => class_code!($lane, $lane::tool_class(&decode(a[0]))),
            "asks_user" => i64::from($lane::asks_user(&decode(a[0]))).to_string(),
            "plan_file" => i64::from($lane::plan_file(&decode(a[0]), as_bool(a[1]), as_bool(a[2]))).to_string(),
            "file_field" => field_code!($lane, $lane::file_field(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]))),
            "is_image_path" => i64::from($lane::is_image_path(&decode(a[0]))).to_string(),
            "result_text" => encode($lane::result_text(&result_items!($lane, a[0], a[1])).as_text()),
            "is_created" => i64::from($lane::is_created(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]), as_bool(a[3]))).to_string(),
            "change_field" => field_code!($lane, $lane::change_field(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]), as_bool(a[3]))),
            "created_content_field" => match $lane::created_content_field(as_bool(a[0]), as_bool(a[1])) {
                None => 0, Some($lane::ContentField::Result) => 1, Some($lane::ContentField::Input) => 2,
            }.to_string(),
            "created_end" => $lane::created_end(&decode(a[0])).to_string(),
            "created_line_count" => $lane::created_line_count(&decode(a[0])).to_string(),
            "created_text_diff" => encode($lane::created_text_diff(&decode(a[0])).as_text()),
            "prefix_lines" => encode($lane::prefix_lines(&decode(a[0]), as_bool(a[1])).as_text()),
            "patch_added" => $lane::patch_added(&list(a[0], decode)).to_string(),
            "patch_removed" => $lane::patch_removed(&list(a[0], decode)).to_string(),
            "patch_diff" => encode($lane::patch_diff(&hunk_list!($lane, a[0], a[1], a[2])).as_text()),
            "proposed_parts" => part_codes!($lane, $lane::proposed_parts(&decode(a[0]), &list(a[1], as_bool), as_bool(a[2]), as_bool(a[3]))),
            "web_status" => match $lane::web_status(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]), as_bool(a[3]), as_bool(a[4]), as_bool(a[5]), as_bool(a[6])) {
                None => 0, Some($lane::WebStatus::Failed) => 1, Some($lane::WebStatus::Unknown) => 2,
                Some($lane::WebStatus::Empty) => 3, Some($lane::WebStatus::Ok) => 4,
            }.to_string(),
            "keep_final_url" => i64::from($lane::keep_final_url(as_bool(a[0]), &decode(a[1]), &decode(a[2]))).to_string(),
            "keep_web_code" => i64::from($lane::keep_web_code(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]))).to_string(),
            "web_error_range" => { let s = decode(a[0]); let r = $lane::web_error_range(&s); encode(span(&s, r.start, r.end)) },
            "web_code_error" => encode($lane::web_code_error(&decode(a[0]), &decode(a[1])).as_text()),
            "put_action" => match $lane::put_action(as_bool(a[0]), as_bool(a[1]), as_bool(a[2]), as_int(a[3]), as_int(a[4])) {
                $lane::PutAction::Ignore => 0, $lane::PutAction::Accept => 1, $lane::PutAction::DropRemember => 2,
                $lane::PutAction::DropOnly => 3,
            }.to_string(),
            "keep_prior" => i64::from($lane::keep_prior(as_bool(a[0]), as_bool(a[1]))).to_string(),
            "todo_done" => $lane::todo_done(&list(a[0], decode)).to_string(),
            "todo_detail" => encode($lane::todo_detail(&list(a[0], decode).into_iter().zip(list(a[1], decode))
                .map(|(status, content)| $lane::Todo { status, content }).collect::<Vec<_>>()).as_text()),
            e => panic!("unknown entry {e}"),
        }
    }};
}
const TOOL_NAMES: [&str; 8] = ["Bash", "PowerShell", "Read", "Grep", "Glob", "Agent", "ExitPlanMode", "other"];
const HUNKS: usize = 2000;

macro_rules! lane {
    ($m:ident, $cell:expr) => {{
        let run: Box<dyn Fn() -> u64> = match $cell {
            "command_title" => {
                let titles: Vec<String> = (0..100_000).map(|i| format!(" # **{i}**\n next")).collect();
                Box::new(move || {
                    let mut a = 0u64;
                    for s in &titles {
                        let r = $m::command_title(black_box(s));
                        a = a * 3 % 1_000_003 + u64::from(r.cut) + r.title.end as u64 * 2;
                    }
                    a
                })
            }
            "tool_class" => Box::new(|| {
                let mut a = 0u64;
                for i in 0..1_000_000 {
                    let v = $m::tool_class(black_box(TOOL_NAMES[i % TOOL_NAMES.len()]));
                    a = a * 3 % 1_000_003 + u64::from(matches!(v, $m::ToolClass::Generic)) * 2 + u64::from(matches!(v, $m::ToolClass::Read));
                }
                a
            }),
            "created_text_diff" => {
                let content = "한 줄 text\n".repeat(20_000);
                Box::new(move || $m::created_text_diff(black_box(&content)).as_text().len() as u64)
            }
            "patch_diff" => {
                let hunks: Vec<$m::Hunk> = (0..HUNKS).map(|h| $m::Hunk {
                    old_start: h.to_string(), old_lines: "10".to_string(), new_start: h.to_string(), new_lines: "10".to_string(),
                    lines: (0..10).map(|i| format!("{}line {i} of hunk {h}", ["+", "-", " "][i % 3])).collect(),
                }).collect();
                Box::new(move || $m::patch_diff(black_box(&hunks)).as_text().len() as u64)
            }
            cell => panic!("unknown cell {cell}"),
        };
        run
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "cases" {
        for line in fs::read_to_string(&args[2]).unwrap().lines() {
            let fields: Vec<_> = line.split('\t').collect();
            let a = &fields[3..];
            println!("{}\t{}", call!(hand, fields[0], a), call!(sol, fields[0], a));
        }
        return;
    }
    assert_eq!(args[1], "perf");
    let rounds: usize = args[2].parse().unwrap();
    let cell = args[3].as_str();
    let only = args.get(4).map(|s| s.as_str()).unwrap_or("both");
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = Vec::new();
    if only != "pruv" { lanes.push(("hand", lane!(hand, cell))); }
    if only != "hand" { lanes.push(("pruv", lane!(sol, cell))); }
    measure(rounds, lanes);
}

// hand and Pruv alternate round by round, the first one flipping each round.
fn measure(rounds: usize, lanes: Vec<(&str, Box<dyn Fn() -> u64>)>) {
    let count = lanes.len();
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64; 2];
    let mut peak = [0usize; 2];
    let mut check = [0u64; 2];
    for (k, (_, run)) in lanes.iter().enumerate() { check[k] = black_box(run()); }
    for round in 0..rounds {
        for s in 0..count {
            let k = (round + s) % count;
            let before = ALLOCS.load(Ordering::Relaxed);
            let live = LIVE.load(Ordering::Relaxed);
            PEAK.store(live, Ordering::Relaxed);
            let start = Instant::now();
            check[k] = black_box((lanes[k].1)());
            times[k].push(start.elapsed().as_nanos());
            allocs[k] += ALLOCS.load(Ordering::Relaxed) - before;
            peak[k] = peak[k].max(PEAK.load(Ordering::Relaxed) - live);
        }
    }
    for k in 0..count {
        times[k].sort_unstable();
        println!("{}\t{}\t{}\t{}\t{}", lanes[k].0, times[k][rounds / 2], allocs[k] / rounds as u64, peak[k], check[k]);
    }
    // Linux only: this process's own high-water mark (wait4 would also count the launcher's pages before exec).
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        if let Some(kib) = status.lines().find_map(|l| l.strip_prefix("VmHWM:")) {
            println!("hwm\t{}", kib.trim().trim_end_matches(" kB"));
        }
    }
}
