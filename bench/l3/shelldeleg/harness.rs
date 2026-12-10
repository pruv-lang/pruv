#![allow(dead_code, unused_imports)]
// LMAP-AJ / LMAP-ACZ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times the hand and Pruv
// lanes in alternation; `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py reads the
// max RSS of that process). The compiled Pruv module is @SOL@, the hand Rust @HAND@. Texts are hex UTF-8 (`-` is the
// empty text); a key list is `-` (none) or `k<hex>` items joined by `,`. A Pruv String result is read through @SB@:
// `.as_bytes()` on rs/rust, `.as_slice()` of the PruvText an rs/llvm entry returns. An Option<String> result is a std
// String on both backends.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn names(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn words(v: &[String]) -> String {
    let mut out = String::from("W");
    for (k, w) in v.iter().enumerate() {
        if k > 0 { out.push(','); }
        out.push_str(&hx(w.as_bytes()));
    }
    out
}
fn opt(o: Option<&[u8]>) -> String { match o { None => "N".into(), Some(b) => "S".to_string() + &hx(b) } }
// the judge's row: `N0` none, `H1<hex>` a script, `H2<hex>` an engine
macro_rules! hit_row {
    ($m:ident, $o:expr) => {
        match $o {
            None => "N0".to_string(),
            Some(h) => format!("H{}{}", match h.kind { $m::HitKind::Script => 1, $m::HitKind::Engine => 2 }, hx(h.name.as_bytes())),
        }
    };
}
macro_rules! hit_sum {
    ($m:ident, $o:expr) => { $o.map_or(0u64, |h| match h.kind { $m::HitKind::Script => 1, $m::HitKind::Engine => 2 }) };
}

fn target(t: &str, w: bool, keys: &Vec<String>) -> (String, String) {
    let hk = hand::configure_shell_scripts(keys);
    let pk = sol::configure_shell_scripts(keys);
    (hit_row!(hand, hand::shell_delegation_target(t, w, &hk)), hit_row!(sol, sol::shell_delegation_target(t, w, &pk)))
}
fn mark(t: &str, w: bool, keys: &Vec<String>) -> (String, String) {
    let hk = hand::configure_shell_scripts(keys);
    let pk = sol::configure_shell_scripts(keys);
    (opt(hand::shell_delegation_mark(t, w, &hk).as_deref().map(str::as_bytes)),
     opt(sol::shell_delegation_mark(t, w, &pk).as_deref().map(str::as_bytes)))
}

// T w keys hex   shellDelegationTarget(text) after configureShellScripts(keys): N0 or H<kind><name hex>
// M w keys hex   shellDelegationMark(text): N or S<hex>
// K 0 - hex      shellScriptKey(text): S<hex>
// C 0 keys -     shellScripts() after configureShellScripts(keys): W<hex>,..
// D 0 keys -     the configured keys: W<hex>,..
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let win = w[1] == "1";
    let keys = names(w[2]);
    let t = unhex(w[3]);
    let (h, p) = match w[0] {
        "T" => target(&t, win, &keys),
        "M" => mark(&t, win, &keys),
        "K" => ("S".to_string() + &hx(hand::shell_script_key(&t).as_bytes()), "S".to_string() + &hx(sol::shell_script_key(&t)@SB@)),
        "C" => (words(&hand::shell_scripts(&keys)), words(&sol::shell_scripts(&keys))),
        "D" => (words(&hand::configure_shell_scripts(&keys)), words(&sol::configure_shell_scripts(&keys))),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const CMDS: [&str; 16] = ["ls -la", "git status", "npm run build", "cat file.txt | grep my-delegate", "echo 'claude -p hi'",
    "FOO=1 make test", "cd src && cargo build --release", "codex exec 'fix it'", "claude --version", "sudo -u me ./run.sh",
    "sh -c 'claude -p x'", "env -S 'grok -p q'", "timeout 5 my-delegate", "f() { claude -p y; }", "echo $(opencode run t)",
    "cat <<'EOF'\nclaude -p inside\nEOF"];

// n command texts of 1..6 commands joined by ; && | or newline
fn inputs(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let r = xs(&mut s);
        let mut t = String::new();
        for k in 0..(1 + r % 6) {
            if k > 0 { t.push_str(["; ", " && ", " | ", "\n"][(xs(&mut s) % 4) as usize]); }
            t.push_str(CMDS[(xs(&mut s) % 16) as usize]);
        }
        out.push(t);
    }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

// hand / Pruv pairs, in this order
fn lanes<'a>(it: &'a [String], hk: &'a Vec<String>, pk: &'a Vec<String>, n: usize) -> Vec<Lane<'a>> {
    let mut lanes: Vec<Lane<'a>> = vec![
        ("key_hand", Box::new(move || (0..n).map(|i| hand::shell_script_key(black_box(&it[i])).len() as u64).sum())),
        ("key_pruv", Box::new(move || (0..n).map(|i| sol::shell_script_key(black_box(&it[i]))@SB@.len() as u64).sum())),
    ];
    tm_lanes(&mut lanes, it, hk, pk, n);
    lanes
}

fn key_names() -> Vec<String> { vec!["my-delegate.sh".to_string(), "run.cmd".to_string()] }

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let names = key_names();
    let hk = hand::configure_shell_scripts(&names);
    let pk = sol::configure_shell_scripts(&names);
    for pair in lanes(&it, &hk, &pk, n).chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64; 2];
        for lane in pair { black_box((lane.1)()); }
        for round in 0..rounds {
            for k in 0..2 {
                let j = (round + k) % 2;
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
            }
        }
        for j in 0..2 {
            let (name, m, s) = (pair[j].0, median(times[j].clone()), sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"check\":{s}}}");
        }
    }
}

fn mem(n: usize, lane: &str) {
    let it = inputs(n);
    let names = key_names();
    let hk = hand::configure_shell_scripts(&names);
    let pk = sol::configure_shell_scripts(&names);
    let lanes = lanes(&it, &hk, &pk, n);
    let run = &lanes.iter().find(|l| l.0 == lane).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn tm_lanes<'a>(lanes: &mut Vec<Lane<'a>>, it: &'a [String], hk: &'a Vec<String>, pk: &'a Vec<String>, n: usize) {
    lanes.push(("target_hand", Box::new(move || (0..n).map(|i| hit_sum!(hand, hand::shell_delegation_target(black_box(&it[i]), false, hk))).sum())));
    lanes.push(("target_pruv", Box::new(move || (0..n).map(|i| hit_sum!(sol, sol::shell_delegation_target(black_box(&it[i]), false, pk))).sum())));
    lanes.push(("targetw_hand", Box::new(move || (0..n).map(|i| hit_sum!(hand, hand::shell_delegation_target(black_box(&it[i]), true, hk))).sum())));
    lanes.push(("targetw_pruv", Box::new(move || (0..n).map(|i| hit_sum!(sol, sol::shell_delegation_target(black_box(&it[i]), true, pk))).sum())));
    lanes.push(("mark_hand", Box::new(move || (0..n).map(|i| hand::shell_delegation_mark(black_box(&it[i]), false, hk).map_or(0, |s| s.len() as u64)).sum())));
    lanes.push(("mark_pruv", Box::new(move || (0..n).map(|i| sol::shell_delegation_mark(black_box(&it[i]), false, pk).map_or(0, |s| s.len() as u64)).sum())));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
