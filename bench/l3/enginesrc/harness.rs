#![allow(dead_code, unused_imports)]
// LMAP-BH harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes;
// `mem <cell> <lane>` runs one round of one lane and prints its allocations and peak heap bytes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods; both take the same Rust shapes (`EngineId`,
// `Option<String>`) and give records (`Option<NpmRoot>`, `Option<BrewCask>`, `GrokCli`). A Pruv String is a std String
// on rs/rust, a PruvText on rs/llvm, both read as bytes through `By` (@BY@ adds the rs/llvm impl).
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
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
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

// an absent field prints `_`
fn opt<T: By>(s: &Option<T>) -> String {
    match s { Some(t) => hex(t), None => "_".to_string() }
}

// the judge's engine number -> the enum (NPM_PACKAGES order); only the harness knows the numbers
macro_rules! engine {
    ($m:ident, $k:expr) => {
        match $k {
            0 => $m::EngineId::Claude, 1 => $m::EngineId::Codex, 2 => $m::EngineId::Grok, 3 => $m::EngineId::Opencode,
            4 => $m::EngineId::Agy, 5 => $m::EngineId::Qwen, 6 => $m::EngineId::Kiro, 7 => $m::EngineId::Gemini,
            8 => $m::EngineId::Copilot, 9 => $m::EngineId::Cursor,
            e => panic!("bad engine {e}"),
        }
    };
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
                    _ => {
                        let value = if t[1] == "u" { None } else { Some(a.to_string()) };
                        $m::unset_or(&value, &bb, w)
                    }
                };
                b(r).to_string()
            }
            "R" => match $m::npm_root(a, engine!($m, t[2].parse::<u32>().unwrap()), t[3] == "1") {
                Some(r) => format!("S{},{}", hex(&r.root), hex(&r.modules)),
                None => "N-,-".to_string(),
            },
            "B" => match $m::brew_cask(a, engine!($m, t[2].parse::<u32>().unwrap()), t[3] == "1") {
                Some(r) => format!("S{},{}", hex(&r.prefix), hex(&r.cask)),
                None => "N-,-".to_string(),
            },
            "Q" => hex(&$m::quote_for_command(a, t[2] == "1")),
            "G" => {
                let r = $m::parse_grok_cli(a);
                format!("{}|{}|{}", opt(&r.installer), opt(&r.channel), b(r.ambiguous))
            }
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
                        sum += if npm {
                            match $m::npm_root(black_box(p), $m::EngineId::Codex, w) { Some(r) => r.root.by().len() as u64, None => 0 }
                        } else {
                            match $m::brew_cask(black_box(p), $m::EngineId::Codex, w) { Some(r) => r.prefix.by().len() as u64, None => 0 }
                        };
                    }
                    sum
                })));
            }
            // parseGrokCli on a config of n bytes
            "grok" => {
                let t: &'static String = Box::leak(Box::new(grok_config(n)));
                let reps = (8_000_000 / n).max(1);
                v.push((format!("grok_{}", $tag), reps, Box::new(move || {
                    let mut sum = 0u64;
                    for _ in 0..reps {
                        let r = $m::parse_grok_cli(black_box(t.as_str()));
                        sum += r.installer.as_ref().map_or(0, |s| s.by().len() as u64)
                            + r.channel.as_ref().map_or(0, |s| s.by().len() as u64) + r.ambiguous as u64;
                    }
                    sum
                })));
            }
            c => panic!("bad cell {c}"),
        }
        v
    }};
}

fn perf(rounds: usize, cell: &str, only: Option<&str>) {
    let cell: &'static str = Box::leak(cell.to_string().into_boxed_str());
    let mut all = lanes!(hand, cell, "hand");
    all.extend(lanes!(sol, cell, "pruv"));
    for (name, calls, f) in all.iter() {
        if let Some(lane) = only {
            // `mem`: one round of one lane (inputs are built before, so they are not counted)
            if name != lane { continue; }
            let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
            PEAK.store(live, Ordering::Relaxed);
            black_box(f());
            println!("{{\"allocs\":{},\"peak_bytes\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
            continue;
        }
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
        "perf" => perf(args[2].parse().unwrap(), &args[3], None),
        "mem" => perf(0, &args[2], Some(&args[3])),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
