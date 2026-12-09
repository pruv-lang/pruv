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

// ---- turn packet (the order of judge.mjs turnTok) ----
macro_rules! names {
    ($name:ident, $ty:ident, $($s:literal => $v:ident),+) => { fn $name(x: &str) -> h::$ty { match x { $($s => h::$ty::$v,)+ x => panic!("bad {} {x}", stringify!($ty)) } } };
}
names!(engine, EngineId, "codex" => Codex, "claude" => Claude, "grok" => Grok, "agy" => Agy, "opencode" => Opencode, "kiro" => Kiro, "qwen" => Qwen, "gemini" => Gemini, "copilot" => Copilot, "cursor" => Cursor);
names!(sandbox, Sandbox, "read-only" => ReadOnly, "none" => Open, "workspace-write" => WorkspaceWrite, "full-access" => FullAccess);
names!(approval, Approval, "ask" => Ask, "workspace" => Workspace, "full" => Full);
names!(req_mode, ReqMode, "research" => Research, "plan" => Plan, "execute" => Execute);
names!(hmode, HMode, "full" => Full, "delta" => Delta);
names!(effect, Effect, "read" => Read, "view" => View, "change" => Change);
names!(aoutcome, AOutcome, "done" => Done, "accepted" => Accepted, "blocked" => Blocked, "conflict" => Conflict, "partial" => Partial, "failed" => Failed, "unknown" => Unknown);
names!(doc_source, DocSource, "attachment" => Attachment, "result" => Result, "project" => Project);
names!(att_mode, AttMode, "reference" => Reference, "copy" => Copy);
names!(ask_state, AskState, "pending" => Pending, "started" => Started, "done" => Done, "skipped" => Skipped, "failed" => Failed, "interrupted" => Interrupted, "cancelled" => Cancelled);
names!(plan_status, PlanStatus, "pending" => Pending, "approved" => Approved, "dismissed" => Dismissed, "superseded" => Superseded);
names!(plan_source, PlanSource, "exit-plan" => ExitPlan, "answer" => Answer);
names!(import_engine, ImportEngine, "claude" => Claude, "codex" => Codex, "grok" => Grok, "opencode" => Opencode, "qwen" => Qwen);
names!(via, Via, "local" => Local, "remote" => Remote, "ai" => Ai);
names!(fkind, FKind, "added" => Added, "deleted" => Deleted, "modified" => Modified);
names!(fsource, FSource, "both" => Both, "observed" => Observed, "engine" => Engine);
names!(xkind, XKind, "both" => Both, "unsure" => Unsure, "command" => Command, "terminal" => Terminal, "temporary" => Temporary);
names!(lang_code, LangCode, "ko" => Ko, "en" => En, "ja" => Ja, "zh" => Zh);
names!(lang_reason, LangReason, "setting" => Setting, "screen" => Screen, "written" => Written, "previous" => Previous);
names!(mstate, MState, "sent" => Sent, "withdrawn" => Withdrawn, "off" => Off);
names!(mreason, MReason, "temporary" => Temporary, "session-off" => SessionOff, "empty" => Empty);
names!(scope, Scope, "global" => Global, "project" => Project, "session" => Session);
names!(rkind, RKind, "user" => User, "project" => Project, "local" => Local, "managed" => Managed, "memory" => Memory, "other" => Other);

fn some<T>(f: &mut It, tag: &str, read: impl FnOnce(&mut It) -> T) -> Option<T> {
    match take(f) { "-" => None, x if x == tag => Some(read(f)), x => panic!("bad tag {x}, want {tag}") }
}
fn oname<T>(f: &mut It, read: fn(&str) -> T) -> Option<T> { match take(f) { "-" => None, x => Some(read(x)) } }
fn oflag(f: &mut It) -> Option<bool> { match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad flag {x}") } }
fn many<T>(f: &mut It, mut read: impl FnMut(&mut It) -> T) -> Vec<T> { let n = count(f); (0..n).map(|_| read(f)).collect() }
fn ostrs(f: &mut It) -> (bool, Vec<String>) { let has = flag(f); (has, strs(f)) }

fn rec_line(f: &mut It) -> h::Rec {
    let (id, action, summary, at, ok, auto) = (text(f), text(f), text(f), text(f), flag(f), flag(f));
    let display = some(f, "D", |f| h::Display { effect: oname(f, effect), outcome: oname(f, aoutcome), detail: otext(f), detail_i18n: wire(f) });
    h::Rec { id, action, summary, at, ok, auto, display }
}

pub struct Case { t: h::Tail, ev: h::Evidence, has_web: bool, web: h::Web, ctx: Option<h::TurnContext> }

fn blank() -> h::Tail {
    h::Tail {
        has_execution: false, ex_engine: h::EngineId::Codex, ex_model: String::new(), ex_project_path: String::new(), ex_sandbox: h::Sandbox::ReadOnly, ex_account: None,
        ex_login_name: None, ex_approval: None, ex_effort: h::Effort::Absent, ex_mode: None,
        has_engine_models: false, engine_models: vec![], context: None,
        has_handoff: false, h_mode: h::HMode::Full, h_from: vec![], h_turns: 0, h_omitted: 0, h_clipped: None, h_decisions: 0,
        h_attachments: 0, h_chars: 0, h_recovered: None, h_summary: None, h_restart: None, h_imported_skipped: None, h_imported_summary: None,
        relocated: None, has_delivery: false, d_ids: vec![], d_chars: 0, d_child_ids: vec![],
        app_actions: vec![], async_questions: vec![], restart_ask: None,
        has_plan: false, p_text: String::new(), p_hash: String::new(), p_status: h::PlanStatus::Pending, p_source: h::PlanSource::ExitPlan, p_created_at: String::new(), p_execution_turn_id: None,
        plan_of: None, revise_of: None, copied_from: None, imported: None, sent_from: None,
        has_checkpoint: false, has_files: false, files: vec![], files_dropped: None, files_partial: false, cross: vec![],
        cp_before: None, cp_kept_entries: 0, cp_before_missing: None, cp_dir: String::new(), cp_worktree_id: None,
        answer_language: None, has_evidence: false,
        has_memory: false, m_state: h::MState::Sent, m_reason: None, m_count: None, memory_candidates: vec![], memory_auto: false,
        has_rules: false, r_version: String::new(), r_chars: 0, r_has_files: false, r_files: vec![], r_memory_dir: None,
    }
}

impl Case {
    pub fn read(line: &str) -> Case {
        let mut it = line.split_ascii_whitespace();
        let f = &mut it;
        assert_eq!(take(f), "tail");
        let mut t = blank();
        t.has_execution = flag(f);
        if t.has_execution {
            t.ex_engine = engine(take(f));
            t.ex_model = text(f);
            t.ex_project_path = text(f);
            t.ex_sandbox = sandbox(take(f));
            t.ex_account = some(f, "A", |f| h::Account { id: text(f), name: text(f) });
            t.ex_login_name = otext(f);
            t.ex_approval = oname(f, approval);
            t.ex_effort = match take(f) { "a" => h::Effort::Absent, "n" => h::Effort::Null, x => h::Effort::Text(decode(x)) };
            t.ex_mode = oname(f, req_mode);
        }
        t.has_engine_models = flag(f);
        if t.has_engine_models { t.engine_models = strs(f); }
        t.context = some(f, "C", |f| h::Context { tokens: count(f), max: count(f) });
        t.has_handoff = flag(f);
        if t.has_handoff {
            t.h_mode = hmode(take(f));
            t.h_from = strs(f);
            t.h_turns = count(f);
            t.h_omitted = count(f);
            t.h_clipped = oflag(f);
            t.h_decisions = count(f);
            t.h_attachments = count(f);
            t.h_chars = count(f);
            t.h_recovered = oflag(f);
            t.h_summary = some(f, "S", |f| h::HSummary { compaction_id: text(f), engine: text(f), covers: count(f), chars: count(f), kind_summary: flag(f), skipped: ouint(f) });
            t.h_restart = some(f, "R", |f| h::HRestart { compaction_id: text(f), engine: text(f), turns: count(f), documents: count(f), chars: count(f) });
            t.h_imported_skipped = ouint(f);
            t.h_imported_summary = some(f, "I", |f| h::HImported { compaction_id: text(f), engine: text(f), chars: count(f) });
        }
        t.relocated = some(f, "L", |f| h::Reloc { from: text(f), to: text(f) });
        t.has_delivery = flag(f);
        if t.has_delivery {
            t.d_ids = strs(f);
            t.d_chars = count(f);
            t.d_child_ids = strs(f);
        }
        t.app_actions = many(f, rec_line);
        t.async_questions = many(f, |f| {
            let (id, at, txt) = (text(f), text(f), otext(f));
            h::AsyncQ { id, at, text: txt, questions: many(f, |f| { let title = text(f); let (has_options, options) = ostrs(f); h::Question { title, has_options, options } }) }
        });
        t.restart_ask = some(f, "K", |f| {
            let (id, next, reason) = (text(f), text(f), otext(f));
            let documents = many(f, |f| h::Doc { name: text(f), path: text(f), source: doc_source(take(f)), mode: oname(f, att_mode) });
            h::Ask { id, next, reason, documents, asked_at: text(f), state: ask_state(take(f)), state_reason: otext(f) }
        });
        t.has_plan = flag(f);
        if t.has_plan {
            t.p_text = text(f);
            t.p_hash = text(f);
            t.p_status = plan_status(take(f));
            t.p_source = plan_source(take(f));
            t.p_created_at = text(f);
            t.p_execution_turn_id = otext(f);
        }
        t.plan_of = otext(f);
        t.revise_of = otext(f);
        t.copied_from = some(f, "F", |f| h::Copied { session_id: text(f), turn_id: text(f) });
        t.imported = some(f, "M", |f| h::Imported { engine: import_engine(take(f)), tools: ouint(f), clipped: flag(f) });
        t.sent_from = some(f, "S", |f| h::Sent { via: via(take(f)), device_name: otext(f), session_id: text(f), session_title: otext(f), chain_count: ouint(f) });
        t.has_checkpoint = flag(f);
        if t.has_checkpoint {
            t.has_files = flag(f);
            t.files = many(f, |f| h::CFile { path: text(f), kind: fkind(take(f)), added: ouint(f), removed: ouint(f), source: fsource(take(f)), uncertain: flag(f) });
            t.files_dropped = ouint(f);
            t.files_partial = flag(f);
            t.cross = many(f, |f| {
                let (session_id, turn_id, title, kind, temporary) = (text(f), otext(f), text(f), xkind(take(f)), flag(f));
                let (has_paths, paths) = ostrs(f);
                h::Cross { session_id, turn_id, title, kind, temporary, has_paths, paths, more: ouint(f) }
            });
            t.cp_before = otext(f);
            t.cp_kept_entries = count(f);
            t.cp_before_missing = otext(f);
            t.cp_dir = text(f);
            t.cp_worktree_id = otext(f);
        }
        t.answer_language = some(f, "A", |f| h::Lang { code: lang_code(take(f)), name: text(f), reason: lang_reason(take(f)), changed_from: oname(f, lang_code) });
        t.has_memory = flag(f);
        if t.has_memory {
            t.m_state = mstate(take(f));
            t.m_reason = oname(f, mreason);
            t.m_count = ouint(f);
        }
        t.memory_candidates = many(f, |f| h::MemCand { key: text(f), text: text(f), scope: scope(take(f)), project_id: otext(f), sensitive: otext(f), expires_at: otext(f) });
        t.memory_auto = flag(f);
        t.has_rules = flag(f);
        if t.has_rules {
            t.r_version = text(f);
            t.r_chars = count(f);
            t.r_has_files = flag(f);
            t.r_files = many(f, |f| h::RuleFile { path: text(f), kind: rkind(take(f)), label: otext(f), tokens: ouint(f) });
            t.r_memory_dir = otext(f);
        }
        let ctx = some(f, "X", |f| h::TurnContext { project_path: text(f), worktree_id: otext(f) });
        t.has_evidence = flag(f);
        let (ev, has_web, web) = if t.has_evidence { evidence(f) } else {
            (h::Evidence { sources: vec![], cited: vec![], unknown: vec![], cited_dropped: None, items_dropped: None, sources_dropped: None, skipped: vec![] }, false, no_web())
        };
        assert!(f.next().is_none(), "trailing packet fields");
        Case { t, ev, has_web, web, ctx }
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
        fn c_effect(x: &h::Effect) -> e::Effect { match x { h::Effect::Read => e::Effect::Read, h::Effect::View => e::Effect::View, h::Effect::Change => e::Effect::Change } }
        fn c_aoutcome(x: &h::AOutcome) -> e::AOutcome { match x { h::AOutcome::Done => e::AOutcome::Done, h::AOutcome::Accepted => e::AOutcome::Accepted, h::AOutcome::Blocked => e::AOutcome::Blocked, h::AOutcome::Conflict => e::AOutcome::Conflict, h::AOutcome::Partial => e::AOutcome::Partial, h::AOutcome::Failed => e::AOutcome::Failed, h::AOutcome::Unknown => e::AOutcome::Unknown } }
        fn c_engineid(x: &h::EngineId) -> e::EngineId { match x { h::EngineId::Codex => e::EngineId::Codex, h::EngineId::Claude => e::EngineId::Claude, h::EngineId::Grok => e::EngineId::Grok, h::EngineId::Agy => e::EngineId::Agy, h::EngineId::Opencode => e::EngineId::Opencode, h::EngineId::Kiro => e::EngineId::Kiro, h::EngineId::Qwen => e::EngineId::Qwen, h::EngineId::Gemini => e::EngineId::Gemini, h::EngineId::Copilot => e::EngineId::Copilot, h::EngineId::Cursor => e::EngineId::Cursor } }
        fn c_sandbox(x: &h::Sandbox) -> e::Sandbox { match x { h::Sandbox::ReadOnly => e::Sandbox::ReadOnly, h::Sandbox::Open => e::Sandbox::Open, h::Sandbox::WorkspaceWrite => e::Sandbox::WorkspaceWrite, h::Sandbox::FullAccess => e::Sandbox::FullAccess } }
        fn c_approval(x: &h::Approval) -> e::Approval { match x { h::Approval::Ask => e::Approval::Ask, h::Approval::Workspace => e::Approval::Workspace, h::Approval::Full => e::Approval::Full } }
        fn c_reqmode(x: &h::ReqMode) -> e::ReqMode { match x { h::ReqMode::Research => e::ReqMode::Research, h::ReqMode::Plan => e::ReqMode::Plan, h::ReqMode::Execute => e::ReqMode::Execute } }
        fn c_effort(x: &h::Effort) -> e::Effort { match x { h::Effort::Absent => e::Effort::Absent, h::Effort::Null => e::Effort::Null, h::Effort::Text(a0) => e::Effort::Text(t(a0)) } }
        fn c_hmode(x: &h::HMode) -> e::HMode { match x { h::HMode::Full => e::HMode::Full, h::HMode::Delta => e::HMode::Delta } }
        fn c_docsource(x: &h::DocSource) -> e::DocSource { match x { h::DocSource::Attachment => e::DocSource::Attachment, h::DocSource::Result => e::DocSource::Result, h::DocSource::Project => e::DocSource::Project } }
        fn c_attmode(x: &h::AttMode) -> e::AttMode { match x { h::AttMode::Reference => e::AttMode::Reference, h::AttMode::Copy => e::AttMode::Copy } }
        fn c_askstate(x: &h::AskState) -> e::AskState { match x { h::AskState::Pending => e::AskState::Pending, h::AskState::Started => e::AskState::Started, h::AskState::Done => e::AskState::Done, h::AskState::Skipped => e::AskState::Skipped, h::AskState::Failed => e::AskState::Failed, h::AskState::Interrupted => e::AskState::Interrupted, h::AskState::Cancelled => e::AskState::Cancelled } }
        fn c_planstatus(x: &h::PlanStatus) -> e::PlanStatus { match x { h::PlanStatus::Pending => e::PlanStatus::Pending, h::PlanStatus::Approved => e::PlanStatus::Approved, h::PlanStatus::Dismissed => e::PlanStatus::Dismissed, h::PlanStatus::Superseded => e::PlanStatus::Superseded } }
        fn c_plansource(x: &h::PlanSource) -> e::PlanSource { match x { h::PlanSource::ExitPlan => e::PlanSource::ExitPlan, h::PlanSource::Answer => e::PlanSource::Answer } }
        fn c_importengine(x: &h::ImportEngine) -> e::ImportEngine { match x { h::ImportEngine::Claude => e::ImportEngine::Claude, h::ImportEngine::Codex => e::ImportEngine::Codex, h::ImportEngine::Grok => e::ImportEngine::Grok, h::ImportEngine::Opencode => e::ImportEngine::Opencode, h::ImportEngine::Qwen => e::ImportEngine::Qwen } }
        fn c_via(x: &h::Via) -> e::Via { match x { h::Via::Local => e::Via::Local, h::Via::Remote => e::Via::Remote, h::Via::Ai => e::Via::Ai } }
        fn c_fkind(x: &h::FKind) -> e::FKind { match x { h::FKind::Added => e::FKind::Added, h::FKind::Deleted => e::FKind::Deleted, h::FKind::Modified => e::FKind::Modified } }
        fn c_fsource(x: &h::FSource) -> e::FSource { match x { h::FSource::Both => e::FSource::Both, h::FSource::Observed => e::FSource::Observed, h::FSource::Engine => e::FSource::Engine } }
        fn c_xkind(x: &h::XKind) -> e::XKind { match x { h::XKind::Both => e::XKind::Both, h::XKind::Unsure => e::XKind::Unsure, h::XKind::Command => e::XKind::Command, h::XKind::Terminal => e::XKind::Terminal, h::XKind::Temporary => e::XKind::Temporary } }
        fn c_langcode(x: &h::LangCode) -> e::LangCode { match x { h::LangCode::Ko => e::LangCode::Ko, h::LangCode::En => e::LangCode::En, h::LangCode::Ja => e::LangCode::Ja, h::LangCode::Zh => e::LangCode::Zh } }
        fn c_langreason(x: &h::LangReason) -> e::LangReason { match x { h::LangReason::Setting => e::LangReason::Setting, h::LangReason::Screen => e::LangReason::Screen, h::LangReason::Written => e::LangReason::Written, h::LangReason::Previous => e::LangReason::Previous } }
        fn c_mstate(x: &h::MState) -> e::MState { match x { h::MState::Sent => e::MState::Sent, h::MState::Withdrawn => e::MState::Withdrawn, h::MState::Off => e::MState::Off } }
        fn c_mreason(x: &h::MReason) -> e::MReason { match x { h::MReason::Temporary => e::MReason::Temporary, h::MReason::SessionOff => e::MReason::SessionOff, h::MReason::Empty => e::MReason::Empty } }
        fn c_scope(x: &h::Scope) -> e::Scope { match x { h::Scope::Global => e::Scope::Global, h::Scope::Project => e::Scope::Project, h::Scope::Session => e::Scope::Session } }
        fn c_rkind(x: &h::RKind) -> e::RKind { match x { h::RKind::User => e::RKind::User, h::RKind::Project => e::RKind::Project, h::RKind::Local => e::RKind::Local, h::RKind::Managed => e::RKind::Managed, h::RKind::Memory => e::RKind::Memory, h::RKind::Other => e::RKind::Other } }
        fn c_display(x: &h::Display) -> e::Display { e::Display { effect: opt(&x.effect, |x| c_effect(x)), outcome: opt(&x.outcome, |x| c_aoutcome(x)), detail: opt(&x.detail, |x| t(x)), detail_i18n: opt(&x.detail_i18n, |x| wire(x)) } }
        fn c_rec(x: &h::Rec) -> e::Rec { e::Rec { id: t(&x.id), action: t(&x.action), summary: t(&x.summary), at: t(&x.at), ok: *&x.ok, auto: *&x.auto, display: opt(&x.display, |x| c_display(x)) } }
        fn c_account(x: &h::Account) -> e::Account { e::Account { id: t(&x.id), name: t(&x.name) } }
        fn c_context(x: &h::Context) -> e::Context { e::Context { tokens: *&x.tokens, max: *&x.max } }
        fn c_hsummary(x: &h::HSummary) -> e::HSummary { e::HSummary { compaction_id: t(&x.compaction_id), engine: t(&x.engine), covers: *&x.covers, chars: *&x.chars, kind_summary: *&x.kind_summary, skipped: opt(&x.skipped, |x| *x) } }
        fn c_hrestart(x: &h::HRestart) -> e::HRestart { e::HRestart { compaction_id: t(&x.compaction_id), engine: t(&x.engine), turns: *&x.turns, documents: *&x.documents, chars: *&x.chars } }
        fn c_himported(x: &h::HImported) -> e::HImported { e::HImported { compaction_id: t(&x.compaction_id), engine: t(&x.engine), chars: *&x.chars } }
        fn c_reloc(x: &h::Reloc) -> e::Reloc { e::Reloc { from: t(&x.from), to: t(&x.to) } }
        fn c_question(x: &h::Question) -> e::Question { e::Question { title: t(&x.title), has_options: *&x.has_options, options: list(&x.options, |x| t(x)) } }
        fn c_asyncq(x: &h::AsyncQ) -> e::AsyncQ { e::AsyncQ { id: t(&x.id), at: t(&x.at), text: opt(&x.text, |x| t(x)), questions: list(&x.questions, |x| c_question(x)) } }
        fn c_doc(x: &h::Doc) -> e::Doc { e::Doc { name: t(&x.name), path: t(&x.path), source: c_docsource(&x.source), mode: opt(&x.mode, |x| c_attmode(x)) } }
        fn c_ask(x: &h::Ask) -> e::Ask { e::Ask { id: t(&x.id), next: t(&x.next), reason: opt(&x.reason, |x| t(x)), documents: list(&x.documents, |x| c_doc(x)), asked_at: t(&x.asked_at), state: c_askstate(&x.state), state_reason: opt(&x.state_reason, |x| t(x)) } }
        fn c_copied(x: &h::Copied) -> e::Copied { e::Copied { session_id: t(&x.session_id), turn_id: t(&x.turn_id) } }
        fn c_imported(x: &h::Imported) -> e::Imported { e::Imported { engine: c_importengine(&x.engine), tools: opt(&x.tools, |x| *x), clipped: *&x.clipped } }
        fn c_sent(x: &h::Sent) -> e::Sent { e::Sent { via: c_via(&x.via), device_name: opt(&x.device_name, |x| t(x)), session_id: t(&x.session_id), session_title: opt(&x.session_title, |x| t(x)), chain_count: opt(&x.chain_count, |x| *x) } }
        fn c_cfile(x: &h::CFile) -> e::CFile { e::CFile { path: t(&x.path), kind: c_fkind(&x.kind), added: opt(&x.added, |x| *x), removed: opt(&x.removed, |x| *x), source: c_fsource(&x.source), uncertain: *&x.uncertain } }
        fn c_cross(x: &h::Cross) -> e::Cross { e::Cross { session_id: t(&x.session_id), turn_id: opt(&x.turn_id, |x| t(x)), title: t(&x.title), kind: c_xkind(&x.kind), temporary: *&x.temporary, has_paths: *&x.has_paths, paths: list(&x.paths, |x| t(x)), more: opt(&x.more, |x| *x) } }
        fn c_lang(x: &h::Lang) -> e::Lang { e::Lang { code: c_langcode(&x.code), name: t(&x.name), reason: c_langreason(&x.reason), changed_from: opt(&x.changed_from, |x| c_langcode(x)) } }
        fn c_memcand(x: &h::MemCand) -> e::MemCand { e::MemCand { key: t(&x.key), text: t(&x.text), scope: c_scope(&x.scope), project_id: opt(&x.project_id, |x| t(x)), sensitive: opt(&x.sensitive, |x| t(x)), expires_at: opt(&x.expires_at, |x| t(x)) } }
        fn c_rulefile(x: &h::RuleFile) -> e::RuleFile { e::RuleFile { path: t(&x.path), kind: c_rkind(&x.kind), label: opt(&x.label, |x| t(x)), tokens: opt(&x.tokens, |x| *x) } }
        fn c_turncontext(x: &h::TurnContext) -> e::TurnContext { e::TurnContext { project_path: t(&x.project_path), worktree_id: opt(&x.worktree_id, |x| t(x)) } }
        fn c_tail(x: &h::Tail) -> e::Tail { e::Tail { has_execution: *&x.has_execution, ex_engine: c_engineid(&x.ex_engine), ex_model: t(&x.ex_model), ex_project_path: t(&x.ex_project_path), ex_sandbox: c_sandbox(&x.ex_sandbox), ex_account: opt(&x.ex_account, |x| c_account(x)), ex_login_name: opt(&x.ex_login_name, |x| t(x)), ex_approval: opt(&x.ex_approval, |x| c_approval(x)), ex_effort: c_effort(&x.ex_effort), ex_mode: opt(&x.ex_mode, |x| c_reqmode(x)), has_engine_models: *&x.has_engine_models, engine_models: list(&x.engine_models, |x| t(x)), context: opt(&x.context, |x| c_context(x)), has_handoff: *&x.has_handoff, h_mode: c_hmode(&x.h_mode), h_from: list(&x.h_from, |x| t(x)), h_turns: *&x.h_turns, h_omitted: *&x.h_omitted, h_clipped: opt(&x.h_clipped, |x| *x), h_decisions: *&x.h_decisions, h_attachments: *&x.h_attachments, h_chars: *&x.h_chars, h_recovered: opt(&x.h_recovered, |x| *x), h_summary: opt(&x.h_summary, |x| c_hsummary(x)), h_restart: opt(&x.h_restart, |x| c_hrestart(x)), h_imported_skipped: opt(&x.h_imported_skipped, |x| *x), h_imported_summary: opt(&x.h_imported_summary, |x| c_himported(x)), relocated: opt(&x.relocated, |x| c_reloc(x)), has_delivery: *&x.has_delivery, d_ids: list(&x.d_ids, |x| t(x)), d_chars: *&x.d_chars, d_child_ids: list(&x.d_child_ids, |x| t(x)), app_actions: list(&x.app_actions, |x| c_rec(x)), async_questions: list(&x.async_questions, |x| c_asyncq(x)), restart_ask: opt(&x.restart_ask, |x| c_ask(x)), has_plan: *&x.has_plan, p_text: t(&x.p_text), p_hash: t(&x.p_hash), p_status: c_planstatus(&x.p_status), p_source: c_plansource(&x.p_source), p_created_at: t(&x.p_created_at), p_execution_turn_id: opt(&x.p_execution_turn_id, |x| t(x)), plan_of: opt(&x.plan_of, |x| t(x)), revise_of: opt(&x.revise_of, |x| t(x)), copied_from: opt(&x.copied_from, |x| c_copied(x)), imported: opt(&x.imported, |x| c_imported(x)), sent_from: opt(&x.sent_from, |x| c_sent(x)), has_checkpoint: *&x.has_checkpoint, has_files: *&x.has_files, files: list(&x.files, |x| c_cfile(x)), files_dropped: opt(&x.files_dropped, |x| *x), files_partial: *&x.files_partial, cross: list(&x.cross, |x| c_cross(x)), cp_before: opt(&x.cp_before, |x| t(x)), cp_kept_entries: *&x.cp_kept_entries, cp_before_missing: opt(&x.cp_before_missing, |x| t(x)), cp_dir: t(&x.cp_dir), cp_worktree_id: opt(&x.cp_worktree_id, |x| t(x)), answer_language: opt(&x.answer_language, |x| c_lang(x)), has_evidence: *&x.has_evidence, has_memory: *&x.has_memory, m_state: c_mstate(&x.m_state), m_reason: opt(&x.m_reason, |x| c_mreason(x)), m_count: opt(&x.m_count, |x| *x), memory_candidates: list(&x.memory_candidates, |x| c_memcand(x)), memory_auto: *&x.memory_auto, has_rules: *&x.has_rules, r_version: t(&x.r_version), r_chars: *&x.r_chars, r_has_files: *&x.r_has_files, r_files: list(&x.r_files, |x| c_rulefile(x)), r_memory_dir: opt(&x.r_memory_dir, |x| t(x)) } }
        pub struct Rec { t: e::Tail, ev: e::Evidence, has_web: bool, web: e::Web, ctx: Option<e::TurnContext> }
        pub fn rec(c: &Case) -> Rec { Rec { t: c_tail(&c.t), ev: evidence(&c.ev), has_web: c.has_web, web: web(&c.web), ctx: opt(&c.ctx, c_turncontext) } }
        pub fn exec(r: &Rec) -> String { sol::turn_tail_of(&r.t, &r.ev, r.has_web, &r.web, &r.ctx).as_str().to_string() }
        // timed: the shaped text is dropped as returned (no copy)
        pub fn shape(r: &Rec) { black_box(sol::turn_tail_of(black_box(&r.t), black_box(&r.ev), r.has_web, black_box(&r.web), &r.ctx)); }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String { h::turn_tail_of(&r.0.t, &r.0.ev, r.0.has_web, &r.0.web, &r.0.ctx) }
    pub fn shape(r: &Rec) { let c = r.0; black_box(h::turn_tail_of(black_box(&c.t), black_box(&c.ev), c.has_web, black_box(&c.web), &c.ctx)); }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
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
        // `judge.mjs --cell S|M|L` writes the one-line packet of a cell
        Some("perf") => {
            let cell_name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let packet = std::fs::read_to_string(&args[6]).unwrap();
            let case = Case::read(packet.trim_end());
            match args[5].as_str() {
                "hand" => { let r = ad_hand::rec(&case); bench("hand", cell_name, rounds, calls, || ad_hand::shape(&r)); }
                "pruv" => { let r = ad_sol::rec(&case); bench("pruv", cell_name, rounds, calls, || ad_sol::shape(&r)); }
                x => panic!("bad lane {x}"),
            }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> hand|pruv <packet>"),
    }
}
