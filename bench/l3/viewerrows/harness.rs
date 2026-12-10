#[allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let c = CUR.fetch_add(layout.size() as u64, Relaxed) + layout.size() as u64;
        PEAK.fetch_max(c, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        if size >= layout.size() {
            let c = CUR.fetch_add((size - layout.size()) as u64, Relaxed) + (size - layout.size()) as u64;
            PEAK.fetch_max(c, Relaxed);
        } else {
            CUR.fetch_sub((layout.size() - size) as u64, Relaxed);
        }
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CUR.fetch_sub(layout.size() as u64, Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}
extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn bit(mask: i64, index: u32) -> bool {
    mask & (1 << index) != 0
}

macro_rules! tab_facts {
    ($m:ident, $mask:expr) => {{
        let mask = $mask;
        $m::TabFacts {
            temp: bit(mask, 0),
            tool: bit(mask, 1),
            source: bit(mask, 2),
            project: bit(mask, 3),
            tab_target: bit(mask, 4),
            outside_more: bit(mask, 5),
            path_nonempty: bit(mask, 6),
            can_jump: bit(mask, 7),
        }
    }};
}

macro_rules! view_facts {
    ($m:ident, $mask:expr) => {{
        let mask = $mask;
        $m::ViewFacts {
            preview_target: bit(mask, 0),
            has_editor: bit(mask, 1),
            editor_is_tab: bit(mask, 2),
            editor_writable: bit(mask, 3),
            editor_dirty: bit(mask, 4),
            save_blocked: bit(mask, 5),
            backend_unavailable: bit(mask, 6),
            restarting: bit(mask, 7),
        }
    }};
}

macro_rules! row_facts {
    ($m:ident, $mask:expr) => {{
        let mask = $mask;
        $m::RowFacts {
            tool: bit(mask, 0),
            source: bit(mask, 1),
            project: bit(mask, 2),
            has_path: bit(mask, 3),
            dirty: bit(mask, 4),
            temp: bit(mask, 5),
        }
    }};
}

macro_rules! mode {
    ($m:ident, $code:expr) => {
        match $code {
            0 => $m::Mode::Preview,
            1 => $m::Mode::Code,
            2 => $m::Mode::Canvas,
            _ => panic!("unknown mode code"),
        }
    };
}

macro_rules! editor_facts {
    ($m:ident, $mask:expr, $modes:expr) => {{
        let mask = $mask;
        let modes = $modes;
        $m::EditorFacts {
            active: bit(mask, 0),
            doc_mode: if bit(mask, 1) { Some(mode!($m, modes[0])) } else { None },
            view_mode: if bit(mask, 2) { Some(mode!($m, modes[1])) } else { None },
            project: bit(mask, 3),
            opens_as_text: bit(mask, 4),
            guess_markdown: bit(mask, 5),
            guess_html: bit(mask, 6),
            tab_mode: if bit(mask, 7) { Some(mode!($m, modes[3])) } else { None },
            guess_mode: mode!($m, modes[2]),
            tool: bit(mask, 8),
            source: bit(mask, 9),
            has_path: bit(mask, 10),
            temp: bit(mask, 11),
            dirty: bit(mask, 12),
            locked: bit(mask, 13),
            has_editor: bit(mask, 14),
            editor_is_tab: bit(mask, 15),
        }
    }};
}

fn fields(values: &[i64]) -> String {
    let mut out = String::new();
    for (i, value) in values.iter().enumerate() {
        if i != 0 { out.push(','); }
        write!(out, "{value}").unwrap();
    }
    out
}

// The protocol rows keep the judge's integer codes; they exist only here.
macro_rules! kind_code {
    ($m:ident, $v:expr) => {
        match $v { $m::TabKind::File => 0i64, $m::TabKind::Tool => 1, $m::TabKind::Source => 2, $m::TabKind::Preview => 3 }
    };
}
macro_rules! label_code {
    ($m:ident, $v:expr) => {
        match $v { $m::Label::Tool => 0i64, $m::Label::ProjectRel => 1, $m::Label::Path => 2, $m::Label::Name => 3 }
    };
}
macro_rules! mode_code {
    ($m:ident, $v:expr) => {
        match $v { $m::Mode::Preview => 0i64, $m::Mode::Code => 1, $m::Mode::Canvas => 2 }
    };
}

macro_rules! info {
    ($m:ident, $output:expr) => {
        match $output {
            Some(r) => {
                let save = match r.save { None => 0, Some(s) => if s.busy { 2 } else { 1 } };
                let (file, target, attach) = match r.file {
                    None => (0, 0, false),
                    Some(f) => (
                        match f.source { $m::FileSource::Files => 1, $m::FileSource::Path => 2 },
                        match f.target { None => 0, Some($m::TargetFrom::Tab) => 1, Some($m::TargetFrom::Workspace) => 2 },
                        f.attach_busy,
                    ),
                };
                fields(&[r.active as i64, r.count as i64, r.temp as i64, r.named as i64, r.jump as i64, r.editor_save as i64, save, file, target, attach as i64])
            }
            None => "-".to_owned(),
        }
    };
}

fn line(output: Option<i64>) -> String {
    output.map_or_else(|| "-".to_owned(), |n| n.to_string())
}

// Lair's -1 (no active tab) is None on the typed side.
fn position(n: i64) -> Option<usize> {
    usize::try_from(n).ok()
}

// Adapt the host buffer to each generated binding before timing the call.
macro_rules! tab_buffer {
    ($lane:ident, $items:expr) => { $items.collect::<Vec<_>>() };
}

macro_rules! case {
    ($m:ident, $op:expr, $args:expr) => {{
        let a = $args;
        match $op {
            "I" => {
                let tab = tab_facts!($m, a[4]);
                let view = view_facts!($m, a[5]);
                let active = position(a[2]);
                let count = a[3] as usize;
                // a negative index names no tab: the host answers None without calling.
                let indexed = match position(a[1]) {
                    Some(index) => $m::viewer_tab_info(a[0] != 0, index, active, count, tab, view),
                    None => None,
                };
                let shown = $m::shown_viewer_info(a[0] != 0, active, count, tab, view);
                format!("{}|{}", info!($m, indexed), info!($m, shown))
            }
            "L" => {
                let first = a[0] != 0;
                let editor_line = if a[1] != 0 && a[5] != 0 { Some(a[2]) } else { None };
                let project_line = if a[3] != 0 { Some(a[4]) } else { None };
                let get = |front| line($m::info_line(front, editor_line, project_line));
                format!("{}|{}", get(first), get(!first))
            }
            "R" => {
                let tabs = tab_buffer!($m, a[1..].iter().map(|&mask| row_facts!($m, mask)));
                let rows = $m::viewer_tab_rows(&tabs, position(a[0]));
                let values: Vec<_> = rows.as_slice().iter().map(|r| fields(&[kind_code!($m, r.kind), label_code!($m, r.label), r.active as i64, r.dirty as i64, r.temp as i64])).collect();
                format!("[{}]", values.join(";"))
            }
            "E" => {
                let r = $m::editor_row_of(editor_facts!($m, a[0], &a[1..5]));
                let abs = match r.abs { None => 0, Some($m::AbsFrom::TabPath) => 1, Some($m::AbsFrom::Joined) => 2 };
                let from = match r.modes_from { None => 0, Some($m::ModesFrom::Doc) => 1, Some($m::ModesFrom::View) => 2, Some($m::ModesFrom::Guess) => 3 };
                fields(&[kind_code!($m, r.kind), label_code!($m, r.label), r.project as i64, abs, mode_code!($m, r.mode), from, r.temp as i64, r.dirty as i64, r.active as i64, r.locked as i64, r.editor as i64])
            }
            _ => panic!("unknown case operation"),
        }
    }};
}

macro_rules! rows_work {
    ($m:ident, $tabs:expr, $calls:expr) => {{
        let mut sum = 0;
        for k in 0..$calls {
            let rows = $m::viewer_tab_rows(black_box($tabs), black_box(Some(k % $tabs.len())));
            sum += kind_code!($m, black_box(rows.as_slice())[k % rows.len()].kind);
        }
        sum
    }};
}

macro_rules! editor_work {
    ($m:ident, $facts:expr, $calls:expr) => {{
        let mut sum = 0;
        for k in 0..$calls {
            let r = $m::editor_row_of(black_box($facts[k % $facts.len()]));
            sum += mode_code!($m, black_box(r).mode);
        }
        sum
    }};
}

fn measure(name: &str, rounds: usize, calls: usize, lane: &str, f: impl Fn() -> i64) {
    black_box(f());
    let mut times = Vec::with_capacity(rounds);
    let a0 = ALLOCS.load(Relaxed);
    let mut peak = 0u64;
    let mut sum = 0;
    for _ in 0..rounds {
        let base = CUR.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        sum = black_box(f());
        times.push(start.elapsed().as_nanos());
        peak = peak.max(PEAK.load(Relaxed) - base);
    }
    let allocs = (ALLOCS.load(Relaxed) - a0) / rounds as u64;
    times.sort_unstable();
    let median = times[rounds / 2];
    println!("{{\"lane\":\"{lane}\",\"n\":\"{name}\",\"median_ns\":{median},\"calls\":{calls},\"ns_per_call\":{:.2},\"allocs_per_round\":{allocs},\"peak_heap_bytes\":{peak},\"check\":{sum}}}",
        median as f64 / calls as f64);
}

// One lane per process (`lane` = hand | pruv) so RSS is per lane; run.py alternates the two.
fn perf(rounds: usize, cell: &str, lane: &str) {
    match cell {
        "M" | "L" => {
            let (n, calls): (i32, usize) = if cell == "M" { (20, 10_000) } else { (10_000, 100) };
            let h: Vec<_> = (0..n).map(|k| row_facts!(hand, i64::from(k) * 37)).collect();
            let p = tab_buffer!(sol, (0..n).map(|k| row_facts!(sol, i64::from(k) * 37)));
            let name = format!("rows_{cell}");
            if lane == "hand" { measure(&name, rounds, calls, lane, || rows_work!(hand, &h, calls)); }
            else { measure(&name, rounds, calls, lane, || rows_work!(sol, &p, calls)); }
        }
        "editor_row" => {
            let calls = 100_000;
            let modes = [0, 2, 1, 0];
            let h: Vec<_> = (0..256).map(|k| editor_facts!(hand, k * 251, &modes)).collect();
            let p: Vec<_> = (0..256).map(|k| editor_facts!(sol, k * 251, &modes)).collect();
            if lane == "hand" { measure(cell, rounds, calls, lane, || editor_work!(hand, h, calls)); }
            else { measure(cell, rounds, calls, lane, || editor_work!(sol, p, calls)); }
        }
        _ => panic!("unknown performance cell"),
    }
    println!("{{\"lane\":\"rss_{lane}\",\"n\":\"{cell}\",\"max_rss_raw\":{}}}", max_rss_raw());
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                let mut tokens = line.split_whitespace();
                let op = tokens.next().unwrap();
                let args: Vec<i64> = tokens.map(|s| s.parse().unwrap()).collect();
                println!("{}\t{}", case!(hand, op, &args), case!(sol, op, &args));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases FILE | perf ROUNDS CELL hand|pruv"),
    }
}
