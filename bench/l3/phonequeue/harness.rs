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
fn mode(x: &str) -> h::AttMode { match x { "r" => h::AttMode::Reference, "c" => h::AttMode::Copy, _ => panic!("bad mode {x}") } }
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
fn queued(f: &mut It) -> h::Queued {
    let (id, text_, created_at) = (text(f), text(f), text(f));
    let state = match take(f) { "p" => h::QState::Pending, "h" => h::QState::Held, "w" => h::QState::Waiting, x => panic!("bad state {x}") };
    let (held_reason, held_reason_i18n, has_delivery) = (otext(f), wire(f), flag(f));
    let delivery = (0..count(f)).map(|_| text(f)).collect();
    let continuation = otext(f);
    let attachments = (0..count(f)).map(|_| attachment(f)).collect();
    let waiting_for = match take(f) {
        "-" => None,
        "F" => Some(h::WaitingFor { session_id: text(f), title: text(f), title_i18n: wire(f), prep: flag(f), stuck: otext(f),
                                    stuck_i18n: wire(f), admin: otext(f), engine_update: flag(f), children: flag(f) }),
        x => panic!("bad waitingFor {x}"),
    };
    h::Queued { id, text: text_, created_at, state, held_reason, held_reason_i18n, has_delivery, delivery, continuation, attachments, waiting_for }
}
fn compaction(f: &mut It) -> h::Compaction {
    let (id, engine, model) = (text(f), text(f), text(f));
    let status = match take(f) {
        "R" => h::RunStatus::Running, "C" => h::RunStatus::Completed, "F" => h::RunStatus::Failed, "I" => h::RunStatus::Interrupted,
        "U" => h::RunStatus::Unknown, "T" => h::RunStatus::Timeout, "S" => h::RunStatus::Stopped, "X" => h::RunStatus::Other(text(f)),
        x => panic!("bad status {x}"),
    };
    let created_at = text(f);
    let trigger = match take(f) { "-" => None, _ => Some(h::Trigger::Auto) };
    let kind = match take(f) { "-" => None, _ => Some(h::CKind::Summary) };
    let source = match take(f) { "-" => None, "t" => Some(h::CSource::Thread), "r" => Some(h::CSource::Record), x => panic!("bad source {x}") };
    let (completed_at, pre_tokens, post_tokens, has_summary, summary_chars, error, error_i18n, after_turn_id, duration_ms) =
        (otext(f), oint(f), oint(f), oflag(f), oint(f), otext(f), wire(f), otext(f), oint(f));
    let restart = match take(f) {
        "-" => None,
        "R" => {
            let documents = (0..count(f)).map(|_| {
                let (name, path) = (text(f), text(f));
                let source = match take(f) { "a" => h::DocSource::Attachment, "r" => h::DocSource::Result, "p" => h::DocSource::Project, x => panic!("bad doc {x}") };
                let m = match take(f) { "-" => None, x => Some(mode(x)) };
                h::Doc { name, path, source, mode: m }
            }).collect();
            Some(h::Restart { documents, auto: oflag(f), reason: otext(f), new_work: flag(f) })
        }
        x => panic!("bad restart {x}"),
    };
    h::Compaction { id, engine, model, status, created_at, trigger, kind, source, completed_at, pre_tokens, post_tokens, has_summary,
                    summary_chars, error, error_i18n, after_turn_id, duration_ms, restart }
}
fn relocation(f: &mut It) -> h::Relocation {
    h::Relocation { id: text(f), from: text(f), to: text(f), at: text(f), after_turn_id: otext(f), delivered_turn_id: otext(f) }
}

enum Case { Att(h::Attachment), Queue(h::Queued), Comp(h::Compaction), Reloc(h::Relocation) }

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        let case = match take(&mut f) {
            "a" => Case::Att(attachment(&mut f)),
            "q" => Case::Queue(queued(&mut f)),
            "c" => Case::Comp(compaction(&mut f)),
            "r" => Case::Reloc(relocation(&mut f)),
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
        pub fn att_mode(x: h::AttMode) -> e::AttMode { match x { h::AttMode::Reference => e::AttMode::Reference, h::AttMode::Copy => e::AttMode::Copy } }
        pub fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        pub fn attachment(x: &h::Attachment) -> e::Attachment {
            e::Attachment { id: t(&x.id), name: t(&x.name), path: t(&x.path), size: x.size, mode: att_mode(x.mode), created_at: t(&x.created_at),
                scene: opt(&x.scene, |s| e::Scene { clip_id: t(&s.clip_id), ms: s.ms, kind: match s.kind {
                    h::SceneKind::Start => e::SceneKind::Start, h::SceneKind::Change => e::SceneKind::Change,
                    h::SceneKind::Interval => e::SceneKind::Interval, h::SceneKind::End => e::SceneKind::End }, duration_ms: s.duration_ms }),
                duration_ms: opt(&x.duration_ms, |n| *n) }
        }
        pub fn queued(x: &h::Queued) -> e::Queued {
            e::Queued { id: t(&x.id), text: t(&x.text), created_at: t(&x.created_at),
                state: match x.state { h::QState::Pending => e::QState::Pending, h::QState::Held => e::QState::Held, h::QState::Waiting => e::QState::Waiting },
                held_reason: opt(&x.held_reason, |s| t(s)), held_reason_i18n: opt(&x.held_reason_i18n, wire), has_delivery: x.has_delivery,
                delivery: list(&x.delivery, |s| t(s)), continuation: opt(&x.continuation, |s| t(s)), attachments: list(&x.attachments, attachment),
                waiting_for: opt(&x.waiting_for, |w| e::WaitingFor { session_id: t(&w.session_id), title: t(&w.title), title_i18n: opt(&w.title_i18n, wire),
                    prep: w.prep, stuck: opt(&w.stuck, |s| t(s)), stuck_i18n: opt(&w.stuck_i18n, wire), admin: opt(&w.admin, |s| t(s)),
                    engine_update: w.engine_update, children: w.children }) }
        }
        pub fn compaction(x: &h::Compaction) -> e::Compaction {
            e::Compaction { id: t(&x.id), engine: t(&x.engine), model: t(&x.model),
                status: match &x.status {
                    h::RunStatus::Running => e::RunStatus::Running, h::RunStatus::Completed => e::RunStatus::Completed,
                    h::RunStatus::Failed => e::RunStatus::Failed, h::RunStatus::Interrupted => e::RunStatus::Interrupted,
                    h::RunStatus::Unknown => e::RunStatus::Unknown, h::RunStatus::Timeout => e::RunStatus::Timeout,
                    h::RunStatus::Stopped => e::RunStatus::Stopped, h::RunStatus::Other(s) => e::RunStatus::Other(t(s)) },
                created_at: t(&x.created_at), trigger: opt(&x.trigger, |_| e::Trigger::Auto), kind: opt(&x.kind, |_| e::CKind::Summary),
                source: opt(&x.source, |s| match s { h::CSource::Thread => e::CSource::Thread, h::CSource::Record => e::CSource::Record }),
                completed_at: opt(&x.completed_at, |s| t(s)), pre_tokens: opt(&x.pre_tokens, |n| *n), post_tokens: opt(&x.post_tokens, |n| *n),
                has_summary: opt(&x.has_summary, |b| *b), summary_chars: opt(&x.summary_chars, |n| *n), error: opt(&x.error, |s| t(s)),
                error_i18n: opt(&x.error_i18n, wire), after_turn_id: opt(&x.after_turn_id, |s| t(s)), duration_ms: opt(&x.duration_ms, |n| *n),
                restart: opt(&x.restart, |r| e::Restart {
                    documents: list(&r.documents, |d| e::Doc { name: t(&d.name), path: t(&d.path), source: match d.source {
                        h::DocSource::Attachment => e::DocSource::Attachment, h::DocSource::Result => e::DocSource::Result,
                        h::DocSource::Project => e::DocSource::Project }, mode: opt(&d.mode, |m| att_mode(*m)) }),
                    auto: opt(&r.auto, |b| *b), reason: opt(&r.reason, |s| t(s)), new_work: r.new_work }) }
        }
        pub fn relocation(x: &h::Relocation) -> e::Relocation {
            e::Relocation { id: t(&x.id), from: t(&x.from), to: t(&x.to), at: t(&x.at), after_turn_id: opt(&x.after_turn_id, |s| t(s)),
                delivered_turn_id: opt(&x.delivered_turn_id, |s| t(s)) }
        }
        pub enum Rec { Att(e::Attachment), Queue(e::Queued), Comp(e::Compaction), Reloc(e::Relocation) }
        pub fn rec(c: &Case) -> Rec {
            match c { Case::Att(x) => Rec::Att(attachment(x)), Case::Queue(x) => Rec::Queue(queued(x)), Case::Comp(x) => Rec::Comp(compaction(x)),
                      Case::Reloc(x) => Rec::Reloc(relocation(x)) }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Att(x) => sol::attachment_of(x).as_str().to_string(), Rec::Queue(x) => sol::queue_of(x).as_str().to_string(),
                Rec::Comp(x) => sol::compaction_of(x).as_str().to_string(), Rec::Reloc(x) => sol::relocation_of(x).as_str().to_string(),
            }
        }
        // timed: the shaped text is dropped as returned (no copy)
        pub fn shape(r: &Rec) {
            match r {
                Rec::Att(x) => { black_box(sol::attachment_of(black_box(x))); }, Rec::Queue(x) => { black_box(sol::queue_of(black_box(x))); },
                Rec::Comp(x) => { black_box(sol::compaction_of(black_box(x))); }, Rec::Reloc(x) => { black_box(sol::relocation_of(black_box(x))); },
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub enum Rec<'a> { Att(&'a h::Attachment), Queue(&'a h::Queued), Comp(&'a h::Compaction), Reloc(&'a h::Relocation) }
    pub fn rec(c: &Case) -> Rec<'_> {
        match c { Case::Att(x) => Rec::Att(x), Case::Queue(x) => Rec::Queue(x), Case::Comp(x) => Rec::Comp(x), Case::Reloc(x) => Rec::Reloc(x) }
    }
    pub fn exec(r: &Rec) -> String {
        match r {
            Rec::Att(x) => h::attachment_of(x), Rec::Queue(x) => h::queue_of(x), Rec::Comp(x) => h::compaction_of(x), Rec::Reloc(x) => h::relocation_of(x),
        }
    }
    pub fn shape(r: &Rec) {
        match r {
            Rec::Att(x) => { black_box(h::attachment_of(black_box(x))); }, Rec::Queue(x) => { black_box(h::queue_of(black_box(x))); },
            Rec::Comp(x) => { black_box(h::compaction_of(black_box(x))); }, Rec::Reloc(x) => { black_box(h::relocation_of(black_box(x))); },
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
// queue_of_S: a waiting item with 2 attachments, a held-reason I18n with 2 args and a stuck text, one call each;
// queue_of_M: 2000 mixed items, one pass per call; compaction_of_S: a restart with 8 documents; relocation_of_S.
fn cell_queue(i: usize) -> h::Queued {
    let att = |k: usize| h::Attachment { id: format!("att-{i}-{k}"), name: "screen shot.png".into(), path: format!("/Users/me/Pictures/shot-{k}.png"),
        size: 182_344 + k as i64, mode: h::AttMode::Copy, created_at: "2026-12-09T03:04:05.000Z".into(),
        scene: (k == 1).then(|| h::Scene { clip_id: "clip-7".into(), ms: 12_500, kind: h::SceneKind::Change, duration_ms: 64_000 }), duration_ms: None };
    let wire = |key: &str| Some(h::WireText { key: key.into(), has_args: true, args: vec![
        h::WireArg { name: "name".into(), value: h::ArgVal::Str("빌드 \"main\"".into()) }, h::WireArg { name: "n".into(), value: h::ArgVal::Num("3".into()) }] });
    h::Queued { id: format!("q-{i:08}"), text: format!("## 다음 작업\n**리뷰** 반영하고 테스트 {i}개 다시 돌려 줘\n둘째 줄"), created_at: "2026-12-09T03:04:05.000Z".into(),
        state: [h::QState::Waiting, h::QState::Held, h::QState::Pending][i % 3], held_reason: (i % 3 == 1).then(|| "사용자가 멈춤".into()),
        held_reason_i18n: if i % 3 == 1 { wire("remote.held") } else { None }, has_delivery: i % 7 == 0, delivery: if i % 7 == 0 { vec!["d1".into(), "d2".into()] } else { vec![] },
        continuation: None, attachments: if i % 2 == 0 { vec![att(0), att(1)] } else { vec![] },
        waiting_for: Some(h::WaitingFor { session_id: format!("s-{i}"), title: "폴더 /Users/me/proj 작업 중".into(), title_i18n: wire("queue.folder"),
            prep: false, stuck: Some("- 다른 대화가 같은 폴더를 쓰는 중".into()), stuck_i18n: None, admin: None, engine_update: false, children: i % 5 == 0 }) }
}
fn cell_compaction() -> h::Compaction {
    h::Compaction { id: "c-0001".into(), engine: "claude".into(), model: "opus".into(), status: h::RunStatus::Completed, created_at: "2026-12-09T03:04:05.000Z".into(),
        trigger: Some(h::Trigger::Auto), kind: Some(h::CKind::Summary), source: Some(h::CSource::Thread), completed_at: Some("2026-12-09T03:05:00.000Z".into()),
        pre_tokens: Some(180_000), post_tokens: Some(12_000), has_summary: Some(true), summary_chars: Some(5400), error: None, error_i18n: None,
        after_turn_id: Some("turn-77".into()), duration_ms: Some(55_000),
        restart: Some(h::Restart { documents: (0..8).map(|k| h::Doc { name: format!("결과 {k}.md"), path: format!("/Users/me/out/result-{k}.md"),
            source: [h::DocSource::Attachment, h::DocSource::Result, h::DocSource::Project][k % 3], mode: (k % 2 == 0).then_some(h::AttMode::Reference) }).collect(),
            auto: Some(true), reason: Some("context 가득 참".into()), new_work: true }) }
}

macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let cases: Vec<Case> = match name {
                "queue_of_S" => vec![Case::Queue(cell_queue(0))],
                "queue_of_M" => (0..2000).map(|i| Case::Queue(cell_queue(i))).collect(),
                "compaction_of_S" => vec![Case::Comp(cell_compaction())],
                "relocation_of_S" => vec![Case::Reloc(h::Relocation { id: "r-1".into(), from: "/Users/me/proj".into(), to: "/Users/me/proj-wt".into(),
                    at: "2026-12-09T03:04:05.000Z".into(), after_turn_id: Some("turn-9".into()), delivered_turn_id: None })],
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
