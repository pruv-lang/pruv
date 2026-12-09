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

// The packet is read into the hand record types (the neutral host model); the Pruv lane converts them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }
fn status(x: &str) -> h::Status {
    match x {
        "idle" => h::Status::Idle, "running" => h::Status::Running, "waiting-approval" => h::Status::WaitingApproval, "stopping" => h::Status::Stopping,
        "completed" => h::Status::Completed, "failed" => h::Status::Failed, "interrupted" => h::Status::Interrupted, "unknown" => h::Status::Unknown,
        _ => panic!("bad status {x}"),
    }
}
fn mark_kind(x: &str) -> h::MarkKind { match x { "same" => h::MarkKind::Same, "new" => h::MarkKind::New, _ => panic!("bad mark kind {x}") } }
fn preview_kind(x: &str) -> h::PreviewKind {
    match x {
        "reply" => h::PreviewKind::Reply, "approval" => h::PreviewKind::Approval, "question" => h::PreviewKind::Question, "sub" => h::PreviewKind::Sub,
        "tool" => h::PreviewKind::Tool, "progress" => h::PreviewKind::Progress, "working" => h::PreviewKind::Working, "failed" => h::PreviewKind::Failed,
        "stopping" => h::PreviewKind::Stopping, "interrupted" => h::PreviewKind::Interrupted, "unknown" => h::PreviewKind::Unknown, "prompt" => h::PreviewKind::Prompt,
        _ => panic!("bad preview kind {x}"),
    }
}
fn approval(x: &str) -> h::Approval { match x { "ask" => h::Approval::Ask, "workspace" => h::Approval::Workspace, "full" => h::Approval::Full, _ => panic!("bad approval {x}") } }
fn term_state(x: &str) -> h::TermState {
    match x { "working" => h::TermState::Working, "waiting" => h::TermState::Waiting, "asking" => h::TermState::Asking, "ended" => h::TermState::Ended, _ => panic!("bad terminal state {x}") }
}
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) {
        "-" => None,
        "W" => {
            let key = text(f);
            let has_args = flag(f);
            let args = list(f, |f| {
                let name = text(f);
                let value = match take(f) { "s" => h::ArgVal::Str(text(f)), "n" => h::ArgVal::Num(text(f)), x => panic!("bad arg kind {x}") };
                h::WireArg { name, value }
            });
            Some(h::WireText { key, has_args, args })
        }
        x => panic!("bad wire {x}"),
    }
}
fn row(f: &mut It) -> h::Row {
    let (id, title, pinned, project_path, model, updated_at, st) = (text(f), text(f), flag(f), text(f), text(f), text(f), status(take(f)));
    let (unread, queued, held, compacting, summarizing, asking, delegating) = (flag(f), num(f), num(f), flag(f), flag(f), flag(f), num(f));
    let (preview, folder_id, tag_id, parent_id, open_question, browser_wait, comment_count) = (text(f), otext(f), otext(f), otext(f), flag(f), flag(f), num(f));
    let (sync_foreign, delegating_commands, chat_folder_path) = (otext(f), num(f), otext(f));
    let marks = list(f, |f| h::Mark { id: text(f), name: text(f), kind: mark_kind(take(f)), next_at: otext(f), paused: flag(f) });
    let run_as = match take(f) { "-" => None, "R" => Some(h::RunAs { person_id: text(f), name: text(f) }), x => panic!("bad runAs {x}") };
    let branch_root = otext(f);
    let origin = match take(f) { "n" => h::Origin::NotWorktree, "u" => h::Origin::Unregistered, "p" => h::Origin::Project(text(f)), x => panic!("bad origin {x}") };
    let (origin_name, project_id) = (otext(f), otext(f));
    let project = match take(f) { "N" => h::Listed::NoNames, "M" => h::Listed::Missing, "K" => h::Listed::Known(text(f)), x => panic!("bad listed {x}") };
    let (engine, account, created_at, working_since) = (otext(f), otext(f), otext(f), otext(f));
    let preview_kind = match take(f) { "-" => None, x => Some(preview_kind(x)) };
    let preview_i18n = wire(f);
    let approval = match take(f) { "-" => None, x => Some(approval(x)) };
    let (effort, locked_reason) = (otext(f), otext(f));
    let locked_reason_i18n = wire(f);
    let terminal = match take(f) {
        "-" => None,
        "X" => {
            let state = match take(f) { "-" => None, x => Some(term_state(x)) };
            let started = match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad started {x}") };
            Some(h::Terminal { state, started, done_at: otext(f) })
        }
        x => panic!("bad terminal {x}"),
    };
    h::Row {
        id, title, pinned, project_path, model, updated_at, status: st, unread, queued, held, compacting, summarizing, asking, delegating, preview, folder_id,
        tag_id, parent_id, open_question, browser_wait, comment_count, sync_foreign, delegating_commands, chat_folder_path, marks, run_as, branch_root, origin,
        origin_name, project_id, project, engine, account, created_at, working_since, preview_kind, preview_i18n, approval, effort, locked_reason,
        locked_reason_i18n, terminal,
    }
}

struct Case { row: h::Row, rev: h::Rev, cleared: bool }

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        assert_eq!(take(&mut f), "r");
        let row = row(&mut f);
        let rev = h::Rev { epoch: text(&mut f), n: num(&mut f) };
        let cleared = flag(&mut f);
        assert!(f.next().is_none(), "packet has extra fields");
        Case { row, rev, cleared }
    }
}

// Record conversion from the host model into the Pruv lane's types.
mod ad_sol {
    use super::*;
    use super::sol as e;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn status(x: h::Status) -> e::Status {
        match x {
            h::Status::Idle => e::Status::Idle, h::Status::Running => e::Status::Running, h::Status::WaitingApproval => e::Status::WaitingApproval,
            h::Status::Stopping => e::Status::Stopping, h::Status::Completed => e::Status::Completed, h::Status::Failed => e::Status::Failed,
            h::Status::Interrupted => e::Status::Interrupted, h::Status::Unknown => e::Status::Unknown,
        }
    }
    fn preview_kind(x: h::PreviewKind) -> e::PreviewKind {
        match x {
            h::PreviewKind::Reply => e::PreviewKind::Reply, h::PreviewKind::Approval => e::PreviewKind::Approval, h::PreviewKind::Question => e::PreviewKind::Question,
            h::PreviewKind::Sub => e::PreviewKind::Sub, h::PreviewKind::Tool => e::PreviewKind::Tool, h::PreviewKind::Progress => e::PreviewKind::Progress,
            h::PreviewKind::Working => e::PreviewKind::Working, h::PreviewKind::Failed => e::PreviewKind::Failed, h::PreviewKind::Stopping => e::PreviewKind::Stopping,
            h::PreviewKind::Interrupted => e::PreviewKind::Interrupted, h::PreviewKind::Unknown => e::PreviewKind::Unknown, h::PreviewKind::Prompt => e::PreviewKind::Prompt,
        }
    }
    fn wire(w: &h::WireText) -> e::WireText {
        e::WireText {
            key: t(&w.key), has_args: w.has_args,
            args: w.args.iter().map(|a| e::WireArg {
                name: t(&a.name),
                value: match &a.value { h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)) },
            }).collect(),
        }
    }
    fn row(r: &h::Row) -> e::Row {
        e::Row {
            id: t(&r.id), title: t(&r.title), pinned: r.pinned, project_path: t(&r.project_path), model: t(&r.model), updated_at: t(&r.updated_at), status: status(r.status),
            unread: r.unread, queued: r.queued, held: r.held, compacting: r.compacting, summarizing: r.summarizing, asking: r.asking, delegating: r.delegating,
            preview: t(&r.preview), folder_id: opt(&r.folder_id, |s| t(s)), tag_id: opt(&r.tag_id, |s| t(s)), parent_id: opt(&r.parent_id, |s| t(s)),
            open_question: r.open_question, browser_wait: r.browser_wait, comment_count: r.comment_count, sync_foreign: opt(&r.sync_foreign, |s| t(s)),
            delegating_commands: r.delegating_commands, chat_folder_path: opt(&r.chat_folder_path, |s| t(s)),
            marks: r.marks.iter().map(|m| e::Mark {
                id: t(&m.id), name: t(&m.name), kind: match m.kind { h::MarkKind::Same => e::MarkKind::Same, h::MarkKind::New => e::MarkKind::New },
                next_at: opt(&m.next_at, |s| t(s)), paused: m.paused }).collect(),
            run_as: opt(&r.run_as, |x| e::RunAs { person_id: t(&x.person_id), name: t(&x.name) }),
            branch_root: opt(&r.branch_root, |s| t(s)),
            origin: match &r.origin { h::Origin::NotWorktree => e::Origin::NotWorktree, h::Origin::Unregistered => e::Origin::Unregistered, h::Origin::Project(id) => e::Origin::Project(t(id)) },
            origin_name: opt(&r.origin_name, |s| t(s)), project_id: opt(&r.project_id, |s| t(s)),
            project: match &r.project { h::Listed::NoNames => e::Listed::NoNames, h::Listed::Missing => e::Listed::Missing, h::Listed::Known(n) => e::Listed::Known(t(n)) },
            engine: opt(&r.engine, |s| t(s)), account: opt(&r.account, |s| t(s)), created_at: opt(&r.created_at, |s| t(s)), working_since: opt(&r.working_since, |s| t(s)),
            preview_kind: r.preview_kind.map(preview_kind), preview_i18n: opt(&r.preview_i18n, wire),
            approval: r.approval.map(|a| match a { h::Approval::Ask => e::Approval::Ask, h::Approval::Workspace => e::Approval::Workspace, h::Approval::Full => e::Approval::Full }),
            effort: opt(&r.effort, |s| t(s)), locked_reason: opt(&r.locked_reason, |s| t(s)), locked_reason_i18n: opt(&r.locked_reason_i18n, wire),
            terminal: opt(&r.terminal, |x| e::Terminal {
                state: x.state.map(|s| match s { h::TermState::Working => e::TermState::Working, h::TermState::Waiting => e::TermState::Waiting,
                    h::TermState::Asking => e::TermState::Asking, h::TermState::Ended => e::TermState::Ended }),
                started: x.started, done_at: opt(&x.done_at, |s| t(s)) }),
        }
    }
    pub struct Rec { row: e::Row, rev: e::Rev, cleared: bool }
    pub fn rec(c: &Case) -> Rec { Rec { row: row(&c.row), rev: e::Rev { epoch: t(&c.rev.epoch), n: c.rev.n }, cleared: c.cleared } }
    pub fn exec(r: &Rec) -> String { sol::row_of(&r.row, &r.rev, r.cleared).as_str().to_string() }
    // timed: the shaped text is dropped as returned (no copy).
    pub fn shape(r: &Rec) { black_box(sol::row_of(black_box(&r.row), black_box(&r.rev), r.cleared)); }
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String { h::row_of(&r.0.row, &r.0.rev, r.0.cleared) }
    pub fn shape(r: &Rec) { black_box(h::row_of(black_box(&r.0.row), black_box(&r.0.rev), r.0.cleared)); }
}

// ---------------------------------------------------------------- perf cells (smoke)
// S: bare row (no optional fields), 1e6 calls. M: every optional field set, 6 schedule marks, project and origin known, terminal, previewI18n with 3 args,
// a 300-unit title so `cut` works, 1e5 calls. M2: three rows cycled: cleared + unregistered origin + Missing project, a worktree origin without a name
// + NoNames project, and a Known project + lockedReason without i18n, 1e5 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn big(unit: &str, n: usize) -> String { clip(&unit.repeat(n / unit.len() + 1), n) }
fn bare() -> h::Row {
    h::Row {
        id: "sess-0001".into(), title: "짧은 제목".into(), pinned: false, project_path: "/Users/me/proj".into(), model: "gpt-6".into(), updated_at: "2026-12-10T00:00:00.000Z".into(),
        status: h::Status::Running, unread: false, queued: 0, held: 0, compacting: false, summarizing: false, asking: false, delegating: 0, preview: "마지막 답".into(),
        folder_id: None, tag_id: None, parent_id: None, open_question: false, browser_wait: false, comment_count: 0, sync_foreign: None, delegating_commands: 0,
        chat_folder_path: None, marks: vec![], run_as: None, branch_root: None, origin: h::Origin::NotWorktree, origin_name: None, project_id: None, project: h::Listed::NoNames,
        engine: None, account: None, created_at: None, working_since: None, preview_kind: None, preview_i18n: None, approval: None, effort: None, locked_reason: None,
        locked_reason_i18n: None, terminal: None,
    }
}
fn full() -> h::Row {
    let mut r = bare();
    r.title = big("긴 제목 😀 title ", 300);
    r.status = h::Status::WaitingApproval;
    r.pinned = true; r.unread = true; r.queued = 3; r.held = 2; r.compacting = true; r.summarizing = true; r.asking = true; r.delegating = 4;
    r.preview = big("미리보기 \"quoted\" 줄\n", 400);
    r.folder_id = some("folder-1"); r.tag_id = some("tag-1"); r.parent_id = some("parent-1"); r.open_question = true; r.browser_wait = true; r.comment_count = 12;
    r.sync_foreign = some("phone-7"); r.delegating_commands = 5; r.chat_folder_path = some("/Users/me/chats/한글");
    r.marks = (0..6).map(|i| h::Mark { id: format!("mark-{i}"), name: format!("예약 {i}"), kind: if i % 2 == 0 { h::MarkKind::Same } else { h::MarkKind::New },
        next_at: if i % 3 == 0 { None } else { Some("2026-12-11T09:00:00.000Z".into()) }, paused: i % 2 == 1 }).collect();
    r.run_as = Some(h::RunAs { person_id: "person-1".into(), name: "참여자".into() });
    r.branch_root = some("root-1");
    r.origin = h::Origin::Project("proj-9".into()); r.origin_name = some("원본 프로젝트");
    r.project_id = some("proj-3"); r.project = h::Listed::Known("프로젝트 이름".into());
    r.engine = some("codex"); r.account = some("acc-1"); r.created_at = some("2026-12-01T00:00:00.000Z"); r.working_since = some("2026-12-10T00:00:00.000Z");
    r.preview_kind = Some(h::PreviewKind::Approval);
    let wire = || h::WireText { key: "preview.approval".into(), has_args: true, args: vec![
        h::WireArg { name: "name".into(), value: h::ArgVal::Str("이름 \"x\"".into()) }, h::WireArg { name: "count".into(), value: h::ArgVal::Num("12".into()) },
        h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/a b".into()) }] };
    r.preview_i18n = Some(wire());
    r.approval = Some(h::Approval::Workspace); r.effort = some("high");
    r.locked_reason = some("다른 곳에서 쓰는 중"); r.locked_reason_i18n = Some(wire());
    r.terminal = Some(h::Terminal { state: Some(h::TermState::Waiting), started: Some(true), done_at: some("2026-12-10T01:00:00.000Z") });
    r
}
fn mix() -> Vec<(h::Row, bool)> {
    let mut a = bare();
    a.origin = h::Origin::Unregistered; a.project_id = some("proj-gone"); a.project = h::Listed::Missing;
    let mut b = bare();
    b.origin = h::Origin::Project("proj-9".into()); b.project_id = some("proj-3"); b.project = h::Listed::NoNames; b.tag_id = some("tag-2");
    let mut c = bare();
    c.project_id = some("proj-4"); c.project = h::Listed::Known("이름".into()); c.locked_reason = some("잠금"); c.terminal = Some(h::Terminal { state: None, started: Some(false), done_at: None });
    vec![(a, true), (b, false), (c, false)]
}
fn cell_cases(name: &str) -> Vec<Case> {
    let rev = || h::Rev { epoch: "epoch-0001".into(), n: 42 };
    match name {
        "S" => vec![Case { row: bare(), rev: rev(), cleared: false }],
        "M" => vec![Case { row: full(), rev: rev(), cleared: false }],
        "M2" => mix().into_iter().map(|(row, cleared)| Case { row, rev: rev(), cleared }).collect(),
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let cases = cell_cases(name);
            let recs: Vec<_> = cases.iter().map(|c| $a::rec(c)).collect();
            let mut k = 0usize;
            bench(lane, name, rounds, calls, || { $a::shape(&recs[k]); k += 1; if k == recs.len() { k = 0; } });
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
