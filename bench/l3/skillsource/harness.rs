#![allow(dead_code, unused_imports)]
// LMAP-BZ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (cell M or L). The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL is empty (no text
// results). Encodings as judge.mjs: a text is the hex of its UTF-8 bytes (`-` empty), a bool 0 / 1, a name list the
// hexes joined by `,` (`-` empty).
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
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn unlist(h: &str) -> Vec<String> { if h == "-" { Vec::new() } else { h.split(',').map(unhex).collect() } }

// the host's string -> code map (every other string is "other")
macro_rules! engine_code {
    ($m:ident, $e:expr) => {
        match $e { "claude" => $m::engine_claude(), "codex" => $m::engine_codex(), "grok" => $m::engine_grok(),
                   "agy" => $m::engine_agy(), _ => $m::engine_other() }
    };
}
macro_rules! kind_code {
    ($m:ident, $k:expr) => {
        match $k { "plugin" => $m::kind_plugin(), "system" => $m::kind_system(), _ => $m::kind_other() }
    };
}

// C | S engine kind has_path path | N names entry_names   (S: path is passed even when has_path is 0; the port ignores it)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => (format!("{},{},{},{},{},{},{},{}", hand::engine_claude(), hand::engine_codex(), hand::engine_grok(),
                        hand::engine_agy(), hand::engine_other(), hand::kind_plugin(), hand::kind_system(), hand::kind_other()),
                format!("{},{},{},{},{},{},{},{}", sol::engine_claude(), sol::engine_codex(), sol::engine_grok(),
                        sol::engine_agy(), sol::engine_other(), sol::kind_plugin(), sol::kind_system(), sol::kind_other())),
        "S" => {
            let (e, k, has, path) = (unhex(w[1]), unhex(w[2]), w[3] == "1", unhex(w[4]));
            let hv = hand::is_official_skill_source(engine_code!(hand, e.as_str()), kind_code!(hand, k.as_str()), has, &path);
            let sv = sol::is_official_skill_source(engine_code!(sol, e.as_str()), kind_code!(sol, k.as_str()), has, &path);
            ((hv as u8).to_string(), (sv as u8).to_string())
        }
        "N" => {
            let (names, entries) = (unlist(w[1]), unlist(w[2]));
            (hand::pick_catalog_entry(&names, &entries).to_string(), sol::pick_catalog_entry(&names, &entries).to_string())
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `n` skill rows (engine code, kind code, path): each engine, posix and Windows `\` paths, official folders and near
// misses one byte off, about 3 in 10 official
fn rows(n: usize) -> Vec<(i64, i64, String)> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let homes = ["/Users/dev", "C:\\Users\\Dev", "/home/dev", "/Users/dev/Library/Application Support/Lair/engine-homes"];
    let folders: [(i64, &str); 16] = [
        (0, "/.claude/plugins/cache/claude-plugins-official/document-skills/1.2.0/skills/"),
        (0, "/.claude/plugins/marketplaces/claude-plugins-official/plugins/example/skills/"),
        (0, "/.claude/plugins/cache/claude-plugins-officia1/document-skills/1.2.0/skills/"),
        (0, "/.claude/plugins/cache/anthropic-agent-skills/document-skills/skills/"),
        (0, "/.claude/skills/"),
        (1, "/.codex/skills/.system/"),
        (1, "/.codex/skills/.systen/"),
        (1, "/.codex/skills/my-team/"),
        (2, "/.grok/bundled/skills/"),
        (2, "/grok/acc_1/bundled/skills/"),
        (2, "/.grok/bundled/skill/"),
        (2, "/.grok/skills/"),
        (3, "/.gemini/antigravity-cli/builtin/skills/"),
        (3, "/.gemini/antigravity-cli/builtin/skill/"),
        (3, "/.gemini/antigravity/skills/"),
        (4, "/.kiro/skills/"),
    ];
    let names = ["pdf", "docx", "skill-creator", "imagegen", "frontend-design", "결과-정리", "web-artifacts-builder"];
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        let home = homes[(xs(&mut s) % homes.len() as u64) as usize];
        let (engine, folder) = folders[(xs(&mut s) % folders.len() as u64) as usize];
        let name = names[(xs(&mut s) % names.len() as u64) as usize];
        let mut p = format!("{home}{folder}{name}/SKILL.md");
        if home.starts_with("C:") { p = p.replace('/', "\\"); }
        let kind = (xs(&mut s) % 3) as i64;
        v.push((engine, kind, p));
    }
    v
}

// `n` asked names and `n` entry names, near misses (same length, one byte off) and the one match last
fn pick_lists(n: usize) -> (Vec<String>, Vec<String>) {
    let names: Vec<String> = (0..n).map(|i| format!("skill-name-{i:06}-a")).collect();
    let mut entries: Vec<String> = (0..n).map(|i| format!("skill-name-{i:06}-b")).collect();
    entries[n - 1] = names[n / 2].clone();
    (names, entries)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (rs, reps_src) = if cell == "M" { (rows(100), 2000usize) } else { (rows(100_000), 2usize) };
    let ((names, entries), reps_pick) = if cell == "M" { (pick_lists(5), 100_000usize) } else { (pick_lists(1000), 2usize) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("source_hand", Box::new(|| (0..reps_src).map(|_| {
            black_box(&rs).iter().map(|(e, k, p)| hand::is_official_skill_source(*e, *k, true, p) as u64).sum::<u64>()
        }).sum())),
        ("source_pruv", Box::new(|| (0..reps_src).map(|_| {
            black_box(&rs).iter().map(|(e, k, p)| sol::is_official_skill_source(*e, *k, true, p) as u64).sum::<u64>()
        }).sum())),
        ("pick_hand", Box::new(|| (0..reps_pick).map(|_| hand::pick_catalog_entry(black_box(&names), black_box(&entries)) as u64).sum())),
        ("pick_pruv", Box::new(|| (0..reps_pick).map(|_| sol::pick_catalog_entry(black_box(&names), black_box(&entries)) as u64).sum())),
    ];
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
            let (name, m, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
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
