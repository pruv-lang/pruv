#![allow(dead_code, unused_imports)]
// LMAP-FA harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust hand/{form,projfolders}.rs. A Pruv `String` result is a std String on
// rs/rust and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait; Vec<i64> results through `Ints` (run.py fills
// the OUTIMPL slot below with the llvm impls).
// The host steps (realpathSync of the base, validateOutsideProject per folder, the wire texts) run here on the case's
// world, the same world judge.mjs gives the TS; the decisions are the module's.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/form.rs"] pub mod form;
    #[path = "@HAND@/projfolders.rs"] pub mod projfolders;
}
use hand::projfolders as hd;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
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

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
// Vec<i64> arguments: a Vec<i64> for the hand Rust and rs/rust, a PruvOwned<i64> on rs/llvm (`&ints_in(&v)`).
trait FromInts { fn from_ints(v: &[i64]) -> Self; }
impl FromInts for Vec<i64> { fn from_ints(v: &[i64]) -> Self { v.to_vec() } }
fn ints_in<T: FromInts>(v: &[i64]) -> T { T::from_ints(v) }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

// Result codes (root.pruv / hand consts).
const OK: i64 = 0;
const TOO_MANY: i64 = 1;
const SAME_AS_BASE: i64 = 2;
const OVERLAP: i64 = 3;
const NOT_FOUND: i64 = 4;
const RETHROW: i64 = 11;
const MOVED: i64 = 12;
const WORDS: [&str; 6] = ["tooWide", "systemFolder", "dataFolder", "denied", "other", "pseudo"];
const KEY: &str = "wireWork.projectFolders.";

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }

// A text as the judge prints it: hex up to 64 bytes ('-' for none), else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig).
fn dig(b: &[u8]) -> String {
    if b.is_empty() { return "-".into(); }
    if b.len() <= 64 { return hx(b); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}
fn hex_list(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn num_list(h: &str) -> Vec<i64> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| k.parse().unwrap()).collect()
}
fn list(xs: &[String]) -> String {
    let s: Vec<String> = xs.iter().map(|x| format!("k{}", dig(x.as_bytes()))).collect();
    if s.is_empty() { "-".into() } else { s.join(",") }
}
fn flag(w: &str) -> bool { w == "1" }

// The case's world (judge.mjs setWorld): the base's real path (or the base when realpathSync fails), a kind and a
// canonical path per folder. Kind 2 (tooWide) is thrown only without a consent option (`consent_option` 0).
struct World { base_real: String, kind: HashMap<String, i64>, canon: HashMap<String, String> }
impl World {
    fn new(w: &[&str]) -> World {
        let base = unhex(w[2]);
        let base_real = if flag(w[3]) { base } else { unhex(w[4]) };
        World { base_real, kind: hex_list(w[5]).into_iter().zip(num_list(w[6])).collect(),
                canon: hex_list(w[7]).into_iter().zip(hex_list(w[8])).collect() }
    }
    fn kind(&self, p: &str, consent: i64) -> i64 {
        let k = *self.kind.get(p).unwrap_or(&0);
        if k == 2 && consent != 0 { 0 } else { k }
    }
    fn canon(&self, p: &str) -> String { self.canon.get(p).cloned().unwrap_or_else(|| p.to_string()) }
}

// The wire text of an error result `[code, i(, j)]`: `col` is the column the indices point into (the canonical column
// after settle, the folder list before it), `real` the canonical column for MOVED.
fn error(r: &[i64], col: &[String], real: &[String]) -> String {
    let at = |q: usize| dig(col[r[q] as usize].as_bytes());
    match r[0] {
        TOO_MANY => format!("X{KEY}tooMany - limit={}", dig(b"8")),
        SAME_AS_BASE => format!("X{KEY}sameAsBase - path={}", at(1)),
        OVERLAP => format!("X{KEY}overlap - path={} other={}", at(1), at(2)),
        NOT_FOUND => format!("X{KEY}notFound - path={}", at(1)),
        MOVED => format!("X{KEY}moved - path={} canonical={}", at(1), dig(real[r[1] as usize].as_bytes())),
        RETHROW => format!("R{}", at(1)),
        c if c >= 5 && c <= 10 => format!("X{KEY}{} c{} path={}", WORDS[(c - 5) as usize], c - 3, at(1)),
        c => panic!("bad code {c}"),
    }
}

// One case on one lane. Forms (judge.mjs prints the same; a text is hex or `-`, a list `-` or `k<hex>` items by `,`):
// N <names>                                                    projectFoldersMissingError: X form
// V <world> <folders> <stored> <broad>                          validateProjectFolders: list or X / R
// C <world> <folders>                                           checkRunFolders: F<list> M<list> or X / R
// P <world> <engine> <has> <folders> <omit>                     pinRunFolders: U, list or X / R
// <world> = <pf d|l> <base> <bfail> <breal> <kind keys> <kinds> <canon keys> <canons>
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let fold = w.len() > 1 && w[1] == "d";
        match w[0] {
            "N" => format!("X{KEY}missingOnSend project-folders-missing names={}",
                           dig(text($m::missing_text(&hex_list(w[1]))).as_bytes())),
            "V" => {
                let world = World::new(&w);
                let (folders, stored) = (hex_list(w[9]), hex_list(w[10]));
                let consent = $m::consent_option(false, flag(w[11]));
                let kinds: Vec<i64> = folders.iter().map(|p| world.kind(p, consent)).collect();
                let rv = $m::validate_folders(&folders, &stored, &ints_in(&kinds)); let r = rv.ints();
                if r[0] != OK { error(r, &folders, &folders) } else {
                    let col: Vec<String> = folders.iter()
                        .map(|p| if $m::is_stored(p, &stored) { p.clone() } else { world.canon(p) }).collect();
                    let sv = $m::settle_folders(&world.base_real, &col, fold); let s = sv.ints();
                    if s[0] != OK { error(s, &col, &col) }
                    else { list(&s[1..].iter().map(|&k| col[k as usize].clone()).collect::<Vec<_>>()) }
                }
            }
            "C" => {
                let world = World::new(&w);
                let folders = hex_list(w[9]);
                match check!($m, world, folders, fold) {
                    Ok((kept, missing)) => format!("F{} M{}", list(&kept), list(&missing)),
                    Err(e) => e,
                }
            }
            "P" => {
                let world = World::new(&w);
                let folders = if flag(w[10]) { hex_list(w[11]) } else { Vec::new() };
                if !$m::pin_applies(w[9].parse().unwrap(), folders.len() as i64) { "U".to_string() } else {
                    match check!($m, world, folders, fold) {
                        Err(e) => e,
                        Ok((kept, missing)) => match $m::pin_outcome(missing.len() as i64, flag(w[12]), kept.len() as i64) {
                            1 => format!("X{KEY}missingOnSend project-folders-missing names={}",
                                         dig(text($m::missing_text(&$m::pin_names(&missing))).as_bytes())),
                            2 => list(&kept),
                            _ => "U".to_string(),
                        },
                    }
                }
            }
            _ => panic!("bad case {}", $line),
        }
    }};
}

// checkRunFolders: the host's canonical path and kind per stored folder (consent inherited), then the module.
macro_rules! check {
    ($m:ident, $world:expr, $folders:expr, $fold:expr) => {{
        let consent = $m::consent_option(true, false);
        let real: Vec<String> = $folders.iter().map(|p| $world.canon(p)).collect();
        let kinds: Vec<i64> = $folders.iter().map(|p| $world.kind(p, consent)).collect();
        let rv = $m::run_folder_check(&$world.base_real, &$folders, &real, &ints_in(&kinds), $fold); let r = rv.ints();
        if r[0] != OK { Err(error(r, &$folders, &real)) } else {
            let u = r[1] as usize;
            let kept: Vec<String> = r[2..2 + u].iter().map(|&k| $folders[k as usize].clone()).collect();
            let missing: Vec<String> = r[2 + u..].iter().map(|&k| $folders[k as usize].clone()).collect();
            Ok::<(Vec<String>, Vec<String>), String>((kept, missing))
        }
    }};
}

// Perf cells (brief): settle_folders M 1,000 sets of 8 folders; run_folder_check L 100,000 calls (4 stored folders,
// one missing); pin_names L 100,000 paths. Deterministic inputs.
fn rng(seed: u64) -> impl FnMut() -> u64 { let mut s = seed; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } }
fn word(r: u64, len: u64) -> String { (0..len).map(|i| (b'a' + ((r >> (i % 20 * 3)) % 26) as u8) as char).collect() }
fn perf_path(next: &mut impl FnMut() -> u64, max: usize) -> String {
    let mut p = String::from("/Users/Me");
    while p.len() < max - 20 {
        let r = next();
        if r % 5 == 0 { break; }
        p.push('/');
        p.push_str(&word(r, 3 + r % 12));
    }
    p
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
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

macro_rules! lanes {
    ($name:expr, $n:expr, $rounds:expr, |$m:ident| $body:expr) => {{
        { use hd as $m; time(&format!("{}_hand", $name), $n, $rounds, &|| $body); }
        { use sol as $m; time(&format!("{}_pruv", $name), $n, $rounds, &|| $body); }
    }};
}

fn perf(rounds: usize, cell: &str) {
    let mut next = rng(0x9E3779B97F4A7C15);
    match cell {
        "settle" => {
            let n = 1_000;
            let sets: Vec<(String, Vec<String>)> = (0..n).map(|_| {
                let base = perf_path(&mut next, 80);
                let set = (0..8).map(|k| format!("/Data/{}/{}", k, perf_path(&mut next, 100))).collect();
                (base, set)
            }).collect();
            lanes!("settle_folders", n, rounds, |m| sets.iter()
                .map(|(b, s)| m::settle_folders(black_box(b), black_box(s), true).ints().len() as u64).sum());
        }
        "check" => {
            let n = 100_000;
            let xs: Vec<(String, Vec<String>, Vec<i64>)> = (0..n).map(|_| {
                let base = perf_path(&mut next, 80);
                let set: Vec<String> = (0..4).map(|k| format!("/Data/{}/{}", k, perf_path(&mut next, 60))).collect();
                let r = next();
                (base, set, (0..4).map(|k| if (r >> k) % 4 == 0 { 1 } else { 0 }).collect())
            }).collect();
            // The kinds column is converted per back end before timing (a PruvOwned<i64> on rs/llvm).
            macro_rules! check_lane {
                ($m:ident, $lane:expr) => {{
                    let ys: Vec<(&String, &Vec<String>, _)> = xs.iter().map(|(b, s, k)| (b, s, ints_in(k))).collect();
                    time($lane, n, rounds, &|| ys.iter()
                        .map(|(b, s, k)| $m::run_folder_check(black_box(b), black_box(s), black_box(s), black_box(k), false).ints().len() as u64).sum());
                }};
            }
            check_lane!(hd, "run_folder_check_hand");
            check_lane!(sol, "run_folder_check_pruv");
        }
        "names" => {
            let n = 100_000;
            let paths: Vec<String> = (0..n).map(|_| {
                let r = next();
                let p = perf_path(&mut next, 120);
                if r % 7 == 0 { format!("{p}/") } else { p }
            }).collect();
            lanes!("pin_names", n, rounds, |m| m::pin_names(black_box(&paths)).iter().map(|s| s.len() as u64).sum());
        }
        _ => panic!("bad cell {cell}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() {
                out.push_str(&case!(hd, line));
                out.push('\t');
                out.push_str(&case!(sol, line));
                out.push('\n');
            }
            print!("{out}");
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
