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
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) {
        "-" => None,
        "W" => {
            let key = text(f);
            let has_args = flag(f);
            let args = (0..num(f)).map(|_| {
                let name = text(f);
                let value = match take(f) { "S" => h::ArgVal::Str(text(f)), "N" => h::ArgVal::Num(text(f)), "O" => h::ArgVal::Other, x => panic!("bad arg {x}") };
                h::WireArg { name, value }
            }).collect();
            Some(h::WireText { key, has_args, args })
        }
        x => panic!("bad wire {x}"),
    }
}
fn untitled(f: &mut It) -> Option<h::Untitled> {
    match take(f) { "-" => None, "U" => Some(h::Untitled { delegations: num(f), children: num(f), attachments: num(f) }), x => panic!("bad untitled {x}") }
}
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
fn vstatus(x: &str) -> h::VStatus { match x { "planned" => h::VStatus::Planned, "done" => h::VStatus::Done, "skipped" => h::VStatus::Skipped, _ => panic!("bad status {x}") } }
fn cstate(x: &str) -> Option<h::CState> {
    Some(match x { "-" => return None, "working" => h::CState::Working, "done" => h::CState::Done, "waiting-user" => h::CState::WaitingUser, "blocked" => h::CState::Blocked, _ => panic!("bad state {x}") })
}
fn effect(x: &str) -> Option<h::Effect> {
    Some(match x { "-" => return None, "read" => h::Effect::Read, "view" => h::Effect::View, "change" => h::Effect::Change, _ => panic!("bad effect {x}") })
}
fn aoutcome(x: &str) -> Option<h::AOutcome> {
    Some(match x {
        "-" => return None, "done" => h::AOutcome::Done, "accepted" => h::AOutcome::Accepted, "blocked" => h::AOutcome::Blocked, "conflict" => h::AOutcome::Conflict,
        "partial" => h::AOutcome::Partial, "failed" => h::AOutcome::Failed, "unknown" => h::AOutcome::Unknown, _ => panic!("bad outcome {x}"),
    })
}
fn vkind(x: &str) -> h::VKind {
    match x {
        "ai" => h::VKind::Ai, "app" => h::VKind::App, "outside" => h::VKind::Outside, "op" => h::VKind::Op, "overlap" => h::VKind::Overlap,
        "first" => h::VKind::First, "now" => h::VKind::Now, _ => panic!("bad kind {x}"),
    }
}
fn vstate(x: &str) -> h::VState {
    match x { "present" => h::VState::Present, "absent" => h::VState::Absent, "unknown" => h::VState::Unknown, "gone" => h::VState::Gone, _ => panic!("bad state {x}") }
}
fn flagk(x: &str) -> h::Flag {
    match x {
        "mixed" => h::Flag::Mixed, "incomplete" => h::Flag::Incomplete, "unrecorded" => h::Flag::Unrecorded, "app" => h::Flag::App, "unconfirmed" => h::Flag::Unconfirmed,
        _ => panic!("bad flag {x}"),
    }
}
fn fkind(x: &str) -> Option<h::FKind> {
    Some(match x { "-" => return None, "file" => h::FKind::File, "exec" => h::FKind::Exec, "link" => h::FKind::Link, _ => panic!("bad file kind {x}") })
}
fn nstate(x: &str) -> h::NState {
    match x { "present" => h::NState::Present, "absent" => h::NState::Absent, "link" => h::NState::Link, "other" => h::NState::Other, _ => panic!("bad now state {x}") }
}
fn source(f: &mut It) -> h::Source {
    h::Source { id: text(f), at: text(f), session_id: otext(f), turn_id: otext(f), title: otext(f), untitled: untitled(f), deleted: flag(f) }
}
fn line(f: &mut It) -> h::Line {
    let (id, kind, at, state, file_kind) = (text(f), vkind(take(f)), text(f), vstate(take(f)), fkind(take(f)));
    let (size, sha256, session_id, turn_id, title, engine, model) = (ouint(f), otext(f), otext(f), otext(f), otext(f), otext(f), otext(f));
    let (untitled, deleted, added, removed) = (untitled(f), flag(f), ouint(f), ouint(f));
    let sources = if flag(f) { Some(list(f, source)) } else { assert_eq!(take(f), "0"); None };
    let flags = list(f, |f| flagk(take(f)));
    h::Line { id, kind, at, state, file_kind, size, sha256, session_id, turn_id, title, engine, model, untitled, deleted, added, removed, sources, flags }
}

enum Case {
    Card { card: h::Card, halted: bool, auto: Option<h::Auto> },
    Action(h::Rec),
    Versions(h::List),
    View(h::View),
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "c" => {
                let f = &mut f;
                let (deliverable, done) = (text(f), list(f, text));
                let targets = match take(f) {
                    "-" => None,
                    "G" => Some(h::Targets { confirmed: num(f), candidate: num(f), unknown: num(f), note: otext(f) }),
                    x => panic!("bad targets {x}"),
                };
                let verify = if flag(f) { Some(list(f, |f| h::Verify { label: text(f), status: vstatus(take(f)) })) } else { assert_eq!(take(f), "0"); None };
                let conflicts = if flag(f) { Some(list(f, text)) } else { assert_eq!(take(f), "0"); None };
                let (state, by_turn, updated_at, halted) = (cstate(take(f)), otext(f), text(f), flag(f));
                let auto = match take(f) { "-" => None, "A" => Some(h::Auto { count: num(f), stopped: flag(f) }), x => panic!("bad auto {x}") };
                Case::Card { card: h::Card { deliverable, done, targets, verify, conflicts, state, by_turn, updated_at }, halted, auto }
            }
            "p" => {
                let f = &mut f;
                let (id, action, summary, at, ok, auto) = (text(f), text(f), text(f), text(f), flag(f), flag(f));
                let display = match take(f) {
                    "-" => None,
                    "D" => Some(h::Display { effect: effect(take(f)), outcome: aoutcome(take(f)), detail: otext(f), detail_i18n: wire(f) }),
                    x => panic!("bad display {x}"),
                };
                Case::Action(h::Rec { id, action, summary, at, ok, auto, display })
            }
            "l" => {
                let f = &mut f;
                let (name, versions, more) = (text(f), list(f, line), flag(f));
                let now = h::Now { state: nstate(take(f)), size: ouint(f), sha256: otext(f), unrecorded: flag(f), app: flag(f) };
                Case::Versions(h::List { name, versions, more, now })
            }
            "v" => {
                let f = &mut f;
                let (id, base_id, state, base_state, viewable) = (text(f), text(f), vstate(take(f)), vstate(take(f)), flag(f));
                let (reason, reason_i18n, text_, base_text, image) = (otext(f), wire(f), otext(f), otext(f), flag(f));
                Case::View(h::View { id, base_id, state, base_state, viewable, reason, reason_i18n, text: text_, base_text, image })
            }
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
// The hand model keeps `Option<Vec<_>>`; the Pruv records take a flag and a list (GAPFIX11-D1).
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn untitled(u: &h::Untitled) -> e::Untitled { e::Untitled { delegations: u.delegations, children: u.children, attachments: u.attachments } }
        fn vstatus(x: h::VStatus) -> e::VStatus { match x { h::VStatus::Planned => e::VStatus::Planned, h::VStatus::Done => e::VStatus::Done, h::VStatus::Skipped => e::VStatus::Skipped } }
        fn vstate(x: h::VState) -> e::VState {
            match x { h::VState::Present => e::VState::Present, h::VState::Absent => e::VState::Absent, h::VState::Unknown => e::VState::Unknown, h::VState::Gone => e::VState::Gone }
        }
        fn card(x: &h::Card) -> e::Card {
            e::Card {
                deliverable: t(&x.deliverable), done: list(&x.done, |s| t(s)),
                targets: opt(&x.targets, |g| e::Targets { confirmed: g.confirmed, candidate: g.candidate, unknown: g.unknown, note: opt(&g.note, |s| t(s)) }),
                has_verify: x.verify.is_some(), verify: list(x.verify.as_deref().unwrap_or(&[]), |v| e::Verify { label: t(&v.label), status: vstatus(v.status) }),
                has_conflicts: x.conflicts.is_some(), conflicts: list(x.conflicts.as_deref().unwrap_or(&[]), |s| t(s)),
                state: x.state.map(|s| match s { h::CState::Working => e::CState::Working, h::CState::Done => e::CState::Done, h::CState::WaitingUser => e::CState::WaitingUser,
                    h::CState::Blocked => e::CState::Blocked }),
                by_turn: opt(&x.by_turn, |s| t(s)), updated_at: t(&x.updated_at),
            }
        }
        fn action(x: &h::Rec) -> e::Rec {
            e::Rec { id: t(&x.id), action: t(&x.action), summary: t(&x.summary), at: t(&x.at), ok: x.ok, auto: x.auto,
                display: opt(&x.display, |d| e::Display {
                    effect: d.effect.map(|v| match v { h::Effect::Read => e::Effect::Read, h::Effect::View => e::Effect::View, h::Effect::Change => e::Effect::Change }),
                    outcome: d.outcome.map(|v| match v {
                        h::AOutcome::Done => e::AOutcome::Done, h::AOutcome::Accepted => e::AOutcome::Accepted, h::AOutcome::Blocked => e::AOutcome::Blocked,
                        h::AOutcome::Conflict => e::AOutcome::Conflict, h::AOutcome::Partial => e::AOutcome::Partial, h::AOutcome::Failed => e::AOutcome::Failed,
                        h::AOutcome::Unknown => e::AOutcome::Unknown }),
                    detail: opt(&d.detail, |s| t(s)), detail_i18n: opt(&d.detail_i18n, wire) }) }
        }
        fn source(s: &h::Source) -> e::Source {
            e::Source { id: t(&s.id), at: t(&s.at), session_id: opt(&s.session_id, |v| t(v)), turn_id: opt(&s.turn_id, |v| t(v)), title: opt(&s.title, |v| t(v)),
                untitled: opt(&s.untitled, untitled), deleted: s.deleted }
        }
        fn line(l: &h::Line) -> e::Line {
            e::Line {
                id: t(&l.id),
                kind: match l.kind { h::VKind::Ai => e::VKind::Ai, h::VKind::App => e::VKind::App, h::VKind::Outside => e::VKind::Outside, h::VKind::Op => e::VKind::Op,
                    h::VKind::Overlap => e::VKind::Overlap, h::VKind::First => e::VKind::First, h::VKind::Now => e::VKind::Now },
                at: t(&l.at), state: vstate(l.state),
                file_kind: l.file_kind.map(|k| match k { h::FKind::File => e::FKind::File, h::FKind::Exec => e::FKind::Exec, h::FKind::Link => e::FKind::Link }),
                size: l.size, sha256: opt(&l.sha256, |v| t(v)), session_id: opt(&l.session_id, |v| t(v)), turn_id: opt(&l.turn_id, |v| t(v)), title: opt(&l.title, |v| t(v)),
                engine: opt(&l.engine, |v| t(v)), model: opt(&l.model, |v| t(v)), untitled: opt(&l.untitled, untitled), deleted: l.deleted, added: l.added, removed: l.removed,
                has_sources: l.sources.is_some(), sources: list(l.sources.as_deref().unwrap_or(&[]), source),
                flags: list(&l.flags, |f| match f { h::Flag::Mixed => e::Flag::Mixed, h::Flag::Incomplete => e::Flag::Incomplete, h::Flag::Unrecorded => e::Flag::Unrecorded,
                    h::Flag::App => e::Flag::App, h::Flag::Unconfirmed => e::Flag::Unconfirmed }),
            }
        }
        fn versions(x: &h::List) -> e::List {
            e::List { name: t(&x.name), versions: list(&x.versions, line), more: x.more, now: e::Now {
                state: match x.now.state { h::NState::Present => e::NState::Present, h::NState::Absent => e::NState::Absent, h::NState::Link => e::NState::Link, h::NState::Other => e::NState::Other },
                size: x.now.size, sha256: opt(&x.now.sha256, |v| t(v)), unrecorded: x.now.unrecorded, app: x.now.app } }
        }
        fn view(x: &h::View) -> e::View {
            e::View { id: t(&x.id), base_id: t(&x.base_id), state: vstate(x.state), base_state: vstate(x.base_state), viewable: x.viewable, reason: opt(&x.reason, |v| t(v)),
                reason_i18n: opt(&x.reason_i18n, wire), text: opt(&x.text, |v| t(v)), base_text: opt(&x.base_text, |v| t(v)), image: x.image }
        }
        pub enum Rec { Card { card: e::Card, halted: bool, auto: Option<e::Auto> }, Action(e::Rec), Versions(e::List), View(e::View) }
        pub fn rec(c: &Case) -> Rec {
            match c {
                Case::Card { card: x, halted, auto } => Rec::Card { card: card(x), halted: *halted, auto: opt(auto, |a| e::Auto { count: a.count, stopped: a.stopped }) },
                Case::Action(x) => Rec::Action(action(x)),
                Case::Versions(x) => Rec::Versions(versions(x)),
                Case::View(x) => Rec::View(view(x)),
            }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Card { card, halted, auto } => sol::work_card_of(card, *halted, *auto).as_str().to_string(),
                Rec::Action(x) => sol::app_action_line_of(x).as_str().to_string(),
                Rec::Versions(x) => sol::file_version_list_of(x).as_str().to_string(),
                Rec::View(x) => sol::file_version_view_of(x).as_str().to_string(),
            }
        }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec) {
            match r {
                Rec::Card { card, halted, auto } => { black_box(sol::work_card_of(black_box(card), *halted, black_box(*auto))); }
                Rec::Action(x) => { black_box(sol::app_action_line_of(black_box(x))); }
                Rec::Versions(x) => { black_box(sol::file_version_list_of(black_box(x))); }
                Rec::View(x) => { black_box(sol::file_version_view_of(black_box(x))); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String {
        match r.0 {
            Case::Card { card, halted, auto } => h::work_card_of(card, *halted, *auto),
            Case::Action(x) => h::app_action_line_of(x),
            Case::Versions(x) => h::file_version_list_of(x),
            Case::View(x) => h::file_version_view_of(x),
        }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Card { card, halted, auto } => { black_box(h::work_card_of(black_box(card), *halted, black_box(*auto))); }
            Case::Action(x) => { black_box(h::app_action_line_of(black_box(x))); }
            Case::Versions(x) => { black_box(h::file_version_list_of(black_box(x))); }
            Case::View(x) => { black_box(h::file_version_view_of(black_box(x))); }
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
// work_card_of_S: 3 done, targets, 4 verify rows, 1e6 calls. _M: 50 done, 200 verify rows, 50 conflicts, 1e4 calls.
// app_action_line_of_S: display with i18n args, 1e6 calls. file_version_list_of_M: 100 versions with 20 sources each and flags, 1e4 calls;
// _L: 5000 versions, 100 calls. file_version_view_of_M: two 64 KiB texts, 1e4 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn card_case(done: usize, verify: usize, conflicts: usize) -> Case {
    Case::Card { card: h::Card {
        deliverable: "폰에 보내는 작업 카드 모양을 Pruv 로 옮긴다".into(),
        done: (0..done).map(|i| format!("완료 조건 {i}: 케이스 전부 통과 \"quote\"")).collect(),
        targets: Some(h::Targets { confirmed: 3, candidate: 2, unknown: 1, note: some("후보는 읽기만 했다") }),
        verify: Some((0..verify).map(|i| h::Verify { label: format!("검증 {i}"), status: [h::VStatus::Planned, h::VStatus::Done, h::VStatus::Skipped][i % 3] }).collect()),
        conflicts: if conflicts > 0 { Some((0..conflicts).map(|i| format!("범위 밖 {i}")).collect()) } else { None },
        state: Some(h::CState::Working), by_turn: some("turn-0042"), updated_at: "2026-12-10T03:04:05.000Z".into(),
    }, halted: true, auto: Some(h::Auto { count: 1, stopped: true }) }
}
fn version_line(i: usize, sources: usize) -> h::Line {
    h::Line { id: format!("cp-{i:05}"), kind: h::VKind::Ai, at: "2026-12-10T03:04:05.000Z".into(), state: h::VState::Present, file_kind: Some(h::FKind::File), size: Some(1000 + i),
        sha256: some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"), session_id: some("ses-0001"), turn_id: some("turn-0042"), title: some("리팩터링 작업"),
        engine: some("claude"), model: some("claude-opus-5-5"), untitled: None, deleted: false, added: Some(12), removed: Some(3),
        sources: if sources > 0 { Some((0..sources).map(|j| h::Source { id: format!("cp-{i:05}-{j}"), at: "2026-12-10T03:04:05.000Z".into(), session_id: some("ses-0001"),
            turn_id: some("turn-0042"), title: some("리팩터링 작업"), untitled: None, deleted: false }).collect()) } else { None },
        flags: vec![h::Flag::Mixed, h::Flag::Unrecorded] }
}
fn cell_case(name: &str) -> Case {
    match name {
        "work_card_of_S" => card_case(3, 4, 0),
        "work_card_of_M" => card_case(50, 200, 50),
        "app_action_line_of_S" => Case::Action(h::Rec { id: "act-0001".into(), action: "changes.commit".into(), summary: "변경을 커밋했다".into(), at: "2026-12-10T03:04:05.000Z".into(), ok: true, auto: false,
            display: Some(h::Display { effect: Some(h::Effect::Change), outcome: Some(h::AOutcome::Done), detail: some("3개 파일을 커밋했다"), detail_i18n: Some(h::WireText { key: "appAction.commit.detail".into(), has_args: true, args: vec![
                h::WireArg { name: "count".into(), value: h::ArgVal::Num("3".into()) }, h::WireArg { name: "branch".into(), value: h::ArgVal::Str("lair/main".into()) }] }) }) }),
        "file_version_list_of_M" | "file_version_list_of_L" => {
            let (n, s) = if name.ends_with('M') { (100, 20) } else { (5000, 0) };
            Case::Versions(h::List { name: "root.pruv".into(), versions: (0..n).map(|i| version_line(i, s)).collect(), more: true,
                now: h::Now { state: h::NState::Present, size: Some(4096), sha256: some("ab".repeat(32).as_str()), unrecorded: true, app: false } })
        }
        "file_version_view_of_M" => {
            let body = "fn main() { println!(\"안녕 \\\"world\\\"\"); }\n".repeat(64 * 1024 / 38 + 1);
            Case::View(h::View { id: "cp-1".into(), base_id: "cp-0".into(), state: h::VState::Present, base_state: h::VState::Present, viewable: true, reason: None, reason_i18n: None,
                text: Some(clip(&body, 64 * 1024)), base_text: Some(clip(&body, 64 * 1024)), image: false })
        }
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = cell_case(name);
            let r = $a::rec(&case);
            bench(lane, name, rounds, calls, || $a::shape(&r));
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
