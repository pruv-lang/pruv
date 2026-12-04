#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EQ harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <cell> <n>` times both lanes.
// The compiled Pruv module is @SOL@; the hand Rust is hand/{form,winroot,broadscope}.rs under @HAND@. Strings come as
// `x<hex of UTF-8>` (judge.mjs). The stateful TS pieces (neutral list, isBroadRoot cache and home snapshot) run one host
// composition below with the hand fns and again with the Pruv fns, so both lanes see the same host.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/form.rs"] pub mod form;
    #[path = "@HAND@/winroot.rs"] pub mod winroot;
    #[path = "@HAND@/broadscope.rs"] pub mod broadscope;
}
use hand::broadscope as h;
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

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn hex(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
fn b(x: bool) -> String { (x as i64).to_string() }

fn folded_hand(p: &str, plat: i64) -> String { h::folded(p, plat) }
fn folded_pruv(p: &str, plat: i64) -> String { @FOLDED@ }

// N: registerNeutralFolder / isNeutralFolder over one module list. `r` -> index of the same folder or `+` (pushed),
// `q` -> 0 / 1.
macro_rules! neutral {
    ($m:ident, $name:ident) => {
        fn $name(plat: i64, steps: &[(char, String)]) -> String {
            let mut list: Vec<String> = Vec::new();
            let mut out = Vec::new();
            for (op, path) in steps {
                if *op == 'r' {
                    let i = $m::neutral_index(&list, path, plat);
                    if i < 0 { list.push(path.clone()); out.push("+".to_string()); } else { out.push(i.to_string()); }
                } else {
                    out.push(b($m::is_neutral_folder(&list, path, plat)));
                }
            }
            out.join(",")
        }
    };
}
neutral!(h, neutral_hand);
neutral!(sol, neutral_pruv);

// G: isBroadRoot over the module state: neutral list, the per-path cache, the home snapshot (sharedFolders).
// Step = (now, path, secret flag, the home homedir() would give now).
macro_rules! broad_root {
    ($m:ident, $name:ident) => {
        fn $name(plat: i64, folders: &Vec<String>, neutral: &Vec<String>, steps: &[(i64, String, bool, String)]) -> String {
            let mut cache: HashMap<String, (i64, bool)> = HashMap::new();
            let mut shared: Option<(i64, String)> = None;
            let mut out = Vec::new();
            for (now, path, secret, home_now) in steps {
                if $m::is_neutral_folder(neutral, path, plat) { out.push("1".to_string()); continue; }
                let hit = cache.get(path).copied();
                let age = hit.map(|c| now - c.0).unwrap_or(0);
                let v = $m::cache_verdict(age, cache.len() as i64, hit.is_some());
                if v == 1 { out.push(b(hit.unwrap().1)); continue; }
                let (has, at) = match &shared { Some((at, _)) => (true, *at), None => (false, 0) };
                if $m::shared_refresh(has, now - at) { shared = Some((*now, home_now.clone())); }
                let home = shared.as_ref().unwrap().1.clone();
                let broad = $m::compute_broad(path, &home, folders, *secret, plat);
                if v == 2 { cache.clear(); }
                cache.insert(path.clone(), (*now, broad));
                out.push(b(broad));
            }
            out.join(",")
        }
    };
}
broad_root!(h, broad_root_hand);
broad_root!(sol, broad_root_pruv);

fn strs(w: &[&str]) -> Vec<String> { w.iter().map(|x| unhex(x)).collect() }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').filter(|s| !s.is_empty()).collect();
    let plat: i64 = w[1].parse().unwrap();
    macro_rules! both { ($e:ident => $body:expr) => {{ let x = { use h as $e; $body }; let y = { use sol as $e; $body }; format!("{x}|{y}") }}; }
    match w[0] {
        "F" => { let p = unhex(w[2]); format!("{}|{}", hex(&folded_hand(&p, plat)), hex(&folded_pruv(&p, plat))) }
        "I" => { let (r, p) = (unhex(w[2]), unhex(w[3])); both!(m => b(m::inside(&r, &p, plat))) }
        "W" => { let (p, hm) = (unhex(w[2]), unhex(w[3])); both!(m => format!("{}{}", m::wide_kind(&p, &hm, plat), b(m::too_wide_folder(&p, &hm, plat)))) }
        "D" => { let p = unhex(w[2]); both!(m => b(m::is_drive_root(&p, plat))) }
        "S" => { let p = unhex(w[2]); let f = strs(&w[3..]); both!(m => m::system_folder_index(&p, &f, plat).to_string()) }
        "Q" => { let p = unhex(w[2]); both!(m => b(m::pseudo_filesystem_of(&p, plat))) }
        "K" => {
            let (p, hm, s) = (unhex(w[2]), unhex(w[3]), w[4] == "1");
            let f = strs(&w[5..]);
            both!(m => format!("{}{}", m::broad_kind(&p, &hm, &f, s, plat), b(m::compute_broad(&p, &hm, &f, s, plat))))
        }
        "H" => { let (p, d) = (unhex(w[2]), unhex(w[3])); both!(m => b(m::holds_data(&p, &d, plat))) }
        "C" => {
            let (p, d, hm, s, c) = (unhex(w[2]), unhex(w[3]), unhex(w[4]), w[5] == "1", w[6].parse::<i64>().unwrap());
            let f = strs(&w[7..]);
            both!(m => m::check_broad_code(&p, &d, &hm, &f, s, c, plat).to_string())
        }
        "V" => {
            let (age, size, hit) = (w[2].parse::<i64>().unwrap(), w[3].parse::<i64>().unwrap(), w[4] == "1");
            both!(m => format!("{}{}", m::cache_verdict(age, size, hit), b(m::shared_refresh(hit, age))))
        }
        "N" => {
            let steps: Vec<(char, String)> = w[2..].iter().map(|x| (x.chars().next().unwrap(), unhex(&x[1..]))).collect();
            format!("{}|{}", neutral_hand(plat, &steps), neutral_pruv(plat, &steps))
        }
        "G" => {
            let nf: usize = w[2].parse().unwrap();
            let folders = strs(&w[3..3 + nf]);
            let nn: usize = w[3 + nf].parse().unwrap();
            let neutral = strs(&w[4 + nf..4 + nf + nn]);
            let steps: Vec<(i64, String, bool, String)> = w[4 + nf + nn..].chunks(4)
                .map(|c| (c[0].parse().unwrap(), unhex(c[1]), c[2] == "1", unhex(c[3]))).collect();
            format!("{}|{}", broad_root_hand(plat, &folders, &neutral, &steps), broad_root_pruv(plat, &folders, &neutral, &steps))
        }
        "X" => {
            let (pa, n, d, s) = (unhex(w[2]), unhex(w[3]), unhex(w[4]), w[5] == "1");
            both!(m => m::child_skip_code(&pa, &n, &d, s, plat).to_string())
        }
        "Y" => {
            let (r, rel, d, k) = (unhex(w[2]), unhex(w[3]), unhex(w[4]), w[5].parse::<i64>().unwrap());
            both!(m => m::blocked_piece_index(&r, &rel, &d, k, plat).to_string())
        }
        op => panic!("unknown op {op}"),
    }
}

// Deterministic perf input (smoke). `inside` L: n calls over pairs of darwin paths of at most 200 bytes;
// `broad_kind` L: n calls with 12 system folders; `blocked` L: n calls over rel paths of at most 20 pieces.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const SEGS: [&str; 10] = ["Users", "me", "Projects", "lair", "src", "Backend", "node_modules", "docs", "A", "notes"];
fn path(s: &mut u64, pieces: usize, max: usize) -> String {
    let mut p = String::new();
    for _ in 0..pieces { let seg = SEGS[pick(s, SEGS.len())]; if p.len() + 1 + seg.len() > max { break; } p.push('/'); p.push_str(seg); }
    if p.is_empty() { p.push('/'); }
    p
}
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str, n: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let roots: Vec<String> = (0..64).map(|i| path(&mut s, 1 + i % 6, 200)).collect();
    let paths: Vec<String> = (0..64).map(|i| { let mut p = roots[(i * 7) % 64].clone(); let t = path(&mut s, 1 + i % 8, 200 - p.len().min(199)); if p != "/" { p.push_str(&t); } else { p = t; } p.truncate(200); while !p.is_char_boundary(p.len()) { p.pop(); } p }).collect();
    let folders: Vec<String> = ["/System", "/Library", "/Applications", "/usr", "/bin", "/sbin", "/private", "/etc", "/var", "/tmp", "/opt", "/cores"]
        .iter().map(|x| x.to_string()).collect();
    let rels: Vec<String> = (0..64).map(|i| { let mut r = String::new(); for k in 0..(1 + i % 20) { if k > 0 { r.push('/'); } r.push_str(SEGS[pick(&mut s, SEGS.len())]); } r }).collect();
    let home = "/Users/me".to_string();
    let data = "/Users/me/Library/Application Support/Lair".to_string();
    let (r, p, f, rl, hm, d) = (&roots, &paths, &folders, &rels, &home, &data);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = match cell {
        "inside" => vec![
            ("inside_hand", Box::new(move || (0..n).map(|i| h::inside(black_box(&r[i % 64]), black_box(&p[i % 64]), 1) as u64).sum())),
            ("inside_pruv", Box::new(move || (0..n).map(|i| sol::inside(black_box(&r[i % 64]), black_box(&p[i % 64]), 1) as u64).sum())),
        ],
        "broad_kind" => vec![
            ("broad_kind_hand", Box::new(move || (0..n).map(|i| h::broad_kind(black_box(&p[i % 64]), hm, f, false, 1) as u64).sum())),
            ("broad_kind_pruv", Box::new(move || (0..n).map(|i| sol::broad_kind(black_box(&p[i % 64]), hm, f, false, 1) as u64).sum())),
        ],
        "blocked" => vec![
            ("blocked_hand", Box::new(move || (0..n).map(|i| (h::blocked_piece_index(black_box(&r[i % 64]), black_box(&rl[i % 64]), d, -1, 2) + 1) as u64).sum())),
            ("blocked_pruv", Box::new(move || (0..n).map(|i| (sol::blocked_piece_index(black_box(&r[i % 64]), black_box(&rl[i % 64]), d, -1, 2) + 1) as u64).sum())),
        ],
        _ => panic!("cell"),
    };
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t0 = Instant::now();
            sum = black_box(f());
            times.push(t0.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <n>"),
    }
}
