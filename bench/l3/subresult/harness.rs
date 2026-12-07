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

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> {
    let token = word(p);
    token.strip_prefix('x').map(unhex)
}
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn show_index(v: Option<usize>) -> String { v.map(|i| i.to_string()).unwrap_or_else(|| "-".into()) }
fn indices(v: &[usize]) -> String { v.iter().map(usize::to_string).collect::<Vec<_>>().join(",") }
fn opt_hex(s: Option<String>) -> String { s.as_deref().map(hex).unwrap_or_else(|| "-".into()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn output(s: String) -> String { s }
    pub fn index(s: &Option<usize>) -> Option<usize> { *s }
    pub fn index_out(s: Option<usize>) -> Option<usize> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
    pub fn output(s: PruvOwned<u8>) -> String { s.into_string().unwrap() }
    pub fn index(s: &PruvOption<usize>) -> &PruvOption<usize> { s }
    pub fn index_out(s: PruvOption<usize>) -> Option<usize> {
        match s { PruvOption::None => None, PruvOption::Some(v) => Some(v) }
    }
}
#[cfg(not(llvm))]
use native as abi;

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            macro_rules! read_worktrees {
                () => { $conv::vec(rows(&mut p, |p| rec::Wt {
                    dir: $conv::text(s(p)), source_root: $conv::text(s(p)),
                    prep_root: $conv::option(opt(p).map($conv::text)), project_id: $conv::option(opt(p).map($conv::text)),
                })) };
            }
            macro_rules! read_results {
                () => { $conv::vec(rows(&mut p, |p| rec::DeliveryRow {
                    id: $conv::text(s(p)), open: flag(p), index: num(p), chain_count: num(p),
                    approval: match num(p) { 0 => rec::Approval::Ask, 1 => rec::Approval::Workspace, _ => rec::Approval::Full },
                })) };
            }
            macro_rules! approval_label {
                ($a:expr) => { match $a { rec::Approval::Ask => "Ask", rec::Approval::Workspace => "Workspace", rec::Approval::Full => "Full" } };
            }
            match word(&mut p) {
                "earlier" => {
                    let id = opt(&mut p);
                    let at = opt(&mut p);
                    let turns = $conv::vec(rows(&mut p, |p| rec::TurnRow {
                        id: $conv::text(s(p)),
                        status: match num(p) {
                            0 => rec::TStatus::Running, 1 => rec::TStatus::Completed,
                            2 => rec::TStatus::Failed, _ => rec::TStatus::Stopped,
                        },
                        no_parent_report: flag(p), completed_at: $conv::option(opt(p).map($conv::text)),
                    }));
                    run!(n, $api::unreported_earlier(black_box(&turns), black_box(&id), black_box(&at)),
                         |v| v.as_slice().iter().map(usize::to_string).collect::<Vec<_>>().join(","))
                }
                "rooms" => {
                    let (h, t, l) = (num(&mut p), num(&mut p), num(&mut p));
                    run!(n, $api::result_rooms(black_box(h), black_box(t), black_box(l)),
                         |v: $api::Rooms| format!("{},{}", v.head, v.tail))
                }
                "clip" => {
                    let (part, room, cut) = (s(&mut p), num(&mut p), s(&mut p));
                    run!(n, $api::clip(black_box(&part), black_box(room), black_box(&cut)),
                         |v| hex(&$conv::output(v)))
                }
                "changed" => {
                    let k = match num(&mut p) {
                        0 => $api::Kind::Done, 1 => $api::Kind::Failed,
                        2 => $api::Kind::Stopped, _ => $api::Kind::Unknown,
                    };
                    let worktree = flag(&mut p);
                    let (turn, earlier) = (rows(&mut p, s), rows(&mut p, s));
                    run!(n, $api::changed_paths(black_box(k), black_box(worktree), black_box(&turn), black_box(&earlier)),
                         |v: Vec<String>| v.iter().map(|p| hex(p)).collect::<Vec<_>>().join(","))
                }
                "append" => {
                    let add = num(&mut p);
                    let slots = rows(&mut p, num);
                    run!(n, $api::with_result($conv::vec(slots.clone()), add), |v| indices(v.as_slice()))
                }
                "drop" => {
                    let ids = rows(&mut p, s);
                    let results = $conv::vec(rows(&mut p, |p| rec::CRow {
                        id: $conv::text(s(p)), delivered: flag(p), dropped: flag(p),
                    }));
                    run!(n, $api::drop_results(black_box(&results), black_box(&ids)),
                         |v| v.as_slice().iter().map(|&b| if b {'1'} else {'0'}).collect())
                }
                "hold" => {
                    let ids = rows(&mut p, s);
                    let queue = $conv::vec(rows(&mut p, |p| rec::QRow {
                        id: $conv::text(s(p)), state: rec::QState::Pending,
                        delivery: $conv::vec(rows(p, |p| $conv::text(s(p)))),
                    }));
                    run!(n, $api::hold_for_chain(black_box(&queue), black_box(&ids)),
                         |v| v.as_slice().iter().map(|&b| if b {'1'} else {'0'}).collect())
                }
                "origin" => {
                    let path = s(&mut p);
                    let wts = read_worktrees!();
                    run!(n, $api::origin_path(black_box(&path), black_box(&wts)), |v| hex(&$conv::output(v)))
                }
                "place" => {
                    let req = rec::PlaceReq {
                        has_parent: flag(&mut p), parent_found: flag(&mut p),
                        project_id: $conv::option(opt(&mut p).map($conv::text)),
                        folder_id: $conv::option(opt(&mut p).map($conv::text)), worktree_iso: flag(&mut p),
                    };
                    let parent = rec::ParentRow {
                        folder_id: $conv::option(opt(&mut p).map($conv::text)), folder_known: flag(&mut p),
                        project_id: $conv::option(opt(&mut p).map($conv::text)), project_path: $conv::text(s(&mut p)),
                    };
                    let path = s(&mut p);
                    let found = $conv::option(word(&mut p).parse().ok());
                    let wts = read_worktrees!();
                    let projects = $conv::vec(rows(&mut p, |p| rec::Proj { id: $conv::text(s(p)), path: $conv::text(s(p)) }));
                    run!(n, $api::inherited_place(black_box(&req), black_box(&parent), black_box(&path), black_box(&wts),
                            black_box(&projects), black_box($conv::index(&found))),
                         |v: $api::Place| format!("{},{}", opt_hex(v.project_id), opt_hex(v.folder_id)))
                }
                "parent" => {
                    let [a,b,c,d,e,f] = std::array::from_fn(|_| flag(&mut p));
                    run!(n, $api::parent_link_for(a,b,c,d,e,f), |v| format!("{v:?}"))
                }
                "sections" => {
                    let asked = flag(&mut p);
                    let kind = match num(&mut p) {
                        0 => $api::Kind::Done, 1 => $api::Kind::Failed, 2 => $api::Kind::Stopped, _ => $api::Kind::Unknown,
                    };
                    let changes = num(&mut p);
                    let earlier = flag(&mut p);
                    let queue = $conv::vec(rows(&mut p, |p| rec::QRow {
                        id: $conv::text(String::new()),
                        state: if flag(p) { rec::QState::Held } else { rec::QState::Pending },
                        delivery: $conv::vec(Vec::new()),
                    }));
                    run!(n, $api::result_sections(asked, &queue, kind, changes, earlier), |v|
                        format!("{},{},{},{},{},{},{}", u8::from(v.user_asked), v.held,
                            show_index($conv::index_out(v.first_held)), match v.body { rec::Kind::Done => 0, rec::Kind::Failed => 1, rec::Kind::Stopped => 2, rec::Kind::Unknown => 3 }, v.shown, v.more, u8::from(v.earlier)))
                }
                "delivery_origin" => {
                    let ids = rows(&mut p, s);
                    let results = read_results!();
                    run!(n, $api::delivery_origin(&results, &ids), |v|
                        format!("{},{},{}", show_index($conv::index_out(v.index)), approval_label!(v.approval), v.chain_count))
                }
                "delivery_start" => {
                    let given = $conv::option(word(&mut p).parse().ok());
                    let first = $conv::option(word(&mut p).parse().ok());
                    let unknown = flag(&mut p);
                    let approval = |p: &mut Words| match num(p) { 0 => $api::Approval::Ask, 1 => $api::Approval::Workspace, _ => $api::Approval::Full };
                    let base = approval(&mut p);
                    let restart = flag(&mut p);
                    let session_approval = approval(&mut p);
                    let recorded = approval(&mut p);
                    let held = flag(&mut p);
                    let limit = num(&mut p);
                    let consent = flag(&mut p);
                    let ids = rows(&mut p, s);
                    let results = read_results!();
                    let sources = $conv::vec(rows(&mut p, |p| rec::SourceRow {
                        has_source: flag(p), index: num(p), ai: flag(p), chain_count: num(p),
                        approval: match num(p) { 0 => rec::Approval::Ask, 1 => rec::Approval::Workspace, _ => rec::Approval::Full },
                    }));
                    run!(n, $api::delivery_start($conv::index(&given), $conv::index(&first), unknown, &sources,
                            base, restart, session_approval, recorded, &results, &ids, held, limit, consent),
                        |v| if v.hold { "hold".into() } else { format!("{},{}", show_index($conv::index_out(v.origin)), approval_label!(v.approval)) })
                }
                "owners" => {
                    let ids = rows(&mut p, s);
                    let delegations = $conv::vec(rows(&mut p, |p| rec::DelegationRow {
                        id: $conv::text(s(p)), turn_id: $conv::text(s(p)), direct: flag(p), has_source: flag(p),
                    }));
                    let turns = $conv::vec(rows(&mut p, |p| rec::OwnerRow {id: $conv::text(s(p)), has_source: flag(p)}));
                    run!(n, $api::delegation_owners(&ids, &delegations, &turns), |v|
                        format!("{};{};{}", indices(v.owners.as_slice()), indices(v.directs.as_slice()), u8::from(v.unknown)))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi);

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
