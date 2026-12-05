#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;
#[cfg(hand_only)]
use hand as sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
#[global_allocator]
static ALLOCATOR: Counting = Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
}

fn decode(token: &str) -> String {
    if token == "-" { return String::new(); }
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn cases(path: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        match words.next().unwrap() {
            "L" => {
                let has_head = words.next().unwrap() == "1";
                let more = words.next().unwrap() == "1";
                let head = decode(words.next().unwrap());
                let n: usize = words.next().unwrap().parse().unwrap();
                let mut oids = Vec::with_capacity(n);
                let mut parents = Vec::new();
                let mut ends = Vec::with_capacity(n);
                for _ in 0..n {
                    oids.push(decode(words.next().unwrap()));
                    let count: usize = words.next().unwrap().parse().unwrap();
                    for _ in 0..count { parents.push(decode(words.next().unwrap())); }
                    ends.push(parents.len() as i64);
                }
                let expected = hand::layout(&oids, &parents, &ends, &head, has_head, more);
                let actual = sol::layout(&oids, &parents, &ends, &head, has_head, more);
                let mut output = String::new();
                write!(output, "{:?}\t{:?}", expected.as_slice(), actual.as_slice()).unwrap();
                println!("{output}");
            }
            "W" => {
                let cap = words.next().unwrap().parse().unwrap();
                let lanes: Vec<i64> = words.by_ref().map(|word| word.parse().unwrap()).collect();
                println!("{}\t{}", hand::graph_width(&lanes, cap), sol::graph_width(&lanes, cap));
            }
            "C" => {
                let color = words.next().unwrap().parse().unwrap();
                println!("{}\t{}", hand::lane_color(color), sol::lane_color(color));
            }
            _ => panic!("unknown case"),
        }
        assert!(words.next().is_none());
    }
}

fn layout_cell(n: usize, merges: bool) -> (Vec<String>, Vec<String>, Vec<i64>) {
    let oids: Vec<_> = (0..n).map(|i| format!("{i:040x}")).collect();
    let mut parents = Vec::new();
    let mut ends = Vec::with_capacity(n);
    for i in 0..n {
        if !merges {
            if i + 1 < n { parents.push(oids[i + 1].clone()); }
        } else {
            let block = i / 1000;
            let end = (1000 * (block + 1)).min(n);
            let width = 8 + (24 * block / 9);
            if i % 1000 == 0 {
                for oid in &oids[i + 1..i + width + 1] { parents.push(oid.clone()); }
            } else if i + width < end {
                parents.push(oids[i + width].clone());
                parents.push(oids[i + 1].clone());
            }
        }
        ends.push(parents.len() as i64);
    }
    (oids, parents, ends)
}

fn measure<T>(f: impl FnOnce() -> T) -> (u128, u64) {
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    let output = black_box(f());
    let elapsed = start.elapsed().as_nanos();
    let allocs = ALLOCS.load(Relaxed) - before;
    drop(output);
    (elapsed, allocs)
}

fn perf_cell<H, P>(name: &str, rounds: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P) {
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    black_box(hand());
    if !cfg!(hand_only) { black_box(pruv()); }
    for round in 0..rounds {
        for slot in [round % 2, 1 - round % 2] {
            if slot == 1 && cfg!(hand_only) { continue; }
            let (ns, allocations) = if slot == 0 { measure(&hand) } else { measure(&pruv) };
            times[slot].push(ns);
            allocs[slot].push(allocations);
        }
    }
    for samples in &mut times { samples.sort_unstable(); }
    for samples in &mut allocs { samples.sort_unstable(); }
    let mid = rounds / 2;
    print!("{name}: hand={} ns allocs={}", times[0][mid], allocs[0][mid]);
    if !cfg!(hand_only) {
        print!(", Pruv={} ns allocs={}, ratio={:.3}",
            times[1][mid], allocs[1][mid], times[1][mid] as f64 / times[0][mid].max(1) as f64);
    }
    println!();
}

fn perf(rounds: usize) {
    for (name, n, merges) in [("layout L", 100_000, false), ("layout M", 10_000, true)] {
        let (oids, parents, ends) = layout_cell(n, merges);
        // rs/llvm takes slices and returns PruvOwned<i64>; &Vec<String> coerces, and the result is dropped outside the timer.
        macro_rules! run {
            ($m:ident) => {
                $m::layout(black_box(&oids), black_box(&parents), black_box(&ends), black_box(&oids[0]), true, false)
            };
        }
        perf_cell(name, rounds, || run!(hand), || run!(sol));
    }
    let lanes: Vec<i64> = (0..100_000).map(|i| 1 + i % 32).collect();
    perf_cell("graph_width L", rounds,
        || hand::graph_width(black_box(&lanes), black_box(24)),
        || sol::graph_width(black_box(&lanes), black_box(24)));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("unknown mode"),
    }
}
