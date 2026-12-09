#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Neutral case data; each lane's `ty` module turns it into that lane's values before any timed run.
#[derive(Clone)]
pub struct SummaryD {
    pub cpu: Option<f64>, pub memory_used: f64, pub memory_total: f64, pub gpu_known: bool,
    pub gpus: Vec<Option<f64>>, pub disk_free: Option<f64>, pub disk_total: Option<f64>,
}
pub type Cells = (Option<i64>, i64, Option<i64>, Option<i64>);

// hand: `&Summary` with `gpus: Vec<Gpu>`.
#[cfg(lane_hand)]
mod ty {
    use super::{sol, Cells, SummaryD};
    pub const FULL: bool = true;
    pub type Input = sol::Summary;
    pub fn input(d: &SummaryD) -> Input {
        sol::Summary { cpu: d.cpu, memory_used: d.memory_used, memory_total: d.memory_total, gpu_known: d.gpu_known,
            gpus: d.gpus.iter().map(|&busy| sol::Gpu { busy }).collect(), disk_free: d.disk_free, disk_total: d.disk_total }
    }
    pub fn percents(s: &Input) -> Cells { let p = sol::resource_percents(s); (p.cpu, p.memory, p.gpu, p.disk) }
    pub fn disk(free: Option<f64>, total: Option<f64>) -> Option<f64> { sol::disk_used_percent(free, total) }
}

// rs/rust: `Summary` without `gpus` plus `gpus: &Vec<Gpu>` (LMAPPLAN111-G2: f64 + Vec in one entry param record).
#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::{sol, Cells, SummaryD};
    pub const FULL: bool = true;
    pub type Input = (sol::Summary, Vec<sol::Gpu>);
    pub fn input(d: &SummaryD) -> Input {
        (sol::Summary { cpu: d.cpu, memory_used: d.memory_used, memory_total: d.memory_total, gpu_known: d.gpu_known,
            disk_free: d.disk_free, disk_total: d.disk_total }, d.gpus.iter().map(|&busy| sol::Gpu { busy }).collect())
    }
    pub fn percents(s: &Input) -> Cells { let p = sol::resource_percents(s.0, &s.1); (p.cpu, p.memory, p.gpu, p.disk) }
    pub fn disk(free: Option<f64>, total: Option<f64>) -> Option<f64> { sol::disk_used_percent(free, total) }
}

// rs/llvm: only clamp / used_percent; the Option<f64> fns are left out (LMAPPLAN103-G1), their cases are off-gate.
#[cfg(lane_llvm)]
mod ty {
    use super::{Cells, SummaryD};
    pub const FULL: bool = false;
    pub type Input = ();
    pub fn input(_: &SummaryD) -> Input {}
    pub fn percents(_: &Input) -> Cells { unreachable!() }
    pub fn disk(_: Option<f64>, _: Option<f64>) -> Option<f64> { unreachable!() }
}
use ty::*;

fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }
fn num(s: &str) -> Option<f64> { if s == "-" { None } else { Some(f64::from_bits(u64::from_str_radix(s, 16).unwrap())) } }
fn opt(v: Option<i64>) -> String { v.map_or("-".to_string(), |x| x.to_string()) }

fn case(line: &str) -> String {
    let f: Vec<&str> = line.split('\t').collect();
    match f[0] {
        "U" => bits(sol::used_percent(num(f[1]).unwrap(), num(f[2]).unwrap())),
        "D" => disk(num(f[1]), num(f[2])).map_or("-".to_string(), bits),
        "P" => {
            let n: usize = f[7].parse().unwrap();
            let d = SummaryD {
                cpu: num(f[1]), memory_used: num(f[2]).unwrap(), memory_total: num(f[3]).unwrap(), gpu_known: f[4] == "1",
                disk_free: num(f[5]), disk_total: num(f[6]), gpus: f[8..8 + n].iter().map(|t| num(t)).collect(),
            };
            let (cpu, memory, gpu, disk) = percents(&input(&d));
            format!("{}|{}|{}|{}", opt(cpu), memory, opt(gpu), opt(disk))
        }
        other => panic!("unknown op {other}"),
    }
}

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
struct Counting;
fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

// Inputs are built once outside the timed run; each call reads one of 16 summaries.
fn smoke(rounds: usize) {
    if FULL {
        // resource_percents S: 16 summaries with 8 GPUs each (some busy null, some disks unknown), 1e7 calls.
        let inputs: Vec<Input> = (0..16usize).map(|i| input(&SummaryD {
            cpu: if i % 5 == 0 { None } else { Some(i as f64 * 6.3) },
            memory_used: 1.7e10 + i as f64 * 1.1e9, memory_total: 3.4e10, gpu_known: i % 7 != 0,
            gpus: (0..8usize).map(|g| if (i + g) % 3 == 0 { None } else { Some(((i * 13 + g * 7) % 101) as f64 + 0.5) }).collect(),
            disk_free: if i % 6 == 0 { None } else { Some(1.0e11 + i as f64 * 3.3e9) }, disk_total: Some(5.0e11),
        })).collect();
        cell("resource_percents S", rounds, || {
            let mut sum = 0usize;
            for i in 0..10_000_000usize {
                let (c, m, g, d) = percents(black_box(&inputs[i % 16]));
                sum = sum.wrapping_add((c.unwrap_or(-1) + m + g.unwrap_or(-1) + d.unwrap_or(-1)) as usize);
            }
            sum
        });
    }
    // used_percent S: 1e7 calls over used / total pairs (zero and negative totals, over 100).
    let pairs: Vec<(f64, f64)> = (0..16usize).map(|i| (i as f64 * 1.3e9, if i % 8 == 0 { 0.0 } else { 1.0e10 + i as f64 * 7.0e8 })).collect();
    cell("used_percent S", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000_000usize {
            let (u, t) = pairs[i % 16];
            sum = sum.wrapping_add(black_box(sol::used_percent(black_box(u), black_box(t))).to_bits() as usize);
        }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
