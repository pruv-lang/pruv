#[path = "hand/browserrun.rs"]
mod hand;
#[path = "solution.rs"]
mod solution;

use std::fmt::Write;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn grow(size: usize) {
    let now = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(now, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        grow(layout.size());
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(layout.size(), Relaxed);
        grow(size);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout)
    }
}
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::time::Instant;

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn text(input: &mut SplitWhitespace<'_>) -> String {
    let word = input.next().unwrap();
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn number<T: std::str::FromStr>(input: &mut SplitWhitespace<'_>) -> T {
    input.next().unwrap().parse().ok().unwrap()
}

fn flag(input: &mut SplitWhitespace<'_>) -> bool {
    number::<u8>(input) == 1
}

fn strings(input: &mut SplitWhitespace<'_>, count: usize) -> Vec<String> {
    (0..count).map(|_| text(input)).collect()
}

fn timed<T>(repeats: usize, mut call: impl FnMut() -> T) -> T {
    let start = Instant::now();
    let allocs = ALLOCS.load(Relaxed);
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    for _ in 1..repeats {
        black_box(call());
    }
    let value = black_box(call());
    let allocations = ALLOCS.load(Relaxed) - allocs;
    eprintln!("{} {} {}", start.elapsed().as_secs_f64() * 1e9 / repeats as f64,
              allocations as f64 / repeats as f64, PEAK.load(Relaxed) - live);
    value
}

struct Tab {
    kind: u8,
    value: String,
}

impl Tab {
    fn read(input: &mut SplitWhitespace<'_>) -> Self {
        Self { kind: number(input), value: text(input) }
    }

    fn defined(&self) -> bool { self.kind != 0 }
}

struct Step {
    shape: u8,
    tool: String,
    args: u8,
    own_tab: Tab,
    bad: bool,
    body: String,
    outcome: u8,
    access: u8,
    reply_tab: Tab,
    error: bool,
    images: bool,
    echo_tab: bool,
    events: Vec<String>,
}

impl Step {
    fn read(input: &mut SplitWhitespace<'_>) -> Self {
        Self {
            shape: number(input), tool: short_name(&text(input)),
            args: number(input), own_tab: Tab::read(input), bad: flag(input),
            body: text(input), outcome: number(input), access: number(input), reply_tab: Tab::read(input),
            error: flag(input), images: flag(input), echo_tab: flag(input),
            events: {
                let count = number(input);
                strings(input, count)
            },
        }
    }

    fn takes_tab(&self) -> bool {
        matches!(self.tool.as_str(), "browser_read" | "browser_click")
    }

    fn known_run_free(&self) -> bool {
        self.takes_tab() || matches!(self.tool.as_str(), "browser_open" | "browser_wait")
    }

    fn tab(&self) -> Option<&Tab> {
        (self.args == 1 && self.own_tab.defined()).then_some(&self.own_tab)
    }

    fn parse_error(&self, tab: Option<&Tab>) -> Option<&'static str> {
        if self.args == 1 && self.bad { Some("bad") }
        else if self.takes_tab() && tab.is_none() { Some("tab") }
        else if tab.is_some_and(|tab| tab.kind != 1) { Some("tabtype") }
        else { None }
    }
}

fn short_name(raw: &str) -> String {
    let short: String = char::decode_utf16(raw.encode_utf16().take(100))
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect();
    for prefix in ["mcp__lair_app__", "lair_app__", "lair_app."] {
        if let Some(name) = short.strip_prefix(prefix) { return name.to_owned(); }
    }
    short
}

fn row(failed: bool, bytes: &[u8], images: bool) -> String {
    format!("{} {} {}", u8::from(failed), hex(bytes), u8::from(images))
}

fn refuse(text: String) -> String {
    row(true, text.as_bytes(), false)
}

// The judge's outcome and access indexes (0 = none) as each lane's enums.
macro_rules! conv {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m::{ArgKind, Outcome, PageAccess};
            pub fn outcome(n: u8) -> Option<Outcome> {
                Some(match n {
                    0 => return None,
                    1 => Outcome::Done, 2 => Outcome::Navigated, 3 => Outcome::Blocked, 4 => Outcome::Stale,
                    5 => Outcome::Timeout, 6 => Outcome::Dialog, 7 => Outcome::NeedsOrigin, 8 => Outcome::Refused,
                    9 => Outcome::User, 10 => Outcome::Cancelled, 11 => Outcome::NeedsApproval,
                    _ => panic!("bad outcome"),
                })
            }
            pub fn access(n: u8) -> Option<PageAccess> {
                Some(match n {
                    0 => return None,
                    1 => PageAccess::Blocked, 2 => PageAccess::Challenge, 3 => PageAccess::Login,
                    4 => PageAccess::RateLimited, 5 => PageAccess::Unknown,
                    _ => panic!("bad access"),
                })
            }
            pub fn kind(n: u8) -> ArgKind {
                match n { 0 => ArgKind::Absent, 1 => ArgKind::Text, _ => ArgKind::NotString }
            }
        }
    };
}
conv!(conv_hand, hand);
conv!(conv_pruv, solution);

macro_rules! replay {
    ($lane:ident, $cv:ident, $input:ident) => {{
        let array = flag(&mut $input);
        let count = number(&mut $input);
        let batch = Tab::read(&mut $input);
        let cancel: i64 = number(&mut $input);
        let batch_defined = batch.defined();
        let batch_tab = batch_defined.then_some(&batch);
        if !$lane::list_ok(array, count) { return refuse("E:steps:12".into()); }
        if $lane::batch_tab_error($cv::kind(batch.kind), &batch.value).is_some() {
            return refuse("E:tabid".into());
        }
        let steps: Vec<_> = (0..count).map(|_| Step::read(&mut $input)).collect();
        let pending = Tab { kind: 1, value: "pending-tab".into() };
        for (index, step) in steps.iter().enumerate() {
            let n = index + 1;
            let tool = &step.tool;
            let shape_ok = step.shape == 1;
            let known = step.known_run_free();
            let args_ok = step.args <= 1;
            match $lane::step_error(shape_ok, tool, known, args_ok, true) {
                None => {}
                Some($lane::StepError::Shape) => return refuse(format!("E:shape:{n}")),
                Some($lane::StepError::Blocked) => return refuse(format!("E:blocked:{n}:{tool}")),
                Some($lane::StepError::Unknown) => return refuse(format!("E:unknown:{n}:{tool}")),
                Some($lane::StepError::ArgsShape) => return refuse(format!("E:argsshape:{n}")),
                Some($lane::StepError::Args) => panic!("argument error before parsing"),
            }
            let probe = match $lane::probe_tab(step.takes_tab(), step.tab().is_some(), batch_defined, index) {
                None => step.tab(),
                Some($lane::ProbeTab::Batch) => batch_tab,
                Some($lane::ProbeTab::Pending) => Some(&pending),
            };
            let error = step.parse_error(probe);
            if matches!($lane::step_error(shape_ok, tool, known, args_ok, error.is_none()), Some($lane::StepError::Args)) {
                return refuse(format!("E:args:{n}:{tool}:{}", error.unwrap()));
            }
        }

        let mut lines: Vec<$lane::StepLine> = steps.iter()
            .map(|step| $lane::StepLine { tool: step.tool.clone(), text: String::new(), events: Vec::new() })
            .collect();
        let mut ran = 0;
        let mut previous: Option<&Tab> = None;
        let mut access_stop: Option<usize> = None;
        let (mut halted, mut cancelled, mut last_error, mut images) = (false, false, false, false);
        for (index, step) in steps.iter().enumerate() {
            if index as i64 == cancel {
                cancelled = true;
                break;
            }
            let mut tab = step.tab();
            if step.takes_tab() {
                match $lane::run_tab(tab.is_some(), previous.is_some(), batch_defined) {
                    None | Some($lane::TabSource::Own) => {}
                    Some($lane::TabSource::Previous) => tab = previous,
                    Some($lane::TabSource::Batch) => tab = batch_tab,
                }
            }
            let (mut outcome, mut access) = (0, 0);
            if let Some(error) = step.parse_error(tab) {
                lines[index].text = error.into();
                previous = None;
                last_error = true;
                images = false;
            } else {
                let mut body = step.body.clone();
                if step.echo_tab {
                    write!(body, " [{}]", tab.map_or("-", |tab| tab.value.as_str())).unwrap();
                }
                lines[index].text = body;
                outcome = step.outcome;
                previous = (outcome != 0 && step.reply_tab.defined()).then_some(&step.reply_tab);
                last_error = step.error;
                images = step.images;
                if outcome != 0 {
                    access = step.access;
                    lines[index].events = step.events.clone();
                }
            }
            ran = index + 1;
            match $lane::step_verdict($cv::outcome(outcome), $cv::access(access), index + 1 == count) {
                $lane::StepVerdict::Next => {}
                $lane::StepVerdict::Halt => {
                    halted = true;
                    break;
                }
                $lane::StepVerdict::AccessStop => {
                    halted = true;
                    access_stop = Some(ran);
                    break;
                }
            }
        }
        let left = count - ran;
        let head = match $lane::head_of(cancelled, halted) {
            $lane::Head::Done => format!("browser_run: ran all {count} steps."),
            $lane::Head::Stopped => {
                let remaining = if left > 0 {
                    format!("; the remaining {left} steps were not run")
                } else { String::new() };
                let verdict = access_stop.map_or(String::new(), |n| format!("\nStep {n} reported a site-access verdict, so the later steps were stopped. No clicks or typing continue on a blocked or check screen."));
                format!("browser_run: stopped at step {ran}{remaining}. The stopped step was not retried; check the result before continuing.{verdict}")
            }
            $lane::Head::Cancelled => format!("browser_run: the call was cancelled, so it stopped after step {ran}. The remaining {left} steps were not run."),
        };
        let header = if ran == 0 { String::new() }
            else { format!("[Full result of step {ran} {}]", lines[ran - 1].tool) };
        let result = $lane::run_text(&head, &lines, ran, "not run", &header);
        row($lane::result_failed(ran, cancelled, halted, last_error), result.as_str().as_bytes(), images)
    }};
}

macro_rules! dispatch {
    ($lane:ident, $cv:ident, $input:ident, $repeats:ident) => {{
        match $input.next().unwrap() {
            "case" => replay!($lane, $cv, $input),
            "first" => {
                let body = text(&mut $input);
                hex(timed($repeats, || $lane::first_line(black_box(&body))).as_str().as_bytes())
            }
            "step" => {
                let tool = text(&mut $input);
                format!("{}", timed($repeats, || $lane::step_error(black_box(true), black_box(&tool),
                    black_box(true), black_box(true), black_box(true))).is_some())
            }
            "verdict" => {
                let sets: Vec<_> = (0..64u8).map(|i| ($cv::outcome(i % 3), $cv::access(i / 3 % 6), i % 7 == 0)).collect();
                let mut at = 0;
                let mut seen = 0u64;
                timed($repeats, || {
                    let (outcome, access, last) = black_box(sets[at % 64]);
                    at += 1;
                    seen = seen * 3 % 1000003 + match $lane::step_verdict(outcome, access, last) {
                        $lane::StepVerdict::Next => 1,
                        $lane::StepVerdict::Halt => 2,
                        $lane::StepVerdict::AccessStop => 3,
                    };
                });
                seen.to_string()
            }
            "render" => {
                let head = text(&mut $input);
                let not_run = text(&mut $input);
                let header = text(&mut $input);
                let step_count: usize = number(&mut $input);
                let lines: Vec<$lane::StepLine> = (0..step_count).map(|_| {
                    let tool = text(&mut $input);
                    let body = text(&mut $input);
                    let events = number(&mut $input);
                    $lane::StepLine { tool, text: body, events: strings(&mut $input, events) }
                }).collect();
                let ran: usize = number(&mut $input);
                hex(timed($repeats, || $lane::run_text(black_box(&head), black_box(&lines), black_box(ran),
                    black_box(&not_run), black_box(&header))).as_str().as_bytes())
            }
            op => panic!("unknown operation {op}"),
        }
    }};
}

fn execute(line: &str, lane: &str, repeats: usize) -> String {
    let mut input = line.split_whitespace();
    match lane {
        "hand" => dispatch!(hand, conv_hand, input, repeats),
        "pruv" => dispatch!(solution, conv_pruv, input, repeats),
        _ => panic!("unknown lane {lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let repeats = args.get(2).map_or(0, |v| v.parse().unwrap());
    for line in io::stdin().lock().lines() {
        println!("{}", execute(&line.unwrap(), &args[1], repeats));
    }
}
