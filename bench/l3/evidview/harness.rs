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
fn ouint(f: &mut It) -> Option<usize> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn count(f: &mut It) -> usize { take(f).parse().unwrap() }
fn strs(f: &mut It) -> Vec<String> { let n = count(f); (0..n).map(|_| text(f)).collect() }
fn wire_body(f: &mut It) -> h::WireText {
    let key = text(f);
    let has_args = flag(f);
    let args = (0..count(f)).map(|_| {
        let name = text(f);
        let value = match take(f) { "S" => h::ArgVal::Str(text(f)), "N" => h::ArgVal::Num(text(f)), "O" => h::ArgVal::Other, x => panic!("bad arg {x}") };
        h::WireArg { name, value }
    }).collect();
    h::WireText { key, has_args, args }
}
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) { "-" => None, "W" => Some(wire_body(f)), x => panic!("bad wire {x}") }
}
// A `fooI18n` list: (present, slots).
fn slots(f: &mut It) -> (bool, Vec<h::Slot>) {
    match take(f) {
        "-" => (false, vec![]),
        "L" => {
            let n = count(f);
            (true, (0..n).map(|_| match take(f) {
                "n" => h::Slot { kind: h::SlotKind::Null, text: None },
                "b" => h::Slot { kind: h::SlotKind::Bad, text: None },
                "W" => h::Slot { kind: h::SlotKind::Text, text: Some(wire_body(f)) },
                x => panic!("bad slot {x}"),
            }).collect())
        }
        x => panic!("bad list {x}"),
    }
}
fn kind(x: &str) -> h::DocKind {
    match x { "p" => h::DocKind::Pdf, "d" => h::DocKind::Docx, "x" => h::DocKind::Xlsx, "c" => h::DocKind::Csv, "t" => h::DocKind::Text, "i" => h::DocKind::Image,
        "u" => h::DocKind::Unknown, "s" => h::DocKind::Unsupported, _ => panic!("bad kind {x}") }
}
fn origin(x: &str) -> h::Origin { match x { "r" => h::Origin::Request, "p" => h::Origin::Project, _ => panic!("bad origin {x}") } }
fn loc(f: &mut It) -> h::Loc {
    match take(f) {
        "P" => h::Loc::Page(count(f)),
        "B" => h::Loc::Block(count(f), count(f)),
        "C" => { let (sheet, range) = (text(f), text(f)); h::Loc::Cells(sheet, range, count(f), count(f), count(f), count(f)) }
        "L" => h::Loc::Lines(count(f), count(f)),
        "I" => h::Loc::Image,
        x => panic!("bad loc {x}"),
    }
}
fn source(f: &mut It) -> h::Source {
    let (n, name, k, o) = (count(f), text(f), kind(take(f)), origin(take(f)));
    let (attachment_id, project_id, source_id) = (otext(f), otext(f), otext(f));
    let mode = match take(f) { "f" => h::SrcMode::Full, "s" => h::SrcMode::Search, x => panic!("bad mode {x}") };
    let (included, total) = (count(f), count(f));
    let omitted = strs(f);
    let (has_omitted_i18n, omitted_i18n) = slots(f);
    let notes = strs(f);
    let (has_notes_i18n, notes_i18n) = slots(f);
    h::Source { n, name, kind: k, origin: o, attachment_id, project_id, source_id, mode, included, total, omitted, has_omitted_i18n, omitted_i18n, notes, has_notes_i18n, notes_i18n }
}
fn web(f: &mut It) -> Option<h::Web> {
    match take(f) {
        "-" => None,
        "V" => {
            let off = flag(f);
            let (has_sites, sites) = match take(f) { "0" => (false, vec![]), "1" => (true, strs(f)), x => panic!("bad sites {x}") };
            let control = match take(f) { "e" => h::Control::Enforced, "s" => h::Control::SearchOnly, "n" => h::Control::Unforced, x => panic!("bad control {x}") };
            let searches = (0..count(f)).map(|_| {
                let (i, q) = (count(f), text(f));
                let status = match take(f) { "o" => h::SearchStatus::Fine, "e" => h::SearchStatus::Empty, "f" => h::SearchStatus::Failed, "u" => h::SearchStatus::Unknown, x => panic!("bad status {x}") };
                h::Search { i, q, status, error: otext(f) }
            }).collect();
            let sources = (0..count(f)).map(|_| { let (n, url, host) = (count(f), text(f), text(f)); h::WSource { n, url, host, title: otext(f), out_of_scope: flag(f) } }).collect();
            let cited = (0..count(f)).map(|_| {
                let url = text(f);
                let state = match take(f) {
                    "o" => h::CiteState::Opened, "l" => h::CiteState::Listed, "f" => h::CiteState::OpenFailed, "u" => h::CiteState::OpenUnknown,
                    "s" => h::CiteState::SameHost, "t" => h::CiteState::Trimmed, "k" => h::CiteState::Unknown, x => panic!("bad state {x}") };
                let cite_ref = match take(f) { "-" => None, "R" => { let n = count(f); Some(h::Ref { n, turn_id: otext(f) }) } x => panic!("bad ref {x}") };
                h::WCite { url, state, cite_ref, out_of_scope: flag(f) }
            }).collect();
            let dropped = match take(f) { "-" => None, "D" => Some(h::Dropped { searches: ouint(f), sources: ouint(f), cited: ouint(f) }), x => panic!("bad dropped {x}") };
            Some(h::Web { off, has_sites, sites, control, searches, sources, cited, dropped })
        }
        x => panic!("bad web {x}"),
    }
}
fn no_web() -> h::Web {
    h::Web { off: false, has_sites: false, sites: vec![], control: h::Control::Enforced, searches: vec![], sources: vec![], cited: vec![], dropped: None }
}
fn evidence(f: &mut It) -> (h::Evidence, bool, h::Web) {
    let sources = (0..count(f)).map(|_| source(f)).collect();
    let cited = (0..count(f)).map(|_| { let (s, c) = (count(f), count(f)); let l = loc(f); h::Cite { s, c, loc: l, turn_id: otext(f) } }).collect();
    let unknown = strs(f);
    let (cited_dropped, items_dropped, sources_dropped) = (ouint(f), ouint(f), ouint(f));
    let skipped = (0..count(f)).map(|_| { let name = text(f); let o = origin(take(f)); let reason = text(f); h::Skipped { name, origin: o, reason, reason_i18n: wire(f) } }).collect();
    let w = web(f);
    (h::Evidence { sources, cited, unknown, cited_dropped, items_dropped, sources_dropped, skipped }, w.is_some(), w.unwrap_or_else(no_web))
}
fn open(f: &mut It) -> h::Open {
    let (s, c, name, k, o) = (count(f), count(f), text(f), kind(take(f)), origin(take(f)));
    let l = loc(f);
    let (defined_in, matched) = (text(f), flag(f));
    let reason = match take(f) { "-" => None, "c" => Some(h::OReason::Changed), "m" => Some(h::OReason::Missing), "r" => Some(h::OReason::Removed), "u" => Some(h::OReason::Unavailable), x => panic!("bad reason {x}") };
    let (reason_text, excerpt) = (otext(f), otext(f));
    let excerpt_at = match take(f) { "-" => None, "A" => { let offset = count(f); Some(h::At { offset, line: ouint(f) }) } x => panic!("bad at {x}") };
    h::Open { s, c, name, kind: k, origin: o, loc: l, defined_in, matched, reason, reason_text, excerpt, excerpt_at }
}
fn preview(f: &mut It) -> h::Preview {
    let files = (0..count(f)).map(|_| {
        let (path, version) = (text(f), text(f));
        let matches = (0..count(f)).map(|_| {
            let (line, start, end) = (count(f), count(f), count(f));
            let (t, after, line_text) = (text(f), text(f), text(f));
            h::Match { line, start, end, text: t, after, line_text, line_offset: ouint(f) }
        }).collect();
        h::RFile { path, version, matches }
    }).collect();
    let skipped = (0..count(f)).map(|_| { let (path, reason) = (text(f), text(f)); h::PSkip { path, reason, reason_i18n: wire(f) } }).collect();
    let truncated = flag(f);
    let truncated_reason = otext(f);
    h::Preview { files, skipped, truncated, truncated_reason, truncated_reason_i18n: wire(f) }
}
fn replaced(f: &mut It) -> h::Replaced {
    let files = (0..count(f)).map(|_| { let path = text(f); h::Done { path, count: count(f) } }).collect();
    let skipped = (0..count(f)).map(|_| { let path = text(f); let line = ouint(f); let reason = text(f); h::RSkip { path, line, reason, reason_i18n: wire(f) } }).collect();
    h::Replaced { files, skipped }
}

enum Case { Ev(h::Evidence, bool, h::Web), Open(h::Open), Prev(h::Preview), Rep(h::Replaced) }

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        let case = match take(&mut f) {
            "e" => { let (e, has, w) = evidence(&mut f); Case::Ev(e, has, w) }
            "o" => Case::Open(open(&mut f)),
            "p" => Case::Prev(preview(&mut f)),
            "d" => Case::Rep(replaced(&mut f)),
            x => panic!("bad kind {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

macro_rules! mapen {
    ($name:ident, $ty:ident, $($v:ident),+) => { fn $name(x: &h::$ty) -> e::$ty { match x { $(h::$ty::$v => e::$ty::$v),+ } } };
}

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        mapen!(m_kind, DocKind, Pdf, Docx, Xlsx, Csv, Text, Image, Unknown, Unsupported);
        mapen!(m_origin, Origin, Request, Project);
        mapen!(m_mode, SrcMode, Full, Search);
        mapen!(m_control, Control, Enforced, SearchOnly, Unforced);
        mapen!(m_status, SearchStatus, Fine, Empty, Failed, Unknown);
        mapen!(m_state, CiteState, Opened, Listed, OpenFailed, OpenUnknown, SameHost, Trimmed, Unknown);
        mapen!(m_reason, OReason, Changed, Missing, Removed, Unavailable);
        mapen!(m_slot, SlotKind, Null, Text, Bad);
        fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn slot(x: &h::Slot) -> e::Slot { e::Slot { kind: m_slot(&x.kind), text: opt(&x.text, wire) } }
        fn strs(x: &[String]) -> Vec<String> { list(x, |s| t(s)) }
        fn loc(x: &h::Loc) -> e::Loc {
            match x {
                h::Loc::Page(a) => e::Loc::Page(*a), h::Loc::Block(a, b) => e::Loc::Block(*a, *b), h::Loc::Lines(a, b) => e::Loc::Lines(*a, *b), h::Loc::Image => e::Loc::Image,
                h::Loc::Cells(s, r, a, b, c, d) => e::Loc::Cells(t(s), t(r), *a, *b, *c, *d),
            }
        }
        fn source(x: &h::Source) -> e::Source {
            e::Source { n: x.n, name: t(&x.name), kind: m_kind(&x.kind), origin: m_origin(&x.origin), attachment_id: opt(&x.attachment_id, |s| t(s)),
                project_id: opt(&x.project_id, |s| t(s)), source_id: opt(&x.source_id, |s| t(s)), mode: m_mode(&x.mode), included: x.included, total: x.total,
                omitted: strs(&x.omitted), has_omitted_i18n: x.has_omitted_i18n, omitted_i18n: list(&x.omitted_i18n, slot),
                notes: strs(&x.notes), has_notes_i18n: x.has_notes_i18n, notes_i18n: list(&x.notes_i18n, slot) }
        }
        fn evidence(x: &h::Evidence) -> e::Evidence {
            e::Evidence { sources: list(&x.sources, source), cited: list(&x.cited, |c| e::Cite { s: c.s, c: c.c, loc: loc(&c.loc), turn_id: opt(&c.turn_id, |s| t(s)) }),
                unknown: strs(&x.unknown), cited_dropped: x.cited_dropped, items_dropped: x.items_dropped, sources_dropped: x.sources_dropped,
                skipped: list(&x.skipped, |k| e::Skipped { name: t(&k.name), origin: m_origin(&k.origin), reason: t(&k.reason), reason_i18n: opt(&k.reason_i18n, wire) }) }
        }
        fn web(x: &h::Web) -> e::Web {
            e::Web { off: x.off, has_sites: x.has_sites, sites: strs(&x.sites), control: m_control(&x.control),
                searches: list(&x.searches, |s| e::Search { i: s.i, q: t(&s.q), status: m_status(&s.status), error: opt(&s.error, |v| t(v)) }),
                sources: list(&x.sources, |s| e::WSource { n: s.n, url: t(&s.url), host: t(&s.host), title: opt(&s.title, |v| t(v)), out_of_scope: s.out_of_scope }),
                cited: list(&x.cited, |c| e::WCite { url: t(&c.url), state: m_state(&c.state), cite_ref: opt(&c.cite_ref, |r| e::Ref { n: r.n, turn_id: opt(&r.turn_id, |v| t(v)) }),
                    out_of_scope: c.out_of_scope }),
                dropped: opt(&x.dropped, |d| e::Dropped { searches: d.searches, sources: d.sources, cited: d.cited }) }
        }
        fn open(x: &h::Open) -> e::Open {
            e::Open { s: x.s, c: x.c, name: t(&x.name), kind: m_kind(&x.kind), origin: m_origin(&x.origin), loc: loc(&x.loc), defined_in: t(&x.defined_in), matched: x.matched,
                reason: opt(&x.reason, m_reason), reason_text: opt(&x.reason_text, |s| t(s)), excerpt: opt(&x.excerpt, |s| t(s)),
                excerpt_at: opt(&x.excerpt_at, |a| e::At { offset: a.offset, line: a.line }) }
        }
        fn preview(x: &h::Preview) -> e::Preview {
            e::Preview {
                files: list(&x.files, |f| e::RFile { path: t(&f.path), version: t(&f.version), matches: list(&f.matches, |m| e::Match { line: m.line, start: m.start, end: m.end,
                    text: t(&m.text), after: t(&m.after), line_text: t(&m.line_text), line_offset: m.line_offset }) }),
                skipped: list(&x.skipped, |k| e::PSkip { path: t(&k.path), reason: t(&k.reason), reason_i18n: opt(&k.reason_i18n, wire) }),
                truncated: x.truncated, truncated_reason: opt(&x.truncated_reason, |s| t(s)), truncated_reason_i18n: opt(&x.truncated_reason_i18n, wire),
            }
        }
        fn replaced(x: &h::Replaced) -> e::Replaced {
            e::Replaced { files: list(&x.files, |f| e::Done { path: t(&f.path), count: f.count }),
                skipped: list(&x.skipped, |k| e::RSkip { path: t(&k.path), line: k.line, reason: t(&k.reason), reason_i18n: opt(&k.reason_i18n, wire) }) }
        }
        pub enum Rec { Ev(e::Evidence, bool, e::Web), Open(e::Open), Prev(e::Preview), Rep(e::Replaced) }
        pub fn rec(c: &Case) -> Rec {
            match c { Case::Ev(x, has, w) => Rec::Ev(evidence(x), *has, web(w)), Case::Open(x) => Rec::Open(open(x)), Case::Prev(x) => Rec::Prev(preview(x)), Case::Rep(x) => Rec::Rep(replaced(x)) }
        }
        pub fn exec(r: &Rec) -> String {
            match r { Rec::Ev(x, has, w) => sol::evidence_of(x, *has, w), Rec::Open(x) => sol::evidence_open_of(x), Rec::Prev(x) => sol::replace_preview_of(x), Rec::Rep(x) => sol::replaced_of(x) }
                .as_str().to_string()
        }
        // timed: the shaped text is dropped as returned (no copy)
        pub fn shape(r: &Rec) {
            match r {
                Rec::Ev(x, has, w) => { black_box(sol::evidence_of(black_box(x), *has, black_box(w))); }
                Rec::Open(x) => { black_box(sol::evidence_open_of(black_box(x))); }
                Rec::Prev(x) => { black_box(sol::replace_preview_of(black_box(x))); }
                Rec::Rep(x) => { black_box(sol::replaced_of(black_box(x))); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String {
        match r.0 { Case::Ev(x, has, w) => h::evidence_of(x, *has, w), Case::Open(x) => h::evidence_open_of(x), Case::Prev(x) => h::replace_preview_of(x), Case::Rep(x) => h::replaced_of(x) }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Ev(x, has, w) => { black_box(h::evidence_of(black_box(x), *has, black_box(w))); }
            Case::Open(x) => { black_box(h::evidence_open_of(black_box(x))); }
            Case::Prev(x) => { black_box(h::replace_preview_of(black_box(x))); }
            Case::Rep(x) => { black_box(h::replaced_of(black_box(x))); }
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
// evidence_of_S: 2 sources, 3 cites, no web, 1e5 calls. evidence_of_M: 20 sources with 10-item i18n lists, 100 cites, web with 20 searches /
// 60 sources / 30 cites, 1e4 calls. evidence_of_L: 500 skipped reasons with paths, 200 calls. evidence_open_of_S: 1e6 calls.
// replace_preview_of_M: 50 files x 20 matches, 1e3 calls. replaced_of_S: 1e5 calls.
fn cell_wire(key: &str) -> Option<h::WireText> {
    Some(h::WireText { key: key.into(), has_args: true, args: vec![
        h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/proj/src/main.rs".into()) }, h::WireArg { name: "n".into(), value: h::ArgVal::Num("3".into()) }] })
}
fn cell_slots(n: usize) -> Vec<h::Slot> {
    (0..n).map(|i| if i % 3 == 2 { h::Slot { kind: h::SlotKind::Null, text: None } } else { h::Slot { kind: h::SlotKind::Text, text: cell_wire("wireWork.evidence.omitted") } }).collect()
}
fn cell_source(i: usize, items: usize) -> h::Source {
    let some = |s: &str| Some(s.to_string());
    h::Source { n: i + 1, name: format!("보고서 {i}.pdf"), kind: h::DocKind::Pdf, origin: if i % 2 == 0 { h::Origin::Request } else { h::Origin::Project },
        attachment_id: if i % 2 == 0 { Some(format!("att-{i}")) } else { None }, project_id: if i % 2 == 1 { some("proj-1") } else { None }, source_id: if i % 2 == 1 { Some(format!("src-{i}")) } else { None },
        mode: h::SrcMode::Full, included: 12, total: 40,
        omitted: (0..items).map(|k| format!("p.{} 은 /Users/me/doc/{i}/page{k}.png 를 못 읽었다", k + 1)).collect(), has_omitted_i18n: items > 0, omitted_i18n: cell_slots(items),
        notes: (0..items).map(|k| format!("note {k}: 표를 잘라 일부만 실었다")).collect(), has_notes_i18n: items > 0, notes_i18n: cell_slots(items) }
}
fn cell_cite(i: usize) -> h::Cite {
    h::Cite { s: i % 20 + 1, c: i + 1, loc: match i % 5 { 0 => h::Loc::Page(i + 1), 1 => h::Loc::Block(i, i + 2), 2 => h::Loc::Cells("Sheet1".into(), "A1:C9".into(), 1, 9, 1, 3),
        3 => h::Loc::Lines(i, i + 5), _ => h::Loc::Image }, turn_id: if i % 2 == 0 { Some(format!("turn-{i}")) } else { None } }
}
fn cell_web() -> h::Web {
    let some = |s: &str| Some(s.to_string());
    h::Web { off: false, has_sites: true, sites: vec!["example.com".into(), "docs.rs".into()], control: h::Control::SearchOnly,
        searches: (0..20).map(|i| h::Search { i: i + 1, q: format!("query {i} 한글 검색어"), status: if i % 4 == 3 { h::SearchStatus::Failed } else { h::SearchStatus::Fine },
            error: if i % 4 == 3 { some("network error at /Users/me/x") } else { None } }).collect(),
        sources: (0..60).map(|i| h::WSource { n: i + 1, url: format!("https://example.com/page/{i}?q=1"), host: "example.com".into(), title: if i % 2 == 0 { Some(format!("Page {i}")) } else { None },
            out_of_scope: i % 7 == 0 }).collect(),
        cited: (0..30).map(|i| h::WCite { url: format!("https://example.com/page/{i}"), state: match i % 3 { 0 => h::CiteState::Opened, 1 => h::CiteState::Listed, _ => h::CiteState::Trimmed },
            cite_ref: if i % 2 == 0 { Some(h::Ref { n: i + 1, turn_id: some("turn-1") }) } else { None }, out_of_scope: false }).collect(),
        dropped: Some(h::Dropped { searches: None, sources: Some(4), cited: Some(1) }) }
}
fn cell_open() -> h::Open {
    h::Open { s: 3, c: 7, name: "보고서.pdf".into(), kind: h::DocKind::Pdf, origin: h::Origin::Project, loc: h::Loc::Cells("Sheet1".into(), "A1:C9".into(), 1, 9, 1, 3),
        defined_in: "R2".into(), matched: false, reason: Some(h::OReason::Changed), reason_text: Some("파일이 /Users/me/doc/a.pdf 에서 바뀌었다".into()),
        excerpt: Some("매출은 전년 대비 12% 늘었다".into()), excerpt_at: Some(h::At { offset: 120, line: Some(4) }) }
}
fn cell_preview() -> h::Preview {
    h::Preview {
        files: (0..50).map(|i| h::RFile { path: format!("src/module{i}/file{i}.rs"), version: "a".repeat(64), matches: (0..20).map(|k| h::Match { line: k + 1, start: 4, end: 9,
            text: "token".into(), after: "ized value".into(), line_text: format!("    let token = parse(\"{i}-{k}\"); // 한글 주석"), line_offset: if k % 3 == 0 { Some(k) } else { None } }).collect() }).collect(),
        skipped: (0..5).map(|i| h::PSkip { path: format!("big{i}.bin"), reason: "너무 커서 건너뜀".into(), reason_i18n: cell_wire("wireWork.replace.tooBig") }).collect(),
        truncated: true, truncated_reason: Some("일치가 너무 많아 일부만 보여 줘".into()), truncated_reason_i18n: cell_wire("wireWork.replace.truncated"),
    }
}
fn cell_replaced() -> h::Replaced {
    h::Replaced { files: (0..8).map(|i| h::Done { path: format!("src/m{i}.rs"), count: i + 1 }).collect(),
        skipped: (0..3).map(|i| h::RSkip { path: format!("x{i}.rs"), line: if i % 2 == 0 { Some(i + 10) } else { None }, reason: "바뀌어서 건너뜀".into(), reason_i18n: cell_wire("wireWork.replace.changed") }).collect() }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = match name {
                "evidence_of_S" => Case::Ev(h::Evidence { sources: (0..2).map(|i| cell_source(i, 2)).collect(), cited: (0..3).map(cell_cite).collect(), unknown: vec![],
                    cited_dropped: None, items_dropped: None, sources_dropped: None, skipped: vec![] }, false, no_web()),
                "evidence_of_M" => Case::Ev(h::Evidence { sources: (0..20).map(|i| cell_source(i, 10)).collect(), cited: (0..100).map(cell_cite).collect(), unknown: vec!["S9-1".into()],
                    cited_dropped: Some(3), items_dropped: None, sources_dropped: None, skipped: vec![] }, true, cell_web()),
                "evidence_of_L" => Case::Ev(h::Evidence { sources: vec![], cited: vec![], unknown: vec![], cited_dropped: None, items_dropped: None, sources_dropped: None,
                    skipped: (0..500).map(|i| h::Skipped { name: format!("file{i}.pdf"), origin: h::Origin::Project, reason: format!("/Users/me/proj/dir{i}/file{i}.pdf 는 너무 커서 건너뜀 (path /Users/me/x)"),
                        reason_i18n: cell_wire("wireWork.evidence.skipped") }).collect() }, false, no_web()),
                "evidence_open_of_S" => Case::Open(cell_open()),
                "replace_preview_of_M" => Case::Prev(cell_preview()),
                "replaced_of_S" => Case::Rep(cell_replaced()),
                other => panic!("unknown cell {other}"),
            };
            let r = $a::rec(&case);
            bench(lane, name, rounds, calls, || { $a::shape(&r); });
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

