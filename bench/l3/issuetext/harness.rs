#[path = "hand/issuetext.rs"]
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

fn timed<T>(repeats: usize, mut call: impl FnMut() -> T) -> T {
    if repeats == 0 { return call(); }
    let allocs = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..repeats {
        black_box(call());
    }
    let value = black_box(call());
    let ns = start.elapsed().as_secs_f64() * 1e9 / repeats as f64;
    let allocations = (ALLOCS.load(Relaxed) - allocs) as f64 / repeats as f64;
    eprintln!("{ns} {allocations}");
    value
}

macro_rules! dispatch {
    ($lane:ident, $input:ident, $repeats:ident) => {{
        let op = $input.next().unwrap();
        match op {
            "status_code" => {
                let status = number(&mut $input);
                timed($repeats, || $lane::status_code(black_box(status))).to_string()
            }
            "linear_error_code" => {
                let status = number(&mut $input);
                let kind = text(&mut $input);
                $lane::linear_error_code(status, &kind).to_string()
            }
            "tenant_ok" => {
                let status = number(&mut $input);
                let valid = flag(&mut $input);
                u8::from($lane::tenant_ok(status, valid)).to_string()
            }
            "tenant_clean" => {
                let status = number(&mut $input);
                let raw = text(&mut $input);
                let cloud_id = $lane::clean_str(&raw, 80);
                let cloud_id = std::str::from_utf8(cloud_id.bytes()).unwrap();
                u8::from($lane::tenant_ok(status, $lane::cloud_id_ok(cloud_id))).to_string()
            }
            _ => {
                let s = text(&mut $input);
                let s: &str = &s;
                match op {
                    "clean_str" => {
                        let max = number(&mut $input);
                        hex(timed($repeats, || $lane::clean_str(black_box(s), black_box(max))).bytes())
                    }
                    "cut_text" => {
                        let max = number(&mut $input);
                        hex(timed($repeats, || $lane::cut_text(black_box(s), black_box(max))).bytes())
                    }
                    "jira_quote" => hex(timed($repeats, || $lane::jira_quote(black_box(s))).bytes()),
                    "slice_units" => hex($lane::slice_units(s, number(&mut $input)).bytes()),
                    "cut_truncated" => u8::from($lane::cut_truncated(s, number(&mut $input))).to_string(),
                    "search_query" => hex($lane::search_query(s).bytes()),
                    "jql" => hex($lane::jql(s).bytes()),
                    "linear_key_ok" => u8::from($lane::linear_key_ok(s)).to_string(),
                    "jira_key_ok" => u8::from($lane::jira_key_ok(s)).to_string(),
                    "token_stamp_ok" => u8::from($lane::token_stamp_ok(s)).to_string(),
                    "email_ok" => u8::from($lane::email_ok(s)).to_string(),
                    "api_base_ok" => u8::from($lane::api_base_ok(s)).to_string(),
                    "cloud_id_ok" => u8::from($lane::cloud_id_ok(s)).to_string(),
                    _ => panic!("unknown operation {op}"),
                }
            }
        }
    }};
}

fn execute(line: &str, lane: &str, repeats: usize) -> String {
    let mut input = line.split_whitespace();
    let value = match lane {
        "hand" => dispatch!(hand, input, repeats),
        "pruv" => dispatch!(solution, input, repeats),
        _ => panic!("unknown lane {lane}"),
    };
    assert!(input.next().is_none(), "extra words");
    value
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let repeats = args.get(2).map_or(0, |v| v.parse().unwrap());
    for line in io::stdin().lock().lines() {
        println!("{}", execute(&line.unwrap(), &args[1], repeats));
    }
}
