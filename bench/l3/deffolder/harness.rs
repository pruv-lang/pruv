#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn ints(value: &str) -> Vec<i64> {
    if value == "-" { return Vec::new(); }
    value.split(',').map(|x| x.parse().unwrap()).collect()
}
fn hexed(text: &[u8]) -> String { text.iter().map(|b| format!("{b:02x}")).collect() }
// The name result is a String on rs/rust and PruvOwned<u8> on rs/llvm; both are read as bytes.
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    match w[0] {
        "N" => {
            let name = string(w[1]);
            format!("{}|{}", hexed(hand::default_name(&name).bytes()), hexed(sol::default_name(&name).bytes()))
        }
        "P" => {
            let (has_path, taken, exact, real) = (ints(w[2]), ints(w[3]), ints(w[4]), ints(w[5]));
            let (created, created_ends, ids, id_ends) = (string(w[6]), ints(w[7]), string(w[8]), ints(w[9]));
            let default_index = number(w[1]);
            format!("{}|{}",
                hand::pick_folder(default_index, &has_path, &taken, &exact, &real, &created, &created_ends, &ids, &id_ends),
                sol::pick_folder(default_index, &has_path, &taken, &exact, &real, &created, &created_ends, &ids, &id_ends))
        }
        _ => panic!("unknown case {}", w[0]),
    }
}

fn measure(name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(call()); }
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    let median = samples[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"calls\":{calls},\"median_ns\":{median},\"check\":{sum}}}");
}

struct Folders { has_path: Vec<i64>, taken: Vec<i64>, exact: Vec<i64>, real: Vec<i64>, created: String, created_ends: Vec<i64>, ids: String, id_ends: Vec<i64> }

// every folder matches the owner path and carries an earlier createdAt than the one before it: the last one wins
fn folders(n: usize) -> Folders {
    let mut created = String::new();
    let mut created_ends = Vec::new();
    let mut ids = String::new();
    let mut id_ends = Vec::new();
    for k in 0..n {
        created.push_str(&format!("2026-01-01T00:{:02}:{:02}.{:03}Z", (n - k) / 3600 % 60, (n - k) / 60 % 60, (n - k) % 1000));
        created_ends.push(created.len() as i64);
        ids.push_str(&format!("folder-{k:06}"));
        id_ends.push(ids.len() as i64);
    }
    Folders { has_path: vec![1; n], taken: vec![0; n], exact: vec![1; n], real: vec![0; n], created, created_ends, ids, id_ends }
}

fn perf(rounds: usize) {
    let big = folders(10_000);
    let mut flat = folders(10_000);
    let last = flat.exact.len() - 1;
    for (k, f) in flat.exact.iter_mut().enumerate() { *f = (k == last) as i64; }
    let mid = folders(200);
    let tiny = folders(8);
    let name: String = format!("  {}\u{1}\u{2028}  ", "ab\u{7}\u{d55c}\u{ae00}\u{1f600}\u{3000}x ".repeat(40));
    macro_rules! lanes {
        ($module:ident) => {
            measure(concat!("pick_folder_L_", stringify!($module)), rounds, 200, || $module::pick_folder(-1, black_box(&big.has_path), &big.taken, &big.exact, &big.real, &big.created, &big.created_ends, &big.ids, &big.id_ends));
            measure(concat!("pick_folder_Lflat_", stringify!($module)), rounds, 200, || $module::pick_folder(-1, black_box(&flat.has_path), &flat.taken, &flat.exact, &flat.real, &flat.created, &flat.created_ends, &flat.ids, &flat.id_ends));
            measure(concat!("pick_folder_M_", stringify!($module)), rounds, 5_000, || $module::pick_folder(-1, black_box(&mid.has_path), &mid.taken, &mid.exact, &mid.real, &mid.created, &mid.created_ends, &mid.ids, &mid.id_ends));
            measure(concat!("default_name_M_", stringify!($module)), rounds, 20_000, || $module::default_name(black_box(&name)).bytes().len() as i64);
            measure(concat!("pick_folder_tiny_", stringify!($module)), rounds, 1_000_000, || $module::pick_folder(-1, black_box(&tiny.has_path), &tiny.taken, &tiny.exact, &tiny.real, &tiny.created, &tiny.created_ends, &tiny.ids, &tiny.id_ends));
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
