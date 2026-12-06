#![allow(dead_code)]

#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Words<'a>(std::str::SplitAsciiWhitespace<'a>);

impl<'a> Words<'a> {
    fn number(&mut self) -> i64 {
        self.0.next().expect("missing case token").parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }
}

const PLUGIN_TRUE: [bool; 12] = [false, false, true, true, true, true, false, false, true, false, false, false];

fn len_of(shape: i64) -> i64 {
    match shape { 1 => 0, 2 => 1, _ => -1 }
}

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len() / 2).map(|i| u8::from_str_radix(&t[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut w = Words($line.split_ascii_whitespace());
        let tag = w.0.next().unwrap();
        let output = match tag {
            "H" => {
                let body = w.number();
                let hooks = w.number();
                let hooks_list = w.number();
                let body_list = w.number();
                u8::from($lane::declares_end(body == 4, hooks == 4, len_of(hooks_list), len_of(body_list))).to_string()
            }
            "E" => {
                let nums: Vec<i64> = w.0.by_ref().map(|t| t.parse().unwrap()).collect();
                let ids: Vec<String> = nums.chunks(2).map(|c| format!("p{}", c[0])).collect();
                let ons: Vec<i64> = nums.chunks(2).map(|c| c[1]).collect();
                let out = $lane::enabled_order(&ids, &ons);
                let out = out.as_slice();
                let members: Vec<String> = (0..5).filter(|j| out.iter().any(|&k| ids[k as usize] == format!("p{j}"))).map(|j| j.to_string()).collect();
                format!("{}|{}", members.join(","), u8::from(!out.is_empty()))
            }
            "P" => {
                let win32 = w.flag();
                let path = unhex(w.0.next().unwrap());
                u8::from($lane::install_path_ok(&path, win32)).to_string()
            }
            "M" => $lane::managed_kind(w.number()).to_string(),
            "V" => {
                let settings_err = w.flag();
                let disable_all = w.flag();
                let any_declares = w.flag();
                let scenario = w.number() as usize;
                u8::from($lane::hook_verdict(settings_err, disable_all, any_declares, PLUGIN_TRUE[scenario])).to_string()
            }
            tag => panic!("unknown case {tag}"),
        };
        output
    }};
}

fn measure(call: &impl Fn() -> u64) -> (u128, u64, u64) {
    let before = ALLOCS.load(Ordering::Relaxed);
    let start = Instant::now();
    let sum = black_box(call());
    let elapsed = start.elapsed().as_nanos();
    (elapsed, ALLOCS.load(Ordering::Relaxed) - before, sum)
}

fn perf(name: &str, rounds: usize, hand: impl Fn() -> u64, pruv: impl Fn() -> u64) {
    let mut samples = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    for round in 0..rounds {
        let mut sums = [0u64; 2];
        for lane in [round % 2, 1 - round % 2] {
            let sample = if lane == 0 { measure(&hand) } else { measure(&pruv) };
            sums[lane] = sample.2;
            samples[lane].push((sample.0, sample.1));
        }
        assert_eq!(sums[0], sums[1], "{name} differs in round {round}");
    }
    for (lane, samples) in ["hand", "pruv"].into_iter().zip(samples.iter_mut()) {
        samples.sort_unstable();
        let lo = samples.iter().map(|sample| sample.1).min().unwrap();
        let hi = samples.iter().map(|sample| sample.1).max().unwrap();
        let low_ns = samples[(rounds - 1) / 2].0;
        let high_ns = samples[rounds / 2].0;
        println!("{name} {lane} {} {lo} {hi}", (low_ns + high_ns) / 2);
    }
}

#[cfg(not(hand_only))]
fn run_perf(rounds: usize, cell: &str) {
    assert_eq!(cell, "M");
    // install_path_ok over long paths (L cell, `str` entry param)
    let long: Vec<String> = (0..8).map(|k| {
        let mut p = if k % 2 == 0 { "/".to_string() } else { "C:\\".to_string() };
        p.push_str(&"x".repeat(1 << 20));
        p
    }).collect();
    perf("path_long", rounds, || {
        let mut sum = 0u64;
        for i in 0..20_000usize {
            sum = sum.wrapping_mul(31).wrapping_add(hand::install_path_ok(black_box(&long[i % 8]), i & 1 == 0) as u64);
        }
        sum
    }, || {
        let mut sum = 0u64;
        for i in 0..20_000usize {
            sum = sum.wrapping_mul(31).wrapping_add(sol::install_path_ok(black_box(&long[i % 8]), i & 1 == 0) as u64);
        }
        sum
    });
    // enabled_order over generated toggle lists (M cell): 2000 settings over 40 plugin ids
    let ids: Vec<String> = {
        let mut seed = 0x9e3779b97f4a7c15u64;
        (0..2000).map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            format!("plugin-{}@market", (seed >> 20) % 40)
        }).collect()
    };
    let ons: Vec<i64> = (0..2000u64).map(|i| ((i * 7 + i / 3) % 3) as i64).collect();
    perf("order_m", rounds, || {
        let mut sum = 0u64;
        for _ in 0..200 {
            let out = hand::enabled_order(black_box(&ids), black_box(&ons));
            sum = out.as_slice().iter().fold(sum, |s, &k| s.wrapping_mul(31).wrapping_add(k as u64));
        }
        sum
    }, || {
        let mut sum = 0u64;
        for _ in 0..200 {
            let out = sol::enabled_order(black_box(&ids), black_box(&ons));
            sum = out.as_slice().iter().fold(sum, |s, &k| s.wrapping_mul(31).wrapping_add(k as u64));
        }
        sum
    });
    // the tiny verdict entries (smoke only)
    perf("verdict_tiny", rounds, || {
        let mut sum = 0u64;
        for i in 0..1_000_000u32 {
            let i = black_box(i);
            sum = sum.wrapping_mul(31).wrapping_add(hand::hook_verdict(i & 1 != 0, i & 2 != 0, i & 4 != 0, i & 8 != 0) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(hand::declares_end(i & 1 != 0, i & 2 != 0, (i % 3) as i64 - 1, (i % 5) as i64 - 1) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(hand::managed_kind((i % 5) as i64) as u64);
        }
        sum
    }, || {
        let mut sum = 0u64;
        for i in 0..1_000_000u32 {
            let i = black_box(i);
            sum = sum.wrapping_mul(31).wrapping_add(sol::hook_verdict(i & 1 != 0, i & 2 != 0, i & 4 != 0, i & 8 != 0) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(sol::declares_end(i & 1 != 0, i & 2 != 0, (i % 3) as i64 - 1, (i % 5) as i64 - 1) as u64);
            sum = sum.wrapping_mul(31).wrapping_add(sol::managed_kind((i % 5) as i64) as u64);
        }
        sum
    });
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                #[cfg(hand_only)]
                println!("{}", case!(hand, line));
                #[cfg(not(hand_only))]
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        #[cfg(not(hand_only))]
        "perf" => run_perf(args[2].parse().unwrap(), &args[3]),
        mode => panic!("unknown mode {mode}"),
    }
}
