#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Packets live here only. A raw origin is the text a frame reports plus the host fact
// `new URL(raw).origin === raw`; own_origin turns each into the origin the Rust entries take.
struct Raw {
    text: String,
    same: bool,
}

fn read_raws<'a>(fields: &mut impl Iterator<Item = &'a str>, n: usize) -> Vec<Raw> {
    (0..n)
        .map(|_| {
            // The text token carries a leading 's' so an empty origin survives the tab split.
            let text = fields.next().unwrap()[1..].to_owned();
            Raw { text, same: fields.next().unwrap() == "1" }
        })
        .collect()
}

// rs/rust returns String; rs/llvm returns PruvOwned<u8>.
#[cfg(not(pruv_llvm))]
fn sol_text(s: String) -> String {
    s
}
#[cfg(pruv_llvm)]
fn sol_text(s: sol::pruv_owned::PruvOwned<u8>) -> String {
    s.into_string().unwrap()
}

fn hand_list(raws: &[Raw]) -> Vec<String> {
    raws.iter().map(|r| hand::own_origin(&r.text, r.same)).collect()
}

fn sol_list(raws: &[Raw]) -> Vec<String> {
    raws.iter().map(|r| sol_text(sol::own_origin(&r.text, r.same))).collect()
}

fn escape(key: &str) -> String {
    key.replace('\n', "\\n")
}

fn check_line(line: &str) -> (String, String) {
    let mut fields = line.split('\t');
    let result = match fields.next().unwrap() {
        "C" => {
            let text = &fields.next().unwrap()[1..];
            let same = fields.next().unwrap() == "1";
            (u8::from(hand::concrete(text, same)).to_string(), u8::from(sol::concrete(text, same)).to_string())
        }
        "W" => {
            let text = &fields.next().unwrap()[1..];
            let same = fields.next().unwrap() == "1";
            (hand::own_origin(text, same), sol_text(sol::own_origin(text, same)))
        }
        op @ ("O" | "S") => {
            let n: usize = fields.next().unwrap().parse().unwrap();
            let raws = read_raws(&mut fields, n);
            let (hl, sl) = (hand_list(&raws), sol_list(&raws));
            let (h, s) = (hand::origins_in(&hl), sol::origins_in(&sl));
            if op == "O" {
                (h.join("|"), s.join("|"))
            } else {
                (escape(&hand::sync_key(&h)), escape(&sol_text(sol::sync_key(&s))))
            }
        }
        "R" => {
            let at: u64 = fields.next().unwrap().parse().unwrap();
            let count: u32 = fields.next().unwrap().parse().unwrap();
            let now: u64 = fields.next().unwrap().parse().unwrap();
            let h = hand::allowed_rate(at, count, now);
            let s = sol::allowed_rate(at, count, now);
            (
                format!("{},{},{}", u8::from(h.allowed), h.at, h.count),
                format!("{},{},{}", u8::from(s.allowed), s.at, s.count),
            )
        }
        op => panic!("unknown case {op}"),
    };
    assert!(fields.next().is_none());
    result
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}

// Own origins of a context list: a mix of storable origins (with repeats, unsorted), other schemes and blanks.
fn origin_lists() -> Vec<Vec<String>> {
    let hosts = ["a.example", "b.example", "zeta.test", "alpha.test", "localhost", "10.0.0.7", "[::1]", "m.example"];
    (0..65)
        .map(|n| {
            (0..n)
                .map(|i| {
                    let k = (i * 7 + n) % 11;
                    let host = hosts[(i * 5 + n) % hosts.len()];
                    match k {
                        0 => String::new(),
                        1 => format!("ftp://{host}"),
                        2 | 3 => format!("http://{host}:{}", 3000 + (i * 3) % 4),
                        _ => format!("https://{host}"),
                    }
                })
                .collect()
        })
        .collect()
}

fn texts(list: &[String]) -> u64 {
    list.iter().map(|s| s.len() as u64 + 1).sum()
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    let hand_lane = lane == "hand";
    match cell {
        "origins_in" => {
            let lists = origin_lists();
            if hand_lane {
                measure(rounds, 100_000, |i| {
                    let found = hand::origins_in(black_box(&lists[i % 65]));
                    texts(&found)
                })
            } else {
                measure(rounds, 100_000, |i| {
                    let found = sol::origins_in(black_box(&lists[i % 65]));
                    texts(&found)
                })
            }
        }
        "sync_key" => {
            let lists: Vec<Vec<String>> = origin_lists().iter().map(|l| hand::origins_in(l)).collect();
            if hand_lane {
                measure(rounds, 100_000, |i| hand::sync_key(black_box(&lists[i % 65])).len() as u64)
            } else {
                measure(rounds, 100_000, |i| sol_text(sol::sync_key(black_box(&lists[i % 65]))).len() as u64)
            }
        }
        "allowed_rate" => {
            if hand_lane {
                measure(rounds, 1_000_000, |i| {
                    let step = hand::allowed_rate((i as u64 >> 3) * 700, (i % 8) as u32, i as u64 * 100);
                    step.at ^ u64::from(step.count) ^ u64::from(step.allowed)
                })
            } else {
                measure(rounds, 1_000_000, |i| {
                    let step = sol::allowed_rate((i as u64 >> 3) * 700, (i % 8) as u32, i as u64 * 100);
                    step.at ^ u64::from(step.count) ^ u64::from(step.allowed)
                })
            }
        }
        "concrete" => {
            let texts: Vec<String> = origin_lists().into_iter().last().unwrap();
            let texts: Vec<String> = texts.into_iter().chain(["null".to_owned(), "nul".to_owned()]).collect();
            let n = texts.len();
            if hand_lane {
                measure(rounds, 1_000_000, |i| u64::from(hand::concrete(black_box(&texts[i % n]), i % 5 != 0)))
            } else {
                measure(rounds, 1_000_000, |i| u64::from(sol::concrete(black_box(&texts[i % n]), i % 5 != 0)))
            }
        }
        _ => panic!("unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check_line(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
