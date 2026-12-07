#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> {
    let token = word(p);
    token.strip_prefix('x').map(unhex)
}
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn show_index(v: Option<usize>) -> String { v.map(|i| i.to_string()).unwrap_or_else(|| "-".into()) }
fn indices(v: &[usize]) -> String { v.iter().map(usize::to_string).collect::<Vec<_>>().join(",") }
fn opt_hex(s: Option<String>) -> String { s.as_deref().map(hex).unwrap_or_else(|| "-".into()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn text_of(s: &String) -> String { s.clone() }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn output(s: String) -> String { s }
    pub fn index(s: &Option<usize>) -> Option<usize> { *s }
    pub fn index_out(s: Option<usize>) -> Option<usize> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
    pub fn text_of(s: &PruvOwned<u8>) -> String { String::from_utf8(s.as_slice().to_vec()).unwrap() }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
    pub fn output(s: PruvOwned<u8>) -> String { s.into_string().unwrap() }
    pub fn index(s: &PruvOption<usize>) -> &PruvOption<usize> { s }
    pub fn index_out(s: PruvOption<usize>) -> Option<usize> {
        match s { PruvOption::None => None, PruvOption::Some(v) => Some(v) }
    }
}
#[cfg(not(llvm))]
use native as abi;

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            macro_rules! akind {
                ($k:expr) => { match $k {
                    0 => rec::AKind::Approval, 1 => rec::AKind::Question, 2 => rec::AKind::Failed, 3 => rec::AKind::Unknown,
                    4 => rec::AKind::Held, 5 => rec::AKind::Result, 6 => rec::AKind::Delegation, 7 => rec::AKind::Plan,
                    8 => rec::AKind::Checks, 9 => rec::AKind::Schedule, 10 => rec::AKind::Sync, 11 => rec::AKind::Budget,
                    _ => rec::AKind::BrowserWait,
                } };
            }
            macro_rules! bits {
                ($v:expr) => { $v.iter().map(|&b| if b { '1' } else { '0' }).collect::<String>() };
            }
            match word(&mut p) {
                "first_line" => {
                    let (text, max) = (s(&mut p), num(&mut p));
                    run!(n, $api::first_line(black_box(&text), black_box(max)), |v| hex(&$conv::output(v)))
                }
                "step" => {
                    let ko = flag(&mut p);
                    let number = num(&mut p);
                    let irreversible = flag(&mut p);
                    let title = s(&mut p);
                    let target = opt(&mut p);
                    let status_token = word(&mut p);
                    let status = match status_token {
                        "pending" => rec::StepStatus::Pending, "running" => rec::StepStatus::Running, "done" => rec::StepStatus::Done,
                        "failed" => rec::StepStatus::Failed, "skipped" => rec::StepStatus::Skipped, "not-run" => rec::StepStatus::NotRun,
                        raw => rec::StepStatus::Other($conv::text(unhex(&raw[1..]))),
                    };
                    let (problem, result) = (opt(&mut p), opt(&mut p));
                    let step = rec::StepLine {
                        number, title: $conv::text(title), target: $conv::option(target.map($conv::text)), status, irreversible,
                        problem: $conv::option(problem.map($conv::text)), result: $conv::option(result.map($conv::text)),
                    };
                    run!(n, $api::plan_step_line(black_box(&step), black_box(ko)), |v| hex(&$conv::output(v)))
                }
                "keeps" => {
                    let (action, raw) = (s(&mut p), s(&mut p));
                    run!(n, $api::keeps_line(black_box(&action), black_box(&raw)), |v| (v as u8).to_string())
                }
                "keep_size" => {
                    let action = s(&mut p);
                    let preview = rows(&mut p, s);
                    run!(n, $api::plan_preview_keep_size(black_box(&action), black_box(&preview)), |v| v.to_string())
                }
                "preview" => {
                    let ko = flag(&mut p);
                    let budget: i64 = word(&mut p).parse().unwrap();
                    let action = s(&mut p);
                    let preview = rows(&mut p, s);
                    run!(n, $api::plan_preview_lines(black_box(&action), black_box(&preview), black_box(budget), black_box(ko)),
                         |v: rec::PreviewOut| format!("{};{}", v.used,
                             v.lines.as_slice().iter().map(|l| hex(&$conv::text_of(l))).collect::<Vec<_>>().join(",")))
                }
                "command" => {
                    let ko = flag(&mut p);
                    let lines = rows(&mut p, s);
                    run!(n, $api::phone_command_text(black_box(&lines), black_box(ko)), |v| hex(&$conv::output(v)))
                }
                "status" => {
                    let status = s(&mut p);
                    let asking = flag(&mut p);
                    run!(n, $api::status_word(black_box(&status), black_box(asking)), |v: rec::RowStatus| {
                        let label = match v {
                            rec::RowStatus::Idle => "쉬는 중".to_string(), rec::RowStatus::Running => "답하는 중".to_string(),
                            rec::RowStatus::WaitingApproval => "승인 기다리는 중".to_string(), rec::RowStatus::Stopping => "멈추는 중".to_string(),
                            rec::RowStatus::Completed => "끝남".to_string(), rec::RowStatus::Failed => "실패".to_string(),
                            rec::RowStatus::Interrupted => "중단됨".to_string(), rec::RowStatus::Unknown => "결과 불명".to_string(),
                            rec::RowStatus::Asking => "질문 기다리는 중".to_string(),
                            rec::RowStatus::Other(raw) => $conv::text_of(&raw),
                        };
                        hex(&label)
                    })
                }
                "wait" => {
                    let [a, b, c, d] = std::array::from_fn(|_| flag(&mut p));
                    run!(n, $api::wait_kind(black_box(a), black_box(b), black_box(c), black_box(d)), |v: $api::WaitKind| {
                        let (kind, word) = match v {
                            $api::WaitKind::Prep => ("prep", "준비 대기"), $api::WaitKind::Children => ("children", "작업 대기"),
                            $api::WaitKind::EngineUpdate => ("engine-update", "작업 대기"), $api::WaitKind::Admin => ("admin", "작업 대기"),
                            $api::WaitKind::Folder => ("folder", "폴더 대기"),
                        };
                        format!("{kind},{}", hex(word))
                    })
                }
                "owned" => {
                    let scope = match num(&mut p) { 0 => $api::MemScope::Global, 1 => $api::MemScope::Project, _ => $api::MemScope::Session };
                    let session = opt(&mut p);
                    let hidden = rows(&mut p, s);
                    run!(n, $api::owned_by_hidden(scope, black_box(&session), black_box(&hidden)), |v| (v as u8).to_string())
                }
                "owner" => {
                    let session = opt(&mut p);
                    let hidden = rows(&mut p, s);
                    run!(n, $api::memory_owner(black_box(&session), black_box(&hidden)), |v| opt_hex(v))
                }
                "memids" => {
                    let kind = match num(&mut p) {
                        0 => $api::ResultKind::Failed, 1 => $api::ResultKind::List, 2 => $api::ResultKind::ListLog,
                        3 => $api::ResultKind::Changed, 4 => $api::ResultKind::ReadRevisions,
                        5 => $api::ResultKind::ListCandidates, _ => $api::ResultKind::Other,
                    };
                    let refs = $conv::vec(rows(&mut p, |p| rec::MemRef {
                        source: $conv::option(opt(p).map($conv::text)), owner: $conv::option(opt(p).map($conv::text)),
                    }));
                    run!(n, $api::memory_session_ids(black_box(kind), black_box(&refs)), |v: Vec<String>|
                        v.iter().map(|id| hex(id)).collect::<Vec<_>>().join(","))
                }
                "attention" => {
                    let browser = flag(&mut p);
                    let kinds = $conv::vec(rows(&mut p, |p| rec::KindRow { kind: akind!(num(p)) }));
                    run!(n, $api::phone_attention(black_box(&kinds), black_box(browser)), |v| indices(v.as_slice()))
                }
                "problems" => {
                    let items = $conv::vec(rows(&mut p, |p| rec::PItem {
                        kind: akind!(num(p)), schedule_id: $conv::option(opt(p).map($conv::text)),
                        sync: $conv::option(match num(p) { 1 => Some(rec::SyncKind::Conflict), 2 => Some(rec::SyncKind::Failing), _ => None }),
                        session_id: $conv::option(opt(p).map($conv::text)), app_action: false,
                    }));
                    run!(n, $api::attention_problems(black_box(&items)), |v| v.as_slice().iter().map(|q| {
                        let branch = match &q.branch {
                            rec::Branch::Schedule(id) => format!("S{}", hex(&$conv::text_of(id))),
                            rec::Branch::SyncConflict(id) => format!("C{}", hex(&$conv::text_of(id))),
                            rec::Branch::SyncFailing => "F".to_string(),
                        };
                        format!("{}:{}:{}", q.at, branch, q.scrub as u8)
                    }).collect::<Vec<_>>().join(";"))
                }
                "differs" => {
                    let items = $conv::vec(rows(&mut p, |p| rec::PItem {
                        kind: rec::AKind::Approval, schedule_id: $conv::option(None), sync: $conv::option(None),
                        session_id: $conv::option(None), app_action: num(p) == 2,
                    }));
                    run!(n, $api::attention_differs(black_box(&items)), |v| (v as u8).to_string())
                }
                "scrub" => {
                    let text = s(&mut p);
                    run!(n, $api::scrub(black_box(&text)), |v| hex(&$conv::output(v)))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let f = if args[1] == "hand" { hand_case } else { sol_case };
        let (answer, time, allocs, peak) = f(&line, n);
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
