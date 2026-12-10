#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod compiled;
#[cfg(pruv)]
use compiled as selected;
#[cfg(not(pruv))]
use hand as selected;

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};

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

struct Words<'a>(std::str::SplitWhitespace<'a>);

impl Words<'_> {
    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.0.next().unwrap().parse().ok().unwrap()
    }
    fn flag(&mut self) -> bool {
        self.number::<u8>() != 0
    }
    fn text(&mut self) -> String {
        fn nibble(b: u8) -> u8 {
            match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                _ => panic!("bad hex"),
            }
        }
        let token = self.0.next().unwrap().as_bytes();
        if token == b"-" { return String::new(); }
        assert_eq!(token.len() % 2, 0);
        String::from_utf8(token.chunks_exact(2)
            .map(|pair| (nibble(pair[0]) << 4) | nibble(pair[1])).collect()).unwrap()
    }
    fn numbers(&mut self) -> Vec<u8> {
        (0..self.number::<usize>()).map(|_| self.number()).collect()
    }
    fn list(&mut self) -> Vec<String> {
        (0..self.number::<usize>()).map(|_| self.text()).collect()
    }
    fn place(&mut self) -> PlaceKind {
        match self.number::<u8>() {
            0 => PlaceKind::Absent, 1 => PlaceKind::New, 2 => PlaceKind::Object, _ => PlaceKind::Invalid,
        }
    }
    fn opt_flag(&mut self) -> OptFlag {
        match self.number::<u8>() {
            0 => OptFlag::Absent, 1 => OptFlag::False, 2 => OptFlag::True, _ => OptFlag::Invalid,
        }
    }
    fn opt_value(&mut self) -> OptValue {
        match self.number::<u8>() {
            0 => OptValue::Absent, 1 => OptValue::Null, 2 => OptValue::Value, _ => OptValue::Invalid,
        }
    }
}

fn slot(code: u8) -> Slot {
    match code { 0 => Slot::Hole, 1 => Slot::Object, 2 => Slot::NotObject, _ => Slot::Create }
}

use selected::{FolderItem, ImportItem, OptFlag, OptValue, PlaceKind, Reject, Slot};

fn code(reject: Reject) -> &'static str {
    match reject {
        Reject::Invalid => "0", Reject::NameControl => "-1", Reject::NameLength => "-2", Reject::Place => "-3",
    }
}

fn bit(ok: bool) -> &'static str { if ok { "1" } else { "0" } }

fn unit(result: Result<(), Reject>) -> &'static str {
    match result { Ok(()) => "1", Err(e) => code(e) }
}

#[cfg(pruv)]
fn reply(out: &mut impl Write, result: compiled::NameCheck) -> io::Result<()> {
    match result.reject {
        None => writeln!(out, "1 {} {}", result.range.start, result.range.end),
        Some(e) => writeln!(out, "{}", code(e)),
    }
}

#[cfg(not(pruv))]
fn reply(out: &mut impl Write, result: Result<hand::NameRange, Reject>) -> io::Result<()> {
    match result {
        Ok(range) => writeln!(out, "1 {} {}", range.start, range.end),
        Err(e) => writeln!(out, "{}", code(e)),
    }
}

fn main() -> io::Result<()> {
    #[cfg(pruv)]
    {
        let args: Vec<String> = std::env::args().collect();
        match args.get(1).map(String::as_str) {
            Some("perf") => { perf(); return Ok(()); }
            Some("rss") => { rss(&args[2]); return Ok(()); }
            _ => {}
        }
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = Words(line.split_whitespace());
        match words.0.next().unwrap() {
            "create_session_folder" => {
                let text = words.text();
                let is_string = words.flag();
                let kind = words.place();
                let path = words.text();
                let path_string = words.flag();
                let is_absolute = words.flag();
                let trust = words.opt_flag();
                reply(&mut out, selected::create_session_folder(&text, is_string, kind, &path, path_string, is_absolute, trust))?
            }
            "set_session_folder_path" => {
                let id = words.text();
                let kind = words.place();
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                let trust = words.opt_flag();
                writeln!(out, "{}", unit(selected::set_session_folder_path(&id, kind, &path, is_string, is_absolute, trust)))?
            }
            "rename_session_folder" => {
                let id = words.text();
                let text = words.text();
                let is_string = words.flag();
                reply(&mut out, selected::rename_session_folder(&id, &text, is_string))?
            }
            "reorder_session_folders" => {
                let is_array = words.flag();
                let ids = words.list();
                writeln!(out, "{}", bit(selected::reorder_session_folders(is_array, &ids)))?
            }
            "map_imported_folders" => {
                let is_array = words.flag();
                let trust_boolean = words.flag();
                let ids = words.list();
                let paths = words.list();
                let facts = words.numbers();
                let absolute = words.numbers();
                let items: Vec<ImportItem> = ids.into_iter().zip(paths).zip(facts).zip(absolute)
                    .map(|(((id, path), fact), abs)| ImportItem { slot: slot(fact), id, path, absolute: abs == 1 }).collect();
                writeln!(out, "{}", bit(selected::map_imported_folders(is_array, trust_boolean, &items)))?
            }
            "set_project_folders" => {
                let id = words.text();
                let is_array = words.flag();
                let paths = words.list();
                let facts = words.numbers();
                let absolute = words.numbers();
                let items: Vec<FolderItem> = paths.into_iter().zip(facts).zip(absolute)
                    .map(|((path, fact), abs)| FolderItem { slot: slot(fact), path, absolute: abs == 1 }).collect();
                writeln!(out, "{}", bit(selected::set_project_folders(&id, is_array, &items)))?
            }
            "relocate_project" => {
                let id = words.text();
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                let expect = words.opt_value();
                let plan = words.opt_value();
                let trust = words.opt_flag();
                let broad = words.opt_flag();
                let dry_run = words.opt_flag();
                writeln!(out, "{}", bit(selected::relocate_project(&id, &path, is_string, is_absolute, expect, plan, trust, broad, dry_run)))?
            }
            "rename_project" => {
                let id = words.text();
                let name = words.text();
                let is_string = words.flag();
                let expect = words.opt_value();
                let plan = words.opt_value();
                let dry_run = words.opt_flag();
                writeln!(out, "{}", bit(selected::rename_project(&id, &name, is_string, expect, plan, dry_run)))?
            }
            "relocate_session" => {
                let session = words.text();
                let path_kind = words.opt_value();
                let path = words.text();
                let is_absolute = words.flag();
                let no_folder = words.opt_flag();
                let expect_kind = words.opt_value();
                let expect = words.text();
                let expect_absolute = words.flag();
                let project_kind = words.opt_value();
                let project = words.text();
                let undo_kind = words.opt_value();
                let undo = words.text();
                writeln!(out, "{}", bit(selected::relocate_session(&session, path_kind, &path, is_absolute, no_folder, expect_kind, &expect, expect_absolute, project_kind, &project, undo_kind, &undo)))?
            }
            "move_session_folder" => {
                let session = words.text();
                let kind = words.opt_value();
                let id = words.text();
                writeln!(out, "{}", bit(selected::move_session_folder(&session, kind, &id)))?
            }
            "set_session_project" => {
                let session = words.text();
                let kind = words.opt_value();
                let id = words.text();
                writeln!(out, "{}", bit(selected::set_session_project(&session, kind, &id)))?
            }
            "add_project" => {
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                let trust = words.opt_flag();
                writeln!(out, "{}", bit(selected::add_project(&path, is_string, is_absolute, trust)))?
            }
            "set_folder_root" => {
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                writeln!(out, "{}", bit(selected::set_folder_root(&path, is_string, is_absolute)))?
            }
            "inspect_folder_scope" => {
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                writeln!(out, "{}", bit(selected::inspect_folder_scope(&path, is_string, is_absolute)))?
            }
            "folder_status" => {
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                writeln!(out, "{}", bit(selected::folder_status(&path, is_string, is_absolute)))?
            }
            "set_workspace" => {
                let path = words.text();
                let is_string = words.flag();
                writeln!(out, "{}", bit(selected::set_workspace(&path, is_string)))?
            }
            "remove_session_folder" => {
                let id = words.text();
                writeln!(out, "{}", bit(selected::remove_session_folder(&id)))?
            }
            "remove_project" => {
                let id = words.text();
                writeln!(out, "{}", bit(selected::remove_project(&id)))?
            }
            "inspect_imported_folders" => {
                writeln!(out, "{}", bit(selected::inspect_imported_folders()))?
            }
            "list_chat_folder_projects" => {
                writeln!(out, "{}", bit(selected::list_chat_folder_projects()))?
            }
            other => panic!("unknown entry: {other}"),
        }
        assert!(words.0.next().is_none());
    }
    Ok(())
}

#[cfg(pruv)]
const ID: &str = "abcdef00-0000-0000-0000-000000000000";

#[cfg(pruv)]
fn name_input() -> String { format!("{}😀{}", " ".repeat(4096), "\u{3000}".repeat(4096)) }
#[cfg(pruv)]
fn path_input() -> String { format!("/{}", "é".repeat(8191)) }

#[cfg(pruv)]
fn hand_items() -> Vec<hand::ImportItem> {
    (0..100).map(|_| hand::ImportItem { slot: hand::Slot::Object, id: ID.to_owned(), path: "/folder/project".to_owned(), absolute: true }).collect()
}
#[cfg(pruv)]
fn pruv_items() -> Vec<compiled::ImportItem> {
    (0..100).map(|_| compiled::ImportItem { slot: compiled::Slot::Object, id: ID.to_owned(), path: "/folder/project".to_owned(), absolute: true }).collect()
}

// One call's allocation count and peak heap above the live bytes at entry.
#[cfg(pruv)]
fn memory<T>(f: &dyn Fn() -> T) -> (u64, u64) {
    let allocs = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    std::hint::black_box(f());
    (ALLOCS.load(Ordering::Relaxed) - allocs, PEAK.load(Ordering::Relaxed) - live)
}

#[cfg(pruv)]
fn measure<T: PartialEq + std::fmt::Debug>(label: &str, count: usize, hand: &dyn Fn() -> T, pruv: &dyn Fn() -> T) {
    use std::hint::black_box;
    use std::time::Instant;
    assert_eq!(hand(), pruv(), "{label}");
    let mut rounds = [Vec::new(), Vec::new()];
    for round in 0..9 {
        for offset in 0..2 {
            let side = (round + offset) % 2;
            let start = Instant::now();
            for _ in 0..count {
                if side == 0 { black_box(hand()); } else { black_box(pruv()); }
            }
            rounds[side].push(start.elapsed().as_secs_f64());
        }
    }
    for r in &mut rounds { r.sort_by(|a, b| a.total_cmp(b)); }
    let (h, p) = (memory(hand), memory(pruv));
    println!("{label}: {:.2}x hand (median of 9; hand {:.0} ns/call), allocs {}/{}, peak bytes {}/{} (pruv/hand)",
        rounds[1][4] / rounds[0][4], rounds[0][4] * 1e9 / count as f64, p.0, h.0, p.1, h.1);
}

#[cfg(pruv)]
fn perf() {
    use std::hint::black_box;
    let name = name_input();
    let path = path_input();
    let ids = vec![ID.to_owned(); 1000];
    let (hi, pi) = (hand_items(), pruv_items());
    measure("folder_name L", 400,
        &|| match hand::folder_name(black_box(&name), true) { Ok(r) => (r.start, r.end), Err(_) => (0, 0) },
        &|| { let r = compiled::folder_name(black_box(&name), true); (r.range.start as usize, r.range.end as usize) });
    measure("status_path_ok L", 400,
        &|| hand::status_path_ok(black_box(&path), true),
        &|| compiled::status_path_ok(black_box(&path), true));
    measure("reorder_session_folders L", 400,
        &|| hand::reorder_session_folders(true, black_box(&ids)),
        &|| compiled::reorder_session_folders(true, black_box(&ids)));
    measure("remove_project tiny", 100_000,
        &|| hand::remove_project(black_box(ID)),
        &|| compiled::remove_project(black_box(ID)));
    measure("map_imported_folders L", 2_000,
        &|| hand::map_imported_folders(true, true, black_box(&hi)),
        &|| compiled::map_imported_folders(true, true, black_box(&pi)));
}

// Max RSS of one side alone (Linux VmHWM).
#[cfg(pruv)]
fn rss(side: &str) {
    use std::hint::black_box;
    let name = name_input();
    let path = path_input();
    let ids = vec![ID.to_owned(); 1000];
    if side == "hand" {
        let items = hand_items();
        for _ in 0..400 {
            let _ = black_box(hand::folder_name(black_box(&name), true));
            black_box(hand::status_path_ok(black_box(&path), true));
            black_box(hand::reorder_session_folders(true, black_box(&ids)));
            black_box(hand::map_imported_folders(true, true, black_box(&items)));
        }
    } else {
        let items = pruv_items();
        for _ in 0..400 {
            black_box(compiled::folder_name(black_box(&name), true));
            black_box(compiled::status_path_ok(black_box(&path), true));
            black_box(compiled::reorder_session_folders(true, black_box(&ids)));
            black_box(compiled::map_imported_folders(true, true, black_box(&items)));
        }
    }
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let peak = status.lines().find(|l| l.starts_with("VmHWM")).unwrap_or("VmHWM: n/a");
    println!("{side} {peak}");
}
