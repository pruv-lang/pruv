#![allow(dead_code, unused_imports)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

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
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(p, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn number<'a>(words: &mut impl Iterator<Item = &'a str>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

/// Returns "hand|pruv" (or only hand under hand_only) for one case line.
fn run(line: &str) -> String {
    let mut words = line.split_whitespace();
    let kind = words.next().unwrap();
    macro_rules! both {
        ($call:ident($($arg:expr),* $(,)?)) => {{
            let h = hand::$call($($arg),*) as i64;
            #[cfg(hand_only)]
            let result = h.to_string();
            #[cfg(not(hand_only))]
            let result = {
                let p = pruv::$call($($arg),*) as i64;
                format!("{h}|{p}")
            };
            result
        }};
    }
    match kind {
        "K" => match number(&mut words) {
            0 => both!(title_max()),
            1 => both!(excerpt_max()),
            index => panic!("bad constant index {index}"),
        },
        "D" => {
            let [has, known, cd] = std::array::from_fn(|_| number(&mut words));
            both!(next_depth(has != 0, known != 0, cd))
        }
        "P" => {
            let [has, hasroot] = std::array::from_fn(|_| number(&mut words));
            both!(root_pick(has != 0, hasroot != 0))
        }
        "L" => {
            let [has, depth, md, rc, mr, hc, mh] = std::array::from_fn(|_| number(&mut words));
            both!(chain_limit(has != 0, depth, md, rc, mr, hc, mh))
        }
        "V" => {
            let [limit, md, mr, mh] = std::array::from_fn(|_| number(&mut words));
            both!(limit_value(limit, md, mr, mh))
        }
        "U" => {
            let text = decode(words.next().unwrap());
            let max = number(&mut words);
            both!(cut_units(&text, max))
        }
        "S" => {
            let text = decode(words.next().unwrap());
            both!(is_secret(&text))
        }
        "W" => {
            let stored = decode(words.next().unwrap());
            let given = decode(words.next().unwrap());
            both!(webhook_precheck(&stored, &given))
        }
        "T" => {
            let text = decode(words.next().unwrap());
            both!(secret_lines(&text))
        }
        _ => panic!("bad case kind {kind}"),
    }
}

fn cases() {
    for line in io::stdin().lock().lines() {
        println!("{}", run(&line.unwrap()));
    }
}

fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> (u128, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        black_box(f());
    }
    (start.elapsed().as_nanos(), ALLOCS.load(Ordering::Relaxed) - before)
}

#[cfg(not(hand_only))]
fn perf(cell: &str, rounds: usize, reps: usize) {
    let mixed = "aé한😀abcdef".repeat(4096);
    let valid = "0123456789abcdef".repeat(4);
    let near_miss = format!("{}g", &valid[..63]);
    let mut lines = String::new();
    for i in 0..20_000 {
        lines.push_str(match i % 4 {
            0 | 1 => &valid,
            2 => &near_miss,
            _ => "short",
        });
        lines.push('\n');
    }
    let ring = [
        (true, 3, 2, 4, 4, 9, 9),
        (true, 2, 2, 4, 4, 9, 9),
        (false, 2, 2, 4, 4, 9, 9),
        (true, 2, 2, 3, 4, 8, 9),
    ];
    let (batches, calls_per_batch) = match cell {
        "cut_units_L" => {
            assert_eq!(hand::cut_units(&mixed, 20_000), pruv::cut_units(&mixed, 20_000));
            (reps, 1)
        }
        "secret_lines_L" => {
            assert_eq!(hand::secret_lines(&lines), pruv::secret_lines(&lines));
            (1, 1)
        }
        "chain_limit_tiny" => {
            for &(has, d, md, rc, mr, hc, mh) in &ring {
                assert_eq!(
                    hand::chain_limit(has, d, md, rc, mr, hc, mh),
                    pruv::chain_limit(has, d, md, rc, mr, hc, mh),
                );
            }
            (reps * 100, ring.len())
        }
        _ => panic!("bad perf cell {cell}"),
    };
    let calls = (batches * calls_per_batch) as f64;

    macro_rules! lane_run {
        ($lane:ident) => {
            match cell {
                "cut_units_L" => measure(batches, || {
                    let (text, max) = black_box((mixed.as_str(), 20_000));
                    $lane::cut_units(text, max)
                }),
                "secret_lines_L" => measure(batches, || {
                    $lane::secret_lines(black_box(lines.as_str()))
                }),
                "chain_limit_tiny" => measure(batches, || {
                    let mut sum = 0;
                    for &(has, d, md, rc, mr, hc, mh) in black_box(&ring) {
                        sum += $lane::chain_limit(has, d, md, rc, mr, hc, mh);
                    }
                    sum
                }),
                _ => unreachable!(),
            }
        };
    }
    for round in 0..rounds {
        let (h, p);
        if round % 2 == 0 {
            h = lane_run!(hand);
            p = lane_run!(pruv);
        } else {
            p = lane_run!(pruv);
            h = lane_run!(hand);
        }
        for (lane, (ns, allocs)) in [("hand", h), ("pruv", p)] {
            println!("{cell} {lane} {} {}", ns as f64 / calls, allocs as f64 / calls);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => cases(),
        #[cfg(not(hand_only))]
        Some("perf") => perf(&args[2], args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases | perf <cell> <rounds> <reps>"),
    }
}
