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

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn hex(s: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * s.len());
    out.push('x');
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}



// The packet is read into the hand record types (the neutral host model); the Pruv lanes convert them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn oflag(f: &mut It) -> Option<bool> { match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad flag {x}") } }
fn count(f: &mut It) -> usize { take(f).parse().unwrap() }
fn oint(f: &mut It) -> Option<i64> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
fn int(f: &mut It) -> i64 { take(f).parse().unwrap() }
fn items<T>(f: &mut It, mut item: impl FnMut(&mut It) -> T) -> Vec<T> { let n = count(f); (0..n).map(|_| item(f)).collect() }
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) {
        "-" => None,
        "W" => {
            let key = text(f);
            let has_args = flag(f);
            let args = (0..count(f)).map(|_| {
                let name = text(f);
                let value = match take(f) { "S" => h::ArgVal::Str(text(f)), "N" => h::ArgVal::Num(text(f)), "O" => h::ArgVal::Other, x => panic!("bad arg {x}") };
                h::WireArg { name, value }
            }).collect();
            Some(h::WireText { key, has_args, args })
        }
        x => panic!("bad wire {x}"),
    }
}
fn osource(f: &mut It) -> Option<h::Source> {
    match take(f) { "-" => None, "S" => { let session_id = text(f); let turn_id = otext(f); Some(h::Source { session_id, turn_id }) } x => panic!("bad source {x}") }
}
fn mem(f: &mut It) -> h::Mem {
    assert_eq!(take(f), "M");
    let id = text(f); let scope = text(f); let project_id = otext(f); let session_id = otext(f); let text_ = text(f); let rev = int(f);
    let created_at = text(f); let updated_at = text(f); let how = text(f); let source = osource(f); let expires_at = otext(f); let expired = oflag(f);
    h::Mem { id, scope, project_id, session_id, text: text_, rev, created_at, updated_at, how, source, expires_at, expired }
}
fn omem(f: &mut It) -> Option<h::Mem> { if f.clone().next() == Some("-") { take(f); None } else { Some(mem(f)) } }
fn log_entry(f: &mut It) -> h::LogEntry {
    assert_eq!(take(f), "E");
    let seq = int(f); let memory_id = text(f); let rev = int(f); let action = text(f); let how = text(f); let scope = text(f);
    let project_id = otext(f); let session_id = otext(f); let text_ = otext(f); let expires_at = otext(f); let source = osource(f); let at = text(f);
    h::LogEntry { seq, memory_id, rev, action, how, scope, project_id, session_id, text: text_, expires_at, source, at }
}
fn rev(f: &mut It) -> h::Rev {
    assert_eq!(take(f), "R");
    let id = text(f); let rev = int(f); let scope = otext(f); let session_id = otext(f); let text_ = otext(f); let expires_at = otext(f); let deleted = flag(f);
    h::Rev { id, rev, scope, session_id, text: text_, expires_at, deleted }
}
fn cand(f: &mut It) -> h::Cand {
    assert_eq!(take(f), "K");
    let turn_id = text(f); let key = text(f); let state = text(f); let memory_id = otext(f); let rev = oint(f); let how = otext(f); let undoable = oflag(f);
    let blocked = otext(f); let auto_skipped = otext(f); let shown_text = otext(f); let edited = otext(f); let removed = flag(f); let expired = oflag(f);
    let owner_session_id = otext(f);
    h::Cand { turn_id, key, state, memory_id, rev, how, undoable, blocked, auto_skipped, shown_text, edited, removed, expired, owner_session_id }
}

enum Req { List(h::ListR), Log(Vec<h::LogEntry>), Revs(Vec<h::Rev>), Cands(Vec<h::Cand>), Changed(h::Changed), Fail(h::FailR) }
// `ids`: the id-walk row (memory_session_ids_*), else the shaper row.
struct Case { ids: bool, hidden: Vec<String>, req: Req }

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        let kind = take(&mut f);
        let ids = kind.chars().all(|c| c.is_ascii_lowercase());
        let hidden = if ids { Vec::new() } else { items(&mut f, |f| text(f)) };
        let f = &mut f;
        let req = match kind.to_ascii_uppercase().as_str() {
            "L" => {
                let memories = items(f, mem);
                let projects = items(f, |f| { let id = text(f); let name = text(f); let registered = flag(f); h::ProjInfo { id, name, registered } });
                let usage_global = int(f);
                let usage_projects = items(f, |f| { let id = text(f); let bytes = int(f); h::ProjUse { id, bytes } });
                let limit_item = int(f); let limit_scope = int(f); let auto_save = flag(f); let current_project_id = otext(f);
                let session = match take(f) { "-" => None, "U" => { let id = text(f); let usage = int(f); Some(h::SessUse { id, usage }) } x => panic!("bad session {x}") };
                Req::List(h::ListR { memories, projects, usage_global, usage_projects, limit_item, limit_scope, auto_save, current_project_id, session })
            }
            "G" => Req::Log(items(f, log_entry)),
            "V" => Req::Revs(items(f, rev)),
            "C" => Req::Cands(items(f, cand)),
            "H" => { let memory = omem(f); let removed_id = otext(f); Req::Changed(h::Changed { memory, removed_id }) }
            "F" => {
                let code = text(f); let error = text(f); let error_i18n = wire(f); let current = omem(f); let usage = oint(f); let sensitive = otext(f);
                Req::Fail(h::FailR { code, error, error_i18n, current, usage, sensitive })
            }
            x => panic!("bad kind {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        Case { ids, hidden, req }
    }
}

// The id rows answer with the ids as hex tokens joined by spaces (an empty list is the empty text).
fn id_line(ids: impl Iterator<Item = String>) -> String { ids.map(|s| hex(&s)).collect::<Vec<_>>().join(" ") }

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn source(x: &h::Source) -> e::Source { e::Source { session_id: t(&x.session_id), turn_id: opt(&x.turn_id, |s| t(s)) } }
        fn mem(x: &h::Mem) -> e::Mem {
            e::Mem { id: t(&x.id), scope: t(&x.scope), project_id: opt(&x.project_id, |s| t(s)), session_id: opt(&x.session_id, |s| t(s)), text: t(&x.text), rev: x.rev,
                created_at: t(&x.created_at), updated_at: t(&x.updated_at), how: t(&x.how), source: opt(&x.source, source), expires_at: opt(&x.expires_at, |s| t(s)),
                expired: x.expired }
        }
        fn log_entry(x: &h::LogEntry) -> e::LogEntry {
            e::LogEntry { seq: x.seq, memory_id: t(&x.memory_id), rev: x.rev, action: t(&x.action), how: t(&x.how), scope: t(&x.scope),
                project_id: opt(&x.project_id, |s| t(s)), session_id: opt(&x.session_id, |s| t(s)), text: opt(&x.text, |s| t(s)),
                expires_at: opt(&x.expires_at, |s| t(s)), source: opt(&x.source, source), at: t(&x.at) }
        }
        fn rev(x: &h::Rev) -> e::Rev {
            e::Rev { id: t(&x.id), rev: x.rev, scope: opt(&x.scope, |s| t(s)), session_id: opt(&x.session_id, |s| t(s)), text: opt(&x.text, |s| t(s)),
                expires_at: opt(&x.expires_at, |s| t(s)), deleted: x.deleted }
        }
        fn cand(x: &h::Cand) -> e::Cand {
            e::Cand { turn_id: t(&x.turn_id), key: t(&x.key), state: t(&x.state), memory_id: opt(&x.memory_id, |s| t(s)), rev: x.rev, how: opt(&x.how, |s| t(s)),
                undoable: x.undoable, blocked: opt(&x.blocked, |s| t(s)), auto_skipped: opt(&x.auto_skipped, |s| t(s)), shown_text: opt(&x.shown_text, |s| t(s)),
                edited: opt(&x.edited, |s| t(s)), removed: x.removed, expired: x.expired, owner_session_id: opt(&x.owner_session_id, |s| t(s)) }
        }
        pub enum Rq { List(e::ListR), Log(Vec<e::LogEntry>), Revs(Vec<e::Rev>), Cands(Vec<e::Cand>), Changed(e::Changed), Fail(e::FailR) }
        pub struct Rec { ids: bool, hidden: Vec<String>, req: Rq }
        pub fn rec(c: &Case) -> Rec {
            let req = match &c.req {
                Req::List(l) => Rq::List(e::ListR { memories: list(&l.memories, mem), projects: list(&l.projects, |p| e::ProjInfo { id: t(&p.id), name: t(&p.name), registered: p.registered }),
                    usage_global: l.usage_global, usage_projects: list(&l.usage_projects, |p| e::ProjUse { id: t(&p.id), bytes: p.bytes }), limit_item: l.limit_item,
                    limit_scope: l.limit_scope, auto_save: l.auto_save, current_project_id: opt(&l.current_project_id, |s| t(s)),
                    session: opt(&l.session, |s| e::SessUse { id: t(&s.id), usage: s.usage }) }),
                Req::Log(v) => Rq::Log(list(v, log_entry)),
                Req::Revs(v) => Rq::Revs(list(v, rev)),
                Req::Cands(v) => Rq::Cands(list(v, cand)),
                Req::Changed(c) => Rq::Changed(e::Changed { memory: opt(&c.memory, mem), removed_id: opt(&c.removed_id, |s| t(s)) }),
                Req::Fail(x) => Rq::Fail(e::FailR { code: t(&x.code), error: t(&x.error), error_i18n: opt(&x.error_i18n, wire), current: opt(&x.current, mem),
                    usage: x.usage, sensitive: opt(&x.sensitive, |s| t(s)) }),
            };
            Rec { ids: c.ids, hidden: list(&c.hidden, |s| t(s)), req }
        }
        pub fn exec(r: &Rec) -> String {
            if r.ids {
                return id_line(match &r.req {
                    Rq::List(l) => sol::memory_session_ids_list(&l.memories),
                    Rq::Log(v) => sol::memory_session_ids_log(v),
                    Rq::Revs(v) => sol::memory_session_ids_revisions(v),
                    Rq::Cands(v) => sol::memory_session_ids_candidates(v),
                    Rq::Changed(c) => sol::memory_session_ids_changed(c),
                    Rq::Fail(x) => sol::memory_session_ids_fail(x),
                }.iter().map(|s| s.as_str().to_string()));
            }
            match &r.req {
                Rq::List(l) => sol::memory_list_of(l, &r.hidden),
                Rq::Log(v) => sol::memory_log_of(v, &r.hidden),
                Rq::Revs(v) => sol::memory_revisions_of(v, &r.hidden),
                Rq::Cands(v) => sol::memory_candidates_of(v, &r.hidden),
                Rq::Changed(c) => sol::memory_changed_of(c, &r.hidden),
                Rq::Fail(x) => sol::memory_fail_of(x, &r.hidden),
            }.as_str().to_string()
        }
        // timed: the shaped text is dropped as returned (no copy)
        pub fn shape(r: &Rec) {
            match &r.req {
                Rq::List(l) => { black_box(sol::memory_list_of(black_box(l), black_box(&r.hidden))); }
                Rq::Log(v) => { black_box(sol::memory_log_of(black_box(v), black_box(&r.hidden))); }
                Rq::Revs(v) => { black_box(sol::memory_revisions_of(black_box(v), black_box(&r.hidden))); }
                Rq::Cands(v) => { black_box(sol::memory_candidates_of(black_box(v), black_box(&r.hidden))); }
                Rq::Changed(c) => { black_box(sol::memory_changed_of(black_box(c), black_box(&r.hidden))); }
                Rq::Fail(x) => { black_box(sol::memory_fail_of(black_box(x), black_box(&r.hidden))); }
            }
        }
        // timed: the id walk, the list dropped as returned
        pub fn walk(r: &Rec) {
            match &r.req {
                Rq::List(l) => { black_box(sol::memory_session_ids_list(black_box(&l.memories))); }
                Rq::Log(v) => { black_box(sol::memory_session_ids_log(black_box(v))); }
                Rq::Revs(v) => { black_box(sol::memory_session_ids_revisions(black_box(v))); }
                Rq::Cands(v) => { black_box(sol::memory_session_ids_candidates(black_box(v))); }
                Rq::Changed(c) => { black_box(sol::memory_session_ids_changed(black_box(c))); }
                Rq::Fail(x) => { black_box(sol::memory_session_ids_fail(black_box(x))); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String {
        let c = r.0;
        if c.ids {
            return id_line(match &c.req {
                Req::List(l) => h::memory_session_ids_list(&l.memories),
                Req::Log(v) => h::memory_session_ids_log(v),
                Req::Revs(v) => h::memory_session_ids_revisions(v),
                Req::Cands(v) => h::memory_session_ids_candidates(v),
                Req::Changed(c) => h::memory_session_ids_changed(c),
                Req::Fail(x) => h::memory_session_ids_fail(x),
            }.into_iter());
        }
        match &c.req {
            Req::List(l) => h::memory_list_of(l, &c.hidden),
            Req::Log(v) => h::memory_log_of(v, &c.hidden),
            Req::Revs(v) => h::memory_revisions_of(v, &c.hidden),
            Req::Cands(v) => h::memory_candidates_of(v, &c.hidden),
            Req::Changed(x) => h::memory_changed_of(x, &c.hidden),
            Req::Fail(x) => h::memory_fail_of(x, &c.hidden),
        }
    }
    pub fn shape(r: &Rec) {
        let c = r.0;
        match &c.req {
            Req::List(l) => { black_box(h::memory_list_of(black_box(l), black_box(&c.hidden))); }
            Req::Log(v) => { black_box(h::memory_log_of(black_box(v), black_box(&c.hidden))); }
            Req::Revs(v) => { black_box(h::memory_revisions_of(black_box(v), black_box(&c.hidden))); }
            Req::Cands(v) => { black_box(h::memory_candidates_of(black_box(v), black_box(&c.hidden))); }
            Req::Changed(x) => { black_box(h::memory_changed_of(black_box(x), black_box(&c.hidden))); }
            Req::Fail(x) => { black_box(h::memory_fail_of(black_box(x), black_box(&c.hidden))); }
        }
    }
    pub fn walk(r: &Rec) {
        let c = r.0;
        match &c.req {
            Req::List(l) => { black_box(h::memory_session_ids_list(black_box(&l.memories))); }
            Req::Log(v) => { black_box(h::memory_session_ids_log(black_box(v))); }
            Req::Revs(v) => { black_box(h::memory_session_ids_revisions(black_box(v))); }
            Req::Cands(v) => { black_box(h::memory_session_ids_candidates(black_box(v))); }
            Req::Changed(x) => { black_box(h::memory_session_ids_changed(black_box(x))); }
            Req::Fail(x) => { black_box(h::memory_session_ids_fail(black_box(x))); }
        }
    }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// memory_list_M: 500 memories, 50 hidden ids, 1e4 calls. memory_list_L: 20000 memories, 50 calls. memory_log_M: 2000 log entries, 1e3 calls.
// memory_candidates_S: 5 candidates, 1e6 calls. memory_ids_list_M: the id walk over 500 memories, 1e4 calls. Half of the session ids are hidden.
fn cell_hidden() -> Vec<String> { (0..50).map(|i| format!("sess-{i:04}")).collect() }
fn cell_sid(i: usize) -> String { format!("sess-{:04}", i % 100) }
fn cell_mem(i: usize) -> h::Mem {
    h::Mem { id: format!("mem-{i:06}"), scope: ["global", "project", "session"][i % 3].into(), project_id: (i % 3 == 1).then(|| format!("proj-{}", i % 7)),
        session_id: (i % 3 == 2).then(|| cell_sid(i)), text: format!("기억 {i}: 항상 한국어 반말로 답한다. 파일 경로 /Users/me/proj/{i} 는 그대로 둔다."),
        rev: (i % 5 + 1) as i64, created_at: "2026-12-09T03:04:05.000Z".into(), updated_at: "2026-12-09T05:06:07.000Z".into(),
        how: ["manual", "candidate", "auto", "imported"][i % 4].into(),
        source: (i % 2 == 0).then(|| h::Source { session_id: cell_sid(i + 1), turn_id: (i % 4 == 0).then(|| format!("turn-{i}")) }),
        expires_at: (i % 9 == 0).then(|| "2027-01-01T00:00:00.000Z".into()), expired: (i % 11 == 0).then(|| false) }
}
fn cell_log(i: usize) -> h::LogEntry {
    h::LogEntry { seq: i as i64, memory_id: format!("mem-{:06}", i / 3), rev: (i % 3 + 1) as i64, action: ["add", "edit", "move", "delete"][i % 4].into(),
        how: ["manual", "candidate", "auto", "imported"][i % 4].into(), scope: ["global", "project", "session"][i % 3].into(),
        project_id: (i % 3 == 1).then(|| format!("proj-{}", i % 7)), session_id: (i % 3 == 2).then(|| cell_sid(i)),
        text: (i % 4 != 3).then(|| format!("기억 {i}: 항상 한국어 반말로 답한다.")), expires_at: None,
        source: (i % 2 == 0).then(|| h::Source { session_id: cell_sid(i + 1), turn_id: Some(format!("turn-{i}")) }), at: "2026-12-09T03:04:05.000Z".into() }
}
fn cell_cand(i: usize) -> h::Cand {
    h::Cand { turn_id: format!("turn-{i}"), key: format!("key-{i}"), state: ["pending", "saved", "dismissed", "duplicate"][i % 4].into(),
        memory_id: (i % 4 == 1).then(|| format!("mem-{i:06}")), rev: (i % 4 == 1).then(|| 2), how: (i % 4 == 1).then(|| "candidate".into()),
        undoable: (i % 4 == 1).then(|| true), blocked: None, auto_skipped: None, shown_text: (i % 4 == 1).then(|| format!("기억 {i}")), edited: None,
        removed: false, expired: None, owner_session_id: (i % 4 == 1).then(|| cell_sid(i)) }
}
fn cell_list(n: usize) -> h::ListR {
    h::ListR { memories: (0..n).map(cell_mem).collect(), projects: (0..7).map(|i| h::ProjInfo { id: format!("proj-{i}"), name: format!("프로젝트 {i}"), registered: i % 2 == 0 }).collect(),
        usage_global: 1234, usage_projects: (0..7).map(|i| h::ProjUse { id: format!("proj-{i}"), bytes: 100 * i as i64 }).collect(), limit_item: 500, limit_scope: 20000,
        auto_save: true, current_project_id: Some("proj-1".into()), session: Some(h::SessUse { id: "sess-0001".into(), usage: 42 }) }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = match name {
                "memory_list_M" => Case { ids: false, hidden: cell_hidden(), req: Req::List(cell_list(500)) },
                "memory_list_L" => Case { ids: false, hidden: cell_hidden(), req: Req::List(cell_list(20000)) },
                "memory_log_M" => Case { ids: false, hidden: cell_hidden(), req: Req::Log((0..2000).map(cell_log).collect()) },
                "memory_candidates_S" => Case { ids: false, hidden: cell_hidden(), req: Req::Cands((0..5).map(cell_cand).collect()) },
                "memory_ids_list_M" => Case { ids: true, hidden: Vec::new(), req: Req::List(cell_list(500)) },
                other => panic!("unknown cell {other}"),
            };
            let r = $a::rec(&case);
            if case.ids { bench(lane, name, rounds, calls, || { $a::walk(&r); }); } else { bench(lane, name, rounds, calls, || { $a::shape(&r); }); }
        }
    }};
}
fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut()) {
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(); }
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
                println!("{}|{}", hex(&ad_hand::exec(&ad_hand::rec(&case))), hex(&ad_sol::exec(&ad_sol::rec(&case))));
            }
        }
        Some("perf") => {
            let cell_name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") { (perf_cells!(ad_hand))(cell_name, "hand", rounds, calls); }
            if selected.is_none() || selected == Some("pruv") { (perf_cells!(ad_sol))(cell_name, "pruv", rounds, calls); }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}

