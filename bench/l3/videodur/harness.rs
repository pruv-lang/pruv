#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(p, layout, size)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn bytes(hex: &str) -> Vec<u8> {
    if hex == "-" { return Vec::new(); }
    (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn read(data: &[u8], position: i64, length: i64) -> Option<&[u8]> {
    if length == 0 { return Some(&[]); }
    let start = usize::try_from(position).ok()?;
    let length = usize::try_from(length).ok()?;
    data.get(start..start.checked_add(length)?)
}

macro_rules! driver {
    ($name:ident, $lane:ident) => {
        fn $name(path: &str, windows: bool, file_size: i64, data: &[u8]) -> Option<i64> {
            if !$lane::read_gate(path, windows, file_size) { return None; }
            let mut position = 0;
            for count in 0..64 {
                let len = $lane::head_len(position, file_size);
                let head = $lane::box_head(read(data, position, len)?, position, file_size);
                let step = $lane::top_step(
                    position, file_size, count, head.status, head.kind, head.size, head.header,
                );
                match step.action {
                    0 => return None,
                    1 => position = step.position,
                    2 => {
                        let mut child = step.position;
                        let end = step.extra;
                        for inner in 0..64 {
                            let len = $lane::head_len(child, end);
                            let head = $lane::box_head(read(data, child, len)?, child, end);
                            let step = $lane::child_step(
                                child, end, inner, head.status, head.kind, head.size, head.header,
                            );
                            match step.action {
                                0 => return None,
                                1 => child = step.position,
                                3 => return Some($lane::duration_ms(read(data, step.position, step.extra)?)),
                                action => panic!("invalid child action {action}"),
                            }
                        }
                        return None;
                    }
                    action => panic!("invalid top action {action}"),
                }
            }
            None
        }
    };
}

driver!(whole_hand, hand);
driver!(whole_pruv, sol);

fn case(line: &str) -> (String, String) {
    let fields: Vec<_> = line.split_whitespace().collect();
    let n = |i: usize| fields[i].parse::<i64>().unwrap();
    let b = |i: usize| bytes(fields[i]);
    let pair = |a: i64, b: i64| (a.to_string(), b.to_string());
    match fields[0] {
        "N" => {
            let path = b(2);
            let path = std::str::from_utf8(&path).unwrap();
            pair(hand::video_name(path, n(1) == 1).into(), sol::video_name(path, n(1) == 1).into())
        }
        "H" => {
            let (position, end, head) = (n(1), n(2), b(3));
            let hand = hand::box_head(&head, position, end);
            let sol = sol::box_head(&head, position, end);
            let show = |s, k, z, h| format!("{s},{k},{z},{h}");
            (show(hand.status, hand.kind, hand.size, hand.header),
             show(sol.status, sol.kind, sol.size, sol.header))
        }
        "D" => {
            let body = b(1);
            pair(hand::duration_ms(&body), sol::duration_ms(&body))
        }
        "F" => {
            let path = b(1);
            let path = std::str::from_utf8(&path).unwrap();
            let data = b(3);
            pair(whole_hand(path, false, n(2), &data).unwrap_or(-1),
                 whole_pruv(path, false, n(2), &data).unwrap_or(-1))
        }
        _ => panic!("invalid case {line}"),
    }
}

macro_rules! perf_lane {
    ($lane:ident, $kernel:expr, $data:expr) => {{
        let data = $data;
        move || {
            let mut check = 0_i64;
            for _ in 0..1_000_000 {
                let sample = black_box(data);
                check = check.wrapping_add(if $kernel == "box_head" {
                    let head = $lane::box_head(sample, black_box(0), black_box(1024));
                    black_box(head.status + head.kind + head.size + head.header)
                } else {
                    black_box($lane::duration_ms(sample))
                });
            }
            check
        }
    }};
}

fn perf(rounds: usize) {
    assert!(rounds > 0);
    let mut head = [0; 16];
    head[..4].copy_from_slice(&1_u32.to_be_bytes());
    head[4..8].copy_from_slice(b"moov");
    head[8..].copy_from_slice(&128_u64.to_be_bytes());
    let mut v0 = [0; 20];
    v0[12..16].copy_from_slice(&3_u32.to_be_bytes());
    v0[16..20].copy_from_slice(&44_u32.to_be_bytes());
    let mut v1 = [0; 32];
    v1[0] = 1;
    v1[20..24].copy_from_slice(&3001_u32.to_be_bytes());
    v1[24..32].copy_from_slice(&4_503_599_627_373_u64.to_be_bytes());

    for (kernel, sample) in [("box_head", &head[..]), ("duration_v0", &v0[..]), ("duration_v1", &v1[..])] {
        let hand = perf_lane!(hand, kernel, sample);
        let pruv = perf_lane!(sol, kernel, sample);
        let lanes: [&dyn Fn() -> i64; 2] = [&hand, &pruv];
        let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        let mut allocs = [0; 2];
        assert_eq!(lanes[0](), lanes[1]());
        for round in 0..rounds {
            let mut checks = [0; 2];
            for offset in 0..2 {
                let lane = (round + offset) % 2;
                let before = ALLOCS.load(Relaxed);
                let start = Instant::now();
                checks[lane] = black_box(lanes[lane]());
                let elapsed = start.elapsed().as_nanos();
                allocs[lane] += ALLOCS.load(Relaxed) - before;
                times[lane].push(elapsed);
            }
            assert_eq!(checks[0], checks[1]);
        }
        for time in &mut times { time.sort_unstable(); }
        let [hand_ns, pruv_ns] = times.map(|row| row[rounds / 2]);
        println!("M {kernel}: hand {hand_ns} ns, Pruv {pruv_ns} ns, ratio {:.3}, allocations/round hand {:.2}, Pruv {:.2}",
            pruv_ns as f64 / hand_ns.max(1) as f64,
            allocs[0] as f64 / rounds as f64, allocs[1] as f64 / rounds as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let (hand, pruv) = case(line);
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: runner cases <file> | perf <rounds>"),
    }
}
