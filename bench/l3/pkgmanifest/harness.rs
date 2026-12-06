#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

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
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { System.dealloc(ptr, layout) }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn hand_ints(values: &[i64]) -> Vec<i64> { values.to_vec() }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Tokens<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    fn text(&mut self) -> String {
        let hex = self.word();
        if hex == "-" { return String::new(); }
        let bytes = (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    }
    fn texts(&mut self) -> Vec<String> { (0..self.int()).map(|_| self.text()).collect() }
    fn ints(&mut self) -> Vec<i64> { (0..self.int()).map(|_| self.int()).collect() }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn show(result: impl Codes) -> String {
    result.codes().iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}
fn check(result: impl Codes) -> u64 {
    result.codes().iter().fold(0, |sum, &code| sum.wrapping_mul(31).wrapping_add(code as u64))
}

type PerfFn<'a> = Box<dyn Fn() -> u64 + 'a>;
macro_rules! driver {
    ($lane:ident, $driver:ident, $ints:ident) => {
        mod $driver {
            use super::*;
            pub fn case(line: &str) -> String {
                let mut t = Tokens(line.split_whitespace());
                let result = match t.word() {
                    "S" => u8::from($lane::safe_relative(&t.text())).to_string(),
                    "P" => $lane::pty_main_choice(&t.text()).to_string(),
                    "R" => format!("{}:{}", $lane::required_count(), hex($lane::required_path(t.int()).bytes())),
                    "I" => show($lane::item_errors(
                        &$ints(&t.ints()), &t.texts(), &$ints(&t.ints()), &t.texts(), &$ints(&t.ints()),
                    )),
                    "W" => show($lane::walk_errors(
                        t.int(), &t.texts(), &t.texts(), &$ints(&t.ints()), &t.texts(), &$ints(&t.ints()),
                        &$ints(&t.ints()), &$ints(&t.ints()), &t.texts(),
                    )),
                    "L" => {
                        let outside = $lane::pty_main_choice(&t.text()) == -1;
                        show($lane::layout_errors(&$ints(&t.ints()), &$ints(&t.ints()), &$ints(&t.ints()), outside))
                    }
                    kind => panic!("unknown case {kind}"),
                };
                assert!(t.0.next().is_none());
                result
            }

            pub fn perf_fns(input: &PerfInput, walk: bool) -> Vec<(&'static str, PerfFn<'_>)> {
                let flags = $ints(&input.flags);
                let sizes = $ints(&input.sizes);
                let modes = $ints(&input.modes);
                let paths = &input.paths;
                let shas = &input.shas;
                let safe: PerfFn<'_> = Box::new(move || {
                    paths.iter().map(|path| u64::from($lane::safe_relative(black_box(path)))).sum()
                });
                let items: PerfFn<'_> = Box::new(move || {
                    check($lane::item_errors(&flags, black_box(paths), &sizes, shas, &modes))
                });
                let mut functions = vec![("safe_relative", safe), ("item_errors", items)];
                if walk {
                    let sizes = $ints(&input.sizes);
                    let modes = $ints(&input.modes);
                    functions.push(("walk_errors", Box::new(move || {
                        check($lane::walk_errors(
                            0, black_box(paths), paths, &sizes, shas, &modes, &sizes, &modes, shas,
                        ))
                    })));
                }
                functions
            }
        }
    };
}
driver!(hand, hand_driver, hand_ints);
driver!(sol, sol_driver, sol_ints);

struct PerfInput {
    paths: Vec<String>,
    flags: Vec<i64>,
    sizes: Vec<i64>,
    shas: Vec<String>,
    modes: Vec<i64>,
}

fn perf(rounds: usize, cell: &str) {
    let n = match cell { "M" => 3_000, "L" => 30_000, _ => panic!("unknown cell {cell}") };
    assert!(rounds > 0);
    let input = PerfInput {
        paths: (0..n).map(|i| format!("app/dist/assets/{:03}/asset-{i:06}.js", i % 64)).collect(),
        flags: vec![15; n],
        sizes: (0..n).map(|i| 128 + (i as i64 * 371 % 65536)).collect(),
        shas: (0..n).map(|i| format!("{i:064x}")).collect(),
        modes: vec![0o644; n],
    };
    let hand = hand_driver::perf_fns(&input, cell == "M");
    let pruv = sol_driver::perf_fns(&input, cell == "M");
    for ((name, hand), (_, pruv)) in hand.into_iter().zip(pruv) {
        black_box(hand());
        black_box(pruv());
        let lanes = [("hand", hand), ("pruv", pruv)];
        let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        let mut allocs = [0, 0];
        let mut checks = [0, 0];
        for round in 0..rounds {
            for turn in 0..2 {
                let side = (round + turn) % 2;
                let start_alloc = ALLOCS.load(Ordering::Relaxed);
                let start_time = Instant::now();
                let result = black_box(lanes[side].1());
                let elapsed = start_time.elapsed().as_nanos();
                allocs[side] += ALLOCS.load(Ordering::Relaxed) - start_alloc;
                times[side].push(elapsed);
                checks[side] = result;
            }
        }
        assert_eq!(checks[0], checks[1], "{name}");
        for (side, (lane, _)) in lanes.iter().enumerate() {
            times[side].sort_unstable();
            println!(
                "{{\"lane\":\"{name}_{lane}\",\"n\":\"{cell}\",\"median_ns\":{},\"allocs_per_round\":{},\"check\":{}}}",
                times[side][rounds / 2], allocs[side] / rounds as u64, checks[side]
            );
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let input = std::fs::read_to_string(&args[2]).unwrap();
            for line in input.lines() {
                println!("{}\t{}", hand_driver::case(line), sol_driver::case(line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
