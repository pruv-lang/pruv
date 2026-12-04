#![allow(dead_code, unused_imports)]
// LMAP-AT harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M files> <L files> <M bytes>
// <L bytes>` times both lanes. The compiled Pruv module is @SOL@, the hand Rust @HAND@. Texts are hex UTF-8 (`-` is the
// empty text). A Pruv String result is read through @SB@ (`.as_bytes()` on rs/rust, `.as_slice()` of the owned bytes an
// rs/llvm entry returns; the Option<String> of unquote is a String on both); Vec results through `.as_slice()` on both. The encodings are judge.mjs's.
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

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn words(v: &[String]) -> String { v.iter().map(|w| hx(w.as_bytes())).collect::<Vec<_>>().join(",") }
fn nums(v: &[i64]) -> String { v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",") }
fn bits(v: &[bool]) -> String { v.iter().map(|&x| if x { "1" } else { "0" }).collect::<Vec<_>>().join(",") }
fn b(x: bool) -> &'static str { if x { "1" } else { "0" } }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[2]);
    let t = t.as_str();
    let (h, p) = match w[0] {
        "N" => {
            let cut = w[1] == "1";
            (format!("P{}|O{}|H{}|K{}", words(&hand::parse_name_status_paths(t, cut)), words(&hand::parse_name_status_old_paths(t, cut)),
                bits(&hand::parse_name_status_has_old(t, cut)), nums(&hand::parse_name_status_kinds(t, cut))),
             format!("P{}|O{}|H{}|K{}", words(sol::parse_name_status_paths(t, cut).as_slice()),
                words(sol::parse_name_status_old_paths(t, cut).as_slice()), bits(sol::parse_name_status_has_old(t, cut).as_slice()),
                nums(sol::parse_name_status_kinds(t, cut).as_slice())))
        }
        "R" => (format!("N{}|K{}|H{}", words(&hand::parse_refs_names(t)), nums(&hand::parse_refs_kinds(t)), bits(&hand::parse_refs_head(t))),
                format!("N{}|K{}|H{}", words(sol::parse_refs_names(t).as_slice()), nums(sol::parse_refs_kinds(t).as_slice()),
                    bits(sol::parse_refs_head(t).as_slice()))),
        "C" => (format!("C{}", words(&hand::records(t))), format!("C{}", words(sol::records(t).as_slice()))),
        "G" => (format!("G{}", hx(hand::config_key(t).as_bytes())), format!("G{}", hx(sol::config_key(t)@SB@))),
        "T" => (format!("A{}|B{}", hand::track_ahead(t), hand::track_behind(t)), format!("A{}|B{}", sol::track_ahead(t), sol::track_behind(t))),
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

fn run_lanes(cell: &str, bytes: usize, files: usize, rounds: usize, lanes: &[(&str, Box<dyn Fn() -> u64 + '_>)]) {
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
        println!("{{\"cell\":\"{cell}\",\"lane\":\"{name}\",\"bytes\":{bytes},\"files\":{files},\"median_ns\":{},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            median(times));
    }
}

fn perf(rounds: usize, nm: usize, nl: usize, bm: usize, bl: usize) {
    for (cell, n) in [("NM", nm), ("NL", nl)] {
        let d = name_status(n);
        let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
            ("paths_hand", Box::new(|| hand::parse_name_status_paths(black_box(&d), true).iter().map(|p| p.len() as u64).sum())),
            ("paths_pruv", Box::new(|| sol::parse_name_status_paths(black_box(&d), true).as_slice().iter().map(|p| p.len() as u64).sum())),
            ("kinds_hand", Box::new(|| hand::parse_name_status_kinds(black_box(&d), true).iter().map(|&x| x as u64).sum())),
            ("kinds_pruv", Box::new(|| sol::parse_name_status_kinds(black_box(&d), true).as_slice().iter().map(|&x| x as u64).sum())),
        ];
        run_lanes(cell, d.len(), n, rounds, &lanes);
    }
    for (cell, bytes) in [("CM", bm), ("CL", bl)] {
        let d = log_text(bytes);
        let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
            ("records_hand", Box::new(|| hand::records(black_box(&d)).iter().map(|p| p.len() as u64).sum())),
            ("records_pruv", Box::new(|| sol::records(black_box(&d)).as_slice().iter().map(|p| p.len() as u64).sum())),
        ];
        run_lanes(cell, d.len(), 0, rounds, &lanes);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => {
            let p = |i: usize| args[i].parse::<usize>().unwrap();
            perf(p(2), p(3), p(4), p(5), p(6));
        }
        _ => panic!("usage: cases <file> | perf <rounds> <M files> <L files> <M bytes> <L bytes>"),
    }
}
