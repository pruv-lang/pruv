#[path = "hand/taskportable.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn unhex(word: &str) -> String {
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn names(word: &str) -> Vec<String> {
    let items = word.strip_prefix('v').unwrap();
    if items.is_empty() { Vec::new() } else { items.split(',').map(unhex).collect() }
}

fn csv(items: impl IntoIterator<Item = i64>) -> String {
    items.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

macro_rules! case {
    ($lane:ident, $input:expr) => {{
        let words: Vec<_> = $input.split_whitespace().collect();
        let number = |i: usize| words[i].parse::<i64>().unwrap();
        let flag = |i: usize| number(i) != 0;
        let trigger = |i| $lane::portable_trigger(number(i), flag(i + 1),
            &unhex(words[i + 2]), flag(i + 3), flag(i + 4));
        match words[0] {
            "K" => $lane::need_code(&unhex(words[1])).to_string(),
            "N" => csv($lane::needs_list(&names(words[2]), number(1)).as_slice().iter().copied()),
            "T" => {
                let plan = trigger(1);
                csv([plan.needs, plan.use_link as i64])
            }
            "S" => $lane::script_mask(&unhex(words[1]), &unhex(words[2]), flag(3)).to_string(),
            "M" => $lane::definition_mask(flag(1), flag(2), flag(3), flag(4), flag(5),
                flag(6), flag(7), flag(8), flag(9), flag(10)).to_string(),
            "D" => {
                let plan = $lane::portable_definition(number(1), &unhex(words[2]), flag(3));
                csv([plan.keep, plan.needs, plan.chat_same as i64])
            }
            "A" => {
                let plan = $lane::portable_action(flag(1), flag(2));
                csv([plan.needs, plan.deliver])
            }
            "C" => {
                let definition = $lane::portable_definition(number(1), &unhex(words[2]), flag(3));
                let script = $lane::script_mask(&unhex(words[4]), &unhex(words[5]), true);
                let on = trigger(6);
                let action = $lane::portable_action(true, flag(11));
                let needs = $lane::needs_list(&names(words[12]), definition.needs | on.needs | action.needs);
                csv([definition.keep, definition.chat_same as i64, script, on.use_link as i64,
                    action.deliver].into_iter().chain(needs.as_slice().iter().copied()))
            }
            entry => panic!("unknown entry {entry}"),
        }
    }};
}

fn measure(iterations: usize, mut run: impl FnMut() -> u64) {
    let mut checksum = 0u64;
    let allocations = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(black_box(run()));
    }
    let ns = start.elapsed().as_nanos() as f64 / iterations as f64;
    let allocs = (ALLOCS.load(Ordering::Relaxed) - allocations) as f64 / iterations as f64;
    println!("{ns} {allocs} {checksum}");
}

macro_rules! time_lane {
    ($lane:ident, $cell:expr, $iterations:expr) => {
        match $cell {
            "needs-L" => {
                let carried: Vec<String> = (0..2000).map(|i| format!("carried-{}", i % 40)).collect();
                measure($iterations, || {
                    let out = $lane::needs_list(black_box(&carried), black_box(21));
                    black_box(out.as_slice()).iter().fold(0u64, |sum, item|
                        sum.wrapping_mul(31).wrapping_add(*item as u64))
                });
            }
            "trigger-tiny" => measure($iterations, || {
                let (source, session, id, found, cwd) = black_box((1, false, "task", true, false));
                let plan = $lane::portable_trigger(source, session, id, found, cwd);
                (plan.needs * 2 + plan.use_link as i64) as u64
            }),
            "defmask-tiny" => measure($iterations, || {
                let [a, b, c, d, e, f, g, h, i, j] =
                    black_box([true, true, false, true, false, false, true, false, true, false]);
                $lane::definition_mask(a, b, c, d, e, f, g, h, i, j) as u64
            }),
            entry => panic!("unknown performance cell {entry}"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let lane = args[1].as_str();
    if let Some(cell) = args.get(2) {
        let iterations = args[3].parse().unwrap();
        match lane {
            "hand" => time_lane!(hand, cell.as_str(), iterations),
            #[cfg(not(hand_only))]
            "pruv" => time_lane!(solution, cell.as_str(), iterations),
            _ => panic!("unknown lane {lane}"),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let result = match lane {
            "hand" => case!(hand, line),
            #[cfg(not(hand_only))]
            "pruv" => case!(solution, line),
            _ => panic!("unknown lane {lane}"),
        };
        println!("{result}");
    }
}
