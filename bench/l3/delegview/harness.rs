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
fn oflag(f: &mut It) -> Option<bool> { match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad flag {x}") } }
fn count(f: &mut It) -> usize { take(f).parse().unwrap() }
// `-` or `L n items...`: (present, items)
fn olist<T>(f: &mut It, mut item: impl FnMut(&mut It) -> T) -> (bool, Vec<T>) {
    match take(f) { "-" => (false, Vec::new()), "L" => { let n = count(f); (true, (0..n).map(|_| item(f)).collect()) }, x => panic!("bad list {x}") }
}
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
fn by(x: &str) -> Option<h::By> { match x { "-" => None, "m" => Some(h::By::Main), "u" => Some(h::By::User), _ => panic!("bad by {x}") } }
fn action(x: &str) -> h::FileAction { match x { "w" => h::FileAction::Write, "d" => h::FileAction::Delete, _ => panic!("bad action {x}") } }
fn write_file(f: &mut It) -> h::WriteFile {
    let path = text(f);
    let kind = match take(f) { "a" => h::FileKind::Added, "m" => h::FileKind::Modified, "d" => h::FileKind::Deleted, "u" => h::FileKind::Unknown, x => panic!("bad kind {x}") };
    h::WriteFile { path, kind, added: ouint(f), removed: ouint(f), binary: oflag(f), reason: otext(f), reason_i18n: wire(f) }
}
fn op(f: &mut It) -> h::Op {
    let id = text(f);
    let kind = match take(f) { "a" => h::OpKind::Apply, "u" => h::OpKind::Undo, x => panic!("bad op kind {x}") };
    let attempt_id = text(f);
    let stage = match take(f) {
        "p" => h::Stage::Preparing, "w" => h::Stage::Writing, "d" => h::Stage::Done, "a" => h::Stage::Partial, "f" => h::Stage::Failed,
        "i" => h::Stage::Interrupted, x => panic!("bad stage {x}"),
    };
    let (started_at, b, undo_of, completed_at) = (text(f), by(take(f)), otext(f), otext(f));
    let files = (0..count(f)).map(|_| {
        let (path, a) = (text(f), action(take(f)));
        let result = match take(f) {
            "p" => h::FileResult::Pending, "w" => h::FileResult::Written, "d" => h::FileResult::Deleted, "s" => h::FileResult::Skipped,
            "f" => h::FileResult::Failed, x => panic!("bad result {x}"),
        };
        h::OpFile { path, action: a, result, merged: flag(f), reason: otext(f) }
    }).collect();
    h::Op { id, kind, attempt_id, stage, started_at, by: b, undo_of, completed_at, files, error: otext(f) }
}
fn attempt(f: &mut It) -> h::Attempt {
    let (id, index, engine, model) = (text(f), count(f), text(f), text(f));
    let status = match take(f) {
        "R" => h::AStatus::Running, "C" => h::AStatus::Completed, "F" => h::AStatus::Failed, "T" => h::AStatus::Timeout, "S" => h::AStatus::Stopped,
        "I" => h::AStatus::Interrupted, "U" => h::AStatus::Unknown, "P" => h::AStatus::Preparing, x => panic!("bad status {x}"),
    };
    let (started_at, completed_at, result_unknown, reply, partial_reply, error) = (text(f), otext(f), flag(f), otext(f), otext(f), otext(f));
    let (has_ignored_new, ignored_new) = olist(f, text);
    let (files_error, files_error_i18n, blocked, blocked_i18n, has_place) = (otext(f), wire(f), otext(f), wire(f), flag(f));
    let (has_files, files) = olist(f, write_file);
    h::Attempt { id, index, engine, model, status, started_at, completed_at, result_unknown, reply, partial_reply, error, has_ignored_new,
                 ignored_new, files_error, files_error_i18n, blocked, blocked_i18n, has_place, has_files, files }
}
fn write(f: &mut It) -> h::Write {
    let attempts = (0..count(f)).map(|_| attempt(f)).collect();
    let (has_ops, ops) = olist(f, op);
    let (outcome, outcome_by) = match take(f) {
        "-" => (None, None),
        "A" => { let (at, attempt_id, op_id) = (text(f), text(f), text(f)); (Some(h::WOutcome::Applied { at, attempt_id, op_id }), by(take(f))) }
        "D" => (Some(h::WOutcome::Discarded { at: text(f) }), None),
        x => panic!("bad outcome {x}"),
    };
    h::Write { attempts, has_ops, ops, outcome, outcome_by }
}


// ---- delegation record (packet order: judge.mjs delegationTok) ----
fn oint(f: &mut It) -> Option<i64> { match take(f) { "-" => None, x => Some(x.parse().unwrap()) } }
fn int(f: &mut It) -> i64 { take(f).parse().unwrap() }
fn astart(f: &mut It) -> Option<h::StartAccount> {
    match take(f) { "-" => None, "A" => Some(h::StartAccount { id: otext(f), name: otext(f) }), x => panic!("bad account {x}") }
}
fn target(f: &mut It) -> Option<h::Target> {
    match take(f) { "-" => None, "G" => Some(h::Target { engine: otext(f), model: otext(f), effort: otext(f), account: otext(f) }), x => panic!("bad target {x}") }
}
fn delegation(f: &mut It) -> (h::Delegation, bool, h::Write, i64) {
    let contract = int(f);
    let (id, turn_id, engine, model) = (text(f), text(f), otext(f), otext(f));
    let mode = match take(f) {
        "r" => h::Mode::Research, "g" => h::Mode::Generate, "c" => h::Mode::Command, "w" => h::Mode::Write, "k" => h::Mode::Check, x => panic!("bad mode {x}"),
    };
    let status = match take(f) {
        "R" => h::RunStatus::Running, "C" => h::RunStatus::Completed, "F" => h::RunStatus::Failed, "I" => h::RunStatus::Interrupted,
        "U" => h::RunStatus::Unknown, "T" => h::RunStatus::Timeout, "S" => h::RunStatus::Stopped,
        x => h::RunStatus::Other(decode(x.strip_prefix('O').expect("status"))),
    };
    let (directory, created_at) = (text(f), text(f));
    let usage = match take(f) {
        "-" => None,
        "U" => Some(h::Usage { input_tokens: int(f), cached_input_tokens: oint(f), output_tokens: int(f), cache_write_tokens: oint(f) }),
        x => panic!("bad usage {x}"),
    };
    let (completed_at, has_result, result_truncated, error, error_i18n) = (otext(f), oflag(f), oflag(f), otext(f), wire(f));
    let (cost_usd_text, delivered_turn_id, outcome, unknown_reason, unknown_reason_i18n) = (otext(f), otext(f), otext(f), otext(f), wire(f));
    let unknown_process = match take(f) {
        "-" => None, "a" => Some(h::Proc::Alive), "g" => Some(h::Proc::Gone), "u" => Some(h::Proc::Unchecked), x => panic!("bad process {x}"),
    };
    let (unknown_released_at, task, command, description, timeout_minutes) = (otext(f), text(f), otext(f), otext(f), oint(f));
    let (role, policy_source, effort, fallback, origin, retry_of, attempt) = (otext(f), otext(f), otext(f), otext(f), otext(f), otext(f), oint(f));
    let exit_code = match take(f) {
        "-" => h::ExitCode::Absent, "N" => h::ExitCode::Signal, x => h::ExitCode::Code(x.strip_prefix('C').expect("exit").parse().unwrap()),
    };
    let fallback_i18n = wire(f);
    let start_choice = match take(f) {
        "-" => None,
        "S" => {
            let (engine, to_engine, to_model, from_account, to_account) = (text(f), otext(f), otext(f), astart(f), astart(f));
            let (reason, credit, scope, all_blocked, reset_at) = (text(f), flag(f), otext(f), flag(f), otext(f));
            Some(h::StartChoice { engine, to_engine, to_model, from_account, to_account, reason, credit, scope, all_blocked, reset_at })
        }
        x => panic!("bad start choice {x}"),
    };
    let account = match take(f) { "-" => None, "A" => Some(h::Account { id: text(f), name: text(f) }), x => panic!("bad account {x}") };
    let requested = match take(f) {
        "-" => None,
        "Q" => Some(h::Requested { role: otext(f), mode: otext(f), folder: otext(f), timeout_minutes: oint(f), target: target(f) }),
        x => panic!("bad requested {x}"),
    };
    let direct = match take(f) {
        "-" => None,
        "D" => Some(h::Direct { request_id: otext(f), client_request_id: otext(f), task: otext(f), at: otext(f), approval: otext(f), role: otext(f),
            mode: otext(f), folder: otext(f), timeout_minutes: oint(f), target: target(f), continue_of: otext(f) }),
        x => panic!("bad direct {x}"),
    };
    let (resolved_by, has_filled, filled) = match take(f) {
        "-" => (None, false, Vec::new()),
        "R" => { let by = text(f); let present = flag(f); let n = count(f); (Some(by), present, (0..n).map(|_| text(f)).collect()) }
        x => panic!("bad resolved {x}"),
    };
    let pending_approval = match take(f) {
        "-" => None, "P" => Some(h::Pending { id: text(f), command: text(f), cwd: text(f), reason: text(f), at: text(f) }), x => panic!("bad pending {x}"),
    };
    let main_apply = match take(f) {
        "-" => None, "M" => Some(h::MainApply { attempt: int(f), at: text(f), state: text(f), detail: otext(f), by: otext(f) }), x => panic!("bad main apply {x}"),
    };
    let (deadline_at, corrected_at, correction_delivered_turn_id) = (otext(f), otext(f), otext(f));
    let handoffs = (0..count(f)).map(|_| h::Handoff { from: text(f), to: text(f), reason: text(f), cause: otext(f), id: otext(f), at: otext(f) }).collect();
    let (delivery_wait, delivery_canceled, followup_of, followup_count, followup_allowed) = (flag(f), flag(f), otext(f), oint(f), flag(f));
    let activity_summary = match take(f) {
        "-" => None,
        "Y" => Some(h::Activity { total: int(f), read: int(f), search: int(f), list: int(f), command: int(f), web: int(f), edit: int(f), other: int(f),
            failed: int(f), unconfirmed: int(f), capped: oflag(f) }),
        x => panic!("bad activity {x}"),
    };
    let (has_write, w) = match take(f) {
        "-" => (false, h::Write { attempts: Vec::new(), has_ops: false, ops: Vec::new(), outcome: None, outcome_by: None }),
        "W" => (true, write(f)),
        x => panic!("bad write {x}"),
    };
    let item = h::Delegation { id, turn_id, engine, model, mode, directory, status, created_at, usage, completed_at, has_result, result_truncated, error,
        error_i18n, cost_usd_text, delivered_turn_id, outcome, unknown_reason, unknown_reason_i18n, unknown_process, unknown_released_at, task, command,
        description, timeout_minutes, role, policy_source, effort, fallback, origin, retry_of, attempt, exit_code, fallback_i18n, start_choice, account,
        requested, direct, resolved_by, has_filled, filled, pending_approval, main_apply, deadline_at, corrected_at, correction_delivered_turn_id, handoffs,
        delivery_wait, delivery_canceled, followup_of, followup_count, followup_allowed, activity_summary };
    (item, has_write, w, contract)
}

struct Case { item: h::Delegation, has_write: bool, write: h::Write, contract: i64 }

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        assert_eq!(take(&mut f), "d", "bad kind");
        let (item, has_write, write, contract) = delegation(&mut f);
        assert!(f.next().is_none(), "packet has extra fields");
        Case { item, has_write, write, contract }
    }
}

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        pub fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn by(x: &h::By) -> e::By { match x { h::By::Main => e::By::Main, h::By::User => e::By::User } }
        fn action(x: h::FileAction) -> e::FileAction { match x { h::FileAction::Write => e::FileAction::Write, h::FileAction::Delete => e::FileAction::Delete } }
        pub fn write_file(x: &h::WriteFile) -> e::WriteFile {
            e::WriteFile { path: t(&x.path), kind: match x.kind { h::FileKind::Added => e::FileKind::Added, h::FileKind::Modified => e::FileKind::Modified,
                h::FileKind::Deleted => e::FileKind::Deleted, h::FileKind::Unknown => e::FileKind::Unknown },
                added: opt(&x.added, |n| *n), removed: opt(&x.removed, |n| *n), binary: opt(&x.binary, |b| *b), reason: opt(&x.reason, |s| t(s)),
                reason_i18n: opt(&x.reason_i18n, wire) }
        }
        pub fn op(x: &h::Op) -> e::Op {
            e::Op { id: t(&x.id), kind: match x.kind { h::OpKind::Apply => e::OpKind::Apply, h::OpKind::Undo => e::OpKind::Undo }, attempt_id: t(&x.attempt_id),
                stage: match x.stage { h::Stage::Preparing => e::Stage::Preparing, h::Stage::Writing => e::Stage::Writing, h::Stage::Done => e::Stage::Done,
                    h::Stage::Partial => e::Stage::Partial, h::Stage::Failed => e::Stage::Failed, h::Stage::Interrupted => e::Stage::Interrupted },
                started_at: t(&x.started_at), by: opt(&x.by, by), undo_of: opt(&x.undo_of, |s| t(s)), completed_at: opt(&x.completed_at, |s| t(s)),
                files: list(&x.files, |f| e::OpFile { path: t(&f.path), action: action(f.action), result: match f.result {
                    h::FileResult::Pending => e::FileResult::Pending, h::FileResult::Written => e::FileResult::Written, h::FileResult::Deleted => e::FileResult::Deleted,
                    h::FileResult::Skipped => e::FileResult::Skipped, h::FileResult::Failed => e::FileResult::Failed }, merged: f.merged, reason: opt(&f.reason, |s| t(s)) }),
                error: opt(&x.error, |s| t(s)) }
        }
        pub fn attempt(x: &h::Attempt) -> e::Attempt {
            e::Attempt { id: t(&x.id), index: x.index, engine: t(&x.engine), model: t(&x.model), status: match x.status {
                    h::AStatus::Running => e::AStatus::Running, h::AStatus::Completed => e::AStatus::Completed, h::AStatus::Failed => e::AStatus::Failed,
                    h::AStatus::Timeout => e::AStatus::Timeout, h::AStatus::Stopped => e::AStatus::Stopped, h::AStatus::Interrupted => e::AStatus::Interrupted,
                    h::AStatus::Unknown => e::AStatus::Unknown, h::AStatus::Preparing => e::AStatus::Preparing },
                started_at: t(&x.started_at), completed_at: opt(&x.completed_at, |s| t(s)), result_unknown: x.result_unknown, reply: opt(&x.reply, |s| t(s)),
                partial_reply: opt(&x.partial_reply, |s| t(s)), error: opt(&x.error, |s| t(s)), has_ignored_new: x.has_ignored_new,
                ignored_new: list(&x.ignored_new, |s| t(s)), files_error: opt(&x.files_error, |s| t(s)), files_error_i18n: opt(&x.files_error_i18n, wire),
                blocked: opt(&x.blocked, |s| t(s)), blocked_i18n: opt(&x.blocked_i18n, wire), has_place: x.has_place, has_files: x.has_files,
                files: list(&x.files, write_file) }
        }
        pub fn write(x: &h::Write) -> e::Write {
            e::Write { attempts: list(&x.attempts, attempt), has_ops: x.has_ops, ops: list(&x.ops, op),
                outcome: opt(&x.outcome, |o| match o {
                    h::WOutcome::Applied { at, attempt_id, op_id } => e::WOutcome::Applied(t(at), t(attempt_id), t(op_id)),
                    h::WOutcome::Discarded { at } => e::WOutcome::Discarded(t(at)) }),
                outcome_by: opt(&x.outcome_by, by) }
        }
        fn astart(x: &h::StartAccount) -> e::StartAccount { e::StartAccount { id: opt(&x.id, |s| t(s)), name: opt(&x.name, |s| t(s)) } }
        fn target(x: &h::Target) -> e::Target {
            e::Target { engine: opt(&x.engine, |s| t(s)), model: opt(&x.model, |s| t(s)), effort: opt(&x.effort, |s| t(s)), account: opt(&x.account, |s| t(s)) }
        }
        pub fn delegation(x: &h::Delegation) -> e::Delegation {
            e::Delegation {
                id: t(&x.id), turn_id: t(&x.turn_id), engine: opt(&x.engine, |s| t(s)), model: opt(&x.model, |s| t(s)),
                mode: match x.mode { h::Mode::Research => e::Mode::Research, h::Mode::Generate => e::Mode::Generate, h::Mode::Command => e::Mode::Command,
                    h::Mode::Write => e::Mode::Write, h::Mode::Check => e::Mode::Check },
                directory: t(&x.directory),
                status: match &x.status {
                    h::RunStatus::Running => e::RunStatus::Running, h::RunStatus::Completed => e::RunStatus::Completed, h::RunStatus::Failed => e::RunStatus::Failed,
                    h::RunStatus::Interrupted => e::RunStatus::Interrupted, h::RunStatus::Unknown => e::RunStatus::Unknown, h::RunStatus::Timeout => e::RunStatus::Timeout,
                    h::RunStatus::Stopped => e::RunStatus::Stopped, h::RunStatus::Other(s) => e::RunStatus::Other(t(s)) },
                created_at: t(&x.created_at),
                usage: opt(&x.usage, |u| e::Usage { input_tokens: u.input_tokens, cached_input_tokens: u.cached_input_tokens, output_tokens: u.output_tokens,
                    cache_write_tokens: u.cache_write_tokens }),
                completed_at: opt(&x.completed_at, |s| t(s)), has_result: x.has_result, result_truncated: x.result_truncated, error: opt(&x.error, |s| t(s)),
                error_i18n: opt(&x.error_i18n, wire), cost_usd_text: opt(&x.cost_usd_text, |s| t(s)), delivered_turn_id: opt(&x.delivered_turn_id, |s| t(s)),
                outcome: opt(&x.outcome, |s| t(s)), unknown_reason: opt(&x.unknown_reason, |s| t(s)), unknown_reason_i18n: opt(&x.unknown_reason_i18n, wire),
                unknown_process: opt(&x.unknown_process, |p| match p { h::Proc::Alive => e::Proc::Alive, h::Proc::Gone => e::Proc::Gone, h::Proc::Unchecked => e::Proc::Unchecked }),
                unknown_released_at: opt(&x.unknown_released_at, |s| t(s)), task: t(&x.task), command: opt(&x.command, |s| t(s)),
                description: opt(&x.description, |s| t(s)), timeout_minutes: x.timeout_minutes, role: opt(&x.role, |s| t(s)),
                policy_source: opt(&x.policy_source, |s| t(s)), effort: opt(&x.effort, |s| t(s)), fallback: opt(&x.fallback, |s| t(s)),
                origin: opt(&x.origin, |s| t(s)), retry_of: opt(&x.retry_of, |s| t(s)), attempt: x.attempt,
                exit_code: match x.exit_code { h::ExitCode::Absent => e::ExitCode::Absent, h::ExitCode::Signal => e::ExitCode::Signal, h::ExitCode::Code(n) => e::ExitCode::Code(n) },
                fallback_i18n: opt(&x.fallback_i18n, wire),
                start_choice: opt(&x.start_choice, |c| e::StartChoice { engine: t(&c.engine), to_engine: opt(&c.to_engine, |s| t(s)), to_model: opt(&c.to_model, |s| t(s)),
                    from_account: opt(&c.from_account, astart), to_account: opt(&c.to_account, astart), reason: t(&c.reason), credit: c.credit,
                    scope: opt(&c.scope, |s| t(s)), all_blocked: c.all_blocked, reset_at: opt(&c.reset_at, |s| t(s)) }),
                account: opt(&x.account, |a| e::Account { id: t(&a.id), name: t(&a.name) }),
                requested: opt(&x.requested, |r| e::Requested { role: opt(&r.role, |s| t(s)), mode: opt(&r.mode, |s| t(s)), folder: opt(&r.folder, |s| t(s)),
                    timeout_minutes: r.timeout_minutes, target: opt(&r.target, target) }),
                direct: opt(&x.direct, |d| e::Direct { request_id: opt(&d.request_id, |s| t(s)), client_request_id: opt(&d.client_request_id, |s| t(s)),
                    task: opt(&d.task, |s| t(s)), at: opt(&d.at, |s| t(s)), approval: opt(&d.approval, |s| t(s)), role: opt(&d.role, |s| t(s)),
                    mode: opt(&d.mode, |s| t(s)), folder: opt(&d.folder, |s| t(s)), timeout_minutes: d.timeout_minutes, target: opt(&d.target, target),
                    continue_of: opt(&d.continue_of, |s| t(s)) }),
                resolved_by: opt(&x.resolved_by, |s| t(s)), has_filled: x.has_filled, filled: list(&x.filled, |s| t(s)),
                pending_approval: opt(&x.pending_approval, |p| e::Pending { id: t(&p.id), command: t(&p.command), cwd: t(&p.cwd), reason: t(&p.reason), at: t(&p.at) }),
                main_apply: opt(&x.main_apply, |m| e::MainApply { attempt: m.attempt, at: t(&m.at), state: t(&m.state), detail: opt(&m.detail, |s| t(s)), by: opt(&m.by, |s| t(s)) }),
                deadline_at: opt(&x.deadline_at, |s| t(s)), corrected_at: opt(&x.corrected_at, |s| t(s)),
                correction_delivered_turn_id: opt(&x.correction_delivered_turn_id, |s| t(s)),
                handoffs: list(&x.handoffs, |k| e::Handoff { from: t(&k.from), to: t(&k.to), reason: t(&k.reason), cause: opt(&k.cause, |s| t(s)), id: opt(&k.id, |s| t(s)),
                    at: opt(&k.at, |s| t(s)) }),
                delivery_wait: x.delivery_wait, delivery_canceled: x.delivery_canceled, followup_of: opt(&x.followup_of, |s| t(s)), followup_count: x.followup_count,
                followup_allowed: x.followup_allowed,
                activity_summary: opt(&x.activity_summary, |a| e::Activity { total: a.total, read: a.read, search: a.search, list: a.list, command: a.command, web: a.web,
                    edit: a.edit, other: a.other, failed: a.failed, unconfirmed: a.unconfirmed, capped: a.capped }),
            }
        }
        pub struct Rec { item: e::Delegation, has_write: bool, write: e::Write, contract: i64 }
        pub fn rec(c: &Case) -> Rec { Rec { item: delegation(&c.item), has_write: c.has_write, write: write(&c.write), contract: c.contract } }
        pub fn exec(r: &Rec) -> String { sol::delegation_of(&r.item, r.has_write, &r.write, r.contract).as_str().to_string() }
        // timed: the shaped text is dropped as returned (no copy)
        pub fn shape(r: &Rec) { black_box(sol::delegation_of(black_box(&r.item), r.has_write, black_box(&r.write), r.contract)); }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String { h::delegation_of(&r.0.item, r.0.has_write, &r.0.write, r.0.contract) }
    pub fn shape(r: &Rec) { black_box(h::delegation_of(black_box(&r.0.item), r.0.has_write, black_box(&r.0.write), r.0.contract)); }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// delegation_of_S: contract 1, a short error, 1e6 calls. delegation_of_M: contract 2 with every extra, 20 handoffs and a 40-file write (1 attempt x 40 files
// + 1 op x 40 files), 1e4 calls. delegation_of_L: contract 2, an error text of 64 KiB and 500 handoffs, 200 calls.
fn cell_wire(key: &str) -> Option<h::WireText> {
    Some(h::WireText { key: key.into(), has_args: true, args: vec![
        h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/proj/src/main.rs".into()) }, h::WireArg { name: "n".into(), value: h::ArgVal::Num("3".into()) }] })
}
fn cell_file(k: usize) -> h::WriteFile {
    h::WriteFile { path: format!("src/module_{}/file_{k}.rs", k % 37), kind: [h::FileKind::Modified, h::FileKind::Added, h::FileKind::Deleted, h::FileKind::Unknown][k % 4],
        added: Some(12 + k % 90), removed: Some(k % 40), binary: (k % 11 == 0).then_some(false),
        reason: (k % 5 == 0).then(|| "읽지 못함: EACCES open '/Users/me/proj/secret.txt'".into()),
        reason_i18n: if k % 10 == 0 { cell_wire("delegation.fileSkipped") } else { None } }
}
fn cell_op(i: usize, files: usize) -> h::Op {
    h::Op { id: format!("op-{i:06}"), kind: if i % 3 == 0 { h::OpKind::Undo } else { h::OpKind::Apply }, attempt_id: format!("att-{}", i % 4),
        stage: [h::Stage::Done, h::Stage::Partial, h::Stage::Writing][i % 3], started_at: "2026-12-09T03:04:05.000Z".into(), by: (i % 2 == 0).then_some(h::By::Main),
        undo_of: (i % 3 == 0).then(|| format!("op-{:06}", i + 1)), completed_at: Some("2026-12-09T03:04:09.000Z".into()),
        files: (0..files).map(|k| h::OpFile { path: format!("src/module_{}/file_{k}.rs", k % 37), action: if k % 9 == 0 { h::FileAction::Delete } else { h::FileAction::Write },
            result: [h::FileResult::Written, h::FileResult::Deleted, h::FileResult::Skipped, h::FileResult::Failed][k % 4], merged: k % 7 == 0,
            reason: (k % 4 == 3).then(|| "쓰기 실패 (/Users/me/proj/locked.txt) 다시 시도".into()) }).collect(),
        error: (i % 5 == 0).then(|| "일부 파일을 쓰지 못함".into()) }
}
fn cell_attempt(i: usize, files: usize) -> h::Attempt {
    h::Attempt { id: format!("att-{i}"), index: i, engine: "claude".into(), model: "opus".into(), status: [h::AStatus::Completed, h::AStatus::Failed, h::AStatus::Running][i % 3],
        started_at: "2026-12-09T03:04:05.000Z".into(), completed_at: Some("2026-12-09T03:14:05.000Z".into()), result_unknown: i % 5 == 4,
        reply: Some("변경 끝. 테스트 통과.".into()), partial_reply: None, error: (i % 3 == 1).then(|| "작업자 오류".into()),
        has_ignored_new: i % 4 == 0, ignored_new: if i % 4 == 0 { vec!["node_modules/.cache/x".into(), "dist/out.js".into()] } else { vec![] },
        files_error: (i % 6 == 5).then(|| "git status 실패: /Users/me/proj".into()), files_error_i18n: None,
        blocked: (i % 7 == 6).then(|| "남은 프로세스 (/Users/me/wt) 정리 필요".into()), blocked_i18n: if i % 7 == 6 { cell_wire("delegation.blocked") } else { None },
        has_place: i % 2 == 0, has_files: true, files: (0..files).map(cell_file).collect() }
}
fn cell_write(attempts: usize, ops: usize, files: usize) -> h::Write {
    h::Write { attempts: (0..attempts).map(|i| cell_attempt(i, files)).collect(), has_ops: ops > 0, ops: (0..ops).map(|i| cell_op(i, files)).collect(),
        outcome: Some(h::WOutcome::Applied { at: "2026-12-09T03:20:00.000Z".into(), attempt_id: "att-1".into(), op_id: "op-000001".into() }), outcome_by: Some(h::By::User) }
}
fn cell_item(mode: h::Mode) -> h::Delegation {
    let some = |s: &str| Some(s.to_string());
    h::Delegation { id: "del-0001".into(), turn_id: "turn-0042".into(), engine: some("codex"), model: some("gpt-6.2-astra"), mode, directory: "/Users/me/proj".into(),
        status: h::RunStatus::Failed, created_at: "2026-12-09T03:04:05.000Z".into(),
        usage: Some(h::Usage { input_tokens: 123456, cached_input_tokens: Some(100000), output_tokens: 4321, cache_write_tokens: Some(77) }),
        completed_at: some("2026-12-09T03:14:05.000Z"), has_result: Some(true), result_truncated: Some(false),
        error: some("**작업 실패** /Users/me/proj/src/main.rs 를 열지 못함\n둘째 줄"), error_i18n: cell_wire("delegation.failed"),
        cost_usd_text: some("0.0123"), delivered_turn_id: some("turn-0043"), outcome: some("partial"), unknown_reason: some("프로세스 확인 불가"),
        unknown_reason_i18n: cell_wire("delegation.unknown"), unknown_process: Some(h::Proc::Unchecked), unknown_released_at: some("2026-12-09T03:15:00.000Z"),
        task: "리팩터링 후 테스트를 돌려라".into(), command: some("cargo test --release"), description: some("명령 위임"), timeout_minutes: Some(30),
        role: some("implement"), policy_source: some("role"), effort: some("high"), fallback: some("claude opus 로 넘김"), origin: some("user"), retry_of: some("del-0000"),
        attempt: Some(2), exit_code: h::ExitCode::Code(1), fallback_i18n: cell_wire("delegation.fallback"),
        start_choice: Some(h::StartChoice { engine: "codex".into(), to_engine: some("claude"), to_model: some("opus"),
            from_account: Some(h::StartAccount { id: some("acc_1"), name: some("개인") }), to_account: Some(h::StartAccount { id: some("acc_2"), name: None }),
            reason: "limit".into(), credit: true, scope: some("model"), all_blocked: false, reset_at: some("2026-12-09T09:00:00.000Z") }),
        account: Some(h::Account { id: "acc_1".into(), name: "개인".into() }),
        requested: Some(h::Requested { role: some("implement"), mode: some("write"), folder: some("/Users/me/proj"), timeout_minutes: Some(30),
            target: Some(h::Target { engine: some("codex"), model: some("gpt-6.2-astra"), effort: some("high"), account: some("acc_1") }) }),
        direct: Some(h::Direct { request_id: some("req-1"), client_request_id: some("c-1"), task: some("리팩터링"), at: some("2026-12-09T03:00:00.000Z"),
            approval: some("auto"), role: some("implement"), mode: some("write"), folder: some("/Users/me/proj"), timeout_minutes: Some(30),
            target: Some(h::Target { engine: some("codex"), model: None, effort: None, account: None }), continue_of: some("del-0000") }),
        resolved_by: Some("role".into()), has_filled: true, filled: vec!["engine".into(), "model".into()],
        pending_approval: Some(h::Pending { id: "p1".into(), command: "rm -rf build".into(), cwd: "/Users/me/proj".into(), reason: "삭제".into(), at: "2026-12-09T03:05:00.000Z".into() }),
        main_apply: Some(h::MainApply { attempt: 1, at: "2026-12-09T03:20:00.000Z".into(), state: "conflict".into(), detail: some("src/main.rs"), by: some("user") }),
        deadline_at: some("2026-12-09T03:34:05.000Z"), corrected_at: None, correction_delivered_turn_id: None,
        handoffs: vec![h::Handoff { from: "codex gpt".into(), to: "claude opus".into(), reason: "한도".into(), cause: some("usage-limit"), id: some("h1"), at: some("2026-12-09T03:10:00.000Z") },
            h::Handoff { from: "claude opus".into(), to: "claude sonnet".into(), reason: "과부하".into(), cause: some("overloaded"), id: None, at: None }],
        delivery_wait: false, delivery_canceled: true, followup_of: some("del-0000"), followup_count: Some(2), followup_allowed: true,
        activity_summary: Some(h::Activity { total: 40, read: 10, search: 5, list: 3, command: 12, web: 1, edit: 8, other: 1, failed: 2, unconfirmed: 1, capped: Some(true) }) }
}

fn cell_handoffs(n: usize) -> Vec<h::Handoff> {
    (0..n).map(|i| h::Handoff { from: format!("codex gpt-6.2-astra · acc_{}", i % 3), to: format!("claude opus · acc_{}", (i + 1) % 3), reason: "한도에 닿아 넘김".into(),
        cause: (i % 2 == 0).then(|| "usage-limit".into()), id: Some(format!("h{i}")), at: Some("2026-12-09T03:10:00.000Z".into()) }).collect()
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = match name {
                // S: contract 1, a short error
                "delegation_of_S" => {
                    let mut item = cell_item(h::Mode::Research);
                    item.error = Some("작업 실패: /Users/me/proj/src/main.rs 를 열지 못함".into());
                    Case { item, has_write: false, write: cell_write(0, 0, 0), contract: 1 }
                }
                // M: contract 2, every extra, 20 handoffs, a 40-file write
                "delegation_of_M" => {
                    let mut item = cell_item(h::Mode::Write);
                    item.handoffs = cell_handoffs(20);
                    Case { item, has_write: true, write: cell_write(1, 1, 40), contract: 2 }
                }
                // L: contract 2, a 64 KiB error with paths (scrubbed only in write members; summary clips its first line), 500 handoffs
                "delegation_of_L" => {
                    let mut item = cell_item(h::Mode::Command);
                    item.error = Some("실패 로그 줄 /Users/me/proj/src/module/file.rs:12 열기 실패 (재시도 3) ".repeat(64 * 1024 / 56 + 1)[..].to_string());
                    item.handoffs = cell_handoffs(500);
                    Case { item, has_write: false, write: cell_write(0, 0, 0), contract: 2 }
                }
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

