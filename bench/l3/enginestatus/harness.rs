#[path = "hand/enginestatus.rs"]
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

fn scalar<T: std::str::FromStr>(input: &mut SplitWhitespace<'_>) -> T
where
    T::Err: std::fmt::Debug,
{
    input.next().unwrap().parse().unwrap()
}

fn timed<T>(repeats: usize, mut call: impl FnMut() -> T) -> T {
    if repeats == 0 {
        return call();
    }
    let start = Instant::now();
    let allocs = ALLOCS.load(Relaxed);
    for _ in 1..repeats {
        black_box(call());
    }
    let value = black_box(call());
    let allocations = ALLOCS.load(Relaxed) - allocs;
    let elapsed = start.elapsed().as_secs_f64();
    eprintln!("{} {}", elapsed * 1e9 / repeats as f64, allocations as f64 / repeats as f64);
    value
}

macro_rules! dispatch {
    ($lane:ident, $input:ident, $repeats:ident, $op:ident) => {{
        match $op {
            "badge_kind" => $lane::badge_kind(scalar(&mut $input)).to_string(),
            "badge_code" => $lane::badge_code(scalar(&mut $input)).to_string(),
            "engine_wide" => $lane::engine_wide(scalar(&mut $input)).to_string(),
            "installing_label" => $lane::installing_label(scalar(&mut $input), scalar(&mut $input)).to_string(),
            "engine_state_label" => $lane::engine_state_label(scalar(&mut $input), scalar(&mut $input), scalar(&mut $input), scalar(&mut $input)).to_string(),
            "engine_badge" => $lane::engine_badge(scalar(&mut $input), scalar(&mut $input), scalar(&mut $input), scalar(&mut $input)).to_string(),
            "detail_code" => $lane::detail_code(scalar(&mut $input), scalar(&mut $input), scalar(&mut $input)).to_string(),
            "locate_flags" => $lane::locate_flags(scalar(&mut $input), scalar(&mut $input), scalar(&mut $input), scalar(&mut $input), scalar(&mut $input), scalar(&mut $input)).to_string(),
            "result_wire_key" => $lane::result_wire_key(scalar(&mut $input)).to_string(),
            "line_plan" => $lane::line_plan(scalar(&mut $input)).to_string(),
            "more_line" => hex($lane::more_line().bytes()),
            "result_line" => {
                let path = text(&mut $input);
                let outcome = scalar(&mut $input);
                let value = timed($repeats, || $lane::result_line(black_box(&path), black_box(outcome)));
                hex(value.bytes())
            }
            "interpreter_missing" => {
                let body = text(&mut $input);
                timed($repeats, || $lane::interpreter_missing(black_box(&body))).to_string()
            }
            _ => panic!("unknown operation: {}", $op),
        }
    }};
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let repeats = args.next().map_or(0, |n| n.parse().unwrap());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = line.split_whitespace();
        let op = input.next().unwrap();
        let result = match lane.as_str() {
            "hand" => dispatch!(hand, input, repeats, op),
            "pruv" => dispatch!(solution, input, repeats, op),
            _ => panic!("unknown lane: {lane}"),
        };
        assert!(input.next().is_none(), "extra input");
        println!("{result}");
    }
}
