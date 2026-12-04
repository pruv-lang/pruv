#![allow(dead_code, unused_imports)]
// LMAP-CM harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M = 100 lines, L = 10,000 lines). The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL
// adds the rs/llvm text result type (`PruvOwned<u8>`). Encodings as judge.mjs: a text is `-` for '', else the hex of its
// UTF-8 bytes.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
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

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".into() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }

// T | R text command | D line
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "T" => (hand::precheck_timeout_ms().to_string(), sol::precheck_timeout_ms().to_string()),
        "R" => {
            let (t, c) = (unhex(w[1]), unhex(w[2]));
            (hex(hand::redact_command_echo(&t, &c).bytes()), hex(sol::redact_command_echo(&t, &c).bytes()))
        }
        "D" => {
            let l = unhex(w[1]);
            let b = |x: bool| if x { "1" } else { "0" }.to_string();
            (b(hand::shell_diagnostic_line(&l)), b(sol::shell_diagnostic_line(&l)))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const SHORT: &str = "ls -la ~/x";
const LONG: &str = "curl -fsS https://example.test/health | grep ok";

// `n` lines of shell output: diagnostic lines of every shell form (sh, bash, zsh, dash, ksh, mksh, fish, tcsh, csh, a
// path, a login `-`, `[pid]`, `(eval)`, leading white space), near misses, plain output, and lines echoing either needle
fn text(n: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let lines = [
        "bash: -c: line 1: syntax error near unexpected token `)'", "sh: 1: Syntax error: \")\" unexpected",
        "zsh:1: parse error near `)'", "dash: 1: x: not found", "ksh: x: not found", "mksh: x: not found",
        "fish: Unknown command", "tcsh: x: Command not found.", "csh: x: Command not found.",
        "/bin/bash: line 1: x: command not found", "/usr/local/bin/zsh:3: no such file", "-bash: x: command not found",
        "bash[1234]: x", "(eval):1: parse error", "   \tbash: eval: line 2: x", "\u{3000}zsh: x",
        "bash x: not a diagnostic", "shell: not one either", "/bin/bashx: no", "total 48", "drwxr-xr-x  5 u staff 160 .",
        "-rw-r--r--  1 u staff 1024 notes.md", "HTTP/1.1 200 OK", "{\"status\":\"ok\",\"time\":12}", "한글 출력 줄 😀",
        "+ ls -la ~/x", "echo: ls -la ~/x was run", "+ curl -fsS https://example.test/health | grep ok", "",
    ];
    let mut out = String::new();
    for i in 0..n {
        if i > 0 { out.push('\n'); }
        out.push_str(lines[(xs(&mut s) % lines.len() as u64) as usize]);
    }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (t, reps) = if cell == "M" { (text(100), 2000usize) } else { (text(10_000), 20usize) };
    let cmds = [("short", SHORT), ("long", LONG), ("absent", "  no-such-command --flag  "), ("empty", " \t ")];
    let mut lanes: Vec<(String, Box<dyn Fn() -> u64 + '_>)> = Vec::new();
    for (name, cmd) in cmds {
        let t = &t;
        lanes.push((format!("{name}_hand"), Box::new(move || (0..reps).map(|_| {
            hand::redact_command_echo(black_box(t), black_box(cmd)).bytes().len() as u64
        }).sum())));
        lanes.push((format!("{name}_pruv"), Box::new(move || (0..reps).map(|_| {
            sol::redact_command_echo(black_box(t), black_box(cmd)).bytes().len() as u64
        }).sum())));
    }
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (&pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
