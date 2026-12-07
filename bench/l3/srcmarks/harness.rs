#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

const SEP: char = '\u{1f}';

// One lane (hand Rust or the Pruv port) behind the same calls, so one script runner and one set of perf cells serve both.
// Packets live here only: op scripts, the kind code and the string conversion of the llvm owned buffers.
trait Lane {
    type S;
    type Live;
    fn empty() -> Self::S;
    fn live(ids: &[String]) -> Self::Live;
    fn has_any(s: &Self::S) -> bool;
    fn set(s: Self::S, session: &str, attachment: &str, kind: u8, tab: &str, url: &str, title: &str) -> Self::S;
    fn drop(s: Self::S, session: &str, attachment: &str) -> Self::S;
    fn prune(s: Self::S, session: &str, live: &Self::Live) -> Self::S;
    fn prune_closed(s: Self::S, live: &Self::Live) -> Self::S;
    fn tab(s: Self::S, tab: &str, closed: bool, url: &str, title: &str) -> (Self::S, bool);
    fn key(s: &Self::S, session: &str, attachment: &str) -> String;
    // (session, attachment) of the rows in order
    fn rows(s: &Self::S) -> Vec<(String, String)>;
}

struct Hand;
impl Lane for Hand {
    type S = hand::Sources;
    type Live = Vec<String>;
    fn empty() -> Self::S {
        hand::Sources::default()
    }
    fn live(ids: &[String]) -> Self::Live {
        ids.to_vec()
    }
    fn has_any(s: &Self::S) -> bool {
        hand::has_any(s)
    }
    fn set(s: Self::S, session: &str, attachment: &str, kind: u8, tab: &str, url: &str, title: &str) -> Self::S {
        let kind = match kind {
            0 => hand::SourceKind::Tab,
            1 => hand::SourceKind::Selection,
            _ => hand::SourceKind::Pick,
        };
        hand::set_source(s, session, attachment, kind, tab, url, title)
    }
    fn drop(s: Self::S, session: &str, attachment: &str) -> Self::S {
        hand::drop_source(s, session, attachment)
    }
    fn prune(s: Self::S, session: &str, live: &Self::Live) -> Self::S {
        hand::prune_sources(s, session, live)
    }
    fn prune_closed(s: Self::S, live: &Self::Live) -> Self::S {
        hand::prune_closed(s, live)
    }
    fn tab(s: Self::S, tab: &str, closed: bool, url: &str, title: &str) -> (Self::S, bool) {
        let out = hand::tab_change(s, tab, closed, url, title);
        (hand::Sources { rows: out.rows }, out.changed)
    }
    fn key(s: &Self::S, session: &str, attachment: &str) -> String {
        hand::source_key(s, session, attachment)
    }
    fn rows(s: &Self::S) -> Vec<(String, String)> {
        s.rows.iter().map(|r| (r.session.clone(), r.attachment.clone())).collect()
    }
}

struct Sol;

#[cfg(not(pruv_llvm))]
mod lane {
    use super::*;
    pub type S = sol::Sources;
    pub type Live = sol::LiveIds;
    pub fn empty() -> S {
        sol::Sources { rows: Vec::new() }
    }
    pub fn live(ids: &[String]) -> Live {
        sol::LiveIds { ids: ids.to_vec() }
    }
    pub fn kind(k: u8) -> sol::SourceKind {
        match k {
            0 => sol::SourceKind::Tab,
            1 => sol::SourceKind::Selection,
            _ => sol::SourceKind::Pick,
        }
    }
    pub fn tab(s: S, tab: &str, closed: bool, url: &str, title: &str) -> (S, bool) {
        let out = sol::tab_change(s, tab, closed, url, title);
        (sol::Sources { rows: out.rows }, out.changed)
    }
    pub fn key(s: &S, session: &str, attachment: &str) -> String {
        sol::source_key(s, session, attachment)
    }
    pub fn rows(s: &S) -> Vec<(String, String)> {
        s.rows.iter().map(|r| (r.session.clone(), r.attachment.clone())).collect()
    }
}

#[cfg(pruv_llvm)]
mod lane {
    use super::*;
    use sol::pruv_elements as el;
    use sol::pruv_owned::PruvOwned;
    pub type S = el::Sources;
    pub type Live = el::LiveIds;
    pub fn empty() -> S {
        el::Sources { rows: PruvOwned::with_capacity(0) }
    }
    pub fn live(ids: &[String]) -> Live {
        let mut list = PruvOwned::with_capacity(ids.len());
        for id in ids {
            list.push(PruvOwned::from_str(id));
        }
        el::LiveIds { ids: list }
    }
    pub fn kind(k: u8) -> sol::SourceKind {
        match k {
            0 => sol::SourceKind::Tab,
            1 => sol::SourceKind::Selection,
            _ => sol::SourceKind::Pick,
        }
    }
    pub fn tab(s: S, tab: &str, closed: bool, url: &str, title: &str) -> (S, bool) {
        let out = sol::tab_change(s, tab, closed, url, title);
        (el::Sources { rows: out.rows }, out.changed)
    }
    pub fn key(s: &S, session: &str, attachment: &str) -> String {
        sol::source_key(s, session, attachment).into_string().unwrap()
    }
    pub fn rows(s: &S) -> Vec<(String, String)> {
        let text = |b: &PruvOwned<u8>| String::from_utf8(b.as_slice().to_vec()).unwrap();
        s.rows.as_slice().iter().map(|r| (text(&r.session), text(&r.attachment))).collect()
    }
}

impl Lane for Sol {
    type S = lane::S;
    type Live = lane::Live;
    fn empty() -> Self::S {
        lane::empty()
    }
    fn live(ids: &[String]) -> Self::Live {
        lane::live(ids)
    }
    fn has_any(s: &Self::S) -> bool {
        sol::has_any(s)
    }
    fn set(s: Self::S, session: &str, attachment: &str, kind: u8, tab: &str, url: &str, title: &str) -> Self::S {
        sol::set_source(s, session, attachment, lane::kind(kind), tab, url, title)
    }
    fn drop(s: Self::S, session: &str, attachment: &str) -> Self::S {
        sol::drop_source(s, session, attachment)
    }
    fn prune(s: Self::S, session: &str, live: &Self::Live) -> Self::S {
        sol::prune_sources(s, session, live)
    }
    fn prune_closed(s: Self::S, live: &Self::Live) -> Self::S {
        sol::prune_closed(s, live)
    }
    fn tab(s: Self::S, tab: &str, closed: bool, url: &str, title: &str) -> (Self::S, bool) {
        lane::tab(s, tab, closed, url, title)
    }
    fn key(s: &Self::S, session: &str, attachment: &str) -> String {
        lane::key(s, session, attachment)
    }
    fn rows(s: &Self::S) -> Vec<(String, String)> {
        lane::rows(s)
    }
}

// One op of a script. Text tokens carry a leading 's' so an empty text survives the tab split.
enum Op {
    Set(String, String, u8, String, String, String),
    Drop(String, String),
    Prune(String, Vec<String>),
    PruneClosed(Vec<String>),
    Tab(String, bool, String, String),
    Key(String, String),
}

fn text<'a>(fields: &mut impl Iterator<Item = &'a str>) -> String {
    fields.next().unwrap()[1..].to_owned()
}

fn texts<'a>(fields: &mut impl Iterator<Item = &'a str>) -> Vec<String> {
    let n: usize = fields.next().unwrap().parse().unwrap();
    (0..n).map(|_| text(fields)).collect()
}

fn parse(line: &str) -> Vec<Op> {
    let mut fields = line.split('\t');
    let n: usize = fields.next().unwrap().parse().unwrap();
    let mut ops = Vec::with_capacity(n);
    for _ in 0..n {
        let op = match fields.next().unwrap() {
            "S" => {
                let (session, attachment) = (text(&mut fields), text(&mut fields));
                let kind: u8 = fields.next().unwrap().parse().unwrap();
                Op::Set(session, attachment, kind, text(&mut fields), text(&mut fields), text(&mut fields))
            }
            "D" => Op::Drop(text(&mut fields), text(&mut fields)),
            "P" => Op::Prune(text(&mut fields), texts(&mut fields)),
            "C" => Op::PruneClosed(texts(&mut fields)),
            "T" => {
                let tab = text(&mut fields);
                let closed = fields.next().unwrap() == "1";
                Op::Tab(tab, closed, text(&mut fields), text(&mut fields))
            }
            "K" => Op::Key(text(&mut fields), text(&mut fields)),
            op => panic!("unknown op {op}"),
        };
        ops.push(op);
    }
    assert!(fields.next().is_none());
    ops
}

fn run_script<L: Lane>(ops: &[Op]) -> String {
    let mut s = L::empty();
    let mut out: Vec<String> = Vec::new();
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut sessions: Vec<String> = Vec::new();
    let mut note = |pairs: &mut Vec<(String, String)>, session: &str, attachment: &str| {
        if !pairs.iter().any(|(a, b)| a == session && b == attachment) {
            pairs.push((session.to_owned(), attachment.to_owned()));
        }
    };
    for op in ops {
        match op {
            Op::Set(session, attachment, kind, tab, url, title) => {
                note(&mut pairs, session, attachment);
                if !sessions.contains(session) {
                    sessions.push(session.clone());
                }
                s = L::set(s, session, attachment, *kind, tab, url, title);
            }
            Op::Drop(session, attachment) => {
                note(&mut pairs, session, attachment);
                s = L::drop(s, session, attachment);
            }
            Op::Prune(session, live) => s = L::prune(s, session, &L::live(live)),
            Op::PruneClosed(live) => s = L::prune_closed(s, &L::live(live)),
            Op::Tab(tab, closed, url, title) => {
                let (next, changed) = L::tab(s, tab, *closed, url, title);
                s = next;
                out.push(format!("T{}", u8::from(changed)));
            }
            Op::Key(session, attachment) => {
                note(&mut pairs, session, attachment);
                out.push(format!("K{}", L::key(&s, session, attachment)));
            }
        }
        out.push(format!("H{}", u8::from(L::has_any(&s))));
    }
    let rows = L::rows(&s);
    for session in &sessions {
        let ids: Vec<&str> = rows.iter().filter(|(a, _)| a == session).map(|(_, b)| b.as_str()).collect();
        out.push(format!("O{}", ids.join(",")));
    }
    let mut count = 0;
    for (session, attachment) in &pairs {
        let key = L::key(&s, session, attachment);
        count += usize::from(!key.is_empty());
        out.push(format!("K{key}"));
    }
    assert_eq!(count, rows.len(), "row count differs from the keyed rows");
    out.push(format!("N{count}"));
    out.join(&SEP.to_string())
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

// `setup` builds the table outside the timed region (and outside the allocation count); `operation` is the timed step.
fn measure<T>(rounds: usize, repetitions: usize, mut setup: impl FnMut() -> T, mut operation: impl FnMut(&mut T, usize) -> u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        let mut state = setup();
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(&mut state, black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
        black_box(&state);
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}

fn ids(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}{i}")).collect()
}

// `sessions` sessions of `per` attachments each; row i is a copy of tab `i % tabs` (every seventh row is a selection).
fn build<L: Lane>(sessions: usize, per: usize, tabs: usize) -> Option<L::S> {
    let (session_names, attachment_names) = (ids("session-", sessions), ids("attachment-", per));
    let (tab_names, urls, titles) = (ids("tab-", tabs), ids("https://example.test/", tabs), ids("Title ", tabs));
    let mut s = L::empty();
    for a in 0..per {
        for k in 0..sessions {
            let i = k * per + a;
            s = L::set(s, &session_names[k], &attachment_names[a], u8::from(i % 7 == 0), &tab_names[i % tabs], &urls[i % tabs], &titles[i % tabs]);
        }
    }
    Some(s)
}

// Cells (names, ids and urls are built before the timed region; the table is built per round and not counted):
//   set_source    replace a row in a 2000-row table (20 sessions x 100)
//   set_grow      2000 new rows into an empty table
//   prune_sources one session of 100 rows against a 100-id live list (nothing dropped), 2000 rows total
//   prune_move    drop the first row of session 0 (all later rows move up), then put it back at the end
//   tab_change    2000 rows, 50 rows per tab; tab_change_few: 50 rows, 1 row per tab
//   prune_closed  200 rows (20 sessions x 10), all live
//   source_key    20 rows
fn perf_lane<L: Lane>(cell: &str, rounds: usize) {
    // PRUV_PER = attachments per session (default 100, so 2000 rows); rs/llvm needs a smaller table (GAPS LMAPRV-P1).
    let per: usize = std::env::var("PRUV_PER").ok().map_or(100, |v| v.parse().unwrap());
    let sessions = ids("session-", 20);
    let attachments = ids("attachment-", 2000);
    let tabs = ids("tab-", 50);
    let urls = ids("https://example.test/", 50);
    let titles = ids("Title ", 50);
    match cell {
        "set_source" => measure(
            rounds,
            2_000,
            || build::<L>(20, per, 40),
            |s, i| {
                let table = s.take().unwrap();
                let next = L::set(table, &sessions[i % 20], &attachments[(i * 7) % per], 0, &tabs[i % 40], "https://example.test/new", "New title");
                let any = L::has_any(&next);
                *s = Some(next);
                u64::from(any)
            },
        ),
        "set_grow" => measure(
            rounds,
            2_000,
            || Some(L::empty()),
            |s, i| {
                let table = s.take().unwrap();
                *s = Some(L::set(table, &sessions[i % 20], &attachments[i], 0, &tabs[i % 40], "https://example.test/new", "New title"));
                i as u64
            },
        ),
        "prune_sources" => {
            let live_ids = ids("attachment-", per);
            measure(
                rounds,
                500,
                || build::<L>(20, per, 40),
                |s, i| {
                    let table = s.take().unwrap();
                    let next = L::prune(table, &sessions[i % 20], &L::live(&live_ids));
                    let any = L::has_any(&next);
                    *s = Some(next);
                    u64::from(any)
                },
            )
        }
        "prune_move" => {
            let live_ids = ids("attachment-", per).split_off(1);
            measure(
                rounds,
                200,
                || build::<L>(20, per, 40),
                |s, i| {
                    let table = s.take().unwrap();
                    let table = L::prune(table, "session-0", &L::live(&live_ids));
                    *s = Some(L::set(table, "session-0", "attachment-0", 0, "tab-0", "https://example.test/0", "Title 0"));
                    i as u64
                },
            )
        }
        "tab_change" => measure(
            rounds,
            20_000,
            || build::<L>(20, per, 50),
            |s, i| {
                let table = s.take().unwrap();
                let url = if i % 3 == 0 { &urls[i % 50] } else { "https://example.test/moved" };
                let (next, changed) = L::tab(table, &tabs[i % 50], i % 997 == 0, url, &titles[i % 50]);
                *s = Some(next);
                u64::from(changed)
            },
        ),
        "tab_change_few" => measure(
            rounds,
            200_000,
            || build::<L>(2, 25, 50),
            |s, i| {
                let table = s.take().unwrap();
                let url = if i % 2 == 0 { "https://example.test/a" } else { "https://example.test/b" };
                let (next, changed) = L::tab(table, &tabs[i % 50], false, url, "t");
                *s = Some(next);
                u64::from(changed)
            },
        ),
        "prune_closed" => {
            let live_ids = ids("session-", 20);
            measure(
                rounds,
                20_000,
                || build::<L>(20, 10, 40),
                |s, i| {
                    let table = s.take().unwrap();
                    *s = Some(L::prune_closed(table, &L::live(&live_ids)));
                    i as u64
                },
            )
        }
        "source_key" => measure(
            rounds,
            500_000,
            || build::<L>(2, 10, 5),
            |s, i| L::key(s.as_ref().unwrap(), &sessions[i % 2], &attachments[i % 10]).len() as u64,
        ),
        _ => panic!("unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let ops = parse(&line.unwrap());
                println!("{}\t{}", run_script::<Hand>(&ops), run_script::<Sol>(&ops));
            }
        }
        "perf" => {
            let rounds = args[4].parse().unwrap();
            if args[3] == "hand" { perf_lane::<Hand>(&args[2], rounds) } else { perf_lane::<Sol>(&args[2], rounds) }
        }
        _ => panic!("expected cases or perf"),
    }
}
