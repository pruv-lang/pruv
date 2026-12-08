#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod solution;

use std::hint::black_box;

#[cfg(all(not(hand_only), not(pruv_llvm)))]
fn port_index(value: Option<usize>) -> Option<usize> { value }
#[cfg(all(not(hand_only), pruv_llvm))]
fn port_index(value: solution::pruv_elements::PruvOption<usize>) -> Option<usize> {
    match value {
        solution::pruv_elements::PruvOption::Some(i) => Some(i),
        solution::pruv_elements::PruvOption::None => None,
    }
}
use std::io::{self, BufRead, Write};
use std::time::Instant;

#[derive(Clone, Copy)]
enum Lane { Hand, #[cfg(not(hand_only))] Pruv }

macro_rules! dispatch {
    ($lane:expr, $function:ident($($arg:expr),*) $(, $method:ident)?) => {
        match $lane {
            Lane::Hand => hand::$function($($arg),*) $(.$method())?,
            #[cfg(not(hand_only))]
            Lane::Pruv => solution::$function($($arg),*) $(.$method())?,
        }
    };
}

fn next(lane: Lane, text: &str, from: usize) -> Option<usize> {
    match lane {
        Lane::Hand => hand::next_newline(text, from),
        #[cfg(not(hand_only))]
        Lane::Pruv => port_index(solution::next_newline(text, from)),
    }
}

fn request(lane: Lane, units: usize, valid: bool, subtype: &str, sdk: bool, app: bool, sink: bool) -> String {
    match lane {
        Lane::Hand => format!("{:?}", hand::control_request(units, valid, subtype, sdk, app, sink)),
        #[cfg(not(hand_only))]
        Lane::Pruv => format!("{:?}", solution::control_request(units, valid, subtype, sdk, app, sink)),
    }
}

fn js_blank(line: &str) -> bool {
    line.chars().all(|c| matches!(c,
        '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}' |
        '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' |
        '\u{205f}' | '\u{3000}' | '\u{feff}'))
}

struct Frames {
    output: Vec<String>,
    tail: String,
    closing: bool,
    stop: usize,
    seen: usize,
}

impl Frames {
    fn read(&mut self, line: &str) {
        self.output.extend(["Line".into(), line.into()]);
        if line.len() > hand::MAX_LINE && !js_blank(line) {
            self.limit();
            return;
        }
        self.seen += 1;
        self.closing |= self.seen == self.stop;
    }

    fn limit(&mut self) {
        self.output.push("Limit".into());
        self.closing = true;
    }

    fn chunk(&mut self, lane: Lane, chunk: &str) {
        if self.closing { return; }
        let mut from = 0;
        while let Some(end) = next(lane, chunk, from) {
            let line = &chunk[from..end];
            if self.tail.is_empty() {
                self.read(line);
            } else {
                let mut carry = std::mem::take(&mut self.tail);
                carry.push_str(line);
                self.read(&carry);
            }
            from = end + 1;
            if self.closing { break; }
        }
        self.tail.push_str(&chunk[from..]);
        if !self.closing && self.tail.len() > hand::MAX_LINE { self.limit(); }
    }

    fn flush(&mut self) {
        if !self.closing && !self.tail.is_empty() {
            let line = std::mem::take(&mut self.tail);
            self.read(&line);
        }
    }
}

// Each field is a decimal byte length followed by a newline and UTF-8 bytes.
fn field(input: &mut impl BufRead) -> Option<String> {
    let mut len = String::new();
    if input.read_line(&mut len).unwrap() == 0 { return None; }
    let mut bytes = vec![0; len.trim_end().parse().unwrap()];
    input.read_exact(&mut bytes).unwrap();
    Some(String::from_utf8(bytes).unwrap())
}

fn run(lane: Lane, op: &str, input: &mut impl BufRead) -> Vec<String> {
    let mut read = || field(input).unwrap();
    match op {
        "frame" => {
            let mut frames = Frames { output: Vec::new(), tail: String::new(),
                closing: read() == "true", stop: read().parse().unwrap(), seen: 0 };
            let flush = read() == "true";
            for _ in 0..read().parse::<usize>().unwrap() { frames.chunk(lane, &read()); }
            if flush { frames.flush(); frames.flush(); }
            frames.output.extend(["Tail".into(), frames.tail]);
            frames.output
        }
        "line" => {
            let mode = read();
            if mode != "Classify" { return vec![mode]; }
            let kind = read();
            let subtype = read();
            let pending = read() == "true";
            let sink = read() == "true";
            vec![match lane {
                Lane::Hand => format!("{:?}", hand::classify_line(&kind, &subtype, pending, sink)),
                #[cfg(not(hand_only))]
                Lane::Pruv => format!("{:?}", solution::classify_line(&kind, &subtype, pending, sink)),
            }]
        }
        "request" => vec![request(lane, read().parse().unwrap(), read() == "true",
            &read(), read() == "true", read() == "true", read() == "true")],
        "mcp" => {
            let method = read();
            let id = read() == "true";
            let sink = read() == "true";
            let closing = read() == "true";
            let closed = read() == "true";
            vec![match lane {
                Lane::Hand => format!("{:?}", hand::mcp_reply(&method, id, sink, closing, closed)),
                #[cfg(not(hand_only))]
                Lane::Pruv => format!("{:?}", solution::mcp_reply(&method, id, sink, closing, closed)),
            }]
        }
        "reuse" => {
            let facts: [bool; 7] = std::array::from_fn(|_| read() == "true");
            let [closed, closing, broken, lost, sink, exited, signalled] = facts;
            vec![dispatch!(lane, reusable(closed, closing, broken, lost, sink, exited, signalled), to_string)]
        }
        _ => panic!("unknown operation {op}"),
    }
}

fn perf(lane: Lane, cell: &str) {
    let chunk = (cell == "frame").then(|| {
        let record = "x".repeat(41) + "\n";
        let chunk = record.repeat(94_304) + &record[1..].repeat(5_696);
        assert_eq!(chunk.len(), 4 * 1024 * 1024);
        chunk
    });
    let start = Instant::now();
    match cell {
        "frame" => for _ in 0..24 {
            let mut from = 0;
            while let Some(end) = next(lane, black_box(chunk.as_deref().unwrap()), from) { from = end + 1; }
            black_box(from);
        },
        "line" => for i in 0..2_000_000 {
            let kind = black_box(["control_request", "control_response", "system", "event"][i % 4]);
            match lane {
                Lane::Hand => { black_box(hand::classify_line(kind, "success", true, true)); }
                #[cfg(not(hand_only))]
                Lane::Pruv => { black_box(solution::classify_line(kind, "success", true, true)); }
            }
        },
        "mcp" => for _ in 0..2_000_000 {
            let method = black_box("tools/call");
            match lane {
                Lane::Hand => { black_box(hand::mcp_reply(method, true, true, false, false)); }
                #[cfg(not(hand_only))]
                Lane::Pruv => { black_box(solution::mcp_reply(method, true, true, false, false)); }
            }
        },
        "reuse" => for i in 0..2_000_000 {
            black_box(dispatch!(lane, reusable(false, false, false, false, black_box(i % 2 == 0), false, false)));
        },
        _ => panic!("unknown perf cell {cell}"),
    }
    println!("{}", start.elapsed().as_nanos());
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = match args.next().as_deref() {
        Some("hand") => Lane::Hand,
        #[cfg(not(hand_only))]
        Some("pruv") => Lane::Pruv,
        _ => panic!("expected lane"),
    };
    if let Some(cell) = args.next() { return perf(lane, &cell); }
    let mut input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    while let Some(op) = field(&mut input) {
        let fields = run(lane, &op, &mut input);
        writeln!(output, "{}", fields.len()).unwrap();
        for value in fields {
            writeln!(output, "{}", value.len()).unwrap();
            output.write_all(value.as_bytes()).unwrap();
        }
    }
}
