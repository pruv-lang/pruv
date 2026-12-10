#![allow(dead_code, unused_imports)]
// LMAP-BL / LMAP-ZV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both
// lanes. The compiled Pruv module and hand Rust are the SOL / HAND path slots. One harness serves rs/rust and rs/llvm.
// Encodings as judge.mjs: text hex (`-` empty), kind list `K` + the Lair kind names joined by `,`, bool 0 / 1, the
// JSONC step `1|<hex>` or `0|` (None). In case lines a text list is `-` or `k<hex>` items joined by `,`.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
            PEAK.fetch_max(live, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Meter = Meter;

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
fn k_of(v: Vec<&str>) -> String { "K".to_string() + &v.join(",") }
macro_rules! kinds {
    ($var:ident, $rec:ident, $m:ident) => {
        fn $var(v: &[$m::VarKind]) -> String {
            k_of(v.iter().map(|k| match k {
                $m::VarKind::Input => "input",
                $m::VarKind::FileRef => "file-ref",
                $m::VarKind::Variable => "variable",
            }).collect())
        }
        fn $rec(v: &[$m::ReconnectKind]) -> String {
            k_of(v.iter().map(|k| match k {
                $m::ReconnectKind::Input => "input",
                $m::ReconnectKind::FileRef => "file-ref",
                $m::ReconnectKind::CommandVariable => "command-variable",
            }).collect())
        }
    };
}
kinds!(hand_vars, hand_recs, hand);
kinds!(sol_vars, sol_recs, sol);
fn b(x: bool) -> String { (x as u8).to_string() }

// J text | C text | P platform a b | V text | K text | F flag | S keys escaped args
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "J" => {
            let t = unhex(w[1]);
            let hj = match hand::jsonc_text(&t) {
                Some(s) => format!("1|{}", hx(hand::remove_trailing_commas(&s).as_bytes())),
                None => "0|".to_string(),
            };
            let pj = match sol::jsonc_text(&t) {
                Some(s) => format!("1|{}", hx(sol::remove_trailing_commas(&s).as_str().as_bytes())),
                None => "0|".to_string(),
            };
            (hj, pj)
        }
        "C" => { let t = unhex(w[1]); (hx(hand::remove_trailing_commas(&t).as_bytes()), hx(sol::remove_trailing_commas(&t).as_str().as_bytes())) }
        "P" => {
            let (x, y) = (unhex(w[2]), unhex(w[3]));
            let (hp, sp) = match w[1] {
                "1" => (hand::Platform::Darwin, sol::Platform::Darwin),
                "2" => (hand::Platform::Win32, sol::Platform::Win32),
                _ => (hand::Platform::Other, sol::Platform::Other),
            };
            (b(hand::same_path_text(&x, &y, hp)), b(sol::same_path_text(&x, &y, sp)))
        }
        "V" => { let t = unhex(w[1]); (hand_vars(&hand::find_variables(&t)), sol_vars(&sol::find_variables(&t))) }
        "K" => { let t = unhex(w[1]); (hand_recs(&hand::command_kinds(&t)), sol_recs(&sol::command_kinds(&t))) }
        "F" => { let t = unhex(w[1]); (b(hand::secret_flag(&t)), b(sol::secret_flag(&t))) }
        "S" => {
            let (k, e, a) = (names(w[1]), names(w[2]), names(w[3]));
            (b(hand::secret_looking(&a, &k, &e)), b(sol::secret_looking(&a, &k, &e)))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// a VS Code style settings.json of about n bytes: line and block comments, strings with `//`, `/*`, escapes and
// multi-byte text, trailing commas before `}` and `]`
fn perf_jsonc(n: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut t = String::with_capacity(n + 256);
    t.push_str("{\n  // settings\n");
    let mut k = 0usize;
    while t.len() < n {
        let r = xs(&mut s) % 8;
        match r {
            0 => t.push_str(&format!("  // comment {k} with \"quotes\" and a, trailing}}\n")),
            1 => t.push_str(&format!("  /* block {k}\n     second line */ \"b{k}\": true,\n")),
            2 => t.push_str(&format!("  \"url{k}\": \"https://example.com/a//b/*c*/\",\n")),
            3 => t.push_str(&format!("  \"arr{k}\": [1, 2, 3,\n  ],\n")),
            4 => t.push_str(&format!("  \"esc{k}\": \"a \\\"q\\\" \\\\ 글자 😀\",\n")),
            5 => t.push_str(&format!("  \"obj{k}\": {{ \"x\": 1, \"y\": \"z\", }},\n")),
            _ => t.push_str(&format!("  \"editor.fontSize{k}\": {},\n", 10 + r)),
        }
        k += 1;
    }
    t.push_str("  \"last\": 0,\n}\n");
    t
}

// an MCP value of about n bytes: `${...}` / `{env:..}` / `{file:..}` / `$NAME` / `%NAME%` / `%E2%80%` pieces in text
fn perf_value(n: usize) -> String {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let parts = ["--flag ", "${input:token} ", "${env:HOME}/x ", "{env:API_KEY} ", "{file:~/.k} ", "a%E2%80%b ",
                 "path/to/bin ", "=$NAME ", "%APPDATA% ", "${workspaceFolder} ", "글자 "];
    let mut t = String::with_capacity(n + 32);
    while t.len() < n {
        t.push_str(parts[(xs(&mut s) % parts.len() as u64) as usize]);
    }
    let mut cut = n.min(t.len());
    while !t.is_char_boundary(cut) { cut -= 1; }
    t.truncate(cut);
    t
}

// n args of a server command line: flags, `--x=value`, values, paths; no arg holds a key and no flag is secret, so
// every arg runs the whole check (8 keys, 2 escaped forms)
fn perf_args(n: usize) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut s: u64 = 0xA0761D6478BD642F;
    let keys: Vec<String> = (0..8).map(|k| format!("sk-test-{k}-{:016x}", xs(&mut s))).collect();
    let escaped: Vec<String> = vec!["sk\\\"q-0123456789".to_string(), "sk\\\\b-0123456789".to_string()];
    let parts = ["--port", "8080", "--config=/etc/mcp/server.json", "-y", "@scope/server-name", "--verbose",
                 "--name=my-server", "/usr/local/bin/node", "--timeout=30", "stdio"];
    let args: Vec<String> = (0..n).map(|_| parts[(xs(&mut s) % parts.len() as u64) as usize].to_string()).collect();
    (args, keys, escaped)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, size: &str) {
    let large = size == "L";
    let jsonc = perf_jsonc(if large { 4 << 20 } else { 4 << 10 });
    let value = perf_value(if large { 64 << 10 } else { 64 });
    let (args, keys, escaped) = perf_args(if large { 10_000 } else { 8 });
    // M cells are repeated inside a round so a round is long enough to time
    let reps = if large { 1 } else { 256 };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("jsonc_hand", Box::new(|| (0..reps).map(|_| hand::remove_trailing_commas(&hand::jsonc_text(black_box(&jsonc)).unwrap()).len() as u64).sum())),
        ("jsonc_pruv", Box::new(|| (0..reps).map(|_| { let s = sol::jsonc_text(black_box(&jsonc)).unwrap(); sol::remove_trailing_commas(&s).as_str().len() as u64 }).sum())),
        ("vars_hand", Box::new(|| (0..reps * 16).map(|_| hand::find_variables(black_box(&value)).len() as u64).sum())),
        ("vars_pruv", Box::new(|| (0..reps * 16).map(|_| sol::find_variables(black_box(&value)).len() as u64).sum())),
        ("secret_hand", Box::new(|| (0..reps).map(|_| hand::secret_looking(black_box(&args), &keys, &escaped) as u64).sum())),
        ("secret_pruv", Box::new(|| (0..reps).map(|_| sol::secret_looking(black_box(&args), &keys, &escaped) as u64).sum())),
    ];
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        let mut peaks = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let live0 = LIVE.load(Ordering::Relaxed);
                PEAK.store(live0, Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
                peaks[j] = peaks[j].max(PEAK.load(Ordering::Relaxed) - live0);
            }
        }
        for j in 0..2 {
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{size}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"peak_bytes\":{},\"check\":{sum}}}", peaks[j]);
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
