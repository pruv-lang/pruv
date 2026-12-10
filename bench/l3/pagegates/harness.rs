#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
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
// call right before the timed loop: (allocations so far, live bytes), with the peak reset to the live bytes
fn mark() -> (usize, usize) {
    let live = LIVE.load(Relaxed);
    PEAK.store(live, Relaxed);
    (ALLOCS.load(Relaxed), live)
}

fn bytes(s: &str) -> Vec<u8> {
    if s == "-" { return Vec::new(); }
    s.as_bytes().chunks_exact(2).map(|pair| {
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
    }).collect()
}

fn string(s: &str) -> String { String::from_utf8(bytes(s)).unwrap() }

macro_rules! harness {
    ($module:ident, $api:ident) => {
        mod $module {
            use super::{black_box, bytes, mark, string, Instant, Relaxed, ALLOCS, PEAK};
            use crate::$api as api;

            fn tab(t: api::Tab) -> &'static str {
                match t {
                    api::Tab::First => "1", api::Tab::Second => "2", api::Tab::Third => "3", api::Tab::Fourth => "4",
                    api::Tab::Fifth => "5", api::Tab::Sixth => "6", api::Tab::Seventh => "7", api::Tab::Eighth => "8",
                    api::Tab::Last => "last",
                }
            }

            fn menu(name: &str) -> api::MenuItem {
                use api::MenuItem::*;
                match name {
                    "link-new-tab" => LinkNewTab, "link-copy" => LinkCopy, "image-save" => ImageSave,
                    "image-copy" => ImageCopy, "selection-copy" => SelectionCopy, "selection-to-chat" => SelectionToChat,
                    "back" => Back, "forward" => Forward, "reload" => Reload, "find" => Find, "inspect" => Inspect,
                    _ => panic!("menu item outside the union is the host's: {name}"),
                }
            }

            pub fn case(line: &str) -> String {
                let tokens: Vec<_> = line.split_ascii_whitespace().collect();
                let number = |i: usize| tokens[i].parse::<i64>().unwrap();
                let flag = |i: usize| tokens[i] == "1";
                match tokens[0] {
                    "key" => match api::table_action(&string(tokens[1]), &string(tokens[2]),
                        flag(3), flag(4), flag(5), flag(6), flag(7)) {
                        None => "null".into(),
                        Some(api::Action::SelectTab(t)) => format!("select-tab:{}", tab(t)),
                        Some(action) => format!("{action:?}"),
                    },
                    "owner" => {
                        let owner = api::remote_owner(&string(tokens[1]));
                        let raw = owner.as_str().as_bytes();
                        if raw.is_empty() { "-".into() }
                        else { raw.iter().map(|b| format!("{b:02x}")).collect() }
                    }
                    "menu" => u8::from(api::menu_hidden(menu(&string(tokens[1])))).to_string(),
                    "clip" => api::find_clip(number(1) as usize).to_string(),
                    "push" => {
                        let order: Vec<_> = if tokens[2] == "-" { Vec::new() } else {
                            tokens[2].split(',').map(|entry| {
                                let (id, count) = entry.split_once(':').unwrap();
                                api::PushedOwner { id: id.parse().unwrap(), count: count.parse().unwrap() }
                            }).collect()
                        };
                        let result = api::push_owner(&order, number(1) as usize);
                        result.as_slice().iter().map(|row| format!("{}:{}", row.id, row.count)).collect::<Vec<_>>().join(",")
                    }
                    "uuid" => u8::from(api::uuid_ok(&string(tokens[1]))).to_string(),
                    "large" => u8::from(api::large_file(number(1) as u64)).to_string(),
                    "dims" => u8::from(api::image_dims_ok(number(1), number(2), flag(3))).to_string(),
                    "png" => match api::png_dims(&bytes(tokens[1]), number(2) as u64) {
                        Ok(dimensions) => format!("{},{}", dimensions.width, dimensions.height),
                        Err(error) => format!("{error:?}"),
                    },
                    "output" => format!("{:?}", api::png_output(api::Dimensions {
                        width: number(1), height: number(2),
                    }, number(3), number(4), flag(5), flag(6), number(7) as u64)),
                    _ => panic!("unknown case: {line}"),
                }
            }

            pub fn perf(cell: &str) {
                let start;
                let before;
                match cell {
                    "table_action" => {
                        let events = [
                ("R", "", true, true, false, false, false),
                ("F5", "", true, false, false, false, false),
                ("R", "", true, true, false, false, true),
                ("F5", "", true, false, false, false, true),
                ("F5", "", false, false, true, false, false),
                ("L", "", true, true, false, false, false),
                ("[", "", true, true, false, false, false),
                ("ARROWLEFT", "", false, false, false, true, false),
                ("]", "", true, true, false, false, false),
                ("ARROWRIGHT", "", false, false, false, true, false),
                ("T", "", true, true, false, false, false),
                ("W", "", true, true, false, false, false),
                ("TAB", "", true, false, true, false, false),
                ("?", "BracketRight", true, true, false, false, true),
                ("TAB", "", true, false, true, false, true),
                ("?", "BracketLeft", true, true, false, false, true),
                ("?", "KeyI", true, true, false, true, false),
                ("I", "", false, false, true, false, true),
                ("F12", "", true, false, false, false, false),
                ("1", "Digit1", true, false, true, false, false),
                ("2", "Digit2", true, false, true, false, false),
                ("3", "Digit3", true, false, true, false, false),
                ("4", "Digit4", true, false, true, false, false),
                ("5", "Digit5", true, false, true, false, false),
                ("6", "Digit6", true, false, true, false, false),
                ("7", "Digit7", true, false, true, false, false),
                ("8", "Digit8", true, false, true, false, false),
                ("9", "Digit9", true, false, true, false, false),
                ("1", "Digit1", false, false, true, true, false),
                ("2", "Digit2", false, false, true, true, false),
                ("3", "Digit3", false, false, true, true, false),
                ("4", "Digit4", false, false, true, true, false),
                ("5", "Digit5", false, false, true, true, false),
                ("6", "Digit6", false, false, true, true, false),
                ("7", "Digit7", false, false, true, true, false),
                ("8", "Digit8", false, false, true, true, false),
                ("9", "Digit9", false, false, true, true, false),
                        ];
                        before = mark();
                        start = Instant::now();
                        for _ in 0..5000 {
                            for _ in 0..50 {
                                for &event in &events {
                                    let (key, code, mac, meta, ctrl, alt, shift) = black_box(event);
                                    black_box(api::table_action(key, code, mac, meta, ctrl, alt, shift));
                                }
                            }
                        }
                    }
                    "uuid_ok" => {
                        let inputs: Vec<_> = (0..1000).map(|i| format!(
                            "{:08x}-89aB-cDEF-0123-456789abcdef", i)).collect();
                        before = mark();
                        start = Instant::now();
                        for _ in 0..4000 {
                            for input in &inputs { black_box(api::uuid_ok(black_box(input))); }
                        }
                    }
                    "image_dims_ok" => {
                        before = mark();
                        start = Instant::now();
                        for i in 0..20000000 {
                            let (w, h, safe) = black_box((4096 + (i & 1), 4096, true));
                            black_box(api::image_dims_ok(w, h, safe));
                        }
                    }
                    "png_dims" => {
                        let png = bytes("89504e470d0a1a0a0000000d494844520000100000001000000000000000000000");
                        before = mark();
                        start = Instant::now();
                        for _ in 0..6000000 {
                            let (header, size) = black_box((png.as_slice(), 33));
                            let _ = black_box(api::png_dims(header, size));
                        }
                    }
                    "push_owner" => {
                        let order: Vec<_> = (0..32).map(|id| api::PushedOwner { id, count: id as u64 + 1 }).collect();
                        before = mark();
                        start = Instant::now();
                        for i in 0..2000000 {
                            black_box(api::push_owner(black_box(&order), black_box(i % 40)));
                        }
                    }
                    _ => panic!("unknown perf cell: {cell}"),
                }
                let ns = start.elapsed().as_nanos();
                println!("{ns} {} {}", ALLOCS.load(Relaxed) - before.0, PEAK.load(Relaxed) - before.1);
            }
        }
    };
}

harness!(baseline, hand);
harness!(candidate, solution);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() > 1 {
        match args[1].as_str() {
            "hand" => baseline::perf(&args[2]),
            "pruv" => candidate::perf(&args[2]),
            _ => panic!("unknown lane"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", baseline::case(&line), candidate::case(&line));
    }
}
