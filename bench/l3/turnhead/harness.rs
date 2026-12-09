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
fn int(f: &mut It) -> i64 { take(f).parse().unwrap() }
fn oint(f: &mut It) -> Option<i64> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn oflag(f: &mut It) -> Option<bool> { match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad flag {x}") } }
fn count(f: &mut It) -> usize { take(f).parse().unwrap() }
fn ocount(f: &mut It) -> Option<usize> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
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
fn mode(x: &str) -> h::AttMode { match x { "r" => h::AttMode::Reference, "c" => h::AttMode::Copy, _ => panic!("bad mode {x}") } }
fn attachment(f: &mut It) -> h::Attachment {
    let (id, name, path, size, m, created_at) = (text(f), text(f), text(f), int(f), mode(take(f)), text(f));
    let scene = match take(f) {
        "-" => None,
        "S" => {
            let (clip_id, ms) = (text(f), int(f));
            let kind = match take(f) { "s" => h::SceneKind::Start, "c" => h::SceneKind::Change, "i" => h::SceneKind::Interval, "e" => h::SceneKind::End, x => panic!("bad scene {x}") };
            Some(h::Scene { clip_id, ms, kind, duration_ms: int(f) })
        }
        x => panic!("bad scene {x}"),
    };
    h::Attachment { id, name, path, size, mode: m, created_at, scene, duration_ms: oint(f) }
}
// The host's asyncReplyDisplay answer travels with the steer.
fn steer(f: &mut It) -> (h::Steer, String) {
    let (id, text_, created_at) = (text(f), text(f), text(f));
    let status = match take(f) { "s" => h::SStatus::Sending, "a" => h::SStatus::Accepted, "d" => h::SStatus::Delivered, "u" => h::SStatus::Unknown, x => panic!("bad status {x}") };
    let (display, cancelled) = (text(f), flag(f));
    let delivery = (0..count(f)).map(|_| text(f)).collect();
    let attachments = (0..count(f)).map(|_| attachment(f)).collect();
    (h::Steer { id, text: text_, created_at, status, delivery, attachments, cancelled }, display)
}
const KINDS: [h::AKind; 10] = [h::AKind::Note, h::AKind::Reasoning, h::AKind::Plan, h::AKind::Command, h::AKind::FileChange, h::AKind::Tool,
    h::AKind::WebSearch, h::AKind::Image, h::AKind::Agent, h::AKind::Notice];
fn activity(f: &mut It) -> h::Activity {
    let (id, kind) = (text(f), KINDS[count(f)]);
    let status = match take(f) { "r" => h::ActStatus::Running, "c" => h::ActStatus::Completed, "f" => h::ActStatus::Failed, "d" => h::ActStatus::Declined, x => panic!("bad status {x}") };
    let (title, started_at) = (text(f), text(f));
    let action = match take(f) { "-" => None, "r" => Some(h::Action::Read), "s" => Some(h::Action::Search), "l" => Some(h::Action::List), x => panic!("bad action {x}") };
    let (detail, truncated, exit_code, duration_ms) = (otext(f), oflag(f), oint(f), oint(f));
    let diff_stat = match take(f) { "-" => None, "D" => Some(h::DiffStat { added: count(f), removed: count(f) }), x => panic!("bad diff {x}") };
    let (completed_at, search_exempt, title_cut, progress_only) = (otext(f), oflag(f), oflag(f), oflag(f));
    let (image_path, shell_delegation, session_id, title_i18n, detail_i18n) = (otext(f), otext(f), otext(f), wire(f), wire(f));
    let items = (0..count(f)).map(|_| { let (raw, text_) = (text(f), wire(f)); h::DetailItem { raw, text: text_, label: otext(f) } }).collect();
    h::Activity { id, kind, status, title, started_at, action, detail, truncated, exit_code, duration_ms, diff_stat, completed_at, search_exempt,
                  title_cut, progress_only, image_path, shell_delegation, session_id, title_i18n, detail_i18n, items }
}
fn astate(x: &str) -> h::AState {
    match x {
        "starting" => h::AState::Starting, "running" => h::AState::Running, "completed" => h::AState::Completed, "failed" => h::AState::Failed,
        "interrupted" => h::AState::Interrupted, "closed" => h::AState::Closed, "unconfirmed" => h::AState::Unconfirmed, _ => panic!("bad agent state {x}"),
    }
}
fn missing(x: &str) -> Option<h::Missing> {
    match x {
        "-" => None, "not-found" => Some(h::Missing::NotFound), "temporary" => Some(h::Missing::Temporary), "self" => Some(h::Missing::SelfRef),
        "over-limit" => Some(h::Missing::OverLimit), "no-room" => Some(h::Missing::NoRoom), _ => panic!("bad missing {x}"),
    }
}
fn agent(f: &mut It) -> h::Agent {
    let (id, state, started_at) = (text(f), astate(take(f)), text(f));
    let (parent_thread_id, call_id, path, task) = (otext(f), otext(f), otext(f), otext(f));
    let (requested_model, requested_effort, model, configured_model, configured_effort, error, completed_at) = (otext(f), otext(f), otext(f), otext(f), otext(f), otext(f), otext(f));
    let has_result = match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad hasResult {x}") };
    let (result_present, result_truncated) = (flag(f), flag(f));
    h::Agent { id, state, started_at, parent_thread_id, call_id, path, task, requested_model, requested_effort, model, configured_model, configured_effort, error, completed_at,
        has_result, result_present, result_truncated }
}
fn chat_ref(f: &mut It) -> h::ChatRef {
    let (id, title, read_at, excerpt, chars, trimmed) = (text(f), text(f), text(f), otext(f), onum(f), flag(f));
    h::ChatRef { id, title, read_at, excerpt, chars, trimmed, missing: missing(take(f)) }
}
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = count(f); (0..n).map(|_| one(f)).collect() }
fn onum(f: &mut It) -> Option<usize> { ocount(f) }
const STATUSES: [h::TStatus; 7] = [h::TStatus::Running, h::TStatus::WaitingApproval, h::TStatus::Stopping, h::TStatus::Completed, h::TStatus::Failed,
    h::TStatus::Interrupted, h::TStatus::Unknown];
const FAILURES: [h::Failure; 7] = [h::Failure::UsageLimit, h::Failure::ContextWindow, h::Failure::RetryLater, h::Failure::Auth, h::Failure::Policy,
    h::Failure::Sandbox, h::Failure::Other];
const CKINDS: [h::CKind; 4] = [h::CKind::Added, h::CKind::Deleted, h::CKind::Renamed, h::CKind::Modified];
const SREASONS: [h::SReason; 3] = [h::SReason::Limit, h::SReason::ModelLimit, h::SReason::NoModel];
fn account(f: &mut It) -> Option<h::SAcct> {
    match take(f) { "-" => None, "A" => Some(h::SAcct { id: otext(f), name: otext(f) }), x => panic!("bad account {x}") }
}
fn head(f: &mut It) -> h::Head {
    let (id, prompt, prompt_display, created_at, reply, progress) = (text(f), text(f), text(f), text(f), text(f), text(f));
    let progress_i18n = wire(f);
    let status = STATUSES[count(f)];
    let usage = match take(f) {
        "-" => None,
        "U" => Some(h::Usage { input_tokens: count(f), cached_input_tokens: ocount(f), output_tokens: count(f), cache_write_tokens: ocount(f) }),
        x => panic!("bad usage {x}"),
    };
    let error = otext(f);
    let attachments = list(f, attachment);
    let merged = list(f, |f| h::Merged { id: text(f), text: text(f), created_at: text(f) });
    let steers = list(f, |f| { let (steer, display) = steer(f); h::SteerIn { steer, display } });
    let activity = list(f, activity);
    let activity_dropped = ocount(f);
    let completed_at = otext(f);
    let failure = ocount(f).map(|k| FAILURES[k]);
    let changes_dropped = ocount(f);
    let cost_usd = otext(f);
    let dispatch = match take(f) { "-" => None, "p" => Some(h::Dispatch::Pending), "s" => Some(h::Dispatch::Sent), x => panic!("bad dispatch {x}") };
    let interruption = flag(f);
    let unknown_resolved_at = otext(f);
    let persistence_error = otext(f);
    let has_changes = flag(f);
    let changes = list(f, |f| h::CSum { path: text(f), kind: CKINDS[count(f)], added: count(f), removed: count(f) });
    let has_result_files = flag(f);
    let result_files = list(f, |f| h::RFile { path: text(f), source: match take(f) { "c" => h::RSource::Changed, "m" => h::RSource::Mentioned, x => panic!("bad source {x}") } });
    let has_suggestions = flag(f);
    let suggestions = list(f, text);
    let has_report = flag(f);
    let has_verified = flag(f);
    let verified = list(f, text);
    let has_unverified = flag(f);
    let unverified = list(f, text);
    let has_remaining = flag(f);
    let remaining = list(f, text);
    let native_agents = list(f, agent);
    let continuation = otext(f);
    let start_choice = match take(f) {
        "-" => None,
        "C" => {
            let (engine, to_engine, to_model) = (text(f), otext(f), otext(f));
            let (from_account, to_account) = (account(f), account(f));
            let (reason, credit, scope, all_blocked, reset_at) = (SREASONS[count(f)], flag(f), otext(f), flag(f), otext(f));
            Some(h::StartChoice { engine, to_engine, to_model, from_account, to_account, reason, credit, scope, all_blocked, reset_at })
        }
        x => panic!("bad start choice {x}"),
    };
    let chat_refs = list(f, chat_ref);
    h::Head { id, prompt, prompt_display, created_at, reply, progress, progress_i18n, status, usage, error, attachments, merged, steers, activity,
        activity_dropped, completed_at, failure, changes_dropped, cost_usd, dispatch, interruption, unknown_resolved_at, persistence_error,
        has_changes, changes, has_result_files, result_files, has_suggestions, suggestions, has_report, has_verified, verified, has_unverified, unverified,
        has_remaining, remaining, native_agents, continuation, start_choice, chat_refs }
}
struct Case { head: h::Head }
impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        take(&mut f); // group letter, read by run.py for its case counts
        let head = head(&mut f);
        assert!(f.next().is_none(), "packet has extra fields");
        Case { head }
    }
}

macro_rules! convert {
    ($e:path) => {
        use $e as e;
        pub fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        pub fn attachment(x: &h::Attachment) -> e::Attachment {
            e::Attachment { id: t(&x.id), name: t(&x.name), path: t(&x.path), size: x.size,
                mode: match x.mode { h::AttMode::Reference => e::AttMode::Reference, h::AttMode::Copy => e::AttMode::Copy }, created_at: t(&x.created_at),
                scene: opt(&x.scene, |s| e::Scene { clip_id: t(&s.clip_id), ms: s.ms, kind: match s.kind {
                    h::SceneKind::Start => e::SceneKind::Start, h::SceneKind::Change => e::SceneKind::Change,
                    h::SceneKind::Interval => e::SceneKind::Interval, h::SceneKind::End => e::SceneKind::End }, duration_ms: s.duration_ms }),
                duration_ms: opt(&x.duration_ms, |n| *n) }
        }
        pub fn steer(x: &h::Steer) -> e::Steer {
            e::Steer { id: t(&x.id), text: t(&x.text), created_at: t(&x.created_at), status: match x.status {
                    h::SStatus::Sending => e::SStatus::Sending, h::SStatus::Accepted => e::SStatus::Accepted,
                    h::SStatus::Delivered => e::SStatus::Delivered, h::SStatus::Unknown => e::SStatus::Unknown },
                delivery: list(&x.delivery, |s| t(s)), attachments: list(&x.attachments, attachment), cancelled: x.cancelled }
        }
        pub fn activity(x: &h::Activity) -> e::Activity {
            e::Activity { id: t(&x.id), kind: match x.kind {
                    h::AKind::Note => e::AKind::Note, h::AKind::Reasoning => e::AKind::Reasoning, h::AKind::Plan => e::AKind::Plan,
                    h::AKind::Command => e::AKind::Command, h::AKind::FileChange => e::AKind::FileChange, h::AKind::Tool => e::AKind::Tool,
                    h::AKind::WebSearch => e::AKind::WebSearch, h::AKind::Image => e::AKind::Image, h::AKind::Agent => e::AKind::Agent,
                    h::AKind::Notice => e::AKind::Notice },
                status: match x.status { h::ActStatus::Running => e::ActStatus::Running, h::ActStatus::Completed => e::ActStatus::Completed,
                    h::ActStatus::Failed => e::ActStatus::Failed, h::ActStatus::Declined => e::ActStatus::Declined },
                title: t(&x.title), started_at: t(&x.started_at),
                action: opt(&x.action, |a| match a { h::Action::Read => e::Action::Read, h::Action::Search => e::Action::Search, h::Action::List => e::Action::List }),
                detail: opt(&x.detail, |s| t(s)), truncated: opt(&x.truncated, |b| *b), exit_code: opt(&x.exit_code, |n| *n),
                duration_ms: opt(&x.duration_ms, |n| *n), diff_stat: opt(&x.diff_stat, |d| e::DiffStat { added: d.added, removed: d.removed }),
                completed_at: opt(&x.completed_at, |s| t(s)), search_exempt: opt(&x.search_exempt, |b| *b), title_cut: opt(&x.title_cut, |b| *b),
                progress_only: opt(&x.progress_only, |b| *b), image_path: opt(&x.image_path, |s| t(s)), shell_delegation: opt(&x.shell_delegation, |s| t(s)),
                session_id: opt(&x.session_id, |s| t(s)), title_i18n: opt(&x.title_i18n, wire), detail_i18n: opt(&x.detail_i18n, wire),
                items: list(&x.items, |i| e::DetailItem { raw: t(&i.raw), text: opt(&i.text, wire), label: opt(&i.label, |s| t(s)) }) }
        }
        pub fn agent(a: &h::Agent) -> e::Agent {
            e::Agent { id: t(&a.id), state: match a.state { h::AState::Starting => e::AState::Starting, h::AState::Running => e::AState::Running,
                    h::AState::Completed => e::AState::Completed, h::AState::Failed => e::AState::Failed, h::AState::Interrupted => e::AState::Interrupted,
                    h::AState::Closed => e::AState::Closed, h::AState::Unconfirmed => e::AState::Unconfirmed },
                started_at: t(&a.started_at), parent_thread_id: opt(&a.parent_thread_id, |s| t(s)), call_id: opt(&a.call_id, |s| t(s)), path: opt(&a.path, |s| t(s)),
                task: opt(&a.task, |s| t(s)), requested_model: opt(&a.requested_model, |s| t(s)), requested_effort: opt(&a.requested_effort, |s| t(s)),
                model: opt(&a.model, |s| t(s)), configured_model: opt(&a.configured_model, |s| t(s)), configured_effort: opt(&a.configured_effort, |s| t(s)),
                error: opt(&a.error, |s| t(s)), completed_at: opt(&a.completed_at, |s| t(s)), has_result: a.has_result, result_present: a.result_present,
                result_truncated: a.result_truncated }
        }
        pub fn chat_ref(r: &h::ChatRef) -> e::ChatRef {
            e::ChatRef { id: t(&r.id), title: t(&r.title), read_at: t(&r.read_at), excerpt: opt(&r.excerpt, |s| t(s)), chars: r.chars, trimmed: r.trimmed,
                missing: r.missing.map(|m| match m { h::Missing::NotFound => e::Missing::NotFound, h::Missing::Temporary => e::Missing::Temporary,
                    h::Missing::SelfRef => e::Missing::SelfRef, h::Missing::OverLimit => e::Missing::OverLimit, h::Missing::NoRoom => e::Missing::NoRoom }) }
        }
        fn account(a: &h::SAcct) -> e::SAcct { e::SAcct { id: opt(&a.id, |s| t(s)), name: opt(&a.name, |s| t(s)) } }
        pub fn head(x: &h::Head) -> e::Head {
            e::Head { id: t(&x.id), prompt: t(&x.prompt), prompt_display: t(&x.prompt_display), created_at: t(&x.created_at), reply: t(&x.reply), progress: t(&x.progress),
                progress_i18n: opt(&x.progress_i18n, wire),
                status: match x.status { h::TStatus::Running => e::TStatus::Running, h::TStatus::WaitingApproval => e::TStatus::WaitingApproval,
                    h::TStatus::Stopping => e::TStatus::Stopping, h::TStatus::Completed => e::TStatus::Completed, h::TStatus::Failed => e::TStatus::Failed,
                    h::TStatus::Interrupted => e::TStatus::Interrupted, h::TStatus::Unknown => e::TStatus::Unknown },
                usage: opt(&x.usage, |u| e::Usage { input_tokens: u.input_tokens, cached_input_tokens: u.cached_input_tokens, output_tokens: u.output_tokens, cache_write_tokens: u.cache_write_tokens }),
                error: opt(&x.error, |s| t(s)), attachments: list(&x.attachments, attachment),
                merged: list(&x.merged, |m| e::Merged { id: t(&m.id), text: t(&m.text), created_at: t(&m.created_at) }),
                steers: list(&x.steers, |s| e::SteerIn { steer: steer(&s.steer), display: t(&s.display) }), activity: list(&x.activity, activity),
                activity_dropped: x.activity_dropped, completed_at: opt(&x.completed_at, |s| t(s)),
                failure: x.failure.map(|f| match f { h::Failure::UsageLimit => e::Failure::UsageLimit, h::Failure::ContextWindow => e::Failure::ContextWindow,
                    h::Failure::RetryLater => e::Failure::RetryLater, h::Failure::Auth => e::Failure::Auth, h::Failure::Policy => e::Failure::Policy,
                    h::Failure::Sandbox => e::Failure::Sandbox, h::Failure::Other => e::Failure::Other }),
                changes_dropped: x.changes_dropped, cost_usd: opt(&x.cost_usd, |s| t(s)),
                dispatch: x.dispatch.map(|d| match d { h::Dispatch::Pending => e::Dispatch::Pending, h::Dispatch::Sent => e::Dispatch::Sent }),
                interruption: x.interruption, unknown_resolved_at: opt(&x.unknown_resolved_at, |s| t(s)), persistence_error: opt(&x.persistence_error, |s| t(s)),
                has_changes: x.has_changes, changes: list(&x.changes, |c| e::CSum { path: t(&c.path), kind: match c.kind { h::CKind::Added => e::CKind::Added,
                    h::CKind::Deleted => e::CKind::Deleted, h::CKind::Renamed => e::CKind::Renamed, h::CKind::Modified => e::CKind::Modified }, added: c.added, removed: c.removed }),
                has_result_files: x.has_result_files, result_files: list(&x.result_files, |f| e::RFile { path: t(&f.path),
                    source: match f.source { h::RSource::Changed => e::RSource::Changed, h::RSource::Mentioned => e::RSource::Mentioned } }),
                has_suggestions: x.has_suggestions, suggestions: list(&x.suggestions, |s| t(s)), has_report: x.has_report,
                has_verified: x.has_verified, verified: list(&x.verified, |s| t(s)), has_unverified: x.has_unverified, unverified: list(&x.unverified, |s| t(s)),
                has_remaining: x.has_remaining, remaining: list(&x.remaining, |s| t(s)),
                native_agents: list(&x.native_agents, agent), continuation: opt(&x.continuation, |s| t(s)),
                start_choice: opt(&x.start_choice, |c| e::StartChoice { engine: t(&c.engine), to_engine: opt(&c.to_engine, |s| t(s)), to_model: opt(&c.to_model, |s| t(s)),
                    from_account: opt(&c.from_account, account), to_account: opt(&c.to_account, account),
                    reason: match c.reason { h::SReason::Limit => e::SReason::Limit, h::SReason::ModelLimit => e::SReason::ModelLimit, h::SReason::NoModel => e::SReason::NoModel },
                    credit: c.credit, scope: opt(&c.scope, |s| t(s)), all_blocked: c.all_blocked, reset_at: opt(&c.reset_at, |s| t(s)) }),
                chat_refs: list(&x.chat_refs, chat_ref) }
        }
        pub type Rec = e::Head;
        pub fn rec(c: &Case) -> Rec { head(&c.head) }
        pub fn exec(r: &Rec) -> String {
            let a = sol::turn_head_of(r).as_str().to_string();
            let b = sol::turn_more_of(r).as_str().to_string();
            format!("{a}\n{b}")
        }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec, more: bool) {
            if more { black_box(sol::turn_more_of(black_box(r))); } else { black_box(sol::turn_head_of(black_box(r))); }
        }
    };
}

mod ad_hand {
    use super::*;
    pub type Rec<'a> = &'a h::Head;
    pub fn rec(c: &Case) -> Rec<'_> { &c.head }
    pub fn exec(r: &Rec) -> String { format!("{}\n{}", h::turn_head_of(r), h::turn_more_of(r)) }
    pub fn shape(r: &Rec, more: bool) {
        if more { black_box(h::turn_more_of(black_box(r))); } else { black_box(h::turn_head_of(black_box(r))); }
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
// turn_head_S: no lists, usage set, completed (1e6). turn_head_M: 5 of each list incl. 5 activity with detail items, report with 3 lines each (1e5).
// turn_head_L: 50 activity, 20 steers with attachments, 100 changes, 50 result files (1e4). turn_more_M: 5 agents, 5 chat refs, start choice (1e5).
fn cell_wire(key: &str) -> Option<h::WireText> {
    Some(h::WireText { key: key.into(), has_args: true, args: vec![
        h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/proj/src/main.rs".into()) }, h::WireArg { name: "n".into(), value: h::ArgVal::Num("3".into()) }] })
}
fn cell_activity(items: usize, raw_len: usize) -> h::Activity {
    h::Activity { id: "act-000123".into(), kind: h::AKind::Command, status: h::ActStatus::Completed,
        title: "## cargo test --release -p pruvc 실행 결과 확인\n둘째 줄".into(), started_at: "2026-12-09T03:04:05.000Z".into(),
        action: Some(h::Action::Read), detail: Some("테스트 812개 통과".into()), truncated: Some(false), exit_code: Some(0), duration_ms: Some(48_213),
        diff_stat: Some(h::DiffStat { added: 120, removed: 33 }), completed_at: Some("2026-12-09T03:04:53.000Z".into()), search_exempt: None,
        title_cut: Some(true), progress_only: None, image_path: None, shell_delegation: Some("acc-1".into()), session_id: Some("sess-42".into()),
        title_i18n: cell_wire("activity.command"), detail_i18n: cell_wire("activity.detail"),
        items: (0..items).map(|k| {
            let mut raw = format!("항목 {k}: 파일 (/Users/me/proj/src/mod_{k}.rs) 를 읽음 ");
            while raw.len() < raw_len { raw.push_str("설명 글 a b c "); }
            h::DetailItem { raw, text: if k % 2 == 0 { cell_wire("activity.item") } else { None }, label: (k % 3 == 0).then(|| "앞말".into()) }
        }).collect() }
}
fn cell_attachment(k: usize) -> h::Attachment {
    h::Attachment { id: format!("att-{k}"), name: format!("화면_{k}.png"), path: format!("/Users/me/Library/Lair/att/{k}.png"), size: 120_000 + k as i64,
        mode: if k % 2 == 0 { h::AttMode::Copy } else { h::AttMode::Reference }, created_at: "2026-12-09T03:04:05.000Z".into(),
        scene: Some(h::Scene { clip_id: format!("clip-{k}"), ms: 12_500 * k as i64, kind: [h::SceneKind::Start, h::SceneKind::Change, h::SceneKind::Interval, h::SceneKind::End][k % 4],
            duration_ms: 64_000 }), duration_ms: (k % 3 == 0).then_some(3_000) }
}
fn cell_steer(delivery: usize, attachments: usize) -> (h::Steer, String) {
    let text_: String = "- **추가 지시**: 테스트를 다시 돌리고 실패한 항목만 고쳐 줘. ".repeat(6);
    (h::Steer { id: "steer-0042".into(), text: if delivery > 0 { String::new() } else { text_.clone() }, created_at: "2026-12-09T03:04:05.000Z".into(),
        status: h::SStatus::Accepted, delivery: (0..delivery).map(|k| format!("dlg-{k:04}")).collect(),
        attachments: (0..attachments).map(cell_attachment).collect(), cancelled: false }, text_)
}
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn full_agent(i: usize) -> h::Agent {
    h::Agent { id: format!("agent-{i:04}"), state: h::AState::Completed, started_at: "2026-12-10T00:00:00.000Z".into(), parent_thread_id: some("thread-parent-0001"),
        call_id: some("call-0001"), path: some("/root/worker/한글 경로"), task: some("조사: \"quoted\" 지시문 한 줄\n둘째 줄 with tab\t"),
        requested_model: some("gpt-6"), requested_effort: some("high"), model: some("gpt-6.2-astra"), configured_model: some("gpt-6"), configured_effort: some("xhigh"),
        error: some("none"), completed_at: some("2026-12-10T01:00:00.000Z"), has_result: Some(true), result_present: true, result_truncated: i % 3 == 0 }
}
fn blank_head() -> h::Head {
    h::Head { id: "turn-000123".into(), prompt: "테스트를 다시 돌리고 실패한 항목만 고쳐 줘".into(), prompt_display: "테스트를 다시 돌리고 실패한 항목만 고쳐 줘".into(),
        created_at: "2026-12-10T00:00:00.000Z".into(), reply: "다 고쳤어. 테스트 812개가 통과해.".into(), progress: String::new(), progress_i18n: None,
        status: h::TStatus::Completed,
        usage: Some(h::Usage { input_tokens: 48_213, cached_input_tokens: Some(40_000), output_tokens: 1_532, cache_write_tokens: None }), error: None,
        attachments: vec![], merged: vec![], steers: vec![], activity: vec![], activity_dropped: None, completed_at: Some("2026-12-10T00:03:00.000Z".into()),
        failure: None, changes_dropped: None, cost_usd: None, dispatch: None, interruption: false, unknown_resolved_at: None, persistence_error: None,
        has_changes: false, changes: vec![], has_result_files: false, result_files: vec![], has_suggestions: false, suggestions: vec![], has_report: false,
        has_verified: false, verified: vec![], has_unverified: false, unverified: vec![], has_remaining: false, remaining: vec![],
        native_agents: vec![], continuation: None, start_choice: None, chat_refs: vec![] }
}
fn big_head(activity: usize, steers: usize, changes: usize, files: usize, small: usize) -> h::Head {
    let mut x = blank_head();
    x.attachments = (0..small).map(cell_attachment).collect();
    x.merged = (0..small).map(|k| h::Merged { id: format!("m-{k}"), text: "합친 요청 \"본문\"\n둘째 줄".into(), created_at: "2026-12-10T00:00:00.000Z".into() }).collect();
    x.steers = (0..steers).map(|_| { let (steer, display) = cell_steer(0, 2); h::SteerIn { steer, display } }).collect();
    x.activity = (0..activity).map(|_| cell_activity(2, 60)).collect();
    x.activity_dropped = Some(3);
    x.cost_usd = Some("0.4213".into());
    x.dispatch = Some(h::Dispatch::Sent);
    x.has_changes = true;
    x.changes = (0..changes).map(|k| h::CSum { path: format!("/Users/me/proj/src/mod_{k}.rs"), kind: h::CKind::Modified, added: 12 + k, removed: k }).collect();
    x.has_result_files = true;
    x.result_files = (0..files).map(|k| h::RFile { path: format!("/Users/me/proj/out/result_{k}.md"), source: h::RSource::Mentioned }).collect();
    x.has_suggestions = true;
    x.suggestions = (0..3).map(|k| format!("다음 제안 {k}")).collect();
    let lines = || (0..3).map(|k| format!("확인한 것 {k}: cargo test 통과")).collect::<Vec<_>>();
    x.has_report = true;
    x.has_verified = true;
    x.verified = lines();
    x.has_unverified = true;
    x.unverified = lines();
    x.has_remaining = true;
    x.remaining = lines();
    x
}
fn cell_case(name: &str) -> (Case, bool) {
    let (head, more) = match name {
        "turn_head_S" => (blank_head(), false),
        "turn_head_M" => (big_head(5, 5, 5, 5, 5), false),
        "turn_head_L" => (big_head(50, 20, 100, 50, 5), false),
        "turn_more_M" => {
            let mut x = blank_head();
            x.native_agents = (0..5).map(full_agent).collect();
            x.chat_refs = (0..5).map(|k| h::ChatRef { id: format!("chat-{k}"), title: "이전 대화 \"제목\"".into(), read_at: "2026-12-10T00:00:00.000Z".into(),
                excerpt: some("앞에서 정한 내용 한 단락\n둘째 줄"), chars: Some(4200), trimmed: k % 2 == 0, missing: None }).collect();
            x.continuation = some("turn-000122");
            x.start_choice = Some(h::StartChoice { engine: "codex".into(), to_engine: some("claude"), to_model: some("sonnet"),
                from_account: Some(h::SAcct { id: some("acc-1"), name: some("계정 1") }), to_account: Some(h::SAcct { id: None, name: None }),
                reason: h::SReason::Limit, credit: true, scope: some("weekly"), all_blocked: false, reset_at: some("2026-12-11T00:00:00.000Z") });
            (x, true)
        }
        other => panic!("unknown cell {other}"),
    };
    (Case { head }, more)
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let (case, more) = cell_case(name);
            let r = $a::rec(&case);
            bench(lane, name, rounds, calls, || $a::shape(&r, more));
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
