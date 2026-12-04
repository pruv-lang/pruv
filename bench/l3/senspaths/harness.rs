#![allow(dead_code, unused_imports)]
// LMAP-DC harness: `cases <file> <keysets>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// Compiled Pruv modules: @SOLC@ (check.pruv), @SOLL@ (list.pruv); hand Rust: hand/{paths,check,list}.rs.
// fold returns String on rs/rust and the owned byte buffer on rs/llvm: @BYTES@ is as_bytes or as_slice.
// A piece the back end cannot build (gap) is replaced by a stub, and its lines print `wait|wait`.
#[path = "@SOLC@"] mod solc;
#[path = "@SOLL@"] mod soll;
mod hand {
    #[path = "@HAND@/paths.rs"] pub mod paths;
    #[path = "@HAND@/check.rs"] pub mod check;
    #[path = "@HAND@/list.rs"] pub mod list;
}
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

const HAVE_C: bool = @HAVE_C@;
const HAVE_L: bool = @HAVE_L@;

fn hex(b: &[u8]) -> String { if b.is_empty() { "~".into() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn unhex(s: &str) -> String {
    if s == "~" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn opt(s: &str) -> Option<String> { if s == "N" { None } else { Some(unhex(s)) } }

// Canonical lines (run.py reads judge.mjs the same way): T: [hex,hex,...]  F: S<hex>  P, D, R: true | false
fn list_line(v: Vec<String>) -> String { format!("[{}]", v.iter().map(|s| hex(s.as_bytes())).collect::<Vec<_>>().join(",")) }

fn case(line: &str, keysets: &[Vec<String>]) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let p = |i: usize| w[i].parse::<i64>().unwrap();
    match w[0] {
        "T" => {
            if !HAVE_L { return "wait|wait".into(); }
            let (h, hr, d, dr) = (unhex(w[1]), unhex(w[2]), opt(w[3]), unhex(w[4]));
            format!("{}|{}", list_line(hand::list::target_list(&h, &hr, &d, &dr)), list_line(soll::target_list(&h, &hr, &d, &dr)))
        }
        "F" => {
            if !HAVE_C { return "wait|wait".into(); }
            let a = unhex(w[2]);
            format!("S{}|S{}", hex(hand::check::fold(&a, p(1)).as_bytes()), hex(solc::fold(&a, p(1)).@BYTES@()))
        }
        "P" | "D" => {
            if !HAVE_C { return "wait|wait".into(); }
            let keys = &keysets[w[1].parse::<usize>().unwrap()];
            let s = unhex(w[3]);
            if w[0] == "P" {
                format!("{}|{}", hand::check::sensitive_path(keys, &s, p(2)), solc::sensitive_path(keys, &s, p(2)))
            } else {
                format!("{}|{}", hand::check::sensitive_folder(keys, &s, p(2)), solc::sensitive_folder(keys, &s, p(2)))
            }
        }
        "R" => {
            if !HAVE_C { return "wait|wait".into(); }
            let (a, d, ra, rb) = (unhex(w[2]), opt(w[3]), unhex(w[4]), opt(w[5]));
            format!("{}|{}", hand::check::is_tool_result_file(&a, &d, &ra, &rb, p(1)),
                solc::is_tool_result_file(&a, &d, &ra, &rb, p(1)))
        }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf input: about 80 keys (a darwin home and its real path, folded and keyed as the host does it, not
// timed) and n subjects: inside a target, a target itself, outside, and prefix-only (`~/.sshx`), and n tool-result
// candidates under a data dir.
fn perf_keys() -> Vec<String> {
    let mut keys = hand::list::target_list("/Users/Perf", "/Volumes/Data/Users/Perf", &Some("/Users/Perf/Library/Application Support/Lair".into()), "/Users/Perf/Library/Application Support/Lair");
    keys.truncate(80);
    keys.into_iter().map(|k| hand::paths::folded(&k, 0)).collect()
}

fn perf_subjects(n: usize, keys: &[String], seed: u64) -> Vec<String> {
    let mut s = seed;
    let mut next = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    (0..n).map(|_| {
        let r = next();
        let k = &keys[(r % keys.len() as u64) as usize];
        match (r >> 8) % 4 {
            0 => format!("{k}/sub/file{}.txt", r % 97),
            1 => k.clone(),
            2 => format!("/users/perf/projects/app{}/src/main.rs", r % 89),
            _ => format!("{k}x/file"),
        }
    }).collect()
}

fn perf_tool(n: usize, seed: u64) -> Vec<(String, String)> {
    let mut s = seed;
    let mut next = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    (0..n).map(|_| {
        let r = next();
        let rel = match r % 4 {
            0 => format!("engine-homes/claude/projects/p{}/tool-results/shot{}.png", r % 31, r % 7),
            1 => format!("engine-homes/codex/sessions/s{}/out{}.json", r % 31, r % 7),
            2 => format!("engine-homes/grok/tool-results/x{}.JPG", r % 13),
            _ => format!("secrets/../engine-homes/a/tool-results/b/c{}.webp", r % 5),
        };
        (format!("/Users/Perf/Library/Application Support/Lair/{rel}"), rel)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let keys = perf_keys();
    let subjects = perf_subjects(n, &keys, 0x9E3779B97F4A7C15);
    let tools = perf_tool(n, 0x2545F4914F6CDD1D);
    let data = Some("/Users/Perf/Library/Application Support/Lair".to_string());
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = Vec::new();
    if HAVE_C {
        lanes.push(("path_hand", Box::new(|| subjects.iter().map(|s| hand::check::sensitive_path(black_box(&keys), black_box(s), 0) as u64).sum())));
        lanes.push(("path_pruv", Box::new(|| subjects.iter().map(|s| solc::sensitive_path(black_box(&keys), black_box(s), 0) as u64).sum())));
        lanes.push(("folder_hand", Box::new(|| subjects.iter().map(|s| hand::check::sensitive_folder(black_box(&keys), black_box(s), 0) as u64).sum())));
        lanes.push(("folder_pruv", Box::new(|| subjects.iter().map(|s| solc::sensitive_folder(black_box(&keys), black_box(s), 0) as u64).sum())));
        lanes.push(("toolres_hand", Box::new(|| tools.iter().map(|(a, r)| hand::check::is_tool_result_file(black_box(a), &data, black_box(r), &None, 0) as u64).sum())));
        lanes.push(("toolres_pruv", Box::new(|| tools.iter().map(|(a, r)| solc::is_tool_result_file(black_box(a), &data, black_box(r), &None, 0) as u64).sum())));
    }
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let keysets: Vec<Vec<String>> = std::fs::read_to_string(&args[3]).unwrap().lines()
                .map(|l| if l.is_empty() { Vec::new() } else { l.split(',').map(unhex).collect() }).collect();
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line, &keysets)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> <keysets> | perf <rounds> <n>"),
    }
}
