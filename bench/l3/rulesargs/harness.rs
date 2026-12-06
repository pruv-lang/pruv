#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn entries(value: &str) -> Vec<i64> {
    if value.is_empty() { return Vec::new(); }
    value.split(',').map(number).collect()
}
fn string(value: &str) -> String {
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    macro_rules! both {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hand::$entry($($arg),*), sol::$entry($($arg),*))
        };
    }
    match w[0] {
        "V" | "M" => {
            let text = string(w[1]);
            if w[0] == "V" { both!(is_version(&text)) } else { both!(has_rules_marker(&text)) }
        }
        "E" => {
            let engines = entries(w[1]);
            both!(engine_mask(&engines))
        }
        "A" => both!(ai_read_bits(flag(w[1]), flag(w[2]))),
        "R" => both!(expected_revision_of(number(w[1]), number(w[2]))),
        "memory" | "project" => {
            let version = string(w[6]);
            if w[0] == "memory" {
                both!(memory_code(flag(w[1]), number(w[2]), flag(w[3]), flag(w[4]), flag(w[5]),
                                  flag(w[7]), &version, flag(w[8]), number(w[9])))
            } else {
                both!(project_code(flag(w[1]), number(w[2]), number(w[3]), flag(w[4]), flag(w[5]),
                                   flag(w[7]), &version, flag(w[8]), number(w[9])))
            }
        }
        "common" => {
            let text = string(w[8]);
            let engines = entries(w[10]);
            let consent = entries(w[12]);
            macro_rules! common {
                ($module:ident) => {{
                    let code = $module::common_code(number(w[1]), flag(w[2]), flag(w[3]), number(w[4]),
                        number(w[5]), number(w[6]), flag(w[7]), &text, flag(w[9]), &engines,
                        number(w[11]), &consent, flag(w[13]), flag(w[14]), number(w[15]), number(w[16]));
                    match code {
                        16 => format!("{code},{},{}", $module::engine_mask(&engines),
                                      $module::expected_revision_of(number(w[15]), number(w[16]))),
                        24 => format!("{code},{}", $module::expected_revision_of(number(w[15]), number(w[16]))),
                        _ => code.to_string(),
                    }
                }};
            }
            format!("{}|{}", common!(hand), common!(sol))
        }
        _ => panic!("unknown case {}", w[0]),
    }
}

fn measure(name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    let start_allocations = ALLOCATIONS.load(Ordering::Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(call()); }
        samples.push(start.elapsed().as_nanos());
    }
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - start_allocations;
    samples.sort_unstable();
    let median = samples[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"calls\":{calls},\"median_ns\":{median},\"allocations\":{allocations},\"check\":{sum}}}");
}

fn perf(rounds: usize) {
    let text = "< rules ".repeat(4096);
    let version = "0123456789abcdef".repeat(4);
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("common_", stringify!($module)), rounds, 128, || {
                $module::common_code(black_box(1), false, false, black_box(1), 0, 0, true, black_box(&text),
                                     true, black_box(&[0, 2]), black_box(0), &[], false, false, black_box(1), 0)
            });
            measure(concat!("version_", stringify!($module)), rounds, 100_000, || {
                $module::is_version(black_box(&version)) as i64
            });
            measure(concat!("memory_", stringify!($module)), rounds, 100_000, || {
                $module::memory_code(black_box(true), black_box(1), black_box(true), black_box(true),
                                     black_box(true), black_box(true), black_box(&version), false, 0)
            });
        };
    }
    lanes!(hand);
    lanes!(sol);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds>"),
    }
}
