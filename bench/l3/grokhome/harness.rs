#![allow(dead_code, unused_imports)]
// LMAP-BM / LMAP-ZW harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both
// lanes. The compiled Pruv module and hand Rust are the SOL / HAND path slots. One harness serves rs/rust and rs/llvm.
// Encodings as judge.mjs: text hex (`-` empty), text list `L` + hex items, bool 0 / 1, the verdict `<kind>|<text hex>`
// (None 0, Start 1, Error 2). In case lines a text list is `-` or `k<hex>` items joined by `,`.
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
fn l_of(v: &[String]) -> String { "L".to_string() + &v.iter().map(|w| hx(w.as_bytes())).collect::<Vec<_>>().join(",") }
fn b(x: bool) -> String { (x as u8).to_string() }

// the case line's platform code: 0 darwin, 2 win32, 1 and 3 other platforms
macro_rules! plat {
    ($m:ident, $code:expr) => {
        match $code { 0 => $m::Platform::Darwin, 2 => $m::Platform::Win32, _ => $m::Platform::Other }
    };
}
macro_rules! decision {
    ($m:ident, $word:expr) => {
        match $word { "ask" => $m::Decision::Ask, "deny" => $m::Decision::Deny, w => panic!("bad decision {w}") }
    };
}
// grep_start_failure as (kind number, text)
macro_rules! verdict {
    ($m:ident, $code:expr, $e:expr, $bd:expr, $k:expr, $x:expr) => {
        match $m::grep_start_failure($code, $e, $bd, $k, $x) {
            Some(g) => (match g.kind { $m::IssueKind::Start => 1u64, $m::IssueKind::Error => 2u64 }, g.text),
            None => (0u64, String::new()),
        }
    };
}

// C | K tool | H decision reason platform | J ask deny platform | P text | I has name
// | V has jscode code err body keys escaped | T vendor
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (format!("{}|{}|{}|{}|{}", l_of(&hand::ask_tools()), l_of(&hand::deny_tools()), hx(hand::config().as_bytes()),
                        hx(hand::worker_sandbox().as_bytes()), hx(hand::redacted().as_bytes())),
                format!("{}|{}|{}|{}|{}", l_of(&sol::ask_tools()), l_of(&sol::deny_tools()), hx(sol::config().as_bytes()),
                        hx(sol::worker_sandbox().as_bytes()), hx(sol::redacted().as_bytes()))),
        "K" => { let t = unhex(w[1]); (b(hand::grok_asks(&t)), b(sol::grok_asks(&t))) }
        "H" => {
            let (d, r, pl) = (unhex(w[1]), unhex(w[2]), w[3].parse::<i64>().unwrap());
            (hx(hand::hook_command(decision!(hand, d.as_str()), &r, plat!(hand, pl)).as_bytes()),
             hx(sol::hook_command(decision!(sol, d.as_str()), &r, plat!(sol, pl)).as_str().as_bytes()))
        }
        "J" => {
            let (a, d, pl) = (unhex(w[1]), unhex(w[2]), w[3].parse::<i64>().unwrap());
            (hx(hand::hook_file(&a, &d, plat!(hand, pl)).as_bytes()),
             hx(sol::hook_file(&a, &d, plat!(sol, pl)).as_str().as_bytes()))
        }
        "P" => {
            let t = unhex(w[1]);
            (b(hand::rg_start_failure(&t)) + "|" + &b(hand::is_ripgrep_start_failure(&t)),
             b(sol::rg_start_failure(&t)) + "|" + &b(sol::is_ripgrep_start_failure(&t)))
        }
        "I" => {
            let (has, t) = (w[1] == "1", unhex(w[2]));
            (b(hand::is_grep_tool(has, &t)), b(sol::is_grep_tool(has, &t)))
        }
        "V" => {
            let (has, code, e, bd, k, x) = (w[1] == "1", w[3].parse::<i64>().unwrap(), unhex(w[4]), unhex(w[5]), names(w[6]), names(w[7]));
            let code = if has { Some(code) } else { None };
            let (hk, ht) = verdict!(hand, code, &e, &bd, &k, &x);
            let (pk, pt) = verdict!(sol, code, &e, &bd, &k, &x);
            (format!("{hk}|{}", hx(ht.as_bytes())), format!("{pk}|{}", hx(pt.as_bytes())))
        }
        "T" => {
            let v = unhex(w[1]);
            (hx(hand::worker_sandbox_toml(&v).as_bytes()), hx(sol::worker_sandbox_toml(&v).as_str().as_bytes()))
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// tool names as grok sends them: the 9 asked names, MCP names (server__tool), plain names that miss (read, grep, …)
fn perf_tools(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let pool = ["run_terminal_command", "write", "search_replace", "use_tool", "image_gen", "image_edit", "image_to_video",
                "reference_to_video", "workflow", "read_file", "grep", "list_dir", "web_search", "todo_write", "view_image"];
    (0..n).map(|_| {
        let r = xs(&mut s);
        if r % 5 == 0 { format!("server{}__tool_{}", r % 7, r % 13) } else { pool[(r % pool.len() as u64) as usize].to_string() }
    }).collect()
}

// rg stderr: lines of rg-like errors with whitespace runs and a key every ~200 bytes, the start phrase at the end
fn perf_err(n: usize, keys: &[String]) -> String {
    let mut s: u64 = 0xD1B54A32D192ED03;
    let mut t = String::with_capacity(n + 64);
    while t.len() + 40 < n {
        let r = xs(&mut s);
        t.push_str(["rg: ./src/x.ts: ", "IO error  for operation\t", "글자 오류 ", "No such file\n\n", "  regex parse "][(r % 5) as usize]);
        if r % 8 == 0 { t.push_str(&keys[(r / 8 % keys.len() as u64) as usize]); t.push(' '); }
    }
    t.push_str("Failed To Launch rg");
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let big = cell == "L";
    // M asks is one name; one call is below the timer's resolution, so the M cell is timed as 1,000 back-to-back
    // driver loops over that one name and reported per round of 1,000 (README "Perf")
    let (tools, asks_reps) = if big { (perf_tools(10_000), 1) } else { (perf_tools(1), 1000) };
    let calls = if big { 1000 } else { 1 };
    let keys: Vec<String> = (0..8).map(|k| format!("xai-{k}abcdefghijklmnop{k}")).collect();
    let escaped: Vec<String> = Vec::new();
    let err = perf_err(if big { 1 << 20 } else { 200 }, &keys);
    let ask = "Lair asks you before this tool runs. 'Approve' in the app.";
    let deny = "Lair cannot handle this tool \"here\".\nUse another way.";
    let vendor = "/Users/someone/Library/Application Support/Lair/engine-homes/grok/vendor\t\"q\"\\";
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("asks_hand", Box::new(|| (0..asks_reps).map(|_| tools.iter().filter(|t| hand::grok_asks(black_box(t))).count() as u64).sum())),
        ("asks_pruv", Box::new(|| (0..asks_reps).map(|_| tools.iter().filter(|t| sol::grok_asks(black_box(t))).count() as u64).sum())),
        ("verdict_hand", Box::new(|| { let (k, t) = verdict!(hand, Some(2), black_box(&err), "", &keys, &escaped); k + t.len() as u64 })),
        ("verdict_pruv", Box::new(|| { let (k, t) = verdict!(sol, Some(2), black_box(&err), "", &keys, &escaped); k + t.len() as u64 })),
        ("hook_hand", Box::new(|| (0..calls).map(|i| hand::hook_file(black_box(ask), deny, plat!(hand, i % 3)).len() as u64).sum())),
        ("hook_pruv", Box::new(|| (0..calls).map(|i| sol::hook_file(black_box(ask), deny, plat!(sol, i % 3)).as_str().len() as u64).sum())),
        ("toml_hand", Box::new(|| (0..calls).map(|_| hand::worker_sandbox_toml(black_box(vendor)).len() as u64).sum())),
        ("toml_pruv", Box::new(|| (0..calls).map(|_| sol::worker_sandbox_toml(black_box(vendor)).as_str().len() as u64).sum())),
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
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_round\":{al},\"peak_bytes\":{},\"check\":{sum}}}", peaks[j]);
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
