#[path = "hand/browserquote.rs"]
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

fn list(input: &mut SplitWhitespace<'_>) -> Vec<String> {
    let count: usize = input.next().unwrap().parse().unwrap();
    (0..count).map(|_| text(input)).collect()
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
            "one" => {
                let body = text(&mut $input);
                let value = timed($repeats, || $lane::one_line(
                    black_box(&body),
                ));
                hex(value.bytes())
            }
            "diag" => {
                let body = text(&mut $input);
                let value = timed($repeats, || $lane::diag_line(
                    black_box(&body),
                ));
                hex(value.bytes())
            }
            "quote" => {
                let head = text(&mut $input);
                let note = text(&mut $input);
                let lines = list(&mut $input);
                let value = timed($repeats, || $lane::browser_quote(
                    black_box(&head),
                    black_box(&note),
                    black_box(&lines),
                ));
                hex(value.bytes())
            }
            "pick" => {
                let head_pre = text(&mut $input);
                let head_post = text(&mut $input);
                let no_url = text(&mut $input);
                let url = text(&mut $input);
                let quote_note = text(&mut $input);
                let selector_pre = text(&mut $input);
                let selector_post = text(&mut $input);
                let selector = text(&mut $input);
                let tag_pre = text(&mut $input);
                let tag_post = text(&mut $input);
                let tag = text(&mut $input);
                let text_body = text(&mut $input);
                let component_pre = text(&mut $input);
                let component_post = text(&mut $input);
                let component = text(&mut $input);
                let source_pre = text(&mut $input);
                let source_post = text(&mut $input);
                let source = text(&mut $input);
                let size_line = text(&mut $input);
                let css_label = text(&mut $input);
                let names = list(&mut $input);
                let values = list(&mut $input);
                let html = text(&mut $input);
                let memo = text(&mut $input);
                let value = timed($repeats, || $lane::pick_block(
                    black_box(&head_pre),
                    black_box(&head_post),
                    black_box(&no_url),
                    black_box(&url),
                    black_box(&quote_note),
                    black_box(&selector_pre),
                    black_box(&selector_post),
                    black_box(&selector),
                    black_box(&tag_pre),
                    black_box(&tag_post),
                    black_box(&tag),
                    black_box(&text_body),
                    black_box(&component_pre),
                    black_box(&component_post),
                    black_box(&component),
                    black_box(&source_pre),
                    black_box(&source_post),
                    black_box(&source),
                    black_box(&size_line),
                    black_box(&css_label),
                    black_box(&names),
                    black_box(&values),
                    black_box(&html),
                    black_box(&memo),
                ));
                hex(value.bytes())
            }
            "picks" => {
                let blocks = list(&mut $input);
                let value = timed($repeats, || $lane::picks_text(
                    black_box(&blocks),
                ));
                hex(value.bytes())
            }
            "memo" => {
                let notes = list(&mut $input);
                let pre = text(&mut $input);
                let mid = text(&mut $input);
                let post = text(&mut $input);
                let value = timed($repeats, || $lane::pick_memo_lines(
                    black_box(&notes),
                    black_box(&pre),
                    black_box(&mid),
                    black_box(&post),
                ));
                hex(value.bytes())
            }
            "inline" => {
                let body = text(&mut $input);
                let url = text(&mut $input);
                let title = text(&mut $input);
                let from_pre = text(&mut $input);
                let from_post = text(&mut $input);
                let value = timed($repeats, || $lane::selection_inline(
                    black_box(&body),
                    black_box(&url),
                    black_box(&title),
                    black_box(&from_pre),
                    black_box(&from_post),
                ));
                hex(value.bytes())
            }
            "markdown" => {
                let head_line = text(&mut $input);
                let title_pre = text(&mut $input);
                let title_post = text(&mut $input);
                let no_title = text(&mut $input);
                let quote_note = text(&mut $input);
                let title = text(&mut $input);
                let body = text(&mut $input);
                let value = timed($repeats, || $lane::selection_markdown(
                    black_box(&head_line),
                    black_box(&title_pre),
                    black_box(&title_post),
                    black_box(&no_title),
                    black_box(&quote_note),
                    black_box(&title),
                    black_box(&body),
                ));
                hex(value.bytes())
            }
            "tail" => {
                let body = text(&mut $input);
                let value = timed($repeats, || $lane::console_tail(
                    black_box(&body),
                ));
                assert!(body.is_char_boundary(value.start));
                assert_eq!(body[..value.start].encode_utf16().count(), value.omitted);
                format!("{} {}", value.omitted, hex(body[value.start..].as_bytes()))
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
