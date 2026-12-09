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
fn gh_event(x: &str) -> h::GhEvent { match x { "p" => h::GhEvent::PrOpened, "c" => h::GhEvent::ChecksFailed, "i" => h::GhEvent::IssueLabeled, _ => panic!("bad event {x}") } }
fn event(f: &mut It) -> Option<h::EventInfo> {
    match take(f) {
        "-" => None,
        "E" => { let kind = gh_event(take(f)); Some(h::EventInfo { kind, number: count(f), title: text(f), ready: flag(f), label: otext(f) }) }
        x => panic!("bad event {x}"),
    }
}
fn run(f: &mut It) -> h::Run {
    let phase = match take(f) { "S" => h::Phase::Starting, "T" => h::Phase::Started, "K" => h::Phase::Skipped, "F" => h::Phase::Failed, x => panic!("bad phase {x}") };
    let (at, start_json) = (text(f), otext(f));
    let trigger = match take(f) { "t" => h::Trigger::Time, "c" => h::Trigger::CatchUp, "m" => h::Trigger::Manual, "e" => h::Trigger::Event, x => panic!("bad trigger {x}") };
    let skip = match take(f) {
        "-" => None, "a" => Some(h::Skip::AppOff), "n" => Some(h::Skip::NotChecked), "o" => Some(h::Skip::TooOld), "p" => Some(h::Skip::PreviousRunning),
        "s" => Some(h::Skip::OtherSchedules), "m" => Some(h::Skip::TooMany), "c" => Some(h::Skip::Changed), "r" => Some(h::Skip::NoPermission),
        "x" => Some(h::Skip::Partial), "e" => Some(h::Skip::PrecheckEmpty), x => panic!("bad skip {x}"),
    };
    let (session_id, turn_id, cnt, ev) = (otext(f), otext(f), ouint(f), event(f));
    let error_code = match take(f) {
        "-" => None, "n" => Some(h::GhError::NotGithub), "g" => Some(h::GhError::NoGit), "d" => Some(h::GhError::Detached), "m" => Some(h::GhError::GhMissing),
        "o" => Some(h::GhError::GhOld), "l" => Some(h::GhError::LoggedOut), "a" => Some(h::GhError::NoAccess), x => panic!("bad error code {x}"),
    };
    let precheck_fail = match take(f) {
        "-" => None, "e" => Some(h::PreFail::Exit), "s" => Some(h::PreFail::Signal), "t" => Some(h::PreFail::Timeout), "p" => Some(h::PreFail::Spawn),
        "n" => Some(h::PreFail::NoFolder), x => panic!("bad precheck fail {x}"),
    };
    let (error, error_tail, error_i18n) = (otext(f), otext(f), wire(f));
    let precheck_text = match take(f) {
        "-" => None,
        "P" => Some(h::PrecheckText { err_ko: text(f), err_en: text(f), tail_ko: text(f), tail_en: text(f) }),
        x => panic!("bad precheck text {x}"),
    };
    h::Run { phase, at, start_json, trigger, skip, session_id, turn_id, count: cnt, event: ev, error_code, precheck_fail, error, error_tail, error_i18n, precheck_text }
}
// The GitHub filter is flattened into the view (`gh_*`), so the repeat reader returns it next to the enum.
fn repeat(f: &mut It) -> (h::Repeat, Option<String>, bool, Vec<String>) {
    match take(f) {
        "O" => (h::Repeat::Once(text(f)), None, false, vec![]),
        "H" => (h::Repeat::Hourly(count(f)), None, false, vec![]),
        "D" => (h::Repeat::Daily(text(f)), None, false, vec![]),
        "W" => (h::Repeat::Weekdays(text(f)), None, false, vec![]),
        "K" => { let day = count(f); (h::Repeat::Weekly(day, text(f)), None, false, vec![]) }
        "E" => (h::Repeat::Every(count(f)), None, false, vec![]),
        "G" => {
            let event = gh_event(take(f));
            let branch = otext(f);
            let (has, labels) = match take(f) { "-" => (false, vec![]), "L" => { let n = count(f); (true, (0..n).map(|_| text(f)).collect()) }, x => panic!("bad labels {x}") };
            (h::Repeat::Github(event), branch, has, labels)
        }
        x => panic!("bad repeat {x}"),
    }
}
fn cause(x: &str) -> h::GapCause { match x { "s" => h::GapCause::Sleep, "a" => h::GapCause::AppOff, "t" => h::GapCause::Stall, "b" => h::GapCause::Busy, _ => panic!("bad cause {x}") } }
fn view(f: &mut It) -> h::View {
    let (id, name, prompt) = (text(f), text(f), text(f));
    let (repeat, gh_branch, gh_has_labels, gh_labels) = repeat(f);
    let (engine, model, project_path, paused, done, started_runs, running) = (text(f), text(f), text(f), flag(f), flag(f), ouint(f), flag(f));
    let runs = (0..count(f)).map(|_| run(f)).collect();
    let failure_unseen = flag(f);
    let picked = match take(f) {
        "-" => None, "P" => Some(h::Picked { key: text(f), number: count(f), title: text(f), at: text(f), pending: flag(f) }), x => panic!("bad picked {x}"),
    };
    let (engine_any_tier, account, start_fallback) = (otext(f), otext(f), oflag(f));
    let done_reason = match take(f) {
        "-" => None, "o" => Some(h::DoneReason::Once), "c" => Some(h::DoneReason::Count), "u" => Some(h::DoneReason::Until), "n" => Some(h::DoneReason::Condition),
        x => panic!("bad done reason {x}"),
    };
    let (done_at, done_note, next_at) = (otext(f), otext(f), otext(f));
    let local = match take(f) { "-" => None, "L" => Some(h::Local { timeout_seconds: count(f) }), x => panic!("bad local {x}") };
    let script = match take(f) { "-" => None, "S" => Some(h::Script { waiting: flag(f) }), x => panic!("bad script {x}") };
    let local_state = match take(f) {
        "-" => None,
        "Q" => {
            let (running, last_at) = (flag(f), otext(f));
            let last_result = match take(f) {
                "-" => None, "o" => Some(h::AutoResult::Fine), "e" => Some(h::AutoResult::Empty), "f" => Some(h::AutoResult::Fail), "t" => Some(h::AutoResult::Timeout),
                x => panic!("bad result {x}"),
            };
            let gap_count = count(f);
            let last_gap = match take(f) { "-" => None, "G" => Some(h::Gap { from: text(f), to: text(f), cause: cause(take(f)) }), x => panic!("bad gap {x}") };
            Some(h::LocalState { running, last_at, last_result, gap_count, last_gap })
        }
        x => panic!("bad state {x}"),
    };
    let stop = match take(f) { "-" => None, "Z" => Some(h::Stop { max_runs: ouint(f), until: otext(f), when: otext(f) }), x => panic!("bad stop {x}") };
    h::View { id, name, prompt, repeat, gh_branch, gh_has_labels, gh_labels, engine, model, project_path, paused, done, started_runs, running, runs, failure_unseen,
              picked, engine_any_tier, account, start_fallback, done_reason, done_at, done_note, next_at, local, script, local_state, stop }
}

enum Case { Run(h::Run), View(h::View) }

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        let case = match take(&mut f) { "r" => Case::Run(run(&mut f)), "s" => Case::View(view(&mut f)), x => panic!("bad kind {x}") };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn gh_event(x: h::GhEvent) -> e::GhEvent { match x { h::GhEvent::PrOpened => e::GhEvent::PrOpened, h::GhEvent::ChecksFailed => e::GhEvent::ChecksFailed, h::GhEvent::IssueLabeled => e::GhEvent::IssueLabeled } }
        fn run(x: &h::Run) -> e::Run {
            e::Run {
                phase: match x.phase { h::Phase::Starting => e::Phase::Starting, h::Phase::Started => e::Phase::Started, h::Phase::Skipped => e::Phase::Skipped, h::Phase::Failed => e::Phase::Failed },
                at: t(&x.at), start_json: opt(&x.start_json, |s| t(s)),
                trigger: match x.trigger { h::Trigger::Time => e::Trigger::Time, h::Trigger::CatchUp => e::Trigger::CatchUp, h::Trigger::Manual => e::Trigger::Manual, h::Trigger::Event => e::Trigger::Event },
                skip: opt(&x.skip, |s| match s {
                    h::Skip::AppOff => e::Skip::AppOff, h::Skip::NotChecked => e::Skip::NotChecked, h::Skip::TooOld => e::Skip::TooOld, h::Skip::PreviousRunning => e::Skip::PreviousRunning,
                    h::Skip::OtherSchedules => e::Skip::OtherSchedules, h::Skip::TooMany => e::Skip::TooMany, h::Skip::Changed => e::Skip::Changed, h::Skip::NoPermission => e::Skip::NoPermission,
                    h::Skip::Partial => e::Skip::Partial, h::Skip::PrecheckEmpty => e::Skip::PrecheckEmpty }),
                session_id: opt(&x.session_id, |s| t(s)), turn_id: opt(&x.turn_id, |s| t(s)), count: x.count,
                event: opt(&x.event, |v| e::EventInfo { kind: gh_event(v.kind), number: v.number, title: t(&v.title), ready: v.ready, label: opt(&v.label, |s| t(s)) }),
                error_code: opt(&x.error_code, |c| match c {
                    h::GhError::NotGithub => e::GhError::NotGithub, h::GhError::NoGit => e::GhError::NoGit, h::GhError::Detached => e::GhError::Detached, h::GhError::GhMissing => e::GhError::GhMissing,
                    h::GhError::GhOld => e::GhError::GhOld, h::GhError::LoggedOut => e::GhError::LoggedOut, h::GhError::NoAccess => e::GhError::NoAccess }),
                precheck_fail: opt(&x.precheck_fail, |p| match p {
                    h::PreFail::Exit => e::PreFail::Exit, h::PreFail::Signal => e::PreFail::Signal, h::PreFail::Timeout => e::PreFail::Timeout, h::PreFail::Spawn => e::PreFail::Spawn,
                    h::PreFail::NoFolder => e::PreFail::NoFolder }),
                error: opt(&x.error, |s| t(s)), error_tail: opt(&x.error_tail, |s| t(s)), error_i18n: opt(&x.error_i18n, wire),
                precheck_text: opt(&x.precheck_text, |p| e::PrecheckText { err_ko: t(&p.err_ko), err_en: t(&p.err_en), tail_ko: t(&p.tail_ko), tail_en: t(&p.tail_en) }),
            }
        }
        fn view(x: &h::View) -> e::View {
            e::View {
                id: t(&x.id), name: t(&x.name), prompt: t(&x.prompt),
                repeat: match &x.repeat {
                    h::Repeat::Once(s) => e::Repeat::Once(t(s)), h::Repeat::Hourly(n) => e::Repeat::Hourly(*n), h::Repeat::Daily(s) => e::Repeat::Daily(t(s)),
                    h::Repeat::Weekdays(s) => e::Repeat::Weekdays(t(s)), h::Repeat::Weekly(d, s) => e::Repeat::Weekly(*d, t(s)), h::Repeat::Github(g) => e::Repeat::Github(gh_event(*g)),
                    h::Repeat::Every(n) => e::Repeat::Every(*n) },
                gh_branch: opt(&x.gh_branch, |s| t(s)), gh_has_labels: x.gh_has_labels, gh_labels: list(&x.gh_labels, |s| t(s)),
                engine: t(&x.engine), model: t(&x.model), project_path: t(&x.project_path), paused: x.paused, done: x.done, started_runs: x.started_runs, running: x.running,
                runs: list(&x.runs, run), failure_unseen: x.failure_unseen,
                picked: opt(&x.picked, |p| e::Picked { key: t(&p.key), number: p.number, title: t(&p.title), at: t(&p.at), pending: p.pending }),
                engine_any_tier: opt(&x.engine_any_tier, |s| t(s)), account: opt(&x.account, |s| t(s)), start_fallback: x.start_fallback,
                done_reason: opt(&x.done_reason, |r| match r { h::DoneReason::Once => e::DoneReason::Once, h::DoneReason::Count => e::DoneReason::Count,
                    h::DoneReason::Until => e::DoneReason::Until, h::DoneReason::Condition => e::DoneReason::Condition }),
                done_at: opt(&x.done_at, |s| t(s)), done_note: opt(&x.done_note, |s| t(s)), next_at: opt(&x.next_at, |s| t(s)),
                local: opt(&x.local, |l| e::Local { timeout_seconds: l.timeout_seconds }), script: opt(&x.script, |s| e::Script { waiting: s.waiting }),
                local_state: opt(&x.local_state, |s| e::LocalState { running: s.running, last_at: opt(&s.last_at, |v| t(v)),
                    last_result: opt(&s.last_result, |r| match r { h::AutoResult::Fine => e::AutoResult::Fine, h::AutoResult::Empty => e::AutoResult::Empty,
                        h::AutoResult::Fail => e::AutoResult::Fail, h::AutoResult::Timeout => e::AutoResult::Timeout }),
                    gap_count: s.gap_count, last_gap: opt(&s.last_gap, |g| e::Gap { from: t(&g.from), to: t(&g.to), cause: match g.cause {
                        h::GapCause::Sleep => e::GapCause::Sleep, h::GapCause::AppOff => e::GapCause::AppOff, h::GapCause::Stall => e::GapCause::Stall, h::GapCause::Busy => e::GapCause::Busy } }) }),
                stop: opt(&x.stop, |s| e::Stop { max_runs: s.max_runs, until: opt(&s.until, |v| t(v)), when: opt(&s.when, |v| t(v)) }),
            }
        }
        pub enum Rec { Run(e::Run), View(e::View) }
        pub fn rec(c: &Case) -> Rec { match c { Case::Run(r) => Rec::Run(run(r)), Case::View(v) => Rec::View(view(v)) } }
        pub fn exec(r: &Rec) -> String { match r { Rec::Run(x) => sol::schedule_run_of(x), Rec::View(x) => sol::schedule_of(x) }.as_str().to_string() }
        // timed: the shaped text is dropped as returned (no copy)
        pub fn shape(r: &Rec) { match r { Rec::Run(x) => { black_box(sol::schedule_run_of(black_box(x))); } Rec::View(x) => { black_box(sol::schedule_of(black_box(x))); } } }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String { match r.0 { Case::Run(x) => h::schedule_run_of(x), Case::View(x) => h::schedule_of(x) } }
    pub fn shape(r: &Rec) { match r.0 { Case::Run(x) => { black_box(h::schedule_run_of(black_box(x))); } Case::View(x) => { black_box(h::schedule_of(black_box(x))); } } }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// schedule_run_of_S: one started run with an event, 1e6 calls. schedule_of_S: a once schedule with 3 short runs, 1e5 calls.
// schedule_of_M: a github schedule with 10 labels, 50 runs (events, failed prechecks with i18n args), localState + stop + picked, 1e4 calls.
// schedule_of_L: a 64 KiB prompt and 2000 runs, 100 calls.
fn cell_wire(key: &str) -> Option<h::WireText> {
    Some(h::WireText { key: key.into(), has_args: true, args: vec![
        h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/proj/src/main.rs".into()) }, h::WireArg { name: "n".into(), value: h::ArgVal::Num("3".into()) }] })
}
fn cell_run(i: usize) -> h::Run {
    let some = |s: &str| Some(s.to_string());
    let phase = [h::Phase::Started, h::Phase::Failed, h::Phase::Skipped, h::Phase::Starting][i % 4];
    let failed = matches!(phase, h::Phase::Failed);
    h::Run {
        phase, at: format!("2026-12-10T03:{:02}:05.000Z", i % 60), start_json: if i % 3 == 0 { some("{\"kind\":\"auto\",\"mode\":\"fresh\",\"n\":3}") } else { None },
        trigger: [h::Trigger::Time, h::Trigger::Event, h::Trigger::Manual, h::Trigger::CatchUp][i % 4], skip: if i % 4 == 2 { Some(h::Skip::TooOld) } else { None },
        session_id: if i % 4 == 0 { Some(format!("sess-{i}")) } else { None }, turn_id: if i % 4 == 0 { Some(format!("turn-{i}")) } else { None },
        count: if i % 5 == 0 { Some(i) } else { None },
        event: if i % 2 == 0 { Some(h::EventInfo { kind: [h::GhEvent::PrOpened, h::GhEvent::ChecksFailed, h::GhEvent::IssueLabeled][i % 3], number: 100 + i,
            title: format!("Fix flaky test in module {i}: 실패하는 테스트 정리"), ready: i % 4 == 0, label: if i % 3 == 2 { some("bug") } else { None } }) } else { None },
        error_code: None, precheck_fail: if failed { Some(h::PreFail::Exit) } else { None },
        error: if failed { some("사전 검사가 종료 코드 1 로 끝났다") } else { None }, error_tail: if failed { some("error: something failed at src/main.rs:12") } else { None },
        error_i18n: if failed { cell_wire("wireWork.schedule.precheckFailed") } else { None },
        precheck_text: if failed { Some(h::PrecheckText { err_ko: "사전 검사 실패 (종료 코드 1)".into(), err_en: "Precheck failed (exit code 1)".into(),
            tail_ko: "표준 오류 끝: error: something failed at src/main.rs:12".into(), tail_en: "stderr tail: error: something failed at src/main.rs:12".into() }) } else { None },
    }
}
fn cell_view(repeat: h::Repeat, labels: usize, runs: usize, prompt: String, rich: bool) -> h::View {
    let some = |s: &str| Some(s.to_string());
    let github = matches!(repeat, h::Repeat::Github(_));
    h::View {
        id: "sch-0001".into(), name: "매일 아침 저장소 점검".into(), prompt, repeat, gh_branch: if github { some("main") } else { None }, gh_has_labels: github && labels > 0,
        gh_labels: if github { (0..labels).map(|i| format!("label-{i}")).collect() } else { vec![] }, engine: "claude".into(), model: "opus".into(),
        project_path: "/Users/me/proj".into(), paused: false, done: false, started_runs: Some(runs), running: rich, runs: (0..runs).map(cell_run).collect(),
        failure_unseen: rich, picked: if rich { Some(h::Picked { key: "pr:o/r#7".into(), number: 7, title: "Add scheduler view".into(), at: "2026-12-10T03:00:00.000Z".into(), pending: true }) } else { None },
        engine_any_tier: if rich { some("small") } else { None }, account: some("acc_1"), start_fallback: if rich { Some(true) } else { None },
        done_reason: if rich { Some(h::DoneReason::Count) } else { None }, done_at: None, done_note: None, next_at: some("2026-12-11T09:00:00.000Z"),
        local: if rich { Some(h::Local { timeout_seconds: 60 }) } else { None }, script: if rich { Some(h::Script { waiting: true }) } else { None },
        local_state: if rich { Some(h::LocalState { running: true, last_at: some("2026-12-10T03:00:00.000Z"), last_result: Some(h::AutoResult::Fail), gap_count: 2,
            last_gap: Some(h::Gap { from: "2026-12-10T01:00:00.000Z".into(), to: "2026-12-10T02:00:00.000Z".into(), cause: h::GapCause::Sleep }) }) } else { None },
        stop: if rich { Some(h::Stop { max_runs: Some(10), until: some("2026-12-31T00:00:00+09:00"), when: some("테스트가 모두 통과하면") }) } else { None },
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = match name {
                "schedule_run_of_S" => Case::Run(cell_run(4)),
                "schedule_of_S" => Case::View(cell_view(h::Repeat::Once("2026-12-11T09:00".into()), 0, 3, "저장소의 열린 PR 을 점검해 줘".into(), false)),
                "schedule_of_M" => Case::View(cell_view(h::Repeat::Github(h::GhEvent::IssueLabeled), 10, 50, "열린 이슈를 분류하고 라벨을 정리해 줘. ".repeat(8), true)),
                "schedule_of_L" => Case::View(cell_view(h::Repeat::Daily("09:00".into()), 0, 2000, "프롬프트 줄 하나 더 / more prompt text. ".repeat(64 * 1024 / 40 + 1)[..].to_string(), true)),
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

