#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Write as _;
use std::io::{self, BufRead, Write as _};

fn bits(text: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(text, 16).unwrap())
}

fn verdict(kind: i64, response: f64, checked: bool) -> String {
    match kind {
        0 => "P".to_owned(),
        1 => format!("R,{:016x},{}", response.to_bits(), u8::from(checked)),
        2 => "F".to_owned(),
        _ => panic!("unknown verdict {kind}"),
    }
}

struct Input<'a> {
    observed: (usize, f64, f64),
    count: usize,
    preaborted: bool,
    default_numeric: bool,
    default_value: f64,
    cancel_numeric: bool,
    cancel_value: f64,
    events: Vec<Event<'a>>,
}

struct Event<'a> {
    name: &'a str,
    numeric: bool,
    value: f64,
    host: bool,
}

impl Event<'_> {
    fn kind(&self) -> i64 {
        match self.name {
            "answer" if self.host => 1,
            "window" | "parent" | "abort" => 2,
            "gone" | "reject" => 3,
            "timeout" if self.host => 3,
            "loadfail" => 4,
            "ready" | "timeout" | "answer" => 0,
            _ => panic!("unknown event {}", self.name),
        }
    }
}

fn parse(line: &str) -> Input<'_> {
    let mut parts = line.split_ascii_whitespace();
    let mut observed = parts.next().unwrap().split(',');
    let observed = (
        observed.next().unwrap().parse().unwrap(),
        bits(observed.next().unwrap()),
        bits(observed.next().unwrap()),
    );
    Input {
        observed,
        count: parts.next().unwrap().parse().unwrap(),
        preaborted: parts.next().unwrap() == "1",
        default_numeric: parts.next().unwrap() == "1",
        default_value: bits(parts.next().unwrap()),
        cancel_numeric: parts.next().unwrap() == "1",
        cancel_value: bits(parts.next().unwrap()),
        events: parts.map(|text| {
            let mut values = text.split(',');
            Event {
                name: values.next().unwrap(),
                numeric: values.next().unwrap() == "1",
                value: bits(values.next().unwrap()),
                host: values.next().unwrap() == "1",
            }
        }).collect(),
    }
}

macro_rules! sequence {
    ($lane:ident, $input:expr, $choices:expr, $observe_choices:expr) => {{
        let input = $input;
        let (count, default_id, cancel_id) = $choices;
        let config = if $observe_choices {
            format!("{},{:016x},{:016x}", count, default_id.to_bits(), cancel_id.to_bits())
        } else {
            "unported".to_owned()
        };
        let mut trace = if input.preaborted || input.events.iter().any(|e| e.name == "reject") {
            "-".to_owned()
        } else {
            config.clone()
        };
        let mut state = $lane::start(input.preaborted, cancel_id);
        write!(trace, " {}", verdict(state.kind, state.response, state.checkbox_checked)).unwrap();
        for event in &input.events {
            state = $lane::step(state.kind, state.response, event.kind(), count,
                                cancel_id, event.numeric, event.value, event.host);
            write!(trace, " {}", verdict(state.kind, state.response, state.checkbox_checked)).unwrap();
        }
        format!("{config}|{trace}")
    }};
}

macro_rules! choices {
    ($lane:ident, $input:expr) => {{
        let c = $lane::choices($input.count, $input.default_numeric, $input.default_value,
                               $input.cancel_numeric, $input.cancel_value);
        (c.count, c.default_id, c.cancel_id)
    }};
}

fn cases() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let input = parse(&line);
        let hand = sequence!(hand, &input, choices!(hand, input), true);
        #[cfg(pruv_choices)]
        let port = sequence!(sol, &input, choices!(sol, input), true);
        #[cfg(not(pruv_choices))]
        let port = sequence!(sol, &input, input.observed, false);
        writeln!(output, "{hand}\t{port}")?;
    }
    output.flush()
}

fn main() -> io::Result<()> {
    cases()
}
