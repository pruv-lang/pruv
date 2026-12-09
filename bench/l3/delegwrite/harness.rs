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
fn preview(f: &mut It) -> h::Preview {
    let (error, version) = (otext(f), text(f));
    let items = (0..count(f)).map(|_| {
        let (path, a) = (text(f), action(take(f)));
        let state = match take(f) { "a" => h::PState::Apply, "s" => h::PState::Same, "c" => h::PState::Conflict, x => panic!("bad state {x}") };
        h::PItem { path, action: a, state, reason: otext(f), reason_i18n: wire(f) }
    }).collect();
    h::Preview { error, version, items, write: count(f), remove: count(f), same: count(f), conflicts: count(f), blocked: otext(f), blocked_i18n: wire(f) }
}
fn change(f: &mut It) -> h::Change {
    let outcome = match take(f) {
        "a" => h::Outcome::Applied, "p" => h::Outcome::Partial, "f" => h::Outcome::Failed, "s" => h::Outcome::Stale, "b" => h::Outcome::Blocked,
        "u" => h::Outcome::Undone, "d" => h::Outcome::Discarded, "n" => h::Outcome::Nothing, "h" => h::Outcome::Scheduled, x => panic!("bad outcome {x}"),
    };
    let (message, message_i18n) = (text(f), wire(f));
    let o = match take(f) { "-" => None, "O" => Some(op(f)), x => panic!("bad op {x}") };
    h::Change { outcome, message, message_i18n, op: o }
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

enum Case { File(h::WriteFile), Op(h::Op), Preview(h::Preview), Change(h::Change), Write(h::Write) }

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        let case = match take(&mut f) {
            "f" => Case::File(write_file(&mut f)),
            "o" => Case::Op(op(&mut f)),
            "p" => Case::Preview(preview(&mut f)),
            "c" => Case::Change(change(&mut f)),
            "w" => Case::Write(write(&mut f)),
            other => panic!("bad kind {other}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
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
        pub fn preview(x: &h::Preview) -> e::Preview {
            e::Preview { error: opt(&x.error, |s| t(s)), version: t(&x.version),
                items: list(&x.items, |i| e::PItem { path: t(&i.path), action: action(i.action), state: match i.state {
                    h::PState::Apply => e::PState::Apply, h::PState::Same => e::PState::Same, h::PState::Conflict => e::PState::Conflict },
                    reason: opt(&i.reason, |s| t(s)), reason_i18n: opt(&i.reason_i18n, wire) }),
                write: x.write, remove: x.remove, same: x.same, conflicts: x.conflicts, blocked: opt(&x.blocked, |s| t(s)), blocked_i18n: opt(&x.blocked_i18n, wire) }
        }
        pub fn change(x: &h::Change) -> e::Change {
            e::Change { outcome: match x.outcome {
                    h::Outcome::Applied => e::Outcome::Applied, h::Outcome::Partial => e::Outcome::Partial, h::Outcome::Failed => e::Outcome::Failed,
                    h::Outcome::Stale => e::Outcome::Stale, h::Outcome::Blocked => e::Outcome::Blocked, h::Outcome::Undone => e::Outcome::Undone,
                    h::Outcome::Discarded => e::Outcome::Discarded, h::Outcome::Nothing => e::Outcome::Nothing, h::Outcome::Scheduled => e::Outcome::Scheduled },
                message: t(&x.message), message_i18n: opt(&x.message_i18n, wire), op: opt(&x.op, op) }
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
        pub enum Rec { File(e::WriteFile), Op(e::Op), Preview(e::Preview), Change(e::Change), Write(e::Write) }
        pub fn rec(c: &Case) -> Rec {
            match c { Case::File(x) => Rec::File(write_file(x)), Case::Op(x) => Rec::Op(op(x)), Case::Preview(x) => Rec::Preview(preview(x)),
                      Case::Change(x) => Rec::Change(change(x)), Case::Write(x) => Rec::Write(write(x)) }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::File(x) => sol::write_file_of(x).as_str().to_string(), Rec::Op(x) => sol::write_op_of(x).as_str().to_string(),
                Rec::Preview(x) => sol::delegation_preview_of(x).as_str().to_string(), Rec::Change(x) => sol::delegation_change_of(x).as_str().to_string(),
                Rec::Write(x) => sol::write_of(x).as_str().to_string(),
            }
        }
        // timed: the shaped text is dropped as returned (no copy)
        pub fn shape(r: &Rec) {
            match r {
                Rec::File(x) => { black_box(sol::write_file_of(black_box(x))); }, Rec::Op(x) => { black_box(sol::write_op_of(black_box(x))); },
                Rec::Preview(x) => { black_box(sol::delegation_preview_of(black_box(x))); },
                Rec::Change(x) => { black_box(sol::delegation_change_of(black_box(x))); }, Rec::Write(x) => { black_box(sol::write_of(black_box(x))); },
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub enum Rec<'a> { File(&'a h::WriteFile), Op(&'a h::Op), Preview(&'a h::Preview), Change(&'a h::Change), Write(&'a h::Write) }
    pub fn rec(c: &Case) -> Rec<'_> {
        match c { Case::File(x) => Rec::File(x), Case::Op(x) => Rec::Op(x), Case::Preview(x) => Rec::Preview(x), Case::Change(x) => Rec::Change(x),
                  Case::Write(x) => Rec::Write(x) }
    }
    pub fn exec(r: &Rec) -> String {
        match r {
            Rec::File(x) => h::write_file_of(x), Rec::Op(x) => h::write_op_of(x), Rec::Preview(x) => h::delegation_preview_of(x),
            Rec::Change(x) => h::delegation_change_of(x), Rec::Write(x) => h::write_of(x),
        }
    }
    pub fn shape(r: &Rec) {
        match r {
            Rec::File(x) => { black_box(h::write_file_of(black_box(x))); }, Rec::Op(x) => { black_box(h::write_op_of(black_box(x))); },
            Rec::Preview(x) => { black_box(h::delegation_preview_of(black_box(x))); },
            Rec::Change(x) => { black_box(h::delegation_change_of(black_box(x))); }, Rec::Write(x) => { black_box(h::write_of(black_box(x))); },
        }
    }
}

#[cfg(not(llvm))]
mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

#[cfg(llvm)]
mod ad_sol {
    use super::*;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    use super::sol::pruv_elements::PruvOption;
    fn t(x: &str) -> PruvText { PruvText::from(x) }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> PruvOption<B> { match x { Some(v) => PruvOption::Some(f(v)), None => PruvOption::None } }
    fn list<A, B: super::sol::pruv_owned::PruvElement>(x: &[A], f: impl Fn(&A) -> B) -> PruvOwned<B> {
        let mut out = PruvOwned::with_capacity(x.len());
        for v in x { out.push(f(v)); }
        out
    }
    convert!(super::sol::pruv_elements);
}

// ---------------------------------------------------------------- perf cells (smoke)
// write_file_of_S: one file with counts, a reason holding a path (scrubbed) and a reasonI18n with 2 args; 1e6 calls.
// write_op_of_M: one op with 2000 files; delegation_preview_of_M: 2000 items; write_of_M: 20 attempts x 200 files + 20 ops x 200 files;
// write_of_L: 4 attempts x 20000 files.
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
fn cell_preview(items: usize) -> h::Preview {
    h::Preview { error: None, version: "sha256-6f1c0d3a9b".into(),
        items: (0..items).map(|k| h::PItem { path: format!("src/module_{}/file_{k}.rs", k % 37), action: if k % 9 == 0 { h::FileAction::Delete } else { h::FileAction::Write },
            state: [h::PState::Apply, h::PState::Same, h::PState::Conflict][k % 3], reason: (k % 3 == 2).then(|| "원래 폴더 /Users/me/proj 가 바뀜".into()),
            reason_i18n: if k % 6 == 2 { cell_wire("delegation.conflict") } else { None } }).collect(),
        write: items / 3, remove: items / 9, same: items / 3, conflicts: items / 3, blocked: None, blocked_i18n: None }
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

macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let cases: Vec<Case> = match name {
                "write_file_of_S" => vec![Case::File(cell_file(0))],
                "write_op_of_M" => vec![Case::Op(cell_op(1, 2000))],
                "delegation_preview_of_M" => vec![Case::Preview(cell_preview(2000))],
                "write_of_M" => vec![Case::Write(cell_write(20, 20, 200))],
                "write_of_L" => vec![Case::Write(cell_write(4, 0, 20000))],
                other => panic!("unknown cell {other}"),
            };
            let recs: Vec<_> = cases.iter().map($a::rec).collect();
            bench(lane, name, rounds, calls, || { for r in &recs { $a::shape(r); } });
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
