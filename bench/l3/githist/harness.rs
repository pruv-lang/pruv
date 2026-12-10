#![allow(dead_code, unused_imports)]
// LMAP-AT / LMAP-ACK harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <size>` times
// both lanes of a cell in alternation; `mem <cell> <size> <hand|pruv>` runs one lane once and prints its allocations and
// peak heap (run.py reads the max RSS of that process). A cell is `NM` / `NL` (parse_name_status, size = files) or `CM` /
// `CL` (records, size = bytes). The compiled Pruv module is @SOL@, the hand Rust @HAND@. Texts are hex UTF-8 (`-` is the
// empty text). A Pruv String result is read through @SB@ (`.as_bytes()` on rs/rust, `.as_slice()` of the owned bytes an
// rs/llvm entry returns); the encodings are judge.mjs's. Rows are built from the records here, only in the harness.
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

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn words(v: &[String]) -> String { v.iter().map(|w| hx(w.as_bytes())).collect::<Vec<_>>().join(",") }
fn b(x: bool) -> &'static str { if x { "1" } else { "0" } }
fn join<T>(v: &[T], f: impl Fn(&T) -> String) -> String { v.iter().map(f).collect::<Vec<_>>().join(",") }

// The hand and the Pruv records have the same field and variant names, so one body reads both.
macro_rules! rows {
    ($name:ident, $lane:ident) => {
        mod $name {
            use super::{b, hx, join, $lane as m};
            pub fn kind(k: &m::Kind) -> u64 {
                match k { m::Kind::Modified => 0, m::Kind::Added => 1, m::Kind::Deleted => 2, m::Kind::Renamed => 3 }
            }
            pub fn name_status(t: &str, cut: bool) -> String {
                let r = m::parse_name_status(t, cut);
                let r = r.as_slice();
                format!("P{}|O{}|H{}|K{}", join(r, |f| hx(f.path.as_bytes())),
                    join(r, |f| hx(f.old_path.as_ref().map_or(&[][..], |o| o.as_bytes()))),
                    join(r, |f| b(f.old_path.is_some()).to_string()), join(r, |f| kind(&f.kind).to_string()))
            }
            pub fn refs(t: &str) -> String {
                let r = m::parse_refs(t);
                let r = r.as_slice();
                format!("N{}|K{}|H{}", join(r, |x| hx(x.name.as_bytes())), join(r, |x| match x.kind {
                    m::RefKind::Branch => "0".to_string(), m::RefKind::Head => "1".to_string(),
                    m::RefKind::Tag => "2".to_string(), m::RefKind::Remote => "3".to_string() }),
                    join(r, |x| b(x.head).to_string()))
            }
            pub fn track(t: &str) -> String {
                let r = m::track_counts(t);
                format!("A{}|B{}", r.ahead, r.behind)
            }
        }
    };
}
rows!(hand_rows, hand);
rows!(sol_rows, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[2]);
    let t = t.as_str();
    let (h, p) = match w[0] {
        "N" => (hand_rows::name_status(t, w[1] == "1"), sol_rows::name_status(t, w[1] == "1")),
        "R" => (hand_rows::refs(t), sol_rows::refs(t)),
        "C" => (format!("C{}", words(&hand::records(t))), format!("C{}", words(sol::records(t).as_slice()))),
        "G" => (format!("G{}", hx(hand::config_key(t).as_bytes())), format!("G{}", hx(sol::config_key(t)@SB@))),
        "T" => (hand_rows::track(t), sol_rows::track(t)),
        "U" => (match hand::unquote(t) { Some(s) => format!("U{}", hx(s.as_bytes())), None => "wait".into() },
                match sol::unquote(t) { Some(s) => format!("U{}", hx(s.as_bytes())), None => "wait".into() }),
        "F" => (format!("F{}", hx(hand::first_line(t).as_bytes())), format!("F{}", hx(sol::first_line(t)@SB@))),
        "P" => (format!("P{}", b(hand::checked_path(t))), format!("P{}", b(sol::checked_path(t)))),
        "O" => (format!("O{}|{}", b(hand::checked_oid(t)), b(hand::is_oid(t))), format!("O{}|{}", b(sol::checked_oid(t)), b(sol::is_oid(t)))),
        "K" => (format!("{}|{}|{}|{}|11", hand::files_max(), hand::output_limit(), hand::fs(), hand::rs()),
                format!("{}|{}|{}|{}|11", sol::files_max(), sol::output_limit(), sol::fs(), sol::rs())),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `git log --name-status -z` style output for `files` files: status, path (and from/to for R/C), NUL separated.
fn name_status(files: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut out = String::new();
    for f in 0..files {
        let path = format!("src/module{}/part{}/file_{f}.rs", f % 37, f % 11);
        match xs(&mut s) % 8 {
            0 => out.push_str(&format!("R087\0old/{path}\0{path}\0")),
            1 => out.push_str(&format!("A\0{path}\0")),
            2 => out.push_str(&format!("D\0{path}\0")),
            3 => out.push_str(&format!("C100\0{path}\0copy/{path}\0")),
            _ => out.push_str(&format!("M\0{path}\0")),
        }
    }
    out
}

// `git log` output with RS-ended records of about `bytes` bytes: FS separated fields, a newline before each record.
fn log_text(bytes: usize) -> String {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let mut out = String::with_capacity(bytes + 512);
    let mut k = 0;
    while out.len() < bytes {
        let oid: String = (0..40).map(|_| char::from(b"0123456789abcdef"[(xs(&mut s) % 16) as usize])).collect();
        out.push_str(&format!("\n{oid}\x1f{oid}\x1fAuthor Name\x1fauthor@example.com\x1f2026-12-04T10:00:00+09:00\x1fHEAD -> refs/heads/main, tag: refs/tags/v{k}\x1fcommit subject number {k} with some words\x1e"));
        k += 1;
    }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn input(cell: &str, size: usize) -> String {
    if cell.starts_with('N') { name_status(size) } else { log_text(size) }
}

// One call and one read of its result.
fn lane(cell: &str, port: bool, d: &str) -> u64 {
    macro_rules! status {
        ($m:ident) => {
            $m::parse_name_status(black_box(d), true).as_slice().iter().map(|f|
                f.path.len() as u64 * 8 + f.old_path.as_ref().map_or(0, |o| o.len() as u64) * 8 + match f.kind {
                    $m::Kind::Modified => 0, $m::Kind::Added => 1, $m::Kind::Deleted => 2, $m::Kind::Renamed => 3 }).sum()
        };
    }
    match (cell.starts_with('N'), port) {
        (true, false) => status!(hand),
        (true, true) => status!(sol),
        (false, false) => hand::records(black_box(d)).iter().map(|p| p.len() as u64).sum(),
        (false, true) => sol::records(black_box(d)).as_slice().iter().map(|p| p.len() as u64).sum(),
    }
}

// The input is built once; hand and Pruv alternate, and the order flips every round.
fn perf(rounds: usize, cell: &str, size: usize) {
    let d = input(cell, size);
    let mut times = [Vec::new(), Vec::new()];
    let mut sums = [0u64; 2];
    black_box(lane(cell, false, &d));
    black_box(lane(cell, true, &d));
    for r in 0..rounds {
        for k in 0..2 {
            let port = (k + r) % 2;
            let t = Instant::now();
            sums[port] = black_box(lane(cell, port == 1, &d));
            times[port].push(t.elapsed().as_nanos());
        }
    }
    let [h, p] = times;
    println!("{{\"bytes\":{},\"hand_ns\":{},\"pruv_ns\":{},\"check\":{}}}", d.len(), median(h), median(p), sums[0] == sums[1]);
}

fn mem(cell: &str, size: usize, port: bool) {
    let d = input(cell, size);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    black_box(lane(cell, port, &d));
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n = |i: usize| args[i].parse::<usize>().unwrap();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(n(2), &args[3], n(4)),
        "mem" => mem(&args[2], n(3), args[4] == "pruv"),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <size> | mem <cell> <size> <hand|pruv>"),
    }
}
