#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const REASONS: [&str; 11] = ["other-session", "shared", "later", "mixed", "unconfirmed", "outside", "changed", "overlap", "broken", "branch-excluded", "unknown"];

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

type It<'a> = std::str::SplitAsciiWhitespace<'a>;

fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn option(field: &str) -> Option<String> { (field != "-").then(|| decode(field)) }
fn flag(field: &str) -> bool { match field { "1" => true, "0" => false, _ => panic!("bad flag {field}") } }
fn num(f: &mut It) -> i64 { take(f).parse().unwrap() }
fn list<T>(f: &mut It, mut each: impl FnMut(&mut It) -> T) -> Vec<T> {
    let n: usize = take(f).parse().unwrap();
    (0..n).map(|_| each(f)).collect()
}
fn texts(f: &mut It) -> Vec<String> { list(f, |f| decode(take(f))) }

#[derive(Clone)]
struct RecN {
    id: String, prev: Option<String>, owner: i64, stage: i64, session_id: String, turn_id: String, op_id: Option<String>,
    made: Option<String>, broken: bool, overflow: bool, mixed: bool, unconfirmed: bool, interleaved: bool, peers_overflow: bool,
    slot_overflow: bool, changes: Vec<(String, bool)>, peers: Vec<String>, concurrent: Vec<String>,
}
#[derive(Clone)]
struct LinkN { id: String, prev: Option<String>, overflow: bool, broken: bool }
#[derive(Clone)]
struct CandN { path: String, abs: String, status: i64, on_disk: bool, same: bool }
#[derive(Clone)]
struct UtrashN { path: String, abs: String, host_abs: bool, present: bool, readable: bool, same: bool }
#[derive(Clone)]
struct SessN { id: String, title: String, temporary: bool }
#[derive(Clone)]
struct CtxN {
    target_id: String, session_id: String, rewind: bool, turn_ids: Vec<String>, target_turn: Option<String>, last_canceled: Option<String>,
    has_op: bool, op_id: String, no_after: bool, late_snapshot: Option<String>, late_paths: Vec<String>, written: Vec<String>,
    cands: Vec<CandN>, unknown_trash: Vec<UtrashN>, sessions: Vec<SessN>, excluded: Vec<String>, excluded_truncated: bool,
    overlap_all: bool, overlap_abs: Vec<String>,
}

fn rec(f: &mut It) -> RecN {
    let id = decode(take(f));
    let prev = option(take(f));
    let owner = num(f);
    let stage = num(f);
    let session_id = decode(take(f));
    let turn_id = decode(take(f));
    let op_id = option(take(f));
    let made = option(take(f));
    let broken = flag(take(f));
    let overflow = flag(take(f));
    let mixed = flag(take(f));
    let unconfirmed = flag(take(f));
    let interleaved = flag(take(f));
    let peers_overflow = flag(take(f));
    let slot_overflow = flag(take(f));
    let changes = list(f, |f| { let p = decode(take(f)); (p, flag(take(f))) });
    let peers = texts(f);
    let concurrent = texts(f);
    RecN { id, prev, owner, stage, session_id, turn_id, op_id, made, broken, overflow, mixed, unconfirmed, interleaved, peers_overflow,
        slot_overflow, changes, peers, concurrent }
}
fn link(f: &mut It) -> LinkN {
    let id = decode(take(f));
    let prev = option(take(f));
    LinkN { id, prev, overflow: flag(take(f)), broken: flag(take(f)) }
}

enum Case {
    First(String),
    Peer(RecN, Vec<String>),
    Chain(Vec<LinkN>, String, LinkN),
    Diff { has: bool, key: String, copied: Vec<i64>, before_has: Vec<i64>, before_key: Vec<String>, unconfirmed: Vec<i64> },
    Judge(Box<(Vec<RecN>, RecN, CtxN)>),
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "first" => Self::First(decode(take(f))),
            "peer" => { let r = rec(f); Self::Peer(r, texts(f)) }
            "chain" => { let body = list(f, link); let target = decode(take(f)); Self::Chain(body, target, link(f)) }
            "diff" => {
                let has = flag(take(f));
                let key = decode(take(f));
                let copied = list(f, num);
                let before_has = list(f, num);
                let before_key = texts(f);
                Self::Diff { has, key, copied, before_has, before_key, unconfirmed: list(f, num) }
            }
            "judge" => {
                let recs = list(f, rec);
                let judge = rec(f);
                let target_id = decode(take(f));
                let session_id = decode(take(f));
                let rewind = flag(take(f));
                let turn_ids = texts(f);
                let target_turn = option(take(f));
                let last_canceled = option(take(f));
                let has_op = flag(take(f));
                let op_id = decode(take(f));
                let no_after = flag(take(f));
                let late_snapshot = option(take(f));
                let late_paths = texts(f);
                let written = texts(f);
                let cands = list(f, |f| { let path = decode(take(f)); let abs = decode(take(f)); let status = num(f);
                    let on_disk = flag(take(f)); CandN { path, abs, status, on_disk, same: flag(take(f)) } });
                let unknown_trash = list(f, |f| { let path = decode(take(f)); let abs = decode(take(f)); let host_abs = flag(take(f));
                    let present = flag(take(f)); let readable = flag(take(f)); UtrashN { path, abs, host_abs, present, readable, same: flag(take(f)) } });
                let sessions = list(f, |f| { let id = decode(take(f)); let title = decode(take(f)); SessN { id, title, temporary: flag(take(f)) } });
                let excluded = texts(f);
                let excluded_truncated = flag(take(f));
                let overlap_all = flag(take(f));
                let overlap_abs = texts(f);
                Self::Judge(Box::new((recs, judge, CtxN { target_id, session_id, rewind, turn_ids, target_turn, last_canceled, has_op, op_id,
                    no_after, late_snapshot, late_paths, written, cands, unknown_trash, sessions, excluded, excluded_truncated, overlap_all,
                    overlap_abs })))
            }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

// ---------------------------------------------------------------- lane adapters
macro_rules! adapter_rs {
    ($ad:ident, $m:ident) => {
        mod $ad {
            use super::*;
            use super::$m as m;
            pub type Recs = Vec<m::Rec>;
            pub type Links = Vec<m::Link>;
            pub type Items = Vec<m::Item>;
            pub fn txt(s: &String) -> &str { s }
            pub fn rec(r: &RecN) -> m::Rec {
                m::Rec { id: r.id.clone(), prev: r.prev.clone(),
                    owner: match r.owner { 0 => m::Owner::Request, 1 => m::Owner::Outside, _ => m::Owner::Op },
                    stage: match r.stage { 0 => m::Stage::Before, 1 => m::Stage::After, 2 => m::Stage::Op, _ => m::Stage::Judge },
                    session_id: r.session_id.clone(), turn_id: r.turn_id.clone(), op_id: r.op_id.clone(), made_session: r.made.clone(),
                    broken: r.broken, overflow: r.overflow, mixed: r.mixed, unconfirmed: r.unconfirmed, interleaved: r.interleaved,
                    peers_overflow: r.peers_overflow, slot_overflow: r.slot_overflow,
                    changes: r.changes.iter().map(|(p, d)| m::Change { path: p.clone(), deleted: *d }).collect(),
                    peers: r.peers.clone(), concurrent: r.concurrent.clone() }
            }
            pub fn recs(v: &[RecN]) -> Recs { v.iter().map(rec).collect() }
            fn link(l: &LinkN) -> m::Link { m::Link { id: l.id.clone(), prev: l.prev.clone(), overflow: l.overflow, broken: l.broken } }
            pub fn links(v: &[LinkN]) -> Links { v.iter().map(link).collect() }
            pub fn one_link(l: &LinkN) -> m::Link { link(l) }
            pub fn ctx(c: &CtxN) -> m::Ctx {
                m::Ctx { target_id: c.target_id.clone(), session_id: c.session_id.clone(), rewind: c.rewind, turn_ids: c.turn_ids.clone(),
                    target_turn: c.target_turn.clone(), last_canceled: c.last_canceled.clone(), has_op: c.has_op, op_id: c.op_id.clone(),
                    no_after: c.no_after, late_snapshot: c.late_snapshot.clone(), late_paths: c.late_paths.clone(), written: c.written.clone(),
                    cands: c.cands.iter().map(|x| m::Cand { path: x.path.clone(), abs: x.abs.clone(), status: x.status, on_disk: x.on_disk, same: x.same }).collect(),
                    unknown_trash: c.unknown_trash.iter().map(|x| m::Utrash { path: x.path.clone(), abs: x.abs.clone(), host_abs: x.host_abs,
                        present: x.present, readable: x.readable, same: x.same }).collect(),
                    sessions: c.sessions.iter().map(|x| m::Sess { id: x.id.clone(), title: x.title.clone(), temporary: x.temporary }).collect(),
                    excluded: c.excluded.clone(), excluded_truncated: c.excluded_truncated, overlap_all: c.overlap_all, overlap_abs: c.overlap_abs.clone() }
            }
            fn reason(r: m::Reason) -> usize {
                match r { m::Reason::OtherSession => 0, m::Reason::Shared => 1, m::Reason::Later => 2, m::Reason::Mixed => 3, m::Reason::Unconfirmed => 4,
                    m::Reason::Outside => 5, m::Reason::Changed => 6, m::Reason::Overlap => 7, m::Reason::Broken => 8, m::Reason::BranchExcluded => 9,
                    m::Reason::Unknown => 10 }
            }
            pub fn items_text(items: &Items) -> String {
                let mut out = String::new();
                for (i, x) in items.iter().enumerate() {
                    if i > 0 { out.push('\n'); }
                    let (group, would) = match x.group { m::Group::Restore => ("restore", "-"), m::Group::Trash => ("trash", "-"),
                        m::Group::Protect => ("protect", if x.would_trash { "trash" } else { "write" }) };
                    let why = match x.reason { None => "-", Some(r) => REASONS[reason(r)] };
                    write!(out, "{}\t{group}\t{would}\t{why}\t{}\t{}\t{}", x.path, x.title_session.as_deref().unwrap_or("-"), x.temporary as u8, x.note).unwrap();
                }
                out
            }
        }
    };
}

adapter_rs!(ad_hand, hand);
#[cfg(not(llvm))]
adapter_rs!(ad_sol, sol);

#[cfg(llvm)]
mod ad_ll {
    use super::*;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::PruvOwned;
    pub type Recs = PruvOwned<e::Rec>;
    pub type Links = PruvOwned<e::Link>;
    pub type Items = PruvOwned<e::Item>;
    pub fn txt(s: &PruvOwned<u8>) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }
    fn s(x: &str) -> PruvOwned<u8> { PruvOwned::from_str(x) }
    fn os(x: &Option<String>) -> O<PruvOwned<u8>> { match x { Some(x) => O::Some(s(x)), None => O::None } }
    fn strs(v: &[String]) -> PruvOwned<PruvOwned<u8>> {
        let mut out = PruvOwned::with_capacity(v.len());
        for x in v { out.push(s(x)); }
        out
    }
    pub fn rec(r: &RecN) -> e::Rec {
        let mut changes = PruvOwned::with_capacity(r.changes.len());
        for (p, d) in &r.changes { changes.push(e::Change { path: s(p), deleted: *d }); }
        e::Rec { id: s(&r.id), prev: os(&r.prev),
            owner: match r.owner { 0 => e::Owner::Request, 1 => e::Owner::Outside, _ => e::Owner::Op },
            stage: match r.stage { 0 => e::Stage::Before, 1 => e::Stage::After, 2 => e::Stage::Op, _ => e::Stage::Judge },
            session_id: s(&r.session_id), turn_id: s(&r.turn_id), op_id: os(&r.op_id), made_session: os(&r.made),
            broken: r.broken, overflow: r.overflow, mixed: r.mixed, unconfirmed: r.unconfirmed, interleaved: r.interleaved,
            peers_overflow: r.peers_overflow, slot_overflow: r.slot_overflow, changes, peers: strs(&r.peers), concurrent: strs(&r.concurrent) }
    }
    pub fn recs(v: &[RecN]) -> Recs {
        let mut out = PruvOwned::with_capacity(v.len());
        for r in v { out.push(rec(r)); }
        out
    }
    pub fn one_link(l: &LinkN) -> e::Link { e::Link { id: s(&l.id), prev: os(&l.prev), overflow: l.overflow, broken: l.broken } }
    pub fn links(v: &[LinkN]) -> Links {
        let mut out = PruvOwned::with_capacity(v.len());
        for l in v { out.push(one_link(l)); }
        out
    }
    pub fn ctx(c: &CtxN) -> e::Ctx {
        let mut cands = PruvOwned::with_capacity(c.cands.len());
        for x in &c.cands { cands.push(e::Cand { path: s(&x.path), abs: s(&x.abs), status: x.status, on_disk: x.on_disk, same: x.same }); }
        let mut unknown = PruvOwned::with_capacity(c.unknown_trash.len());
        for x in &c.unknown_trash {
            unknown.push(e::Utrash { path: s(&x.path), abs: s(&x.abs), host_abs: x.host_abs, present: x.present, readable: x.readable, same: x.same });
        }
        let mut sessions = PruvOwned::with_capacity(c.sessions.len());
        for x in &c.sessions { sessions.push(e::Sess { id: s(&x.id), title: s(&x.title), temporary: x.temporary }); }
        e::Ctx { target_id: s(&c.target_id), session_id: s(&c.session_id), rewind: c.rewind, turn_ids: strs(&c.turn_ids),
            target_turn: os(&c.target_turn), last_canceled: os(&c.last_canceled), has_op: c.has_op, op_id: s(&c.op_id), no_after: c.no_after,
            late_snapshot: os(&c.late_snapshot), late_paths: strs(&c.late_paths), written: strs(&c.written), cands, unknown_trash: unknown,
            sessions, excluded: strs(&c.excluded), excluded_truncated: c.excluded_truncated, overlap_all: c.overlap_all, overlap_abs: strs(&c.overlap_abs) }
    }
    fn reason(r: &e::Reason) -> usize {
        match r { e::Reason::OtherSession => 0, e::Reason::Shared => 1, e::Reason::Later => 2, e::Reason::Mixed => 3, e::Reason::Unconfirmed => 4,
            e::Reason::Outside => 5, e::Reason::Changed => 6, e::Reason::Overlap => 7, e::Reason::Broken => 8, e::Reason::BranchExcluded => 9,
            e::Reason::Unknown => 10 }
    }
    pub fn items_text(items: &Items) -> String {
        let mut out = String::new();
        for (i, x) in items.as_slice().iter().enumerate() {
            if i > 0 { out.push('\n'); }
            let (group, would) = match x.group { e::Group::Restore => ("restore", "-"), e::Group::Trash => ("trash", "-"),
                e::Group::Protect => ("protect", if x.would_trash { "trash" } else { "write" }) };
            let why = match &x.reason { O::None => "-", O::Some(r) => REASONS[reason(r)] };
            let title = match &x.title_session { O::None => "-", O::Some(t) => txt(t) };
            write!(out, "{}\t{group}\t{would}\t{why}\t{title}\t{}\t{}", txt(&x.path), x.temporary as u8, txt(&x.note)).unwrap();
        }
        out
    }
}

// ---------------------------------------------------------------- glue, one copy per lane
fn done<T>(render: bool, v: T, f: impl FnOnce(&T) -> String) -> String {
    if render { f(&v) } else { black_box(&v); String::new() }
}

macro_rules! lane {
    ($lane:ident, $m:ident, $ad:ident) => {
        mod $lane {
            use super::*;
            use super::$m as m;
            use super::$ad as ad;

            pub fn exec(case: &Case, render: bool) -> String {
                match case {
                    Case::First(s) => { let v = m::first_line(s); done(render, v, |v| ad::txt(v).to_string()) }
                    Case::Peer(r, mine) => {
                        let r = ad::rec(r);
                        let peer = m::shared_peer(&r);
                        let with = m::shared_with_me(&r, mine);
                        done(render, (peer, with), |(p, w)| format!("{}|{}", match p { None => "N".to_string(), Some(x) => format!("S:{x}") }, *w as u8))
                    }
                    Case::Chain(body, target, judge) => {
                        let body = ad::links(body);
                        let v = m::chain_unknown(&body, target, &ad::one_link(judge));
                        done(render, v, |v| (*v as u8).to_string())
                    }
                    Case::Diff { has, key, copied, before_has, before_key, unconfirmed } => {
                        let v = m::diff_base(*has, key, copied, before_has, before_key, unconfirmed);
                        done(render, v, |v| v.to_string())
                    }
                    Case::Judge(j) => {
                        let (recs_n, judge_n, ctx_n) = &**j;
                        let recs = ad::recs(recs_n);
                        let judge = ad::rec(judge_n);
                        let ctx = ad::ctx(ctx_n);
                        let items = m::judge_items(&recs, &judge, &ctx);
                        let base = m::base_pick(&recs);
                        let others = m::others_ids(&recs, &ctx_n.session_id);
                        done(render, (items, base, others), |(items, base, others)| format!("{}|{base}|{}", ad::items_text(items), others.join(",")))
                    }
                }
            }
        }
    };
}

lane!(hand_lane, hand, ad_hand);
#[cfg(not(llvm))]
lane!(sol_lane, sol, ad_sol);
#[cfg(llvm)]
lane!(sol_lane, sol, ad_ll);

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * value.len());
    out.push('x');
    for b in value.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// ---------------------------------------------------------------- perf cells (smoke)
fn x(s: &str) -> String { encode(s) }
fn rec_tok(id: &str, prev: &str, owner: u8, session: &str, turn: &str, changes: &[String], peers: &[&str]) -> String {
    let mut t: Vec<String> = vec![x(id), if prev.is_empty() { "-".into() } else { x(prev) }, owner.to_string(), "0".into(), x(session), x(turn), "-".into(), "-".into()];
    t.extend(std::iter::repeat("0".to_string()).take(7));
    t.push(changes.len().to_string());
    for p in changes { t.push(x(p)); t.push("0".into()); }
    t.push(peers.len().to_string());
    for p in peers { t.push(x(p)); }
    t.push("0".into());
    t.join(" ")
}

fn judge_line(n: usize, cands: usize) -> String {
    let paths: Vec<String> = (0..cands).map(|i| format!("dir{}/file{i}.txt", i % 5)).collect();
    let mut t: Vec<String> = vec!["judge".to_string(), n.to_string()];
    for i in 0..n {
        let own: Vec<String> = (0..3).map(|k| paths[(i * 3 + k) % cands].clone()).collect();
        t.push(rec_tok(&format!("R{i}"), &if i == 0 { "T".to_string() } else { format!("R{}", i - 1) }, 0, if i % 4 == 3 { "B" } else { "S" }, &format!("t{}", i / 4), &own, &[]));
    }
    t.push(rec_tok("J", &if n == 0 { "T".to_string() } else { format!("R{}", n - 1) }, 0, "", "", &[], &[]));
    t.extend([x("T"), x("S"), "1".into()]);
    let turns: Vec<String> = (0..=n / 4).map(|i| x(&format!("t{i}"))).collect();
    t.push(turns.len().to_string());
    t.extend(turns);
    t.extend([x("t0"), "-".into(), "0".into(), x(""), "0".into(), "-".into(), "0".into(), "0".into()]);
    t.push(cands.to_string());
    for p in &paths { t.extend([x(p), x(&format!("/w/{p}")), "2".into(), "0".into(), "0".into()]); }
    t.push("0".into());
    t.extend(["2".into(), x("A"), x("title"), "0".into(), x("B"), x(""), "1".into()]);
    t.extend(["0".into(), "0".into(), "0".into(), "0".into()]);
    t.join(" ")
}

fn cell(name: &str) -> Case {
    let line = match name {
        "judge_M" => judge_line(24, 30),
        "judge_tiny" => judge_line(1, 1),
        "first_M" => format!("first {}", x(&format!("  {}\nsecond", "가나다 abc ".repeat(40)))),
        "first_tiny" => format!("first {}", x("hello world")),
        "peer_M" => format!("peer {} 2 {} {}", rec_tok("R", "", 0, "S", "t1", &[], &["A", "B", "C"]), x("B"), x("Z")),
        "chain_M" => {
            let n = 200;
            let links: Vec<String> = (0..n).map(|i| format!("{} {} 0 0", x(&format!("R{i}")), if i == 0 { x("T") } else { x(&format!("R{}", i - 1)) })).collect();
            format!("chain {n} {} {} {} {} 0 0", links.join(" "), x("T"), x("J"), x(&format!("R{}", n - 1)))
        }
        "diff_M" => {
            let n = 300;
            let ones = vec!["1"; n].join(" ");
            let zeros = vec!["0"; n].join(" ");
            let keys = vec![x("k"); n].join(" ");
            format!("diff 1 {} {n} {ones} {n} {ones} {n} {keys} {n} {zeros}", x("k"))
        }
        other => panic!("unknown cell {other}"),
    };
    Case::read(&line)
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut(&Case)) {
    let pool = cell(cell_name);
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(black_box(&pool)); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","cell":"{cell_name}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", encode(&hand_lane::exec(&case, true)), encode(&sol_lane::exec(&case, true)));
            }
        }
        Some("perf") => {
            let cell = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") {
                bench("hand", cell, rounds, calls, |case| { black_box(hand_lane::exec(case, false)); });
            }
            if selected.is_none() || selected == Some("pruv") {
                bench("pruv", cell, rounds, calls, |case| { black_box(sol_lane::exec(case, false)); });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
