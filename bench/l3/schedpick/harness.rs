#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{
    DoneReason, Field, Flag, GhEvent, GithubCheck, LocalCheck, PrecheckCheck, Raw, RepeatCheck, RepeatKind, StopCheck,
};

// rs/rust uses the generated crate-level types; rs/llvm needs the pruv_elements records and owned vectors.
#[cfg(lane_llvm)]
mod ty {
    pub use super::sol::pruv_elements::{Run, RunPick, Skip, SkipReason, Trigger};
    pub use super::sol::pruv_owned::PruvOwned;
}
#[cfg(not(lane_llvm))]
mod ty {
    pub use super::sol::{Run, RunPick, Skip, SkipReason, Trigger};
}
use ty::*;

#[cfg(lane_llvm)]
type Rows<T> = PruvOwned<T>;
#[cfg(not(lane_llvm))]
type Rows<T> = Vec<T>;

#[cfg(lane_llvm)]
fn rows_of<T: sol::pruv_owned::PruvElement + Copy>(items: &[T]) -> Rows<T> { PruvOwned::from_slice(items) }
#[cfg(not(lane_llvm))]
fn rows_of<T: Clone>(items: &[T]) -> Rows<T> { items.to_vec() }

#[cfg(lane_llvm)]
fn skips(p: &RunPick) -> &[Skip] { p.skipped.as_slice() }
#[cfg(not(lane_llvm))]
fn skips(p: &RunPick) -> &[Skip] { &p.skipped }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            other => panic!("invalid flag {other}"),
        }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn opt(&mut self) -> Option<String> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.text()) }
    }
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn opt_int(&mut self) -> Option<i64> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.integer()) }
    }
    fn strings(&mut self) -> Vec<String> {
        let n = self.number();
        (0..n).map(|_| self.text()).collect()
    }
    fn raw(&mut self) -> Raw {
        match self.number() { 0 => Raw::Absent, 1 => Raw::Bad, 2 => Raw::Object, other => panic!("raw {other}") }
    }
    fn field(&mut self) -> Field {
        match self.number() { 0 => Field::Missing, 1 => Field::NotArray, 2 => Field::List, other => panic!("field {other}") }
    }
    fn flagged(&mut self) -> Flag {
        match self.number() {
            0 => Flag::Missing, 1 => Flag::False, 2 => Flag::True, 3 => Flag::Other, other => panic!("flag {other}"),
        }
    }
}

fn trigger_name(t: &Trigger) -> &'static str { match t { Trigger::Time => "time", Trigger::CatchUp => "catch-up" } }
fn skip_name(r: &SkipReason) -> &'static str {
    match r { SkipReason::TooOld => "too-old", SkipReason::AppOff => "app-off", SkipReason::NotChecked => "not-checked" }
}
fn repeat_name(r: RepeatCheck) -> &'static str {
    match r {
        RepeatCheck::Good => "good", RepeatCheck::Shape => "shape", RepeatCheck::TimeShape => "timeShape",
        RepeatCheck::Minute => "minute", RepeatCheck::Weekday => "weekday", RepeatCheck::OnceAt => "onceAt",
        RepeatCheck::OncePast => "oncePast", RepeatCheck::Seconds => "seconds", RepeatCheck::Github => "github",
    }
}
fn local_name(r: LocalCheck) -> &'static str {
    match r {
        LocalCheck::Good => "good", LocalCheck::CommandLength => "commandLength",
        LocalCheck::CommandOneLine => "commandOneLine", LocalCheck::Timeout => "timeout",
    }
}
fn precheck_name(r: PrecheckCheck) -> &'static str {
    match r {
        PrecheckCheck::Absent => "absent", PrecheckCheck::Invalid => "invalid", PrecheckCheck::RepeatOnly => "repeatOnly",
        PrecheckCheck::CommandLength => "commandLength", PrecheckCheck::CommandOneLine => "commandOneLine",
        PrecheckCheck::Good => "good",
    }
}
fn github_name(r: GithubCheck) -> &'static str {
    match r {
        GithubCheck::Good => "good", GithubCheck::EventRequired => "eventRequired",
        GithubCheck::BaseBranchPrOnly => "baseBranchPrOnly", GithubCheck::BaseBranchLength => "baseBranchLength",
        GithubCheck::LabelsCount => "labelsCount", GithubCheck::LabelLength => "labelLength",
        GithubCheck::LabelsIssueOnly => "labelsIssueOnly", GithubCheck::ActorsCount => "actorsCount",
        GithubCheck::ActorLogin => "actorLogin", GithubCheck::DraftPrOpenedOnly => "draftPrOpenedOnly",
        GithubCheck::AnyoneInvalid => "anyoneInvalid",
    }
}
fn stop_name(r: StopCheck) -> &'static str {
    match r {
        StopCheck::Empty => "empty", StopCheck::Good => "good", StopCheck::Shape => "shape", StopCheck::Runs => "runs",
        StopCheck::Until => "until", StopCheck::When => "when",
    }
}
fn done_name(r: DoneReason) -> &'static str {
    match r {
        DoneReason::Open => "open", DoneReason::Once => "once", DoneReason::Count => "count",
        DoneReason::Until => "until", DoneReason::Condition => "condition",
    }
}

fn pick_text(p: &RunPick, out: &mut String) {
    if p.run { write!(out, "1 {} {}", p.at, trigger_name(&p.trigger)).unwrap(); } else { out.push('0'); }
    let list = skips(p);
    write!(out, " {}", list.len()).unwrap();
    for s in list { write!(out, " {} {} {}", skip_name(&s.reason), s.count, s.at).unwrap(); }
}

fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_owned();
    let mut out = String::new();
    match op.as_str() {
        "P" => {
            let n = t.number();
            let due: Vec<i64> = (0..n).map(|_| t.integer()).collect();
            let (next_at, now) = (t.integer(), t.integer());
            let prev = t.opt_int();
            let boot = t.integer();
            let last = t.opt_int();
            let p = sol::pick_run(&rows_of(&due), next_at, now, prev, boot, last);
            pick_text(&p, &mut out);
        }
        "U" => {
            let at = t.text();
            match sol::once_parts(&at) {
                Some(o) => write!(out, "{} {} {} {} {}", o.y, o.mo, o.d, o.h, o.mi).unwrap(),
                None => out.push('~'),
            }
        }
        "C" => {
            let kind = match t.number() {
                0 => RepeatKind::Hourly, 1 => RepeatKind::Daily, 2 => RepeatKind::Weekdays, 3 => RepeatKind::Weekly,
                4 => RepeatKind::Once, 5 => RepeatKind::Github, 6 => RepeatKind::Every, 7 => RepeatKind::Other,
                other => panic!("kind {other}"),
            };
            let object = t.flag();
            let (minute, time, day) = (t.opt_int(), t.opt(), t.opt_int());
            let (once_ms, seconds, now) = (t.opt_int(), t.opt_int(), t.integer());
            out.push_str(repeat_name(sol::check_repeat(kind, object, minute, &time, day, once_ms, seconds, now)));
        }
        "L" => {
            let command = t.text();
            let timeout = t.opt_int();
            let bad = t.flag();
            out.push_str(local_name(sol::check_local_command(&command, timeout, bad)));
        }
        "K" => {
            let raw = t.raw();
            let github = t.flag();
            let command = t.text();
            out.push_str(precheck_name(sol::check_precheck(raw, github, &command)));
        }
        "G" => {
            let event = match t.number() {
                0 => GhEvent::Missing, 1 => GhEvent::PrOpened, 2 => GhEvent::ChecksFailed, 3 => GhEvent::IssueLabeled,
                other => panic!("event {other}"),
            };
            let branch = t.opt();
            let bad = t.flag();
            let labels_kind = t.field();
            let labels = t.strings();
            let authors_kind = t.field();
            let authors = t.strings();
            let drafts = t.flagged();
            let anyone = t.flagged();
            out.push_str(github_name(sol::check_github_repeat(event, &branch, bad, labels_kind, &labels, authors_kind,
                &authors, drafts, anyone)));
        }
        "S" => {
            let raw = t.raw();
            let max_runs = t.opt_int();
            let max_bad = t.flag();
            let has_until = t.flag();
            let until = t.opt_int();
            let when = t.opt();
            out.push_str(stop_name(sol::check_stop(raw, max_runs, max_bad, has_until, until, &when)));
        }
        "Y" => {
            let f: Vec<bool> = (0..6).map(|_| t.flag()).collect();
            write!(out, "{}", u8::from(sol::same_chat_usable(f[0], f[1], f[2], f[3], f[4], f[5]))).unwrap();
        }
        "D" => {
            let done = t.flag();
            let reason = match t.number() {
                0 => DoneReason::Open, 1 => DoneReason::Once, 2 => DoneReason::Count, 3 => DoneReason::Until,
                4 => DoneReason::Condition, other => panic!("reason {other}"),
            };
            let once = t.flag();
            out.push_str(done_name(sol::done_reason(done, reason, once)));
        }
        "N" => {
            let until = t.opt_int();
            let now = t.integer();
            write!(out, "{}", u8::from(sol::until_passed(until, now))).unwrap();
        }
        "R" => {
            let max = t.opt_int();
            let started = t.opt_int();
            write!(out, "{}", u8::from(sol::runs_reached(max, started))).unwrap();
        }
        "T" => {
            let n = t.number();
            let runs: Vec<Run> = (0..n).map(|_| Run { id: t.integer(), live: t.flag() }).collect();
            #[cfg(lane_llvm)]
            let runs = PruvOwned::from_slice(&runs);
            let kept = sol::trim_runs(&runs);
            #[cfg(lane_llvm)]
            let kept = kept.as_slice();
            write!(out, "{}", kept.len()).unwrap();
            for run in kept.iter() { write!(out, " {}", run.id).unwrap(); }
        }
        op => panic!("unknown operation {op}"),
    }
    assert!(t.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            add_bytes(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() {
                add_bytes(size - old.size());
            } else {
                LIVE.fetch_sub(old.size() - size, Relaxed);
            }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

// Each timed sample includes building its inputs (the host list, strings), as every smoke cell here.
fn smoke(rounds: usize) {
    // pick_run over 400 due times, most of them skipped (two reasons); also the L size.
    for (name, n) in [("pick_run M", 400usize), ("pick_run L", 20000)] {
        cell(name, rounds, || {
            let now: i64 = 1_800_000_000_000;
            let due: Vec<i64> = (0..n as i64).map(|i| now - 600_000 * (n as i64 - i)).collect();
            let rows = rows_of(&due);
            let r = black_box(sol::pick_run(black_box(&rows), due[0] - 60_000, now, Some(now - 1000), now - 3_000_000,
                Some(now - 700_000_000)));
            let list = skips(&r);
            r.at as usize + list.iter().map(|s| s.count + s.at as usize).sum::<usize>() + list.len()
        });
    }
    cell("check_repeat S", rounds, || {
        let mut sum = 0usize;
        let time = Some("09:30".to_owned());
        for i in 0..64i64 {
            let kind = match i % 7 {
                0 => RepeatKind::Hourly, 1 => RepeatKind::Daily, 2 => RepeatKind::Weekdays, 3 => RepeatKind::Weekly,
                4 => RepeatKind::Once, 5 => RepeatKind::Every, _ => RepeatKind::Other,
            };
            sum += sol::check_repeat(black_box(kind), true, Some(i % 70), black_box(&time), Some(i % 9),
                Some(1000 + i), Some(i * 2000), 1050) as usize;
        }
        sum
    });
    cell("check_local_command M", rounds, || {
        let mut command = String::from("  ");
        for i in 0..1200 { write!(command, "echo é{i}\t\u{1F600} ").unwrap(); }
        command.push_str("\u{3000}");
        let mut sum = 0usize;
        for (extra, timeout) in [("", Some(30)), ("\u{85}", None), ("", Some(9000))] {
            let text = format!("{}{}", &command[..command.len().min(2900)], extra);
            sum += sol::check_local_command(black_box(&text), timeout, false) as usize;
            let short = &command[..command.len().min(1900)];
            sum += sol::check_local_command(black_box(short), timeout, false) as usize;
        }
        sum
    });
    cell("check_github_repeat S", rounds, || {
        let labels: Vec<String> = (0..10).map(|i| format!(" label-{i} ")).collect();
        let authors: Vec<String> = (0..20).map(|i| format!("user-{i}[bot]")).collect();
        let branch = Some("  release/2026-12  ".to_owned());
        let mut sum = 0usize;
        for i in 0..8 {
            let event = if i % 2 == 0 { GhEvent::IssueLabeled } else { GhEvent::PrOpened };
            let b = if i % 2 == 0 { None } else { branch.clone() };
            sum += sol::check_github_repeat(black_box(event), &b, false, Field::List, black_box(&labels), Field::List,
                black_box(&authors), Flag::Missing, Flag::Missing) as usize;
        }
        sum
    });
    cell("once_parts S", rounds, || {
        let mut sum = 0usize;
        for i in 0..64 {
            let at = format!("20{:02}-{:02}-{:02}T{:02}:{:02}", 24 + i % 6, 1 + i % 12, 1 + i % 28, i % 24, i % 60);
            sum += black_box(sol::once_parts(black_box(&at))).map_or(0, |o| (o.y + o.mo + o.d + o.h + o.mi) as usize);
        }
        sum
    });
    cell("check_stop tiny", rounds, || {
        let when = Some("stop when the migration is finished".to_owned());
        sol::check_stop(black_box(Raw::Object), Some(5), false, true, Some(1_900_000_000_000), black_box(&when)) as usize
    });
    cell("trim_runs M", rounds, || {
        let runs: Vec<Run> = (0..400).map(|i| Run { id: i, live: i == 250 }).collect();
        let rows = rows_of(&runs);
        let kept = black_box(sol::trim_runs(black_box(&rows)));
        #[cfg(lane_llvm)]
        let kept = kept.as_slice();
        kept.iter().map(|r| r.id as usize).sum::<usize>() + kept.len()
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
