// `hand|pruv <wire file>` prints the `{:?}` of every reader result; `perf <rounds>` times the cells and counts
// allocations and peak live bytes; `rss <hand|pruv> <cell>` prints the max RSS of one cell's lane.
// Wire tokens: a TextField is `a` (absent), `t<hex>`, `n` (null) or `o`; a NumField `a`, `i<int>` or `o`; a FlagField
// `a`, `t`, `f` or `o`; a list shape `a`, `x` (not an array) or `y` followed by the count and items.
#![allow(dead_code)]
#[path = "hand/migratein.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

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

type Wire<'a> = std::str::SplitWhitespace<'a>;

fn word<'a>(w: &mut Wire<'a>) -> &'a str { w.next().unwrap() }
fn count(w: &mut Wire) -> usize { word(w).parse().unwrap() }
fn unhex(h: &str) -> String {
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}

// Everything whose types come from one lane's module. `$extra` holds the three entries whose parameters differ.
macro_rules! lane {
    ($name:ident, $m:ident, { $($extra:tt)* }) => {
        mod $name {
            use super::*;
            use super::$m as m;

            pub fn text(w: &mut Wire) -> m::TextField {
                let t = word(w);
                match &t[..1] {
                    "a" => m::TextField::Absent,
                    "n" => m::TextField::Null,
                    "t" => m::TextField::Text(unhex(&t[1..])),
                    _ => m::TextField::Other,
                }
            }
            fn num(w: &mut Wire) -> m::NumField {
                let t = word(w);
                match &t[..1] {
                    "a" => m::NumField::Absent,
                    "i" => m::NumField::Int(t[1..].parse().unwrap()),
                    _ => m::NumField::Other,
                }
            }
            fn flag(w: &mut Wire) -> m::FlagField {
                match word(w) {
                    "a" => m::FlagField::Absent,
                    "t" => m::FlagField::True,
                    "f" => m::FlagField::False,
                    _ => m::FlagField::Other,
                }
            }
            fn shape(w: &mut Wire) -> m::ListShape {
                match word(w) {
                    "a" => m::ListShape::Absent,
                    "y" => m::ListShape::Array,
                    _ => m::ListShape::NotArray,
                }
            }
            fn value(field: &m::TextField) -> &str {
                match field { m::TextField::Text(v) => v, _ => "" }
            }
            // A list of strings; a non-string element is the empty string (every key schema asks for one unit or more).
            fn strings(w: &mut Wire) -> Vec<String> {
                (0..count(w)).map(|_| value(&text(w)).to_string()).collect()
            }
            fn paths(w: &mut Wire) -> Vec<m::PathItem> {
                (0..count(w)).map(|_| m::PathItem { value: text(w), absolute: word(w) == "1" }).collect()
            }
            fn items(w: &mut Wire) -> Vec<m::MemoryItem> {
                (0..count(w)).map(|_| {
                    let key = text(w);
                    let scope = m::scope_of(value(&text(w)));
                    m::MemoryItem { key, scope, project: text(w), text: text(w), confirm: flag(w) }
                }).collect()
            }

            $($extra)*

            pub fn case(line: &str) -> String {
                let w = &mut line.split_whitespace();
                let op = word(w);
                let out = match op {
                    "schema:thread" => { let s = text(w); let t = text(w); format!("{:?}", m::thread_ok(&s, &t)) }
                    "schema:rule_key" => format!("{:?}", m::rule_key_ok(&text(w))),
                    "schema:archive_source_id" => format!("{:?}", m::archive_source_id_ok(&text(w))),
                    "scan-start" => format!("{:?}", m::scan_start()),
                    "scan-read" => { let id = text(w); format!("{:?}", m::scan_read(&id, num(w))) }
                    "scan-continue" => format!("{:?}", m::scan_continue(&text(w))),
                    "scan-cancel" => format!("{:?}", m::scan_cancel(&text(w))),
                    "scan-main" => { let id = text(w); format!("{:?}", m::scan_main(&id, num(w))) }
                    "work-threads" => { let id = text(w); let row = text(w); format!("{:?}", m::work_threads(&id, &row, num(w))) }
                    "work-checkup" => { let id = text(w); format!("{:?}", m::work_checkup(&id, &text(w))) }
                    "work-rule" => { let id = text(w); let row = text(w); let key = text(w); format!("{:?}", m::work_rule(&id, &row, &key, num(w))) }
                    "mcp-scan" => { let id = text(w); format!("{:?}", m::mcp_scan(&id, &text(w))) }
                    "mcp-import" => { let id = text(w); let row = text(w); let s = shape(w); format!("{:?}", m::mcp_import(&id, &row, s, &strings(w))) }
                    "rules-scan" => { let id = text(w); format!("{:?}", m::rules_scan(&id, &text(w))) }
                    "rules-preview" => { let id = text(w); let row = text(w); format!("{:?}", m::rules_preview(&id, &row, &text(w))) }
                    "rules-apply" => rules_apply(w),
                    "memory-scan" => { let id = text(w); let row = text(w); format!("{:?}", m::memory_scan(&id, &row, num(w))) }
                    "memory-paste" => { let app = text(w); let body = text(w); format!("{:?}", m::memory_paste(&app, &body, num(w))) }
                    "memory-apply" => memory_apply(w),
                    "archive-sources" => format!("{:?}", m::archive_sources(num(w))),
                    "archive-conversations" => { let o = num(w); format!("{:?}", m::archive_conversations(o, &text(w))) }
                    "archive-read" => { let c = num(w); let o = num(w); format!("{:?}", m::archive_read(c, o, num(w))) }
                    "archive-import" => { let s = shape(w); format!("{:?}", m::archive_import(s, &paths(w))) }
                    "archive-resume" => format!("{:?}", m::archive_resume(&text(w))),
                    "archive-delete" => format!("{:?}", m::archive_delete(&text(w))),
                    "archive-stop" => format!("{:?}", m::archive_stop()),
                    "work-run" => work_run(w),
                    "first-work" => { let id = text(w); format!("{:?}", m::first_work(&id, &text(w))) }
                    "suggest-add" => { let s = shape(w); format!("{:?}", m::suggest_add(s, &paths(w))) }
                    "run-read" => { let id = text(w); format!("{:?}", m::run_read(&id, num(w))) }
                    "run-cancel" => format!("{:?}", m::run_cancel(&text(w))),
                    "undo-preview" => { let id = text(w); format!("{:?}", m::undo_preview(&id, num(w))) }
                    "undo-run" => format!("{:?}", m::undo_run(&text(w))),
                    "history" => format!("{:?}", m::history(num(w))),
                    "import-summary-preview" => format!("{:?}", m::import_summary_preview(&text(w))),
                    "import-summary-start" => {
                        let f: Vec<m::TextField> = (0..6).map(|_| text(w)).collect();
                        format!("{:?}", m::import_summary_start(&f[0], &f[1], &f[2], &f[3], &f[4], &f[5]))
                    }
                    "import-summary-decide" => {
                        let f: Vec<m::TextField> = (0..5).map(|_| text(w)).collect();
                        format!("{:?}", m::import_summary_decide(&f[0], &f[1], &f[2], &f[3], &f[4]))
                    }
                    "import-card-folder" => format!("{:?}", m::import_card_folder(&text(w))),
                    _ => panic!("unrecognized operation {op}"),
                };
                assert!(w.next().is_none(), "extra fields for {op}");
                out
            }

            fn field(s: &str) -> m::TextField { m::TextField::Text(s.to_string()) }

            // One perf cell: prepares its inputs, then returns the number of accepted calls out of `n`.
            pub fn cell(name: &str, n: usize, timed: &mut dyn FnMut(&dyn Fn(usize) -> bool, usize) -> usize) -> usize {
                let id = [field(&"i".repeat(64)), field(&"i".repeat(65))];
                let row = field(&"r".repeat(32));
                match name {
                    "thread list M" | "thread list L" => {
                        let len = if name == "thread list M" { 50 } else { 100 };
                        let inputs = [thread_input(len, 256), thread_input(len, 257)];
                        timed(&|i| run_threads(black_box(&id[0]), black_box(&inputs[i % 2])), n)
                    }
                    "rules apply M" => {
                        let keys = vec!["k".repeat(1200); 30];
                        let engines = rules_engines();
                        timed(&|i| run_rules(black_box(&id[i % 2]), &row, black_box(&keys), black_box(&engines)), n)
                    }
                    "scan continue tiny" => timed(&|i| m::scan_continue(black_box(&id[i % 2])).is_ok(), n),
                    "memory apply M" => {
                        let list = |last: usize| -> Vec<m::MemoryItem> {
                            (0..30).map(|k| m::MemoryItem {
                                key: field(&"k".repeat(if k == 29 { last } else { 64 })),
                                scope: Some(m::Scope::Project), project: field("project"), text: field(&"t".repeat(200)),
                                confirm: m::FlagField::True,
                            }).collect()
                        };
                        let inputs = [list(1200), list(1201)];
                        let source = row_source(&id[0], &row);
                        timed(&|i| run_memory(black_box(&source), black_box(&inputs[i % 2])), n)
                    }
                    "archive import L" => {
                        let list = |absolute: bool| -> Vec<m::PathItem> {
                            (0..1000).map(|k| m::PathItem { value: field(&format!("/archive/export-{k:04}.zip")), absolute: k != 999 || absolute }).collect()
                        };
                        let inputs = [list(true), list(false)];
                        timed(&|i| m::archive_import(m::ListShape::Array, black_box(&inputs[i % 2])).is_ok(), n)
                    }
                    _ => panic!("unrecognized cell {name}"),
                }
            }
        }
    };
}

lane!(hand_lane, hand, {
    pub fn rules_apply(w: &mut Wire) -> String {
        let id = text(w); let row = text(w); let s = shape(w); let keys = strings(w);
        let engines = match word(w) {
            "a" => m::CommonEngines::Absent,
            "o" => m::CommonEngines::Other,
            _ => {
                let list: Vec<Option<m::CommonEngine>> = (0..count(w)).map(|_| m::common_engine_of(value(&text(w)))).collect();
                match list.into_iter().collect::<Option<Vec<_>>>() { Some(l) => m::CommonEngines::Listed(l), None => m::CommonEngines::Other }
            }
        };
        format!("{:?}", m::rules_apply(&id, &row, s, &keys, &engines))
    }
    pub fn memory_apply(w: &mut Wire) -> String {
        let kind = m::source_kind_of(value(&text(w)));
        let id = text(w); let row = text(w); let app = m::paste_app_of(value(&text(w))); let body = text(w);
        let source = match kind {
            Some(m::SourceKind::Row) => m::MemorySource::Row(id, row),
            Some(m::SourceKind::Paste) => m::MemorySource::Paste(app, body),
            None => m::MemorySource::Other,
        };
        let s = shape(w);
        format!("{:?}", m::memory_apply(&source, s, &items(w)))
    }
    pub fn work_run(w: &mut Wire) -> String {
        let id = text(w); let s = shape(w);
        let rows: Vec<m::Row> = (0..count(w)).map(|_| {
            let row_id = text(w);
            let threads = match word(w) {
                "a" => m::RowThreads::Absent,
                "o" => m::RowThreads::Other,
                _ => m::RowThreads::Listed((0..count(w)).map(|_| m::Thread { source: text(w), thread: text(w) }).collect()),
            };
            m::Row { row_id, threads }
        }).collect();
        format!("{:?}", m::work_run(&id, s, &rows))
    }
    pub fn thread_input(len: usize, last: usize) -> Vec<m::Row> {
        let mut threads = vec![m::Thread { source: field(&"s".repeat(128)), thread: field(&"t".repeat(256)) }; len];
        threads[len - 1].thread = field(&"t".repeat(last));
        vec![m::Row { row_id: field("row"), threads: m::RowThreads::Listed(threads) }]
    }
    pub fn run_threads(id: &m::TextField, rows: &Vec<m::Row>) -> bool { m::work_run(id, m::ListShape::Array, rows).is_ok() }
    pub fn rules_engines() -> m::CommonEngines { m::CommonEngines::Listed(vec![m::CommonEngine::Claude, m::CommonEngine::Codex]) }
    pub fn run_rules(id: &m::TextField, row: &m::TextField, keys: &Vec<String>, engines: &m::CommonEngines) -> bool {
        m::rules_apply(id, row, m::ListShape::Array, keys, engines).is_ok()
    }
    pub fn row_source(id: &m::TextField, row: &m::TextField) -> m::MemorySource { m::MemorySource::Row(id.clone(), row.clone()) }
    pub fn run_memory(source: &m::MemorySource, items: &Vec<m::MemoryItem>) -> bool { m::memory_apply(source, m::ListShape::Array, items).is_ok() }
});

#[cfg(not(hand_only))]
lane!(pruv_lane, pruv, {
    pub fn rules_apply(w: &mut Wire) -> String {
        let id = text(w); let row = text(w); let s = shape(w); let keys = strings(w);
        let mut engines = Vec::new();
        let engines_shape = match word(w) {
            "a" => m::EnginesShape::Absent,
            "o" => m::EnginesShape::Other,
            _ => {
                let list: Vec<Option<m::CommonEngine>> = (0..count(w)).map(|_| m::common_engine_of(value(&text(w)))).collect();
                match list.into_iter().collect::<Option<Vec<_>>>() { Some(l) => { engines = l; m::EnginesShape::Listed } None => m::EnginesShape::Other }
            }
        };
        format!("{:?}", m::rules_apply(&id, &row, s, &keys, engines_shape, &engines))
    }
    pub fn memory_apply(w: &mut Wire) -> String {
        let kind = m::source_kind_of(value(&text(w)));
        let id = text(w); let row = text(w); let app = m::paste_app_of(value(&text(w))); let body = text(w);
        let s = shape(w);
        format!("{:?}", m::memory_apply(kind, &id, &row, app, &body, s, &items(w)))
    }
    pub fn work_run(w: &mut Wire) -> String {
        let id = text(w); let s = shape(w);
        let mut threads = Vec::new();
        let rows: Vec<m::Row> = (0..count(w)).map(|_| {
            let row_id = text(w);
            let list = match word(w) {
                "a" => m::ThreadList::Absent,
                "o" => m::ThreadList::Other,
                _ => {
                    let n = count(w);
                    for _ in 0..n { threads.push(m::Thread { source: text(w), thread: text(w) }); }
                    m::ThreadList::Listed(n)
                }
            };
            m::Row { row_id, threads: list }
        }).collect();
        format!("{:?}", m::work_run(&id, s, &rows, &threads))
    }
    pub fn thread_input(len: usize, last: usize) -> (Vec<m::Row>, Vec<m::Thread>) {
        let mut threads = vec![m::Thread { source: field(&"s".repeat(128)), thread: field(&"t".repeat(256)) }; len];
        threads[len - 1].thread = field(&"t".repeat(last));
        (vec![m::Row { row_id: field("row"), threads: m::ThreadList::Listed(len) }], threads)
    }
    pub fn run_threads(id: &m::TextField, input: &(Vec<m::Row>, Vec<m::Thread>)) -> bool {
        m::work_run(id, m::ListShape::Array, &input.0, &input.1).is_ok()
    }
    pub fn rules_engines() -> Vec<m::CommonEngine> { vec![m::CommonEngine::Claude, m::CommonEngine::Codex] }
    pub fn run_rules(id: &m::TextField, row: &m::TextField, keys: &Vec<String>, engines: &Vec<m::CommonEngine>) -> bool {
        m::rules_apply(id, row, m::ListShape::Array, keys, m::EnginesShape::Listed, engines).is_ok()
    }
    pub fn row_source(id: &m::TextField, row: &m::TextField) -> (m::TextField, m::TextField) { (id.clone(), row.clone()) }
    pub fn run_memory(source: &(m::TextField, m::TextField), items: &Vec<m::MemoryItem>) -> bool {
        let none = m::TextField::Absent;
        m::memory_apply(Some(m::SourceKind::Row), &source.0, &source.1, None, &none, m::ListShape::Array, items).is_ok()
    }
});

const CELLS: [(&str, usize); 6] = [
    ("thread list M", 200_000), ("thread list L", 100_000), ("rules apply M", 100_000),
    ("scan continue tiny", 5_000_000), ("memory apply M", 200_000), ("archive import L", 10_000),
];

#[cfg(not(hand_only))]
fn timed_run(pruv_side: bool, name: &str, n: usize) -> (f64, usize, u64, u64) {
    let mut seconds = 0.0;
    let (mut allocs, mut peak) = (0, 0);
    let mut timed = |call: &dyn Fn(usize) -> bool, n: usize| {
        let before = ALLOCS.load(Ordering::Relaxed);
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let start = Instant::now();
        let mut accepted = 0;
        for i in 0..n { accepted += black_box(call(i)) as usize; }
        seconds = start.elapsed().as_secs_f64();
        allocs = ALLOCS.load(Ordering::Relaxed) - before;
        peak = PEAK.load(Ordering::Relaxed) - base;
        accepted
    };
    let accepted = if pruv_side { pruv_lane::cell(name, n, &mut timed) } else { hand_lane::cell(name, n, &mut timed) };
    (seconds, accepted, allocs, peak)
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    for (name, n) in CELLS {
        let mut ratios = Vec::with_capacity(rounds);
        let mut memory = String::new();
        let mut hand_seconds = Vec::new();
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                let h = timed_run(false, name, n);
                (h, timed_run(true, name, n))
            } else {
                let p = timed_run(true, name, n);
                (timed_run(false, name, n), p)
            };
            assert_eq!(h.1, p.1);
            assert_eq!(h.1, n / 2, "{name}: half of the calls are accepted");
            ratios.push(p.0 / h.0);
            hand_seconds.push(h.0);
            memory = format!("allocs hand {} pruv {}, peak bytes hand {} pruv {}", h.2, p.2, h.3, p.3);
        }
        ratios.sort_by(f64::total_cmp);
        hand_seconds.sort_by(f64::total_cmp);
        let median = (ratios[(rounds - 1) / 2] + ratios[rounds / 2]) / 2.0;
        println!("{name}: {median:.3}x Pruv/hand (range {:.3}-{:.3}, hand {:.1} ns/call); {memory}",
            ratios[0], ratios[rounds - 1], hand_seconds[rounds / 2] * 1e9 / n as f64);
    }
}

#[repr(C)]
struct Usage { times: [i64; 4], maxrss: i64, rest: [i64; 13] }
extern "C" { fn getrusage(who: i32, usage: *mut Usage) -> i32; }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args[0].as_str() {
        #[cfg(not(hand_only))]
        "perf" => perf(args[1].parse().unwrap()),
        #[cfg(not(hand_only))]
        "rss" => {
            let (name, n) = *CELLS.iter().find(|c| c.0 == args[2]).unwrap();
            timed_run(args[1] == "pruv", name, n / 10);
            let mut usage = Usage { times: [0; 4], maxrss: 0, rest: [0; 13] };
            assert_eq!(unsafe { getrusage(0, &mut usage) }, 0);
            println!("{}", usage.maxrss);
        }
        "hand" => for line in std::fs::read_to_string(&args[1]).unwrap().lines() { println!("{}", hand_lane::case(line)); },
        #[cfg(not(hand_only))]
        "pruv" => for line in std::fs::read_to_string(&args[1]).unwrap().lines() { println!("{}", pruv_lane::case(line)); },
        _ => panic!("unrecognized mode"),
    }
}
