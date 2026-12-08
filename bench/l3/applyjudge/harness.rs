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
struct SessN { id: String, title: String, temporary: bool }
// status: -1 none, 0 added, 1 modified, 2 deleted
#[derive(Clone)]
struct FactN { path: String, host_abs: bool, status: i64, present: bool, wanted: bool, matches: bool, overlap: bool, origin_path: bool }
#[derive(Clone)]
struct CtxN {
    origin_id: String, branch_id: String, origin_turn: String, overlap_all: bool, judge_changed: Vec<String>, target_excluded: Vec<String>,
    branch_excluded: Vec<String>, branch_truncated: bool, sessions: Vec<SessN>,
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
    Paths(Vec<String>, Vec<String>),
    Limit(usize, usize),
    Chain(Vec<LinkN>, String, LinkN),
    Peer(RecN, Vec<String>),
    Apply(Box<ApplyN>),
}

struct ApplyN { chain: Vec<RecN>, judge: RecN, target_id: String, facts: Vec<FactN>, ctx: CtxN, origin_after: RecN, branch_after: RecN, diff_base: RecN }

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "paths" => { let a = texts(f); Self::Paths(a, texts(f)) }
            "limit" => { let c: usize = take(f).parse().unwrap(); Self::Limit(c, take(f).parse().unwrap()) }
            "chain" => { let body = list(f, link); let target = decode(take(f)); Self::Chain(body, target, link(f)) }
            "peer" => { let r = rec(f); Self::Peer(r, texts(f)) }
            "apply" => {
                let chain = list(f, rec);
                let judge = rec(f);
                let target_id = decode(take(f));
                let facts = list(f, |f| { let path = decode(take(f)); let host_abs = flag(take(f)); let status = num(f); let present = flag(take(f));
                    let wanted = flag(take(f)); let matches = flag(take(f)); let overlap = flag(take(f)); FactN { path, host_abs, status, present, wanted, matches, overlap, origin_path: flag(take(f)) } });
                let origin_id = decode(take(f));
                let branch_id = decode(take(f));
                let origin_turn = decode(take(f));
                let overlap_all = flag(take(f));
                let judge_changed = texts(f);
                let target_excluded = texts(f);
                let branch_excluded = texts(f);
                let branch_truncated = flag(take(f));
                let sessions = list(f, |f| { let id = decode(take(f)); let title = decode(take(f)); SessN { id, title, temporary: flag(take(f)) } });
                let origin_after = rec(f);
                let branch_after = rec(f);
                let diff_base = rec(f);
                Self::Apply(Box::new(ApplyN { chain, judge, target_id, facts, ctx: CtxN { origin_id, branch_id, origin_turn, overlap_all, judge_changed,
                    target_excluded, branch_excluded, branch_truncated, sessions }, origin_after, branch_after, diff_base }))
            }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

const GROUPS: [&str; 3] = ["restore", "trash", "protect"];
const STATUSES: [&str; 3] = ["A", "M", "D"];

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
            fn status(s: i64) -> Option<m::Status> { match s { 0 => Some(m::Status::Added), 1 => Some(m::Status::Modified), 2 => Some(m::Status::Deleted), _ => None } }
            pub fn facts(v: &[FactN]) -> Vec<m::Fact> {
                v.iter().map(|x| m::Fact { path: x.path.clone(), host_abs: x.host_abs, status: status(x.status), present: x.present, wanted: x.wanted,
                    matches: x.matches, overlap: x.overlap, origin_path: x.origin_path }).collect()
            }
            pub fn ctx(c: &CtxN, unknown_all: bool) -> m::ApplyCtx {
                m::ApplyCtx { origin_id: c.origin_id.clone(), branch_id: c.branch_id.clone(), origin_turn: c.origin_turn.clone(), unknown_all,
                    overlap_all: c.overlap_all, judge_changed: c.judge_changed.clone(), target_excluded: c.target_excluded.clone(),
                    branch_excluded: c.branch_excluded.clone(), branch_truncated: c.branch_truncated,
                    sessions: c.sessions.iter().map(|x| m::Sess { id: x.id.clone(), title: x.title.clone(), temporary: x.temporary }).collect() }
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
                    let group = match x.group { m::Group::Restore => GROUPS[0], m::Group::Trash => GROUPS[1], m::Group::Protect => GROUPS[2] };
                    let would = match x.would { None => "-", Some(m::Act::Write) => "write", Some(m::Act::Trash) => "trash" };
                    let why = match x.reason { None => "-", Some(r) => REASONS[reason(r)] };
                    let source = match x.source { None => "-", Some(m::Source::Branch) => "branch", Some(m::Source::Origin) => "origin" };
                    let st = match x.status { None => "-", Some(m::Status::Added) => STATUSES[0], Some(m::Status::Modified) => STATUSES[1], Some(m::Status::Deleted) => STATUSES[2] };
                    write!(out, "{}\t{group}\t{would}\t{why}\t{}\t{}\t{source}\t{st}\t{}", x.path, x.title.as_deref().unwrap_or("-"), x.temporary as u8, x.note).unwrap();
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
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    pub type Recs = PruvOwned<e::Rec>;
    pub type Links = PruvOwned<e::Link>;
    pub type Items = PruvOwned<e::Item>;
    pub fn txt(s: &PruvText) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }
    fn s(x: &str) -> PruvText { PruvOwned::from_str(x) }
    fn os(x: &Option<String>) -> O<PruvText> { match x { Some(x) => O::Some(s(x)), None => O::None } }
    fn strs(v: &[String]) -> PruvOwned<PruvText> {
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
    fn status(x: i64) -> O<e::Status> { match x { 0 => O::Some(e::Status::Added), 1 => O::Some(e::Status::Modified), 2 => O::Some(e::Status::Deleted), _ => O::None } }
    pub fn facts(v: &[FactN]) -> PruvOwned<e::Fact> {
        let mut out = PruvOwned::with_capacity(v.len());
        for x in v {
            out.push(e::Fact { path: s(&x.path), host_abs: x.host_abs, status: status(x.status), present: x.present, wanted: x.wanted,
                matches: x.matches, overlap: x.overlap, origin_path: x.origin_path });
        }
        out
    }
    pub fn ctx(c: &CtxN, unknown_all: bool) -> e::ApplyCtx {
        let mut sessions = PruvOwned::with_capacity(c.sessions.len());
        for x in &c.sessions { sessions.push(e::Sess { id: s(&x.id), title: s(&x.title), temporary: x.temporary }); }
        e::ApplyCtx { origin_id: s(&c.origin_id), branch_id: s(&c.branch_id), origin_turn: s(&c.origin_turn), unknown_all, overlap_all: c.overlap_all,
            judge_changed: strs(&c.judge_changed), target_excluded: strs(&c.target_excluded), branch_excluded: strs(&c.branch_excluded),
            branch_truncated: c.branch_truncated, sessions }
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
            let group = match x.group { e::Group::Restore => GROUPS[0], e::Group::Trash => GROUPS[1], e::Group::Protect => GROUPS[2] };
            let would = match &x.would { O::None => "-", O::Some(e::Act::Write) => "write", O::Some(e::Act::Trash) => "trash" };
            let why = match &x.reason { O::None => "-", O::Some(r) => REASONS[reason(r)] };
            let title = match &x.title { O::None => "-", O::Some(t) => txt(t) };
            let source = match &x.source { O::None => "-", O::Some(e::Source::Branch) => "branch", O::Some(e::Source::Origin) => "origin" };
            let st = match &x.status { O::None => "-", O::Some(e::Status::Added) => STATUSES[0], O::Some(e::Status::Modified) => STATUSES[1], O::Some(e::Status::Deleted) => STATUSES[2] };
            write!(out, "{}\t{group}\t{would}\t{why}\t{title}\t{}\t{source}\t{st}\t{}", txt(&x.path), x.temporary as u8, txt(&x.note)).unwrap();
        }
        out
    }
}

// ---------------------------------------------------------------- glue, one copy per lane
fn done<T>(render: bool, v: T, f: impl FnOnce(&T) -> String) -> String {
    if render { f(&v) } else { black_box(&v); String::new() }
}

trait OptU { fn get(&self) -> Option<usize>; }
impl OptU for Option<usize> { fn get(&self) -> Option<usize> { *self } }
#[cfg(llvm)]
impl OptU for sol::pruv_elements::PruvOption<usize> {
    fn get(&self) -> Option<usize> { match self { sol::pruv_elements::PruvOption::Some(n) => Some(*n), _ => None } }
}

macro_rules! lane {
    ($lane:ident, $m:ident, $ad:ident) => {
        mod $lane {
            use super::*;
            use super::$m as m;
            use super::$ad as ad;

            pub fn exec(case: &Case, render: bool) -> String {
                match case {
                    Case::Paths(a, b) => { let v = m::apply_paths(a, b); done(render, v, |v| v.join("\n")) }
                    Case::Limit(c, l) => { let v = m::over_limit(*c, *l); done(render, v, |v| match v.get() { None => "N".to_string(), Some(n) => format!("S:{n}") }) }
                    Case::Chain(body, target, judge) => {
                        let body = ad::links(body);
                        let v = m::chain_unknown(&body, target, &ad::one_link(judge));
                        done(render, v, |v| (*v as u8).to_string())
                    }
                    Case::Peer(r, mine) => {
                        let r = ad::rec(r);
                        let peer = m::shared_peer(&r);
                        let with = m::shared_with_me(&r, mine);
                        done(render, (peer, with), |(p, w)| format!("{}|{}", match p { None => "N".to_string(), Some(x) => format!("S:{x}") }, *w as u8))
                    }
                    Case::Apply(a) => {
                        let chain = ad::recs(&a.chain);
                        let judge = ad::rec(&a.judge);
                        let broken = m::chain_broken(&chain, &a.target_id, &judge);
                        let facts = ad::facts(&a.facts);
                        let ctx = ad::ctx(&a.ctx, broken);
                        let items = m::apply_items(&chain, &facts, &ctx, &ad::rec(&a.origin_after), &ad::rec(&a.branch_after), &ad::rec(&a.diff_base));
                        let base = m::apply_base(&chain);
                        let others = m::apply_others(&chain, &a.ctx.origin_id, &a.ctx.branch_id);
                        done(render, (items, base, others, broken), |(items, base, others, broken)| format!("{}|{}|{}|{}", ad::items_text(items),
                            match base.get() { None => "-".to_string(), Some(i) => i.to_string() }, others.join(","), *broken as u8))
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

fn apply_line(n: usize, paths_n: usize) -> String {
    let paths: Vec<String> = (0..paths_n).map(|i| format!("dir{}/file{i:05}.txt", i % 5)).collect();
    let mut t: Vec<String> = vec!["apply".to_string(), n.to_string()];
    for i in 0..n {
        let own: Vec<String> = (0..3).map(|k| paths[(i * 3 + k) % paths_n].clone()).collect();
        t.push(rec_tok(&format!("R{i}"), &if i == 0 { "T".to_string() } else { format!("R{}", i - 1) }, 0, if i % 4 == 3 { "B" } else { "O" }, &format!("t{}", i / 4), &own, &[]));
    }
    t.push(rec_tok("J", &if n == 0 { "T".to_string() } else { format!("R{}", n - 1) }, 0, "", "", &[], &[]));
    t.push(x("T"));
    t.push(paths_n.to_string());
    for (i, p) in paths.iter().enumerate() {
        let status = if i % 3 == 0 { "1" } else { "-1" };
        t.extend([x(p), "0".into(), status.into(), "1".into(), "1".into(), "0".into(), "0".into(), if i % 2 == 0 { "1" } else { "0" }.into()]);
    }
    t.extend([x("O"), x("G"), x("t0"), "0".into(), "0".into(), "0".into(), "0".into(), "0".into()]);
    t.extend(["2".into(), x("B"), x("title"), "0".into(), x("A"), x(""), "1".into()]);
    for _ in 0..3 { t.push(rec_tok("X", "", 0, "O", "t0", &[], &[])); }
    t.join(" ")
}

fn cell(name: &str) -> Case {
    let line = match name {
        "items_M" => apply_line(50, 200),
        "items_L" => apply_line(200, 3000),
        "items_tiny" => apply_line(1, 1),
        "paths_M" => {
            let a: Vec<String> = (0..2000).map(|i| x(&format!("dir{}/a{i:05}.txt", i % 7))).collect();
            let b: Vec<String> = (0..2000).map(|i| x(&format!("dir{}/{}{i:05}.txt", i % 7, if i % 2 == 0 { "a" } else { "b" }))).collect();
            format!("paths 2000 {} 2000 {}", a.join(" "), b.join(" "))
        }
        "chain_M" => {
            let n = 500;
            let links: Vec<String> = (0..n).map(|i| format!("{} {} 0 0", x(&format!("R{i}")), if i == 0 { x("T") } else { x(&format!("R{}", i - 1)) })).collect();
            format!("chain {n} {} {} {} {} 0 0", links.join(" "), x("T"), x("J"), x(&format!("R{}", n - 1)))
        }
        "limit_tiny" => "limit 3001 3000".to_string(),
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
