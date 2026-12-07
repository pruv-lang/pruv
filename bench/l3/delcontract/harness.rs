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
fn opt_hex(s: Option<String>) -> String { s.as_deref().map(hex).unwrap_or_else(|| "-".into()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn text_of(s: &String) -> String { s.clone() }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn texts(s: Vec<String>) -> Vec<String> { s }
    pub fn output(s: String) -> String { s }
    pub fn opt_out<T>(s: Option<T>) -> Option<T> { s }
    pub fn opt_map<T, R>(s: &Option<T>, f: impl Fn(&T) -> R) -> Option<R> { s.as_ref().map(f) }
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
    pub fn texts(s: Vec<String>) -> PruvOwned<PruvOwned<u8>> { vec(s.into_iter().map(text).collect()) }
    pub fn output(s: PruvOwned<u8>) -> String { s.into_string().unwrap() }
    pub fn opt_out<T>(s: PruvOption<T>) -> Option<T> { match s { PruvOption::None => None, PruvOption::Some(v) => Some(v) } }
    pub fn opt_map<T, R>(s: &PruvOption<T>, f: impl Fn(&T) -> R) -> Option<R> {
        match s { PruvOption::None => None, PruvOption::Some(v) => Some(f(v)) }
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
fn inum(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn opt_num(p: &mut Words) -> Option<i64> { let t = word(p); if t == "-" { None } else { Some(t.parse().unwrap()) } }
fn show_num(v: Option<i64>) -> String { v.map(|n| n.to_string()).unwrap_or_else(|| "-".into()) }
fn joined(v: Vec<String>) -> String { v.join(",") }

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            macro_rules! outcome {
                ($k:expr) => { match $k { 0 => rec::Outcome::Done, 1 => rec::Outcome::Partial, 2 => rec::Outcome::Blocked, 3 => rec::Outcome::Empty, _ => rec::Outcome::Unstructured } };
            }
            macro_rules! outcome_top {
                ($k:expr) => { match $k { 0 => $api::Outcome::Done, 1 => $api::Outcome::Partial, 2 => $api::Outcome::Blocked, 3 => $api::Outcome::Empty, _ => $api::Outcome::Unstructured } };
            }
            match word(&mut p) {
                "parse" => {
                    let command = flag(&mut p);
                    let (given, is_list, all_strings) = (flag(&mut p), flag(&mut p), flag(&mut p));
                    let items = rows(&mut p, s);
                    let (rgiven, is_string) = (flag(&mut p), flag(&mut p));
                    let text = s(&mut p);
                    let done = rec::DoneArg { given, is_list, all_strings, items: $conv::texts(items) };
                    let returns = rec::RetArg { given: rgiven, is_string, text: $conv::text(text) };
                    run!(n, $api::parse_contract_input(black_box(command), black_box(&done), black_box(&returns)), |v| {
                        let err = $conv::opt_map(&v.error, |e| match e {
                            rec::ContractErr::BadInput => "BI", rec::ContractErr::BadDone => "BD", rec::ContractErr::BadReturns => "BR",
                        }).unwrap_or("-");
                        let items: Vec<String> = v.done.as_slice().iter().map(|t| hex(&$conv::text_of(t))).collect();
                        let returns = $conv::opt_map(&v.returns, |t| hex(&$conv::text_of(t)));
                        format!("{err};{};{};{}", v.from_input as u8, items.join(","), returns.unwrap_or_else(|| "-".into()))
                    })
                }
                "method" => {
                    let shell = if num(&mut p) == 0 { $api::ShellKind::NoShell } else { $api::ShellKind::HasShell };
                    let (shell_line, files) = (flag(&mut p), flag(&mut p));
                    run!(n, $api::method_lines(black_box(shell), black_box(shell_line), black_box(files)), |v| v.as_slice().iter().map(|m| match m.line {
                        rec::MethodLine::NoShell => "N", rec::MethodLine::ShellLine => "S", rec::MethodLine::FinishShell => "F", rec::MethodLine::Parallel => "P",
                    }).collect::<Vec<_>>().join(","))
                }
                "finish" => {
                    let (generate, has_caps) = (flag(&mut p), flag(&mut p));
                    let shell = if num(&mut p) == 0 { $api::ShellKind::NoShell } else { $api::ShellKind::HasShell };
                    let (shell_line, files) = (flag(&mut p), flag(&mut p));
                    run!(n, $api::finish_lines(black_box(generate), black_box(has_caps), black_box(shell), black_box(shell_line), black_box(files)),
                        |v| v.as_slice().iter().map(|m| match m.line {
                            rec::FinishLine::All => "A", rec::FinishLine::NoShell => "N", rec::FinishLine::ShellLine => "S", rec::FinishLine::Shell => "F",
                            rec::FinishLine::Parallel => "P", rec::FinishLine::Partial => "R", rec::FinishLine::Scope => "C",
                        }).collect::<Vec<_>>().join(","))
                }
                "parts" => {
                    let mode = match num(&mut p) { 0 => $api::TaskMode::Research, 1 => $api::TaskMode::Generate, 2 => $api::TaskMode::Check, _ => $api::TaskMode::Write };
                    let [a, b, c, d, e] = std::array::from_fn(|_| flag(&mut p));
                    run!(n, $api::task_parts(black_box(mode), black_box(a), black_box(b), black_box(c), black_box(d), black_box(e)),
                        |v| v.as_slice().iter().map(|m| match m.part {
                            rec::Part::Carry => "carry", rec::Part::Baseline => "base", rec::Part::Task => "task", rec::Part::WriteConditions => "wc",
                            rec::Part::DoneList => "done", rec::Part::ReturnsText => "ret", rec::Part::Goal => "goal", rec::Part::Scope => "scope",
                            rec::Part::DoneNone => "donenone", rec::Part::ReturnsDefault => "retdef", rec::Part::Finish => "finish", rec::Part::ReportHow => "how",
                        }).collect::<Vec<_>>().join(","))
                }
                "carry" => {
                    let [h, o, sl, ml, el, nf, bl, nt, pr] = std::array::from_fn(|_| s(&mut p));
                    let text = rec::CarryText {
                        carry_head: $conv::text(h), outcome_line: $conv::text(o), summary_label: $conv::text(sl), missing_label: $conv::text(ml),
                        evidence_label: $conv::text(el), no_format: $conv::text(nf), body_label: $conv::text(bl), not_full: $conv::text(nt), priority: $conv::text(pr),
                    };
                    let structured = flag(&mut p);
                    let summary = s(&mut p);
                    let missing = $conv::vec(rows(&mut p, |p| { let item = s(p); let reason = s(p); rec::Miss { item: $conv::text(item), reason: $conv::text(reason) } }));
                    let evidence = rows(&mut p, s);
                    let body = s(&mut p);
                    let report = rec::Report { structured, summary: $conv::text(summary), missing, evidence: $conv::texts(evidence) };
                    run!(n, $api::carry_report(black_box(&text), black_box(&report), black_box(&body)), |v| hex(&$conv::output(v)))
                }
                "report" => {
                    let outcome = { let t = word(&mut p); if t == "-" { None } else { Some(outcome_top!(t.parse::<usize>().unwrap())) } };
                    let runs = num(&mut p);
                    let (ok, issues) = (flag(&mut p), flag(&mut p));
                    let missing = $conv::vec(rows(&mut p, |p| {
                        let ok = flag(p); let item = s(p); let reason = opt(p);
                        rec::MissIn { ok, item: $conv::text(item), reason: $conv::option(reason.map($conv::text)) }
                    }));
                    let last = rec::LastReport { ok, issues, missing };
                    run!(n, $api::report_lines(black_box(outcome), black_box(runs), black_box(&last)), |v| match v {
                        None => "N".to_string(),
                        Some(l) if l.unstructured => "U".to_string(),
                        Some(l) => format!("L{};{}", l.issues as u8, hex(&l.missing.join("; "))),
                    })
                }
                "rule" => {
                    let slots = $conv::vec(rows(&mut p, |p| { let set = flag(p); let k = num(p); rec::OutSlot { set, outcome: outcome!(k) } }));
                    run!(n, $api::receiving_rule(black_box(&slots)), |v| match v {
                        None => "-", Some($api::Rule::AllDone) => "A", Some($api::Rule::NotDone) => "N",
                    }.to_string())
                }
                "chain" => {
                    let has_of = flag(&mut p);
                    let count = opt_num(&mut p);
                    run!(n, $api::followup_chain(black_box(has_of), black_box(count)), |v| show_num(v))
                }
                "remaining" => {
                    let items = $conv::vec(rows(&mut p, |p| { let id = s(p); let command = flag(p); let count = opt_num(p); rec::RemItem { id: $conv::text(id), command, count: $conv::option(count) } }));
                    run!(n, $api::remaining_lines(black_box(&items)), |v| v.as_slice().iter().map(|l| format!("{}:{}", hex(&$conv::text_of(&l.prefix)), l.left)).collect::<Vec<_>>().join(";"))
                }
                "still" => {
                    let created = opt_num(&mut p);
                    let now = inum(&mut p);
                    run!(n, $api::still_running_minutes(black_box(created), black_box(now)), |v| v.to_string())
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
