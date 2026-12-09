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
fn mark(f: &mut It) -> h::RestoreMark {
    let id = text(f);
    let kind = match take(f) { "w" => h::RKind::Rewind, "u" => h::RKind::Undo, "a" => h::RKind::Apply, x => panic!("bad kind {x}") };
    let target_turn_id = otext(f);
    let stage = match take(f) {
        "p" => h::RStage::Planned, "w" => h::RStage::Writing, "d" => h::RStage::Done, "f" => h::RStage::Failed, "i" => h::RStage::Interrupted,
        x => panic!("bad stage {x}"),
    };
    let (wrote, trashed, skipped, unknown, at) = (count(f), count(f), count(f), ocount(f), text(f));
    let resolved = match take(f) { "-" => None, "u" => Some(h::Resolved::Undone), "r" => Some(h::Resolved::Redone), x => panic!("bad resolved {x}") };
    h::RestoreMark { id, kind, target_turn_id, stage, wrote, trashed, skipped, unknown, at, resolved }
}
fn folder(f: &mut It) -> Option<h::FolderStatus> {
    match take(f) {
        "-" => None,
        "F" => Some(h::FolderStatus { missing: flag(f), branch: otext(f), commit: otext(f), worktree: flag(f) }),
        x => panic!("bad folder {x}"),
    }
}

enum Case { Steer(h::Steer, String), Activity(h::Activity), Mark(h::RestoreMark), Folder(Option<h::FolderStatus>) }

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        let case = match take(&mut f) {
            "s" => { let (s, d) = steer(&mut f); Case::Steer(s, d) }
            "a" => Case::Activity(activity(&mut f)),
            "r" => Case::Mark(mark(&mut f)),
            "f" => Case::Folder(folder(&mut f)),
            other => panic!("bad kind {other}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// Record conversion from the host model; `t`, `opt`, `ropt`, `list` and `ostr` are the lane's text, option, entry record option, list and
// option-text readers.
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
        pub fn mark(x: &h::RestoreMark) -> e::RestoreMark {
            e::RestoreMark { id: t(&x.id), kind: match x.kind { h::RKind::Rewind => e::RKind::Rewind, h::RKind::Undo => e::RKind::Undo, h::RKind::Apply => e::RKind::Apply },
                target_turn_id: opt(&x.target_turn_id, |s| t(s)), stage: match x.stage {
                    h::RStage::Planned => e::RStage::Planned, h::RStage::Writing => e::RStage::Writing, h::RStage::Done => e::RStage::Done,
                    h::RStage::Failed => e::RStage::Failed, h::RStage::Interrupted => e::RStage::Interrupted },
                wrote: x.wrote, trashed: x.trashed, skipped: x.skipped, unknown: opt(&x.unknown, |n| *n), at: t(&x.at),
                resolved: opt(&x.resolved, |r| match r { h::Resolved::Undone => e::Resolved::Undone, h::Resolved::Redone => e::Resolved::Redone }) }
        }
        pub fn folder(x: &h::FolderStatus) -> e::FolderStatus {
            e::FolderStatus { missing: x.missing, branch: opt(&x.branch, |s| t(s)), commit: opt(&x.commit, |s| t(s)), worktree: x.worktree }
        }
        pub enum Rec { Steer(e::Steer, Txt), Activity(e::Activity), Mark(e::RestoreMark), Folder(ROpt<e::FolderStatus>) }
        pub fn rec(c: &Case) -> Rec {
            match c { Case::Steer(x, d) => Rec::Steer(steer(x), t(d)), Case::Activity(x) => Rec::Activity(activity(x)), Case::Mark(x) => Rec::Mark(mark(x)),
                      Case::Folder(x) => Rec::Folder(ropt(x, folder)) }
        }
        // `null` stands for folderStatusOf's undefined, as the judge writes it.
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Steer(x, d) => sol::steer_of(x, d).as_str().to_string(), Rec::Activity(x) => sol::activity_of(x).as_str().to_string(),
                Rec::Mark(x) => sol::restore_mark_of(x).as_str().to_string(),
                Rec::Folder(x) => ostr(sol::folder_status_of(x)).unwrap_or_else(|| "null".into()),
            }
        }
        // timed: the shaped text is dropped as returned (no copy)
        pub fn shape(r: &Rec) {
            match r {
                Rec::Steer(x, d) => { black_box(sol::steer_of(black_box(x), black_box(d))); },
                Rec::Activity(x) => { black_box(sol::activity_of(black_box(x))); },
                Rec::Mark(x) => { black_box(sol::restore_mark_of(black_box(x))); },
                Rec::Folder(x) => { black_box(sol::folder_status_of(black_box(x))); },
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub enum Rec<'a> { Steer(&'a h::Steer, &'a str), Activity(&'a h::Activity), Mark(&'a h::RestoreMark), Folder(&'a Option<h::FolderStatus>) }
    pub fn rec(c: &Case) -> Rec<'_> {
        match c { Case::Steer(x, d) => Rec::Steer(x, d), Case::Activity(x) => Rec::Activity(x), Case::Mark(x) => Rec::Mark(x), Case::Folder(x) => Rec::Folder(x) }
    }
    pub fn exec(r: &Rec) -> String {
        match r {
            Rec::Steer(x, d) => h::steer_of(x, d), Rec::Activity(x) => h::activity_of(x), Rec::Mark(x) => h::restore_mark_of(x),
            Rec::Folder(x) => h::folder_status_of(x).unwrap_or_else(|| "null".into()),
        }
    }
    pub fn shape(r: &Rec) {
        match r {
            Rec::Steer(x, d) => { black_box(h::steer_of(black_box(x), black_box(d))); },
            Rec::Activity(x) => { black_box(h::activity_of(black_box(x))); },
            Rec::Mark(x) => { black_box(h::restore_mark_of(black_box(x))); },
            Rec::Folder(x) => { black_box(h::folder_status_of(black_box(x))); },
        }
    }
}

#[cfg(not(llvm))]
mod ad_sol {
    use super::*;
    type Txt = String;
    type ROpt<T> = Option<T>;
    fn ropt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    fn ostr(x: Option<String>) -> Option<String> { x }
    convert!(super::sol);
}

#[cfg(llvm)]
mod ad_sol {
    use super::*;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    use super::sol::pruv_elements::PruvOption;
    type Txt = PruvText;
    // An entry's Option<record> parameter is a PruvRecordOption; the Option<String> result is a std Option.
    type ROpt<T> = super::sol::pruv_elements::PruvRecordOption<T>;
    fn ropt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> ROpt<B> { match x { Some(v) => ROpt::Some(f(v)), None => ROpt::None } }
    fn t(x: &str) -> PruvText { PruvText::from(x) }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> PruvOption<B> { match x { Some(v) => PruvOption::Some(f(v)), None => PruvOption::None } }
    fn list<A, B: super::sol::pruv_owned::PruvElement>(x: &[A], f: impl Fn(&A) -> B) -> PruvOwned<B> {
        let mut out = PruvOwned::with_capacity(x.len());
        for v in x { out.push(f(v)); }
        out
    }
    fn ostr(x: Option<String>) -> Option<String> { x }
    convert!(super::sol::pruv_elements);
}

// ---------------------------------------------------------------- perf cells (smoke)
// activity_of_S: one command activity with every scalar field, a titleI18n / detailI18n and 2 detail items; 1e6 calls.
// activity_of_M: 30 detail items of 500 chars with paths (scrubbed) and wire args; 1e4 calls.
// steer_of_S: one plain steer with a 300-char display (cut at 150); steer_of_D: a delegation-result steer with 40 ids; 1e6 calls.
// steer_of_M: 40 attachments with scenes; 1e4 calls. restore_mark_of_S / folder_status_of_S: one record; 1e6 calls.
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
fn cell_mark() -> h::RestoreMark {
    h::RestoreMark { id: "op-000123".into(), kind: h::RKind::Undo, target_turn_id: Some("turn-77".into()), stage: h::RStage::Done, wrote: 12, trashed: 3,
        skipped: 1, unknown: Some(0), at: "2026-12-09T03:04:05.000Z".into(), resolved: Some(h::Resolved::Redone) }
}

macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let cases: Vec<Case> = match name {
                "activity_of_S" => vec![Case::Activity(cell_activity(2, 60))],
                "activity_of_M" => vec![Case::Activity(cell_activity(30, 500))],
                "steer_of_S" => { let (s, d) = cell_steer(0, 0); vec![Case::Steer(s, d)] }
                "steer_of_D" => { let (s, d) = cell_steer(40, 0); vec![Case::Steer(s, d)] }
                "steer_of_M" => { let (s, d) = cell_steer(0, 40); vec![Case::Steer(s, d)] }
                "restore_mark_of_S" => vec![Case::Mark(cell_mark())],
                "folder_status_of_S" => vec![Case::Folder(Some(h::FolderStatus { missing: false, branch: Some("lair/read-and-follow".into()),
                    commit: Some("9c3b7bf3".into()), worktree: true }))],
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
