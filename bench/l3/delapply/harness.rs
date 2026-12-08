#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn bb<T: ?Sized>(x: &T) -> &T { black_box(x) }

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

// Packet words (test harness only): `x`+hex strings, `-` for None, numeric enum codes.
type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn int(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> { word(p).strip_prefix('x').map(unhex) }
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement, PruvText}};
    pub fn text(s: String) -> PruvText { PruvOwned::from_str(&s) }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
}
#[cfg(not(llvm))]
use native as abi;

// rs/llvm element enums are #[repr(i64)] without Copy: read the discriminant in place
macro_rules! disc_native { ($x:expr) => { $x as usize }; }
#[cfg(llvm)]
macro_rules! disc_abi { ($x:expr) => { unsafe { *(&$x as *const _ as *const i64) as usize } }; }
#[cfg(not(llvm))]
macro_rules! disc_abi { ($x:expr) => { $x as usize }; }
macro_rules! optd_native { ($x:expr) => { match &$x { None => "-".to_string(), Some(v) => (*v as usize).to_string() } }; }
macro_rules! optu_native { ($x:expr) => { match &$x { None => "-".to_string(), Some(v) => v.to_string() } }; }
#[cfg(llvm)]
macro_rules! optd_abi { ($x:expr) => { match &$x {
    crate::sol::pruv_elements::PruvOption::None => "-".to_string(),
    crate::sol::pruv_elements::PruvOption::Some(v) => disc_abi!(*v).to_string() } }; }
#[cfg(llvm)]
macro_rules! optu_abi { ($x:expr) => { match &$x {
    crate::sol::pruv_elements::PruvOption::None => "-".to_string(),
    crate::sol::pruv_elements::PruvOption::Some(v) => v.to_string() } }; }
#[cfg(not(llvm))]
macro_rules! optd_abi { ($x:expr) => { optd_native!($x) }; }
#[cfg(not(llvm))]
macro_rules! optu_abi { ($x:expr) => { optu_native!($x) }; }

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident, $optd:ident, $optu:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            macro_rules! act { ($x:expr) => { if $x == 0 { rec::Act::Write } else { rec::Act::Delete } }; }
            macro_rules! res { ($x:expr) => { match $x { 0 => rec::OpResult::Pending, 1 => rec::OpResult::Written, 2 => rec::OpResult::Deleted,
                3 => rec::OpResult::Skipped, _ => rec::OpResult::Failed } }; }
            macro_rules! cur { ($p:expr) => { match num($p) { 0 => rec::CurKind::NoFile, 1 => rec::CurKind::File, 2 => rec::CurKind::Exec,
                3 => rec::CurKind::Link, _ => rec::CurKind::Other } }; }
            macro_rules! wkind { ($p:expr) => { match word($p) { "-" => None, "0" => Some(rec::WKind::File), _ => Some(rec::WKind::Exec) } }; }
            macro_rules! snapref { ($p:expr) => {{
                let t = word($p);
                if t == "-" { $conv::option(None) } else {
                    let kind = match t.parse::<usize>().unwrap() { 0 => rec::SnapKind::File, 1 => rec::SnapKind::Exec, _ => rec::SnapKind::Link };
                    $conv::option(Some(rec::SnapRef { kind, sha: $conv::text(s($p)) }))
                }
            }}; }
            macro_rules! optstr { ($p:expr) => { $conv::option(opt($p).map(|x| $conv::text(x))) }; }
            match word(&mut p) {
                "judge" => {
                    let windows = flag(&mut p);
                    let files = $conv::vec(rows(&mut p, |p| {
                        let kind = match num(p) { 0 => rec::FKind::Added, 1 => rec::FKind::Modified, 2 => rec::FKind::Deleted, _ => rec::FKind::Unknown };
                        let safe = flag(p);
                        let snap_err = flag(p);
                        let cur = cur!(p);
                        let cur_sha = $conv::text(s(p));
                        let base = snapref!(p);
                        let cand = snapref!(p);
                        rec::FileIn { kind, safe, snap_err, cur, cur_sha, base, cand }
                    }));
                    run!(n, $api::judge_items(bb(&files), windows), |v| v.as_slice().iter().map(|r| format!("{},{},{},{}",
                        r.at, $disc!(r.action), $disc!(r.state), $optd!(r.reason))).collect::<Vec<_>>().join(";"))
                }
                w @ ("preview" | "plan") => {
                    let items = $conv::vec(rows(&mut p, |p| {
                        let action = act!(num(p));
                        let state = match num(p) { 0 => rec::JState::Apply, 1 => rec::JState::Same, _ => rec::JState::Conflict };
                        rec::Item { action, state, merged: flag(p) }
                    }));
                    if w == "preview" {
                        run!(n, $api::preview_counts(bb(&items)), |v| format!("{},{},{},{}", v.write, v.remove, v.same, v.conflicts))
                    } else {
                        run!(n, $api::apply_plan(bb(&items)), |v| v.as_slice().iter().map(|r| $disc!(r.act).to_string()).collect::<Vec<_>>().join(","))
                    }
                }
                "bounds" => {
                    let ops = $conv::vec(rows(&mut p, |p| {
                        let has_before = flag(p);
                        let has_after = flag(p);
                        let files = $conv::vec(rows(p, |p| {
                            let path = $conv::text(s(p));
                            let result = res!(num(p));
                            let merged = flag(p);
                            let written_sha = optstr!(p);
                            let written_kind = $conv::option(wkind!(p));
                            rec::OpFile { path, result, merged, written_sha, written_kind }
                        }));
                        rec::Op { has_before, has_after, files }
                    }));
                    run!(n, $api::undo_bounds(bb(&ops)), |v| v.as_slice().iter().map(|r| format!("{},{},{},{}",
                        r.last_op, r.file, $optu!(r.before_op), $disc!(r.act))).collect::<Vec<_>>().join(";"))
                }
                "undo" => {
                    let rows_in = $conv::vec(rows(&mut p, |p| {
                        let act = match num(p) { 0 => rec::UndoAct::FailMergedUnknown, 1 => rec::UndoAct::SkipResultMissing, _ => rec::UndoAct::Restore };
                        let before = match num(p) { 0 => rec::Ans::Existed, 1 => rec::Ans::Absent, _ => rec::Ans::Failed };
                        rec::UndoIn { act, before, written: flag(p), merged: flag(p) }
                    }));
                    run!(n, $api::undo_rows(bb(&rows_in)), |v| v.as_slice().iter().map(|r| format!("{},{},{},{},{}",
                        $disc!(r.result), $disc!(r.action), $optd!(r.reason), $disc!(r.from), u8::from(r.restore))).collect::<Vec<_>>().join(";"))
                }
                "rec" => {
                    let kind = if num(&mut p) == 0 { $api::OpKind::Apply } else { $api::OpKind::Undo };
                    let was_writing = flag(&mut p);
                    let windows = flag(&mut p);
                    let files = $conv::vec(rows(&mut p, |p| {
                        let safe = flag(p);
                        let action = act!(num(p));
                        let merged = flag(p);
                        let has_before = flag(p);
                        let has_after = flag(p);
                        let bound_present = flag(p);
                        let w_sha = optstr!(p);
                        let w_kind = $conv::option(wkind!(p));
                        let read_err = flag(p);
                        let cur = cur!(p);
                        let cur_sha = $conv::text(s(p));
                        let intended = snapref!(p);
                        let original = snapref!(p);
                        let before = snapref!(p);
                        rec::PendFile { safe, action, merged, has_before, has_after, bound_present, w_sha, w_kind, read_err, cur, cur_sha, intended, original, before }
                    }));
                    run!(n, $api::reconcile(kind, was_writing, bb(&files), windows), |v| v.as_slice().iter().map(|r| format!("{}:{}",
                        $disc!(r.result), $disc!(r.reason))).collect::<Vec<_>>().join(";"))
                }
                "totals" => {
                    let files = $conv::vec(rows(&mut p, |p| {
                        let added = int(p);
                        let removed = int(p);
                        rec::FileCh { added, removed, has_added: flag(p), has_removed: flag(p) }
                    }));
                    run!(n, $api::line_totals(bb(&files)), |v| format!("{},{}", v.added, v.removed))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native, disc_native, optd_native, optu_native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi, disc_abi, optd_abi, optu_abi);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi, disc_abi, optd_abi, optu_abi);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let f = if args[1] == "hand" { hand_case } else { sol_case };
        let (answer, time, allocs, peak) = f(&line, n);
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
