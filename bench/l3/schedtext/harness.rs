#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{ModelVerdict, NotifyIn, NotifyVerdict, SkipReason, Slot};

// rs/rust and hand use the crate-level types; rs/llvm records use the pruv_elements types and owned ABI text / vectors.
#[cfg(lane_llvm)]
mod ty {
    pub use super::sol::pruv_elements::{Arg, Event, EventInfo, Kind, Presence, PruvOption, Repeat, Source, Stop, StopKind, StopPart, Trigger,
        TriggerBad, TriggerIn, WireText};
    pub use super::sol::pruv_owned::{PruvOwned, PruvText};
    pub type Text = PruvText;
    pub type OptText = PruvOption<PruvText>;
    pub type TextList = PruvOwned<PruvText>;
    pub fn t(s: &str) -> Text { PruvText::from(s) }
    pub fn ot(o: &Option<String>) -> OptText { match o { Some(s) => PruvOption::Some(PruvText::from(s.as_str())), None => PruvOption::None } }
    pub fn oi<T: Copy>(o: Option<T>) -> PruvOption<T> { match o { Some(v) => PruvOption::Some(v), None => PruvOption::None } }
    pub fn list(v: &[String]) -> TextList {
        let mut out = PruvOwned::<PruvText>::with_capacity(v.len());
        for s in v { out.push(PruvText::from(s.as_str())); }
        out
    }
    pub fn s(x: &Text) -> &str { x.as_str() }
    pub fn unopt(o: &OptText) -> Option<&str> { match o { PruvOption::Some(x) => Some(x.as_str()), PruvOption::None => None } }
}
#[cfg(not(lane_llvm))]
mod ty {
    pub use super::sol::{Arg, Event, EventInfo, Kind, Presence, Repeat, Source, Stop, StopKind, StopPart, Trigger, TriggerBad, TriggerIn, WireText};
    pub type Text = String;
    pub type OptText = Option<String>;
    pub type TextList = Vec<String>;
    pub fn t(s: &str) -> Text { s.to_string() }
    pub fn ot(o: &Option<String>) -> OptText { o.clone() }
    pub fn oi<T: Copy>(o: Option<T>) -> Option<T> { o }
    pub fn list(v: &[String]) -> TextList { v.to_vec() }
    pub fn s(x: &Text) -> &str { x.as_str() }
    pub fn unopt(o: &OptText) -> Option<&str> { o.as_deref() }
}
use ty::*;

#[cfg(lane_llvm)]
fn stop_parts(p: &PruvOwned<StopPart>) -> &[StopPart] { p.as_slice() }
#[cfg(not(lane_llvm))]
fn stop_parts(p: &Vec<StopPart>) -> &[StopPart] { p }
#[cfg(lane_llvm)]
fn wire_args(w: &WireText) -> &[Arg] { w.args.as_slice() }
#[cfg(not(lane_llvm))]
fn wire_args(w: &WireText) -> &[Arg] { &w.args }
#[cfg(lane_llvm)]
fn owned_text(p: PruvText) -> String { p.as_str().to_string() }
#[cfg(not(lane_llvm))]
fn owned_text(p: String) -> String { p }
// Length of a result text without copying it (the timed runs must not add a copy in one lane only).
#[cfg(lane_llvm)]
fn text_len(p: &PruvText) -> usize { p.as_str().len() }
#[cfg(not(lane_llvm))]
fn text_len(p: &String) -> usize { p.len() }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() { "0" => false, "1" => true, other => panic!("invalid flag {other}") }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn opt(&mut self) -> Option<String> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.text()) }
    }
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn unsigned(&mut self) -> u64 { self.token().parse().unwrap() }
    fn opt_int(&mut self) -> Option<i64> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.integer()) }
    }
    fn opt_unsigned(&mut self) -> Option<u64> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.unsigned()) }
    }
    fn strings(&mut self) -> Vec<String> {
        let n = self.number();
        (0..n).map(|_| self.text()).collect()
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: Option<&str>) -> String { match text { Some(s) => hex(s), None => "~".to_string() } }

// A repeat as the wire carries it; mk_repeat builds the lane's record.
struct PlainRepeat {
    kind: usize, seconds: u64, time: String, day: Option<i64>, minute: u64, at: String, event: usize, branch: Option<String>,
    labels: Vec<String>, authors: Vec<String>, drafts: bool, anyone: bool,
}

fn plain_repeat(t: &mut Tokens) -> PlainRepeat {
    PlainRepeat { kind: t.number(), seconds: t.unsigned(), time: t.text(), day: t.opt_int(), minute: t.unsigned(), at: t.text(),
        event: t.number(), branch: t.opt(), labels: t.strings(), authors: t.strings(), drafts: t.flag(), anyone: t.flag() }
}

fn kind_of(n: usize) -> Kind {
    match n { 0 => Kind::Every, 1 => Kind::Daily, 2 => Kind::Weekdays, 3 => Kind::Weekly, 4 => Kind::Hourly, 5 => Kind::Once, _ => Kind::Github }
}
fn event_of(n: usize) -> Event { match n { 0 => Event::PrOpened, 1 => Event::ChecksFailed, _ => Event::IssueLabeled } }

fn mk_repeat(p: &PlainRepeat) -> Repeat {
    Repeat { kind: kind_of(p.kind), seconds: p.seconds, time: t(&p.time), day: oi(p.day), minute: p.minute, at: t(&p.at),
        event: event_of(p.event), branch: ot(&p.branch), labels: list(&p.labels), authors: list(&p.authors), drafts: p.drafts, anyone: p.anyone }
}

fn wire_line(w: &WireText) -> String {
    let mut out = s(&w.key).to_string();
    for a in wire_args(w) { write!(out, "|{}={}", s(&a.name), hex(s(&a.value))).unwrap(); }
    out
}

fn presence(n: usize) -> Presence { match n { 0 => Presence::Undefined, 1 => Presence::Empty, 2 => Presence::Text, _ => Presence::Other } }
fn source_name(x: &Source) -> &'static str {
    match x { Source::Delegation => "delegation", Source::Task => "task", Source::Webhook => "webhook", Source::Connector => "connector", Source::Other => "other" }
}
fn bad_name(x: &TriggerBad) -> &'static str {
    match x {
        TriggerBad::Shape => "Shape", TriggerBad::SessionId => "SessionId", TriggerBad::ScheduleId => "ScheduleId",
        TriggerBad::CommandLength => "CommandLength", TriggerBad::CommandOneLine => "CommandOneLine", TriggerBad::Cwd => "Cwd",
        TriggerBad::Source => "Source",
    }
}
fn mk_trigger_in(shaped: bool, source: usize, sess: (usize, String), sched: (usize, String), command: (bool, String), cwd: (usize, String), abs: bool) -> TriggerIn {
    let source = match source { 0 => Source::Delegation, 1 => Source::Task, 2 => Source::Webhook, 3 => Source::Connector, _ => Source::Other };
    TriggerIn { shaped, source, session: presence(sess.0), session_id: t(&sess.1), schedule: presence(sched.0), schedule_id: t(&sched.1),
        command_text: command.0, command: t(&command.1), cwd_slot: presence(cwd.0), cwd: t(&cwd.1), cwd_absolute: abs }
}
fn trigger_line(r: &Trigger) -> String {
    #[cfg(lane_llvm)]
    let bad = match &r.bad { PruvOption::Some(b) => Some(bad_name(b)), PruvOption::None => None };
    #[cfg(not(lane_llvm))]
    let bad = r.bad.as_ref().map(bad_name);
    if let Some(b) = bad { return format!("bad={b}"); }
    format!("ok|{}|{}|{}|{}", source_name(&r.source), opt_hex(unopt(&r.id)), hex(s(&r.command)), opt_hex(unopt(&r.cwd)))
}

fn skip_reason(n: usize) -> SkipReason {
    match n {
        0 => SkipReason::AppOff, 1 => SkipReason::NotChecked, 2 => SkipReason::TooOld, 3 => SkipReason::PreviousRunning,
        4 => SkipReason::TooMany, 5 => SkipReason::Changed, 6 => SkipReason::NoPermission, 7 => SkipReason::PrecheckEmpty,
        8 => SkipReason::Partial, _ => SkipReason::Busy,
    }
}

fn mk_info(t_: &mut Tokens) -> EventInfo {
    EventInfo { kind: t(&t_.text()), repo: t(&t_.text()), number: t_.integer(), title: t(&t_.text()), url: t(&t_.text()),
        actor: t(&t_.text()), base_branch: t(&t_.text()), head_branch: t(&t_.text()), head_oid: t(&t_.text()), label: t(&t_.text()),
        ready: t_.flag(), at: t(&t_.text()) }
}

fn mk_stop(max_runs: Option<u64>, until: &Option<String>, when: &Option<String>) -> Stop {
    Stop { max_runs: oi(max_runs), until: ot(until), when: ot(when) }
}
fn stop_line(parts: &[StopPart]) -> String {
    if parts.is_empty() { return "none".to_string(); }
    let mut items: Vec<String> = Vec::new();
    for p in parts {
        match p.kind {
            StopKind::Runs => items.push(format!("runs={}", p.count)),
            StopKind::Until => items.push(format!("until={}", hex(s(&p.text)))),
            StopKind::When => items.push(format!("when={}", hex(s(&p.text)))),
        }
    }
    items.join(";")
}

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_owned();
    let out = match op.as_str() {
        "R" => {
            let p = plain_repeat(&mut t_);
            let repeat = mk_repeat(&p);
            wire_line(&sol::repeat_text(&repeat))
        }
        "M" => {
            let slot = match t_.number() { 0 => Slot::Missing, 1 => Slot::Text, _ => Slot::Other };
            let text = t_.text();
            let allow = t_.flag();
            match sol::check_model(slot, &text, allow) {
                ModelVerdict::Keep => "keep", ModelVerdict::Empty => "empty", ModelVerdict::MissingBad => "missingBad", ModelVerdict::Bad => "bad",
            }.to_string()
        }
        "A" => {
            let any = t_.flag();
            let auto = t_.flag();
            let same = t_.flag();
            let word = |ok: bool| if ok { "ok" } else { "bad" };
            format!("{},{}", word(sol::check_engine_account(any, auto)), word(sol::check_engine_chat(any, same)))
        }
        "N" => {
            let notify = match t_.number() { 0 => NotifyIn::Unset, 1 => NotifyIn::Bool, _ => NotifyIn::Other };
            let same = t_.flag();
            match sol::check_notify(notify, same) { NotifyVerdict::Good => "good", NotifyVerdict::Shape => "shape", NotifyVerdict::NeedsSameChat => "needsSameChat" }.to_string()
        }
        "T" => {
            let shaped = t_.flag();
            let source = t_.number();
            let sess = (t_.number(), t_.text());
            let sched = (t_.number(), t_.text());
            let command = (t_.flag(), t_.text());
            let cwd = (t_.number(), t_.text());
            let abs = t_.flag();
            let input = mk_trigger_in(shaped, source, sess, sched, command, cwd, abs);
            trigger_line(&sol::check_trigger(&input))
        }
        "S" => {
            let has_when = t_.flag();
            let has_run = t_.flag();
            let turn_same = t_.flag();
            let run_gen = t_.opt_unsigned();
            let item_gen = t_.unsigned();
            let done = t_.flag();
            #[cfg(lane_llvm)]
            let due = sol::stop_context_due(has_when, has_run, turn_same, &oi(run_gen), item_gen, done);
            #[cfg(not(lane_llvm))]
            let due = sol::stop_context_due(has_when, has_run, turn_same, oi(run_gen), item_gen, done);
            due.to_string()
        }
        "D" => {
            let max_runs = t_.opt_unsigned();
            let until = t_.opt();
            let when = t_.opt();
            let stop = mk_stop(max_runs, &until, &when);
            stop_line(stop_parts(&sol::describe_stop(&stop)))
        }
        "Q" => {
            let a = mk_repeat(&plain_repeat(&mut t_));
            let b = mk_repeat(&plain_repeat(&mut t_));
            sol::same_trigger(&a, &b).to_string()
        }
        "E" => {
            let info = mk_info(&mut t_);
            hex(&owned_text(sol::event_prompt(&info)))
        }
        "P" => {
            let body = t_.text();
            hex(&owned_text(sol::precheck_prompt_text(&body)))
        }
        "K" => hex(&owned_text(sol::skip_text(skip_reason(t_.number())))),
        other => panic!("unknown operation {other}"),
    };
    assert!(t_.0.next().is_none());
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
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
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
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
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

fn wire_size(w: &WireText) -> usize { s(&w.key).len() + wire_args(w).iter().map(|a| s(&a.value).len() + 1).sum::<usize>() }

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // repeat_text M: 200000 repeats of mixed kinds.
    let repeats: Vec<Repeat> = (0..200_000usize).map(|i| {
        let p = PlainRepeat { kind: i % 7, seconds: 60 + (i as u64 % 5) * 60, time: "09:30".to_string(), day: if i % 3 == 0 { Some((i % 9) as i64) } else { None },
            minute: (i % 60) as u64, at: format!("2026-{:02}-{:02}T{:02}:{:02}", 1 + i % 12, 1 + i % 28, i % 24, i % 60), event: i % 3,
            branch: if i % 2 == 0 { Some("release/2026-12".to_string()) } else { None },
            labels: (0..(i % 4)).map(|k| format!("label-{k}")).collect(), authors: Vec::new(), drafts: false, anyone: false };
        mk_repeat(&p)
    }).collect();
    cell("repeat_text M", rounds, || {
        let mut sum = 0usize;
        for r in &repeats { sum += wire_size(&black_box(sol::repeat_text(black_box(r)))); }
        sum
    });
    // check_trigger M: 200000 connector / task / delegation inputs.
    let triggers: Vec<TriggerIn> = (0..200_000usize).map(|i| match i % 4 {
        0 => mk_trigger_in(true, 3, (0, String::new()), (0, String::new()), (true, format!("  run-{i} --flag\t")), (2, " /srv/work ".to_string()), true),
        1 => mk_trigger_in(true, 1, (0, String::new()), (2, format!("sched-{i}")), (false, String::new()), (0, String::new()), false),
        2 => mk_trigger_in(true, 0, (2, format!("session-{i}")), (0, String::new()), (false, String::new()), (0, String::new()), false),
        _ => mk_trigger_in(true, 3, (0, String::new()), (0, String::new()), (true, "bad\ncommand".to_string()), (0, String::new()), false),
    }).collect();
    cell("check_trigger M", rounds, || {
        let mut sum = 0usize;
        for r in &triggers { sum += trigger_line_size(&black_box(sol::check_trigger(black_box(r)))); }
        sum
    });
    // event_prompt M: 100000 events.
    let infos: Vec<EventInfo> = (0..100_000usize).map(|i| EventInfo {
        kind: t("pull_request"), repo: t("octo/lair"), number: i as i64, title: t(&format!("Fix \"parser\" <crash> #{i} é😀")),
        url: t(&format!("https://github.com/octo/lair/pull/{i}")), actor: t("octocat"), base_branch: t("main"),
        head_branch: t(&format!("feature/{i}")), head_oid: t("0123456789abcdef0123456789abcdef01234567"),
        label: t(if i % 2 == 0 { "bug" } else { "" }), ready: i % 3 == 0, at: t("2026-12-09T10:00:00Z") }).collect();
    cell("event_prompt M", rounds, || {
        let mut sum = 0usize;
        for info in &infos { sum += text_len(&black_box(sol::event_prompt(black_box(info)))); }
        sum
    });
    // same_trigger M: 20000 pairs of 20 labels, equal as multisets in different order and case.
    let pairs: Vec<(Repeat, Repeat)> = (0..20_000usize).map(|i| {
        let labels: Vec<String> = (0..20).map(|k| format!("Label-{}", (k * 7 + i) % 20)).collect();
        let mut other: Vec<String> = labels.iter().rev().map(|l| l.to_lowercase()).collect();
        if i % 5 == 0 { other[3] = "different".to_string(); }
        let a = PlainRepeat { kind: 6, seconds: 0, time: String::new(), day: None, minute: 0, at: String::new(), event: 2, branch: None,
            labels, authors: vec!["alice".to_string(), "Bob".to_string()], drafts: false, anyone: true };
        let b = PlainRepeat { kind: 6, seconds: 0, time: String::new(), day: None, minute: 0, at: String::new(), event: 2, branch: Some(String::new()),
            labels: other, authors: vec!["BOB".to_string(), "ALICE".to_string()], drafts: false, anyone: true };
        (mk_repeat(&a), mk_repeat(&b))
    }).collect();
    cell("same_trigger M", rounds, || pairs.iter().filter(|(a, b)| black_box(sol::same_trigger(black_box(a), black_box(b)))).count());
    // describe_stop and skip_text, tiny.
    let stop = mk_stop(Some(5), &Some("2026-12-31T00:00:00.000Z".to_string()), &Some(format!("stop when   the migration\n is finished {}", "x".repeat(200))));
    cell("describe_stop tiny", rounds, || {
        let mut sum = 0usize;
        for _ in 0..64 { sum += stop_parts(&black_box(sol::describe_stop(black_box(&stop)))).iter().map(|p| s(&p.text).len() + p.count as usize).sum::<usize>(); }
        sum
    });
    cell("skip_text tiny", rounds, || {
        let mut sum = 0usize;
        for i in 0..64 { sum += text_len(&black_box(sol::skip_text(skip_reason(i % 10)))); }
        sum
    });
    cell("precheck_prompt M", rounds, || {
        let body: String = (0..3000).map(|i| if i % 97 == 0 { "<precheck-output>" } else { "line é\n" }).collect();
        text_len(&black_box(sol::precheck_prompt_text(black_box(&body))))
    });
}

fn trigger_line_size(r: &Trigger) -> usize {
    #[cfg(lane_llvm)]
    let bad = matches!(&r.bad, PruvOption::Some(_));
    #[cfg(not(lane_llvm))]
    let bad = r.bad.is_some();
    s(&r.command).len() + unopt(&r.id).map_or(0, |x| x.len()) + unopt(&r.cwd).map_or(0, |x| x.len()) + bad as usize
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
