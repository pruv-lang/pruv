#![allow(dead_code, unused_imports)]
// LMAP-E harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// Compiled Pruv modules: @SOLU@ (unit.pruv), @SOLC@ (cli.pruv); hand Rust: @HANDU@, @HANDC@.
// A missing piece (back end gap) is replaced by @MISSING@, and its lines print `wait|wait`.
#[path = "@SOLU@"] mod solu;
#[path = "@SOLC@"] mod solc;
#[path = "@HANDU@"] mod handu;
#[path = "@HANDC@"] mod handc;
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

const HAVE_U: bool = @HAVE_U@;
const HAVE_C: bool = @HAVE_C@;

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> String {
    if s == "~" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

// Words -> (joined, ends) as the drivers take them.
fn pack(words: &[String]) -> (String, Vec<i64>) {
    let mut j = String::new();
    let mut ends = Vec::new();
    for w in words { j.push_str(w); ends.push(j.len() as i64); }
    (j, ends)
}

// The unit result as text: rs/rust returns String, rs/llvm the owned UTF-8 bytes (PruvOwned<u8>, @UNITTEXT@).
trait UnitText { fn text(&self) -> &str; }
impl UnitText for String { fn text(&self) -> &str { self } }
@UNITTEXT@

fn unit_line(r: &str) -> String {
    match r.as_bytes().first() {
        Some(b'O') => format!("O{}", hex(&r.as_bytes()[1..])),
        _ => r.to_string(),
    }
}

const OPT_NAME: [&str; 9] = ["--data-dir", "--engine", "--model", "--folder", "--limit", "--json", "--no-wait", "--help", "--version"];
const CMD_NAME: [&str; 5] = ["open", "new", "send", "status", "list"];
const USAGE_KEY: [&str; 10] = ["unknownOption", "unknownOption", "optionDuplicate", "optionValue", "noCommand",
    "unknownCommand", "dataDirEmpty", "needSession", "needText", "extraArgument"];

// The canonical line judge.mjs prints, rendered from a driver result.
fn args_line(argv: &[String], r: i64, o: &[i64]) -> String {
    match r {
        0 => "help".into(),
        1 => "version".into(),
        2 => {
            let v = |at: usize| if o[at] < 0 { "-".to_string() } else { hex(&argv[o[at] as usize].as_bytes()[o[at + 1] as usize..]) };
            let mut s = format!("run {} {} {} {} {} {} {} {}", CMD_NAME[o[0] as usize], o[1], o[2], v(3), v(5), v(7), v(9), v(11));
            for k in 0..o[13] as usize { s.push(' '); s.push_str(&hex(argv[o[14 + k] as usize].as_bytes())); }
            s
        }
        3 => {
            let key = USAGE_KEY[o[0] as usize];
            match o[0] {
                0 => format!("usage {key} {}", hex(&argv[o[1] as usize].as_bytes()[..o[2] as usize])),
                1 | 2 | 3 => format!("usage {key} {}", hex(OPT_NAME[o[1] as usize].as_bytes())),
                5 | 9 => format!("usage {key} {}", hex(argv[o[1] as usize].as_bytes())),
                _ => format!("usage {key}"),
            }
        }
        x => format!("bad{x}"),
    }
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let words: Vec<String> = w[2..].iter().map(|x| unhex(x)).collect();
    assert_eq!(words.len(), w[1].parse::<usize>().unwrap());
    let (j, ends) = pack(&words);
    match w[0] {
        "U" => {
            if !HAVE_U { return "wait|wait".into(); }
            format!("{}|{}", unit_line(&handu::exec_start_test(&j, &ends)), unit_line(solu::exec_start_test(&j, &ends).text()))
        }
        "P" => {
            if !HAVE_C { return "wait|wait".into(); }
            let mut oh = vec![0i64; 14 + ends.len()];
            let mut op = vec![0i64; 14 + ends.len()];
            let rh = handc::parse_args_test(&j, &ends, &mut oh);
            let rp = solc::parse_args_test(&j, &ends, &mut op);
            format!("{}|{}", args_line(&words, rh, &oh), args_line(&words, rp, &op))
        }
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf input: n words of 8..40 bytes, about one special (\ " % $) per word, no controls.
fn perf_words(n: usize, seed: u64) -> Vec<String> {
    let mut s = seed;
    (0..n).map(|_| {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        let len = 8 + (s % 33) as usize;
        (0..len).map(|i| {
            let x = (s >> (i % 50)) as usize ^ i * 31;
            if x % 23 == 0 { ['\\', '"', '%', '$'][x % 4] } else { (b'a' + (x % 26) as u8) as char }
        }).collect()
    }).collect()
}

// Deterministic argv sets that all parse to `run` (every command, inline and separate values, positionals).
fn perf_argvs(n: usize) -> Vec<(String, Vec<i64>)> {
    const SETS: [&[&str]; 6] = [
        &["new", "--engine", "codex", "--model=gpt-5", "--folder", "/home/me/work", "--no-wait", "write the report"],
        &["--data-dir=/var/lair", "send", "s-1234", "hello there", "--json"],
        &["list", "--limit", "20", "--json"],
        &["status", "--data-dir", "/tmp/x"],
        &["open", "session-77"],
        &["send", "--no-wait", "abc", "--", "--literal text"],
    ];
    (0..n).map(|i| {
        let words: Vec<String> = SETS[i % SETS.len()].iter().map(|x| x.to_string()).collect();
        pack(&words)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let (uj, ue) = pack(&perf_words(n, 0x9E3779B97F4A7C15));
    let sets = perf_argvs(n);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = Vec::new();
    if HAVE_U {
        lanes.push(("exec_start_hand", Box::new(|| handu::exec_start_test(black_box(&uj), black_box(&ue)).len() as u64)));
        lanes.push(("exec_start_pruv", Box::new(|| solu::exec_start_test(black_box(&uj), black_box(&ue)).len() as u64)));
    }
    if HAVE_C {
        lanes.push(("parse_args_hand", Box::new(|| { let mut o = [0i64; 24];
            sets.iter().map(|(j, e)| handc::parse_args_test(black_box(j), black_box(e), &mut o) as u64 + o[13] as u64).sum() })));
        lanes.push(("parse_args_pruv", Box::new(|| { let mut o = [0i64; 24];
            sets.iter().map(|(j, e)| solc::parse_args_test(black_box(j), black_box(e), &mut o) as u64 + o[13] as u64).sum() })));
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
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
