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

// Enabled only in the memory runner. LLVM links the runtime with PRUV_RUST_ALLOCATOR.
#[cfg(alloc_stats)]
mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    struct Counting;

    pub static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
    pub static LIVE: AtomicUsize = AtomicUsize::new(0);
    pub static PEAK: AtomicUsize = AtomicUsize::new(0);

    fn record(bytes: usize) {
        ALLOCATIONS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
        PEAK.fetch_max(live, Relaxed);
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let ptr = unsafe { System.alloc(layout) };
            if !ptr.is_null() { record(layout.size()); }
            ptr
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size(), Relaxed);
            unsafe { System.dealloc(ptr, layout) };
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let resized = unsafe { System.realloc(ptr, layout, size) };
            if !resized.is_null() {
                LIVE.fetch_sub(layout.size(), Relaxed);
                record(size);
            }
            resized
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    pub fn measure(check: impl FnOnce() -> u64) {
        let baseline = LIVE.load(Relaxed);
        ALLOCATIONS.store(0, Relaxed);
        PEAK.store(baseline, Relaxed);
        let checksum = std::hint::black_box(check());
        println!("{} {} {checksum}", ALLOCATIONS.load(Relaxed), PEAK.load(Relaxed) - baseline);
    }
}

fn hex(text: &[u8]) -> String {
    if text.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in text { write!(out, "{byte:02x}").unwrap(); }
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
    fn size(&mut self) -> usize { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn bytes(&mut self) -> Vec<u8> {
        let word = self.word();
        if word == "-" { return Vec::new(); }
        (0..word.len()).step_by(2)
            .map(|at| u8::from_str_radix(&word[at..at + 2], 16).unwrap()).collect()
    }
    fn text(&mut self) -> String {
        String::from_utf8(self.bytes()).unwrap()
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

trait NoteBytes {
    fn note_bytes(&self) -> &[u8];
}

impl NoteBytes for String {
    fn note_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(all(not(hand_only), llvm))]
impl NoteBytes for solution::pruv_owned::PruvText {
    fn note_bytes(&self) -> &[u8] {
        self.as_slice()
    }
}


fn texts(values: &[String]) -> String {
    let mut out = values.len().to_string();
    for value in values {
        write!(out, " {}", hex(value.as_bytes())).unwrap();
    }
    out
}

fn flags(input: &mut Input<'_>) -> Vec<bool> {
    input.ints().into_iter().map(|flag| flag == 1).collect()
}

macro_rules! gate_code {
    ($port:ident, $gate:expr) => {{
        use $port::Gate::*;
        match $gate {
            Accept => 0u64, FileLimit => 1, OtherTurn => 2, Foreign => 3, NotResult => 4,
            Outside => 5, ImageSize => 6, TextSize => 7, Kind => 8, TotalLimit => 9,
        }
    }};
}

macro_rules! status_code {
    ($port:ident, $status:expr) => {{
        use $port::TurnStatus::*;
        match $status { Included => 0, NotCompleted => 1, Limit => 2 }
    }};
}

macro_rules! counts {
    ($value:expr) => {{
        let value = $value;
        numbers(&[value.secrets, value.emails, value.paths])
    }};
}

macro_rules! read_counts {
    ($port:ident, $input:ident) => {
        $port::Redactions { secrets: $input.int(), emails: $input.int(), paths: $input.int() }
    };
}

macro_rules! dispatch {
    ($port:ident, $line:expr) => {{
        use $port as p;
        let mut input = Input($line.split_whitespace());
        let result = match input.word() {
            "share_turn_limit" => p::share_turn_limit().to_string(),
            "share_file_limit" => p::share_file_limit().to_string(),
            "share_text_bytes" => p::share_text_bytes().to_string(),
            "share_image_bytes" => p::share_image_bytes().to_string(),
            "share_total_bytes" => p::share_total_bytes().to_string(),
            "share_path_prefix" => hex(p::share_path_prefix().as_bytes()),
            "share_link" => hex(p::share_link(&input.text(), &input.text(), &input.text()).note_bytes()),
            "image_mime" => {
                use p::ImageMime::*;
                match p::image_mime(&input.text()) {
                    Some(Png) => 1, Some(Jpeg) => 2, Some(Gif) => 3, Some(Webp) => 4, None => 0,
                }.to_string()
            }
            "pick_turns" => {
                let wanted = input.texts();
                let turns: Vec<_> = input.texts().into_iter().zip(flags(&mut input))
                    .map(|(id, completed)| p::TurnInput { id, completed }).collect();
                let values: Vec<_> = p::pick_turns(&wanted, &turns).iter()
                    .flat_map(|row| [row.index as i64, status_code!(p, row.status)]).collect();
                numbers(&values)
            }
            "base_name" => hex(p::base_name(&input.text()).note_bytes()),
            "base_names" => texts(&p::base_names(&input.texts())),
            "add_counts" => counts!(p::add_counts(read_counts!($port, input), read_counts!($port, input))),
            "mask_lines" => {
                let lines = input.texts();
                let home = input.text();
                texts(&p::mask_lines(&lines, &home))
            }
            "list_counts" => {
                let lines = input.texts();
                let home = input.text();
                counts!(p::list_counts(&lines, &home))
            }
            "redact_text" => hex(p::redact(&input.text(), &input.text()).text.note_bytes()),
            "redact_counts" => counts!(p::redact(&input.text(), &input.text()).redactions),
            "prompt_counts" | "scan_prompt" => {
                let show_text = $line.starts_with("scan_prompt ");
                let scanned = p::scan_prompt(&input.text(), &input.text(), &input.text(), &input.text());
                let counts = counts!(scanned.redactions);
                if show_text { format!("{};{counts}", hex(scanned.text.note_bytes())) } else { counts }
            }
            "has_report" => {
                let (v, u, r) = (input.texts(), input.texts(), input.texts());
                i64::from(p::has_report(&v, &u, &r)).to_string()
            }
            "report_counts" => {
                let (v, u, r, home) = (input.texts(), input.texts(), input.texts(), input.text());
                counts!(p::report_counts(&v, &u, &r, &home))
            }
            "report_text" => {
                let (v, u, r) = (input.texts(), input.texts(), input.texts());
                let (hv, hu, hr) = (input.text(), input.text(), input.text());
                hex(p::report_text(&v, &u, &r, &hv, &hu, &hr).note_bytes())
            }
            "has_nul" => i64::from(p::has_nul(&input.bytes())).to_string(),
            "first_files" => {
                let (ids, paths) = (input.texts(), input.texts());
                let files: Vec<_> = ids.into_iter().zip(paths)
                    .map(|(turn_id, path)| p::FileInput { turn_id, path }).collect();
                numbers(&p::first_files(&files).into_iter().map(|index| index as i64).collect::<Vec<_>>())
            }
            "find_turn" => p::find_turn(&input.texts(), &input.text()).map_or(-1, |index| index as i64).to_string(),
            "in_result" => {
                let (path, paths, changes) = (input.text(), input.texts(), input.texts());
                let changes: Vec<_> = changes.into_iter().zip(flags(&mut input))
                    .map(|(path, deleted)| p::FileChange { path, deleted }).collect();
                let checkpoint: Vec<_> = input.texts().into_iter().zip(flags(&mut input))
                    .map(|(path, deleted)| p::FileChange { path, deleted }).collect();
                i64::from(p::in_result(&path, &paths, &changes, &checkpoint)).to_string()
            }
            "pre_gate" => {
                let counted = input.size();
                let index = usize::try_from(input.int()).ok();
                gate_code!(p, p::pre_gate(counted, index, input.flag(), input.flag(), input.flag())).to_string()
            }
            "body_gate" => gate_code!(p, p::body_gate(input.flag(), input.size(), input.flag(), input.flag())).to_string(),
            "total_gate" => gate_code!(p, p::total_gate(input.size(), input.size(), input.size(), input.size())).to_string(),
            op => panic!("unknown operation {op}"),
        };
        assert!(input.0.next().is_none());
        result
    }};
}

macro_rules! bench_lane {
    ($port:ident, $cell:expr, $rounds:expr, $ids:expr, $wanted:expr, $flags:expr) => {{
        use $port as p;
        let turns: Vec<_> = $ids.iter().cloned().zip($flags)
            .map(|(id, completed)| p::TurnInput { id, completed }).collect();
        let check = || {
            match black_box($cell) {
                "pick_turns-L" => {
                    let rows = p::pick_turns(black_box($wanted), black_box(&turns));
                    (rows.len() as u64).wrapping_mul(31) ^ rows.last().map_or(u64::MAX, |row| {
                        (row.index as u64).wrapping_mul(3) + status_code!(p, row.status) as u64
                    })
                }
                "report_text-M" | "report_text-L" => {
                    let lines = black_box($ids);
                    checksum(p::report_text(lines, lines, lines, "Verified", "Unverified", "Remaining").note_bytes())
                }
                "share_link" => checksum(p::share_link(black_box("https://lair///"), "id", "key").note_bytes()),
                "file_gate" => {
                    let (counted, index, foreign, in_result, spot) = black_box((19, Some(0), false, true, true));
                    let (image, bytes, nul, utf8) = black_box((false, 524288, false, true));
                    let (size, raw_size, grow, raw_grow) = black_box((8388607, 8388607, 1, 2));
                    gate_code!(p, p::pre_gate(counted, index, foreign, in_result, spot))
                        + 10 * gate_code!(p, p::body_gate(image, bytes, nul, utf8))
                        + 100 * gate_code!(p, p::total_gate(size, raw_size, grow, raw_grow))
                }
                _ => panic!("unknown cell"),
            }
        };
        #[cfg(alloc_stats)]
        if std::env::args().nth(1).as_deref() == Some("mem") {
            memory::measure(check);
            return;
        }
        let mut sum = 0u64;
        let start = Instant::now();
        for _ in 0..$rounds {
            sum = sum.wrapping_add(black_box(check()));
        }
        println!("{} {}", start.elapsed().as_secs_f64() * 1e9 / f64::from($rounds), sum);
    }};
}

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0u64, |sum, &byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench" || arg == "mem") {
        let cell = args[3].as_str();
        let n = if cell.ends_with("-L") { 8192 } else { 128 };
        let ids: Vec<String> = (0..n).map(|i| format!("{}-{i:06}", "작업/😀/".repeat(10))).collect();
        let wanted: Vec<String> = ids.iter().step_by(2).cloned().collect();
        let flags: Vec<bool> = (0..n).map(|i| i % 3 != 0).collect();
        let rounds = if cell.ends_with("-L") { 100 } else { 5000 };
        if args[2] == "hand" { bench_lane!(hand, cell, rounds, &ids, &wanted, flags.clone()); }
        #[cfg(not(hand_only))]
        if args[2] == "pruv" { bench_lane!(solution, cell, rounds, &ids, &wanted, flags.clone()); }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = dispatch!(hand, &line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{hand}|{}", dispatch!(solution, &line));
    }
}
