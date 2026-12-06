#[path = "hand/browserrun.rs"]
mod hand;
#[path = "solution.rs"]
mod solution;

use std::fmt::Write;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOCATOR: Counting = Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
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

trait TextResult {
    fn bytes(&self) -> &[u8];
}

impl TextResult for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl TextResult for solution::pruv_owned::PruvOwned<u8> {
    fn bytes(&self) -> &[u8] { self.as_slice() }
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
    for _ in 1..repeats {
        black_box(call());
    }
    let value = black_box(call());
    let allocations = ALLOCS.load(Relaxed) - allocs;
    eprintln!("{} {}", start.elapsed().as_secs_f64() * 1e9 / repeats as f64,
              allocations as f64 / repeats as f64);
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
    outcome: i64,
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
            body: text(input), outcome: number(input), reply_tab: Tab::read(input),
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

macro_rules! replay {
    ($lane:ident, $input:ident) => {{
        let array = flag(&mut $input);
        let count = number(&mut $input);
        let batch = Tab::read(&mut $input);
        let cancel: i64 = number(&mut $input);
        let batch_defined = batch.defined();
        let batch_tab = batch_defined.then_some(&batch);
        if $lane::list_code(array, count) != 0 { return refuse("E:steps:12".into()); }
        if $lane::batch_tab_code(batch_defined, batch.kind == 1, &batch.value) != 0 {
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
            let code = $lane::step_code(shape_ok, tool, known, args_ok, true);
            match code {
                0 => {}
                3 => return refuse(format!("E:shape:{n}")),
                4 => return refuse(format!("E:blocked:{n}:{tool}")),
                5 => return refuse(format!("E:unknown:{n}:{tool}")),
                6 => return refuse(format!("E:argsshape:{n}")),
                _ => panic!("unexpected validation code {code}"),
            }
            let probe = match $lane::probe_tab(step.takes_tab(), step.tab().is_some(), batch_defined, index) {
                0 => step.tab(),
                1 => batch_tab,
                2 => Some(&pending),
                code => panic!("unexpected probe code {code}"),
            };
            let error = step.parse_error(probe);
            if $lane::step_code(shape_ok, tool, known, args_ok, error.is_none()) == 7 {
                return refuse(format!("E:args:{n}:{tool}:{}", error.unwrap()));
            }
        }

        let tools: Vec<_> = steps.iter().map(|step| step.tool.clone()).collect();
        let mut texts = Vec::new();
        let mut counts = Vec::new();
        let mut events = Vec::new();
        let mut previous: Option<&Tab> = None;
        let (mut halted, mut cancelled, mut last_error, mut images) = (false, false, false, false);
        for (index, step) in steps.iter().enumerate() {
            if index as i64 == cancel {
                cancelled = true;
                break;
            }
            let mut tab = step.tab();
            if step.takes_tab() {
                match $lane::run_tab(tab.is_some(), previous.is_some(), batch_defined) {
                    0 | 3 => {}
                    1 => tab = previous,
                    2 => tab = batch_tab,
                    code => panic!("unexpected run tab code {code}"),
                }
            }
            let outcome;
            if let Some(error) = step.parse_error(tab) {
                texts.push(error.into());
                counts.push(0);
                previous = None;
                last_error = true;
                images = false;
                outcome = 0;
            } else {
                let mut body = step.body.clone();
                if step.echo_tab {
                    write!(body, " [{}]", tab.map_or("-", |tab| tab.value.as_str())).unwrap();
                }
                texts.push(body);
                outcome = step.outcome;
                previous = (outcome != 0 && step.reply_tab.defined()).then_some(&step.reply_tab);
                last_error = step.error;
                images = step.images;
                let step_events = if outcome != 0 { &step.events[..] } else { &[] };
                counts.push(step_events.len() as i64);
                events.extend_from_slice(step_events);
            }
            if !$lane::outcome_continues(outcome != 0, outcome) {
                halted = true;
                break;
            }
        }
        let ran = texts.len();
        let left = count - ran;
        let head = match $lane::head_code(cancelled, halted) {
            0 => format!("browser_run: ran all {count} steps."),
            1 => {
                let remaining = if left > 0 {
                    format!("; the remaining {left} steps were not run")
                } else { String::new() };
                format!("browser_run: stopped at step {ran}{remaining}. The stopped step was not retried; check the result before continuing.")
            }
            2 => format!("browser_run: the call was cancelled, so it stopped after step {ran}. The remaining {left} steps were not run."),
            code => panic!("unexpected head code {code}"),
        };
        let header = if ran == 0 { String::new() }
            else { format!("[Full result of step {ran} {}]", tools[ran - 1]) };
        let result = $lane::run_text(&head, &tools, &texts, &counts, &events, "not run", &header);
        row($lane::result_failed(ran, cancelled, halted, last_error), result.bytes(), images)
    }};
}

macro_rules! dispatch {
    ($lane:ident, $input:ident, $repeats:ident) => {{
        match $input.next().unwrap() {
            "case" => replay!($lane, $input),
            "first" => {
                let body = text(&mut $input);
                hex(timed($repeats, || $lane::first_line(black_box(&body))).bytes())
            }
            "step" => {
                let tool = text(&mut $input);
                timed($repeats, || $lane::step_code(black_box(true), black_box(&tool),
                    black_box(true), black_box(true), black_box(true))).to_string()
            }
            "render" => {
                let head = text(&mut $input);
                let not_run = text(&mut $input);
                let header = text(&mut $input);
                let tool_count = number(&mut $input);
                let tools = strings(&mut $input, tool_count);
                let ran = number(&mut $input);
                let texts = strings(&mut $input, ran);
                let counts: Vec<i64> = (0..ran).map(|_| number(&mut $input)).collect();
                let event_count = number(&mut $input);
                let events = strings(&mut $input, event_count);
                hex(timed($repeats, || $lane::run_text(black_box(&head), black_box(&tools),
                    black_box(&texts), black_box(&counts), black_box(&events),
                    black_box(&not_run), black_box(&header))).bytes())
            }
            op => panic!("unknown operation {op}"),
        }
    }};
}

fn execute(line: &str, lane: &str, repeats: usize) -> String {
    let mut input = line.split_whitespace();
    match lane {
        "hand" => dispatch!(hand, input, repeats),
        "pruv" => dispatch!(solution, input, repeats),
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
