#[allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[allow(dead_code)]
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::{FromStr, SplitWhitespace};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(live, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

struct Input<'a>(SplitWhitespace<'a>);

impl Input<'_> {
    fn word(&mut self) -> &str {
        self.0.next().expect("missing input field")
    }

    fn get<T: FromStr>(&mut self) -> T {
        self.word().parse().ok().expect("invalid input field")
    }

    fn flag(&mut self) -> bool {
        self.get::<u8>() == 1
    }

    fn text(&mut self) -> String {
        let hex = self.word().as_bytes();
        if hex == b"-" {
            return String::new();
        }
        assert_eq!(hex.len() % 2, 0);
        let bytes = hex.chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        String::from_utf8(bytes).unwrap()
    }
}

// rounds == 0: one call. Otherwise print "ns-per-call allocations peak-bytes" for the loop to stderr.
fn exercise<T, R: Copy>(rounds: usize, args: R, mut call: impl FnMut(R) -> T) -> T {
    if rounds == 0 {
        return call(args);
    }
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..rounds {
        black_box(call(black_box(args)));
    }
    let result = black_box(call(black_box(args)));
    let ns = start.elapsed().as_secs_f64() * 1e9 / rounds as f64;
    eprintln!("{ns} {} {}", ALLOCS.load(Relaxed) - allocs, PEAK.load(Relaxed) - live);
    result
}

fn number(value: f64) -> String {
    if value.is_infinite() {
        return String::from(if value > 0.0 { "Infinity" } else { "-Infinity" });
    }
    (value + 0.0).to_string()
}

// The case lines carry codes; they become enums and records here and nowhere else.
macro_rules! lane {
    ($m:ident, $input:ident, $op:ident, $rounds:ident) => {{
        use $m::{ControlVerdict as Verdict, DownloadAction as Action, DownloadState as State,
                 FinishEvent as Event, NumberKind as Number, StateLabel as Label};
        const STATES: [State; 6] = [State::Progress, State::Paused, State::Interrupted,
                                    State::Done, State::Failed, State::Cancelled];
        const ACTIONS: [Action; 6] = [Action::Pause, Action::Resume, Action::Cancel,
                                      Action::Show, Action::Remove, Action::ClearFinished];
        let input = &mut $input;
        let state_code = |s: State| STATES.iter().position(|&x| x == s).unwrap();
        let optional_state = |code: i64| usize::try_from(code).ok().and_then(|i| STATES.get(i).copied());
        match $op {
            "constants" => format!("{} {} {} {} {}", $m::version(), $m::save_ms(),
                                  $m::scope_limit(), $m::total_limit(), $m::url_limit()),
            "is_state" => i64::from($m::is_state(optional_state(input.get()))).to_string(),
            "is_count" => {
                let kind = [Number::NotNumber, Number::NonFinite, Number::Negative, Number::Count]
                    [input.get::<usize>()];
                i64::from($m::is_count(kind)).to_string()
            }
            "read_entry" => {
                let raw = $m::RawEntry {
                    state: optional_state(input.get()),
                    id: input.flag(),
                    name: input.flag(),
                    received: input.flag(),
                    started: input.flag(),
                    origin: input.flag(),
                    url_string: input.flag(),
                    url: input.text(),
                    path: input.flag(),
                    total: input.flag(),
                    ended: input.flag(),
                    session: input.flag(),
                    tab: input.flag(),
                };
                match exercise($rounds, &raw, |raw| $m::read_entry(raw)) {
                    None => String::from("-1"),
                    Some(e) => {
                        let flags = [e.origin, e.url, e.path, e.total, e.ended, e.session, e.tab];
                        let mask: usize = (0..7).map(|i| usize::from(flags[i]) << i).sum();
                        (state_code(e.state) + 8 * mask).to_string()
                    }
                }
            }
            "enforce_limits" => {
                let (target, per_scope, total_max): (usize, usize, usize) =
                    (input.get(), input.get(), input.get());
                let len: usize = input.get();
                let mut rows = Vec::with_capacity(len);
                for _ in 0..len {
                    rows.push($m::DlRow {
                        scope: input.get(),
                        id: input.get(),
                        live: input.flag(),
                        started: input.get(),
                    });
                }
                exercise($rounds, &rows, |rows| $m::enforce_limits(rows, target, per_scope, total_max))
                    .iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
            }
            "total_of" => $m::total_of(input.get()).unwrap_or(-1).to_string(),
            "refresh_state" => {
                state_code($m::refresh_state(input.flag(), input.flag())).to_string()
            }
            "refresh_notice" => {
                match $m::refresh_notice(STATES[input.get::<usize>()], STATES[input.get::<usize>()],
                                         input.flag(), input.flag(), input.flag(), input.flag()) {
                    None => "0",
                    Some($m::Notice::Moved) => "1",
                    Some($m::Notice::Changed) => "2",
                }.to_string()
            }
            "finish_state" | "finish_received" => {
                let event = match input.get::<i64>() {
                    0 => Event::Completed,
                    1 => Event::Cancelled,
                    _ => Event::Interrupted,
                };
                if $op == "finish_state" {
                    state_code($m::finish_state(event)).to_string()
                } else {
                    $m::finish_received(event, input.get(), input.get()).to_string()
                }
            }
            "control_code" => {
                let facts = $m::ControlFacts {
                    action: ACTIONS[input.get::<usize>()],
                    disposed: input.flag(),
                    found: input.flag(),
                    entry_live: input.flag(),
                    record_present: input.flag(),
                    state: STATES[input.get::<usize>()],
                    has_path: input.flag(),
                    file_ok: input.flag(),
                    disposed_after: input.flag(),
                    can_resume: input.flag(),
                    item_ok: input.flag(),
                };
                match $m::control_code(&facts) {
                    Verdict::Done => "0",
                    Verdict::Gone => "1",
                    Verdict::Busy => "2",
                    Verdict::Missing => "3",
                    Verdict::Refused => "4",
                }.to_string()
            }
            "download_action_allowed" => {
                let state = STATES[input.get::<usize>()];
                let action = ACTIONS[input.get::<usize>()];
                let facts = $m::RowFacts { state, live: input.flag(), can_resume: input.flag(),
                    missing: input.flag(), web: false, receive: false };
                i64::from($m::download_action_allowed(&facts, action)).to_string()
            }
            "row_buttons" => {
                let facts = $m::RowFacts {
                    state: STATES[input.get::<usize>()],
                    live: input.flag(),
                    can_resume: input.flag(),
                    missing: input.flag(),
                    web: input.flag(),
                    receive: input.flag(),
                };
                let b = exercise($rounds, &facts, |facts| $m::row_buttons(facts));
                (usize::from(b.pause) + 2 * usize::from(b.resume) + 4 * usize::from(b.cancel)
                    + 8 * usize::from(b.show) + 16 * usize::from(b.remove)
                    + 64 * usize::from(b.receive)).to_string()
            }
            "finished" => i64::from($m::finished(STATES[input.get::<usize>()])).to_string(),
            "bytes_text" => {
                // A value that is not an integer has no byte count.
                let bytes = input.word().parse::<i64>().ok();
                exercise($rounds, bytes, |bytes| $m::bytes_text(bytes)).as_str().to_string()
            }
            "state_label" => {
                match $m::state_label(STATES[input.get::<usize>()], input.flag(), input.flag(),
                                      input.flag(), input.flag()) {
                    Label::Progress => "0",
                    Label::ProgressNoTotal => "1",
                    Label::Paused => "2",
                    Label::InterruptedResume => "3",
                    Label::InterruptedNoResume => "4",
                    Label::Done => "5",
                    Label::Missing => "6",
                    Label::Failed => "7",
                    Label::Cancelled => "8",
                }.to_string()
            }
            "percent" => number($m::percent(input.get(), input.get())),
            _ => panic!("unknown operation: {}", $op),
        }
    }};
}

fn run(line: &str, pruv: bool, rounds: usize) -> String {
    let mut input = Input(line.split_whitespace());
    let op = input.0.next().expect("missing operation");
    let result = if pruv {
        lane!(solution, input, op, rounds)
    } else {
        lane!(hand, input, op, rounds)
    };
    assert!(input.0.next().is_none(), "trailing input for {op}");
    result
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        if args.len() == 3 {
            println!("{}", run(&line, args[1] == "pruv", args[2].parse().unwrap()));
        } else {
            println!("{}|{}", run(&line, false, 0), run(&line, true, 0));
        }
    }
}
