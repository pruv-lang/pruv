#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;
#[cfg(hand_only)]
use hand as pruv;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn decode(word: &str) -> String {
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(out: &mut impl Write, value: &[u8]) {
    if value.is_empty() { write!(out, "-").unwrap(); }
    for byte in value { write!(out, "{byte:02x}").unwrap(); }
}

macro_rules! pair {
    ($name:ident($($arg:expr),*)) => {
        (hand::$name($($arg),*), pruv::$name($($arg),*))
    };
}

trait OutputBytes {
    fn output_bytes(&self) -> &[u8];
}

impl OutputBytes for String {
    fn output_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl OutputBytes for pruv::pruv_owned::PruvText {
    fn output_bytes(&self) -> &[u8] { self.as_slice() }
}

// Feed the chunks through term_plain, carrying the state with term_state; returns `<text hex>:<mode><skip>`.
macro_rules! walk {
    ($m:ident, $parts:expr) => {{
        let mut state = $m::AnsState { mode: $m::Mode::Plain, skip_lf: false };
        let mut text = Vec::new();
        for part in $parts {
            text.extend_from_slice($m::term_plain(state, part).output_bytes());
            state = $m::term_state(state, part);
        }
        let mode = match state.mode {
            $m::Mode::Plain => 0, $m::Mode::Esc => 1, $m::Mode::EscInter => 2, $m::Mode::Csi => 3,
            $m::Mode::CtrlString => 4, $m::Mode::CtrlStringEsc => 5,
        };
        let mut line = Vec::new();
        encode(&mut line, &text);
        write!(&mut line, ":{mode}{}", state.skip_lf as u8).unwrap();
        String::from_utf8(line).unwrap()
    }};
}

fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let op = words.next().unwrap();
        if op == "walk" {
            let parts: Vec<String> = words.map(decode).collect();
            writeln!(&mut out, "{}|{}", walk!(hand, &parts), walk!(pruv, &parts)).unwrap();
            continue;
        }
        let text = decode(words.next().unwrap());
        let (hand, pruv) = match op {
            "strip" => pair!(strip_decoration(&text)),
            "trim" => pair!(trim_utf16_tail(&text)),
            "bound" => {
                let piece = decode(words.next().unwrap());
                pair!(bounded_tail(&text, &piece))
            }
            "lines" => {
                let count = words.next().unwrap().parse::<u64>().unwrap() as usize;
                pair!(last_lines(&text, count))
            }
            "sanitize" => pair!(sanitize_display(&text)),
            _ => panic!("Unknown operation {op}"),
        };
        assert!(words.next().is_none());
        encode(&mut out, hand.output_bytes());
        write!(&mut out, "|").unwrap();
        encode(&mut out, pruv.output_bytes());
        writeln!(&mut out).unwrap();
    }
}

// One lane per process, so run.py can read its max RSS.
fn time(lane: &str, calls: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let rounds = 3;
    let mut times = Vec::with_capacity(rounds);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let mut sum = 0;
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(f()); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    times.sort_unstable();
    println!("{{\"lane\":\"{lane}\",\"median_ns\":{},\"allocs\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}", times[rounds / 2]);
}

macro_rules! perf_lane {
    ($m:ident, $lane:expr, $cell:expr, $calls:expr) => {{
        match $cell {
            "sanitize_display" => {
                let text = "\x1b[32m✓ progress 한🙂\r\x1b]title\x07\n🚀 done\n".repeat(256);
                time($lane, $calls, &|| $m::sanitize_display(black_box(&text)).output_bytes().len() as u64);
            }
            "trim_utf16_tail" => {
                let text = "progress 한🙂\n".repeat(16_384);
                time($lane, $calls, &|| $m::trim_utf16_tail(black_box(&text)).output_bytes().len() as u64);
            }
            "last_lines" => {
                let text = "progress 한🙂\n".repeat(16_384) + &"\n".repeat(4096);
                time($lane, $calls, &|| $m::last_lines(black_box(&text), black_box(8)).output_bytes().len() as u64);
            }
            "term_state" => {
                let unit = "\x1b[32mok 한🙂\r\n\x1b]title\x1b\\ \x1b(B\u{9b}1m plain text\t\x07";
                let text = unit.repeat((1 << 20) / unit.len());
                time($lane, $calls, &|| {
                    let s = $m::term_state(black_box($m::AnsState { mode: $m::Mode::Plain, skip_lf: false }), black_box(&text));
                    (s.mode == $m::Mode::Plain) as u64 + 2 * s.skip_lf as u64
                });
            }
            other => panic!("Unknown perf cell {other}"),
        }
    }};
}

fn perf(cell: &str, lane: &str, calls: usize) {
    match lane {
        "hand" => perf_lane!(hand, "hand", cell, calls),
        "pruv" => perf_lane!(pruv, "pruv", cell, calls),
        other => panic!("Unknown lane {other}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(),
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        other => panic!("Unknown mode {other}"),
    }
}
