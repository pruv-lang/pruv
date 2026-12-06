#![allow(dead_code)]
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

trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn u8s(&self) -> &[u8] { self.as_slice() } }

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    macro_rules! both {
        ($entry:ident($($arg:expr),* $(,)?)) => {
            format!("{}|{}", hand::$entry($($arg),*), sol::$entry($($arg),*))
        };
    }
    match w[0] {
        "H" => {
            let dir = string(w[1]);
            format!("{}|{}", hex(hand::home_of(&dir).u8s()), hex(sol::home_of(&dir).u8s()))
        }
        "U" => both!(auto_update_off(flag(w[1]), number(w[2]))),
        "E" => both!(keep_env(&string(w[1]))),
        "P" => both!(rule_path_ok(&string(w[1]))),
        "N" => both!(needs_root(number(w[1]), &string(w[2]))),
        "R" => {
            let (root, extra) = (string(w[2]), string(w[3]));
            let (kind, web, shell, policy) = (number(w[1]), flag(w[4]), flag(w[5]), flag(w[6]));
            format!("{}|{}", hex(hand::rules_for(kind, &root, &extra, web, shell, policy).u8s()),
                    hex(sol::rules_for(kind, &root, &extra, web, shell, policy).u8s()))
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
    // Many extra roots, a long path and one tiny home_of (LMAPJE-P1).
    let extra = (0..2000).map(|i| format!("/work/extra/folder-{i}")).collect::<Vec<_>>().join("\n");
    let path = "/Users/x/projects/".repeat(200);
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("rules_for_L_", stringify!($module)), rounds, 200, || {
                $module::rules_for(black_box(5), black_box("/work/root"), black_box(&extra), false, true, true).u8s().len() as i64
            });
            measure(concat!("rule_path_ok_L_", stringify!($module)), rounds, 100_000, || {
                $module::rule_path_ok(black_box(&path))
            });
            measure(concat!("home_of_tiny_", stringify!($module)), rounds, 1_000_000, || {
                $module::home_of(black_box("/Users/x/.lair")).u8s().len() as i64
            });
            measure(concat!("keep_env_", stringify!($module)), rounds, 1_000_000, || {
                $module::keep_env(black_box("LAIR_DELEG_ABCDEF")) as i64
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
