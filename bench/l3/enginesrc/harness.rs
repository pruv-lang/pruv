#![allow(dead_code, unused_imports)]
// LMAP-BH harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods; every entry takes `&str` / `i64` / `bool` and
// gives `bool` / a String: a std String on rs/rust, a PruvOwned<u8> on rs/llvm, both read as bytes through `By`
// (@BY@ adds the rs/llvm impl).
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

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

trait By { fn by(&self) -> &[u8]; }
impl By for String { fn by(&self) -> &[u8] { self.as_bytes() } }
impl By for str { fn by(&self) -> &[u8] { self.as_bytes() } }
@BY@

fn hex<T: By + ?Sized>(s: &T) -> String {
    let s = s.by();
    if s.is_empty() { return "-".to_string(); }
    s.iter().map(|b| format!("{b:02x}")).collect()
}

// A text as the case writes it: `-` or chunks `<hex>*<count>` joined by `,`, each chunk repeated count times.
fn text_of(t: &str) -> String {
    let mut s = String::new();
    if t == "-" || t == "u" { return s; }
    for chunk in t.split(',') {
        let (h, k) = chunk.split_once('*').unwrap();
        let piece = unhex(h);
        for _ in 0..k.parse::<usize>().unwrap() { s.push_str(&piece); }
    }
    s
}

fn b(x: bool) -> &'static str { if x { "1" } else { "0" } }

// a `has` + text pair: the text when present, `_` when absent and empty, `X<hex>` when absent but a text came back
fn opt<T: By + ?Sized>(has: bool, s: &T) -> String {
    if has { hex(s) } else if s.by().is_empty() { "_".to_string() } else { format!("X{}", hex(s)) }
}

// One case on one lane: `$m` the module. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let t: Vec<&str> = $line.split(' ').collect();
        let a = text_of(t[1]);
        let a = a.as_str();
        match t[0] {
            "N" => hex(&$m::norm(a, t[2] == "1")),
            "I" | "C" | "S" | "U" => {
                let bb = text_of(t[2]);
                let w = t[3] == "1";
                let r = match t[0] {
                    "I" => $m::inside(a, &bb, w),
                    "C" => $m::contains(a, &bb, w),
                    "S" => $m::same(a, &bb, w),
                    _ => $m::unset_or(a, &bb, w),
                };
                b(r).to_string()
            }
            "R" | "B" => {
                let e: i64 = t[2].parse().unwrap();
                let w = t[3] == "1";
                let (has, x, y) = if t[0] == "R" {
                    ($m::npm_root_has(a, e, w), $m::npm_root_root(a, e, w), $m::npm_root_modules(a, e, w))
                } else {
                    ($m::brew_cask_has(a, e, w), $m::brew_cask_prefix(a, e, w), $m::brew_cask_cask(a, e, w))
                };
                if has { format!("S{},{}", hex(&x), hex(&y)) } else { format!("N{},{}", hex(&x), hex(&y)) }
            }
            "Q" => hex(&$m::quote_for_command(a, t[2] == "1")),
            "G" => format!("{}|{}|{}",
                opt($m::parse_grok_cli_has_installer(a), &$m::parse_grok_cli_installer(a)),
                opt($m::parse_grok_cli_has_channel(a), &$m::parse_grok_cli_channel(a)),
                b($m::parse_grok_cli_ambiguous(a))),
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `k`-th of the paths a host compares: Unix and Windows forms, trailing slashes, an npm and a Caskroom path
fn path_of(k: usize, win: bool) -> String {
    let base = if win { format!("C:\\Users\\Me\\AppData\\Roaming\\npm\\node_modules\\Pkg-{}\\", k % 37) }
               else { format!("/Users/me/Projects/app-{}/src/backend/", k % 37) };
    if k % 3 == 0 { base + "engine-source.ts" } else { base }
}
// a path of about `bytes`: deep folders, the package (npm) / cask (brew) near the end
fn long_path(bytes: usize, npm: bool) -> String {
    let mut s = String::from("/opt/homebrew");
    while s.len() + 64 < bytes { s.push_str("/Some Folder/한글 폴더/deeper"); }
    if npm { s.push_str("/lib/node_modules/@openai/codex-old/x/node_modules/@openai/codex/bin/codex.js"); }
    else { s.push_str("/Caskroom/codex/0.130.0/codex-aarch64-apple-darwin"); }
    s
}
// a config.toml of about `bytes`: other sections, comments, quoted keys, the `[cli]` part at the end
fn grok_config(bytes: usize) -> String {
    let block = "[model]\nname = \"grok-4\" # default\n'temperature' = 0.7\n# a comment line with cli.channel words\n\n\
                 [ui]\ntheme = 'dark'\nwidth = 120\r\n";
    let mut s = String::with_capacity(bytes + 256);
    while s.len() + block.len() + 80 < bytes { s.push_str(block); }
    s.push_str("[\"cli\"]  # managed\ninstaller = \"npm\"\n'channel' = stable # pinned\n");
    s
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// one perf lane: (name, calls per round, the round)
type Lane = (String, usize, Box<dyn Fn() -> u64>);

macro_rules! lanes {
    ($m:ident, $cell:expr, $tag:literal) => {{
        let cell: &'static str = $cell;
        let f: Vec<&'static str> = cell.split(':').collect();
        let mut v: Vec<Lane> = Vec::new();
        let n: usize = f[1].parse().unwrap();
        match f[0] {
            // norm / inside / contains / same over n paths (Unix and Windows halves)
            "paths" => {
                let ps: &'static Vec<String> = Box::leak(Box::new((0..n).map(|k| path_of(k, k % 2 == 1)).collect()));
                let reps = (100_000 / n).max(1);
                v.push((format!("norm_{}", $tag), reps * n, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps { for (k, p) in ps.iter().enumerate() { sum += $m::norm(black_box(p), k % 2 == 1).by().len() as u64; } }
                    sum
                })));
                v.push((format!("inside_{}", $tag), reps * n, Box::new(move || {
                    let mut sum = 0u64;
                    let dirs = ["/Users/me/Projects/app-3", "c:/users/me/appdata/roaming/npm"];
                    for _ in 0..reps { for (k, p) in ps.iter().enumerate() { sum += $m::inside(black_box(p), dirs[k % 2], k % 2 == 1) as u64; } }
                    sum
                })));
                v.push((format!("contains_{}", $tag), reps * n, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps { for (k, p) in ps.iter().enumerate() { sum += $m::contains(black_box(p), "node_modules", k % 2 == 1) as u64; } }
                    sum
                })));
                v.push((format!("same_{}", $tag), reps * n, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps { for (k, p) in ps.iter().enumerate() { sum += $m::same(black_box(p), &ps[(k + 37) % n], k % 2 == 1) as u64; } }
                    sum
                })));
            }
            // npmRoot / brewCask on one path of n bytes
            "npm" | "brew" => {
                let npm = f[0] == "npm";
                let p: &'static String = Box::leak(Box::new(long_path(n, npm)));
                let reps = (4_000_000 / n).max(1);
                v.push((format!("{}_{}", f[0], $tag), reps, Box::new(move || {
                    let mut sum = 0u64;
                    for k in 0..reps {
                        let w = k % 2 == 1;
                        sum += if npm { $m::npm_root_root(black_box(p), 1, w).by().len() as u64 }
                               else { $m::brew_cask_prefix(black_box(p), 1, w).by().len() as u64 };
                    }
                    sum
                })));
            }
            // parseGrokCli on a config of n bytes (the five field entries)
            "grok" => {
                let t: &'static String = Box::leak(Box::new(grok_config(n)));
                let reps = (8_000_000 / n).max(1);
                v.push((format!("grok_{}", $tag), reps, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps {
                        let t = black_box(t.as_str());
                        sum += $m::parse_grok_cli_installer(t).by().len() as u64 + $m::parse_grok_cli_channel(t).by().len() as u64
                            + $m::parse_grok_cli_ambiguous(t) as u64;
                    }
                    sum
                })));
            }
            c => panic!("bad cell {c}"),
        }
        v
    }};
}

fn perf(rounds: usize, cell: &str) {
    let cell: &'static str = Box::leak(cell.to_string().into_boxed_str());
    let mut all = lanes!(hand, cell, "hand");
    all.extend(lanes!(sol, cell, "pruv"));
    for (name, calls, f) in all.iter() {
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
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
