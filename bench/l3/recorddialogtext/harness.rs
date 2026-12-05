#[path = "hand/recorddialogtext.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

trait TextResult {
    fn as_utf8(&self) -> &str;
    // Timing reads the bytes only; the owned LLVM result must not pay a UTF-8 scan.
    fn raw(&self) -> &[u8] { self.as_utf8().as_bytes() }
}
impl TextResult for String {
    fn as_utf8(&self) -> &str { self }
}
impl TextResult for &str {
    fn as_utf8(&self) -> &str { self }
}
#[cfg(pruv_llvm)]
impl TextResult for solution::pruv_owned::PruvOwned<u8> {
    fn as_utf8(&self) -> &str { std::str::from_utf8(self.as_slice()).unwrap() }
    fn raw(&self) -> &[u8] { self.as_slice() }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".into(); }
    let mut result = String::with_capacity(text.len() * 2);
    for byte in text.bytes() { write!(result, "{byte:02x}").unwrap(); }
    result
}

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

struct Input<'a> {
    words: SplitWhitespace<'a>,
    values: &'a [String],
}

impl Input<'_> {
    fn number(&mut self) -> i64 {
        let word = self.words.next().unwrap();
        word.strip_prefix('$').map_or(word, |index| &self.values[index.parse::<usize>().unwrap()])
            .parse().unwrap()
    }
    fn text(&mut self) -> String {
        let mut text = String::new();
        for piece in self.words.next().unwrap().split(':') {
            if let Some(index) = piece.strip_prefix('$') {
                text.push_str(&self.values[index.parse::<usize>().unwrap()]);
            } else {
                text.push_str(&unhex(piece));
            }
        }
        text
    }
    fn list(&mut self) -> Vec<String> {
        let column = self.words.next().unwrap().strip_prefix('v').unwrap();
        if column.is_empty() { Vec::new() } else { column.split(',').map(unhex).collect() }
    }
}

macro_rules! dispatch {
    ($lane:ident, $entry:expr, $input:expr) => {{
        let input = &mut $input;
        match $entry {
            "names_list" => {
                let list = input.list();
                let more_head = input.text();
                let more_tail = input.text();
                let value = $lane::names_list(&list, &more_head, &more_tail);
                value.as_utf8().to_owned()
            }
            "backup_type" => {
                let ok = input.number() != 0;
                let value = $lane::backup_type(ok);
                value.to_string()
            }
            "backup_title" => {
                let ok = input.number() != 0;
                let done = input.text();
                let mismatch = input.text();
                let value = $lane::backup_title(ok, &done, &mismatch);
                value.as_utf8().to_owned()
            }
            "integrity_text" => {
                let integrity = input.text();
                let ok_label = input.text();
                let value = $lane::integrity_text(&integrity, &ok_label);
                value.as_utf8().to_owned()
            }
            "match_text" => {
                let matches = input.number() != 0;
                let yes = input.text();
                let no = input.text();
                let value = $lane::match_text(matches, &yes, &no);
                value.as_utf8().to_owned()
            }
            "backup_found" => {
                let copies = input.number();
                let missing = input.number();
                let value = $lane::backup_found(copies, missing);
                value.to_string()
            }
            "backup_message" => {
                let path = input.text();
                let counts_line = input.text();
                let checks_line = input.text();
                let excluded_head = input.text();
                let excluded = input.list();
                let excluded_tail = input.text();
                let hint = input.text();
                let value = $lane::backup_message(&path, &counts_line, &checks_line, &excluded_head, &excluded, &excluded_tail, &hint);
                value.as_utf8().to_owned()
            }
            "restore_question" => {
                let path = input.text();
                let info_line = input.text();
                let current_line = input.text();
                let missing = input.number();
                let missing_line = input.text();
                let changes_line = input.text();
                let has_archive = input.number();
                let none_line = input.text();
                let included_line = input.text();
                let kept_line = input.text();
                let procedure_line = input.text();
                let value = $lane::restore_question(&path, &info_line, &current_line, missing, &missing_line, &changes_line, has_archive, &none_line, &included_line, &kept_line, &procedure_line);
                value.as_utf8().to_owned()
            }
            "import_nothing_detail" => {
                let base_line = input.text();
                let removed = input.number();
                let removed_line = input.text();
                let unreadable = input.number();
                let unreadable_line = input.text();
                let value = $lane::import_nothing_detail(&base_line, removed, &removed_line, unreadable, &unreadable_line);
                value.as_utf8().to_owned()
            }
            "unreadable_files" => {
                let files = input.list();
                let value = $lane::unreadable_files(&files);
                value.as_utf8().to_owned()
            }
            "filed_part" => {
                let filed = input.number();
                let filed_line = input.text();
                let created = input.number();
                let created_line = input.text();
                let merged = input.number();
                let merged_line = input.text();
                let value = $lane::filed_part(filed, &filed_line, created, &created_line, merged, &merged_line);
                value.as_utf8().to_owned()
            }
            "attach_code" => {
                let uploads_null = input.number() != 0;
                let has_found = input.number() != 0;
                let found = input.number();
                let total = input.number();
                let value = $lane::attach_code(uploads_null, has_found, found, total);
                value.to_string()
            }
            "attach_found" => {
                let has_found = input.number() != 0;
                let found = input.number();
                let value = $lane::attach_found(has_found, found);
                value.to_string()
            }
            "attach_lost" => {
                let has_found = input.number() != 0;
                let found = input.number();
                let total = input.number();
                let value = $lane::attach_lost(has_found, found, total);
                value.to_string()
            }
            "attach_text" => {
                let code = input.number();
                let none_line = input.text();
                let all_line = input.text();
                let some_line = input.text();
                let value = $lane::attach_text(code, &none_line, &all_line, &some_line);
                value.as_utf8().to_owned()
            }
            "rest_count" => {
                let total = input.number();
                let filed = input.number();
                let value = $lane::rest_count(total, filed);
                value.to_string()
            }
            "import_question" => {
                let folder = input.text();
                let counts_line = input.text();
                let removed = input.number();
                let removed_line = input.text();
                let unreadable = input.number();
                let unreadable_line = input.text();
                let folders_line = input.text();
                let attach_total = input.number();
                let attach_line = input.text();
                let includes_line = input.text();
                let excludes_line = input.text();
                let kept_line = input.text();
                let value = $lane::import_question(&folder, &counts_line, removed, &removed_line, unreadable, &unreadable_line, &folders_line, attach_total, &attach_line, &includes_line, &excludes_line, &kept_line);
                value.as_utf8().to_owned()
            }
            "import_result_detail" => {
                let counts_line = input.text();
                let removed = input.number();
                let removed_line = input.text();
                let folders_line = input.text();
                let attach_line = input.text();
                let failed_head = input.text();
                let failed_files = input.list();
                let failed_reasons = input.list();
                let failed_tail = input.text();
                let value = $lane::import_result_detail(&counts_line, removed, &removed_line, &folders_line, &attach_line, &failed_head, &failed_files, &failed_reasons, &failed_tail);
                value.as_utf8().to_owned()
            }
            entry => panic!("unknown entry {entry}"),
        }
    }};
}

fn measure<T: TextResult>(repeats: usize, mut call: impl FnMut() -> T) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    let mut bytes = 0;
    for _ in 0..repeats {
        let result = black_box(call());
        bytes += black_box(result.raw()).len();
    }
    let elapsed = start.elapsed().as_secs_f64();
    let allocations = ALLOCS.load(Ordering::Relaxed) - before;
    println!("{} {} {}", elapsed * 1e9 / repeats as f64, allocations as f64 / repeats as f64, bytes);
}

macro_rules! perf {
    ($lane:ident, $cell:expr, $repeats:expr) => {{
        let tiny = vec!["a".to_owned(), "한".to_owned(), "😀".to_owned()];
        let count = if $cell == "question-L" { 4096 } else { 64 };
        let name = "한국어😀".repeat(if $cell == "question-L" { 32 } else { 4 });
        let created: Vec<_> = (0..count).map(|i| format!("Created folder {i} {name}")).collect();
        let merged: Vec<_> = (0..count).map(|i| format!("Merged folder {i} {name}")).collect();
        let more_tail = format!(" and {} more", count - 5);
        // The host lines are built once so the timed region holds only port calls.
        let shown = created[..5].join(", ");
        let created_line = format!(" · folders to create: {shown}{more_tail}");
        let merged_line = format!(" · folders merged: {shown}{more_tail}");
        let folders = format!("Folders: 7 chats filed{created_line}{merged_line} · the other 4 stay");
        match $cell {
            "names-tiny" => measure($repeats, || {
                $lane::names_list(black_box(&tiny), "", " and more")
            }),
            "question-M" | "question-L" => measure($repeats, || {
                black_box($lane::names_list(black_box(&created), "", &more_tail));
                black_box($lane::names_list(black_box(&merged), "", &more_tail));
                black_box($lane::filed_part(7, "7 chats filed", count as i64, black_box(&created_line),
                    count as i64, black_box(&merged_line)));
                $lane::import_question("/import", "11 conversations found", 1, " · 1 deleted", 0, "",
                    black_box(&folders), 2, "2 attachments", "Imported: chats", "Excluded: logs",
                    "Source is kept")
            }),
            "result-M" => measure($repeats, || {
                $lane::import_result_detail("87 requests", 2, " · 2 deleted", "Folders: 1",
                    "Attachments: 2", "Could not import: ", black_box(&created), black_box(&merged), "")
            }),
            cell => panic!("unknown perf cell {cell}"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let lane = &args[1];
    if let Some(cell) = args.get(2).map(String::as_str) {
        let repeats = args[3].parse().unwrap();
        match lane.as_str() {
            "hand" => perf!(hand, cell, repeats),
            #[cfg(not(hand_only))]
            "pruv" => perf!(solution, cell, repeats),
            _ => panic!("unknown lane {lane}"),
        }
        return;
    }

    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut values: Vec<String> = Vec::new();
        for step in line.split('|') {
            let mut words = step.split_whitespace();
            let entry = words.next().unwrap();
            if entry == "out" {
                let fields: Vec<_> = words.map(|word| {
                    let index = word.strip_prefix('$').unwrap().parse::<usize>().unwrap();
                    hex(&values[index])
                }).collect();
                println!("{}", fields.join(" "));
                continue;
            }
            let mut input = Input { words, values: &values };
            let value = match lane.as_str() {
                "hand" => dispatch!(hand, entry, input),
                #[cfg(not(hand_only))]
                "pruv" => dispatch!(solution, entry, input),
                _ => panic!("unknown lane {lane}"),
            };
            assert!(input.words.next().is_none());
            values.push(value);
        }
    }
}
