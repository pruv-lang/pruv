#![allow(dead_code, unused_imports)]
// LMAP-DD harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is the SOL path, the hand Rust the HAND path. The OUTIMPL slot below adds the back-end
// forms: `SolInts` (the `Vec<i64>` policy engine list: `Vec<i64>` on rs/rust, `PruvOwned<i64>` on rs/llvm) and
// `sol_path` (the record entry `participant_home_path`, rs/rust only: on rs/llvm it is cut out, LG-REC-OUT-F, and
// `sol_path` answers None so the case prints `skip`).
// Words are `x` + hex of their UTF-8 bytes (so the empty word is `x`), `n` is None; lists are `-` or comma joined.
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

fn unhex(w: &str) -> String {
    let h = &w[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn opt(w: &str) -> Option<String> { if w == "n" { None } else { Some(unhex(w)) } }
fn hex(b: &[u8]) -> String {
    if b.is_empty() { return "-".to_string(); }
    let mut o = String::new();
    for x in b { o.push_str(&format!("{x:02x}")); }
    o
}
fn ints(w: &str) -> Vec<i64> { if w == "-" { Vec::new() } else { w.split(',').map(|x| x.parse().unwrap()).collect() } }
fn texts(w: &str) -> Vec<String> { if w == "-" { Vec::new() } else { w.split(',').map(unhex).collect() } }
fn b01(x: bool) -> &'static str { if x { "1" } else { "0" } }
fn res(r: Result<String, i64>) -> String { match r { Ok(s) => hex(s.as_bytes()), Err(e) => format!("E{e}") } }

/// The problem inputs after the tag, in `participant_problem` order.
struct Pin { engine: i64, pid: Option<String>, allowed: bool, policy: Vec<i64>, boundary: i64, i18n: bool, reason: Option<String>,
             grant: bool, projects: Vec<String>, has_project: bool, cleaning: bool, key_a: bool, key_o: bool, installing: bool,
             missing: bool }
fn pin(w: &[&str]) -> Pin {
    let b = |i: usize| w[i] == "1";
    Pin { engine: w[0].parse().unwrap(), pid: opt(w[1]), allowed: b(2), policy: ints(w[3]), boundary: w[4].parse().unwrap(),
          i18n: b(5), reason: opt(w[6]), grant: b(7), projects: texts(w[8]), has_project: b(9), cleaning: b(10), key_a: b(11),
          key_o: b(12), installing: b(13), missing: b(14) }
}
fn hand_problem(p: &Pin) -> i64 {
    hand::participant_problem(p.engine, &p.pid, p.allowed, &p.policy, p.boundary, p.i18n, &p.reason, p.grant, &p.projects,
                              p.has_project, p.cleaning, p.key_a, p.key_o, p.installing, p.missing)
}
fn sol_problem(p: &Pin, policy: &SolInts) -> i64 {
    sol::participant_problem(p.engine, &p.pid, p.allowed, policy, p.boundary, p.i18n, &p.reason, p.grant, &p.projects,
                             p.has_project, p.cleaning, p.key_a, p.key_o, p.installing, p.missing)
}

// P engine pid allowed policy boundary i18n reason grant projects hasProject cleaning keyA keyO installing missing
// C value                  checked_id
// H dir person project part   participant_home
// S dir person project        participant_home_path (all five fields, space joined; host checks ids with checked_id)
// I dir target             inside_homes
// F                        participant_profile
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "P" => {
            let p = pin(&w[1..16]);
            format!("{}|{}", hand_problem(&p), sol_problem(&p, &sol_ints(&p.policy)))
        }
        "C" => { let v = unhex(w[1]); format!("{}|{}", b01(hand::checked_id(&v)), b01(sol::checked_id(&v))) }
        "H" => {
            let (d, a, b, k) = (unhex(w[1]), unhex(w[2]), unhex(w[3]), w[4].parse::<i64>().unwrap());
            format!("{}|{}", res(hand::participant_home(&d, &a, &b, k)), res(sol::participant_home(&d, &a, &b, k)))
        }
        "S" => {
            let (d, a, b) = (unhex(w[1]), unhex(w[2]), unhex(w[3]));
            let h = match hand::participant_home_path(&d, &a, &b) {
                Ok(r) => [r.root, r.home, r.tmp, r.claude, r.codex].map(|s| hex(s.as_bytes())).join(" "),
                Err(e) => format!("E{e}"),
            };
            let p = if !sol::checked_id(&a) { "E1".to_string() } else if !sol::checked_id(&b) { "E2".to_string() } else {
                match sol_path(&d, &a, &b) { Some(r) => r.map(|s| hex(s.as_bytes())).join(" "), None => "skip".to_string() }
            };
            format!("{h}|{p}")
        }
        "I" => { let (d, t) = (unhex(w[1]), unhex(w[2])); format!("{}|{}", b01(hand::inside_homes(&d, &t)), b01(sol::inside_homes(&d, &t))) }
        "F" => format!("{}|{}", hex(hand::participant_profile().as_bytes()), hex(sol::participant_profile().as_bytes())),
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(s: &mut u64) -> String {
    let (a, b) = (xs(s), xs(s));
    format!("{:08x}-{:04x}-4{:03x}-a{:03x}-{:012x}", a as u32, (a >> 32) as u16, (a >> 48) & 0xfff, b & 0xfff, (b >> 12) & 0xffff_ffff_ffff)
}

/// 1024 problem inputs reaching every branch 0..12 (grant project lists of 0..50 UUIDs), cycled for n calls.
fn problem_pool() -> Vec<Pin> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..1024).map(|i| {
        let stop = i % 13;     // the branch this input stops at (0 = ready)
        let mut projects: Vec<String> = (0..(xs(&mut s) % 51)).map(|_| uuid(&mut s)).collect();
        if projects.is_empty() && stop != 8 { projects.push(uuid(&mut s)); }
        // past the permission test the id is in the list; at 8 it is missing / not listed / not a project
        let pid = if stop != 8 { Some(projects[(xs(&mut s) % projects.len() as u64) as usize].clone()) }
                  else if i % 3 == 0 { None } else { Some(uuid(&mut s)) };
        Pin { engine: if stop == 1 { [2, 3, 9, 10][i % 4] } else { (i % 2) as i64 }, pid, allowed: stop != 2,
              policy: if stop == 3 { vec![5, 7] } else { vec![2, 1, 0] }, boundary: match stop { 4 => 0, 5 | 6 | 7 => 2, _ => 1 },
              i18n: stop == 5, reason: if stop == 6 { [None, Some(String::new())][i % 2].clone() } else { Some("경계 없음".to_string()) },
              grant: true, projects, has_project: !(stop == 8 && i % 3 == 2), cleaning: stop == 9, key_a: stop != 10,
              key_o: stop != 10, installing: stop == 11, missing: stop == 12 }
    }).collect()
}

const DIRS: [&str; 4] = ["/Users/someone/Library/Application Support/Lair", "/", "/var/lair-data", "/home/u/.local/share/lair"];

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let pool = problem_pool();
    let spool: Vec<SolInts> = pool.iter().map(|p| sol_ints(&p.policy)).collect();
    let mut s: u64 = 0xD1B54A32D192ED03;
    let ids: Vec<(String, String)> = (0..1024).map(|i| {
        let (a, b) = (uuid(&mut s), uuid(&mut s));
        if i % 16 == 0 { (format!("{a}/x"), b) } else if i % 16 == 1 { (a, format!("{b}.")) } else { (a, b) }
    }).collect();
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("problem_hand", Box::new(|| (0..n).map(|i| hand_problem(black_box(&pool[i & 1023])) as u64).sum())),
        ("problem_pruv", Box::new(|| (0..n).map(|i| sol_problem(black_box(&pool[i & 1023]), &spool[i & 1023]) as u64).sum())),
        ("home_hand", Box::new(|| (0..n).map(|i| { let (a, b) = &ids[i & 1023];
            hand::participant_home(DIRS[i & 3], black_box(a), black_box(b), (i % 5) as i64).map_or(0, |x| x.len() as u64) }).sum())),
        ("home_pruv", Box::new(|| (0..n).map(|i| { let (a, b) = &ids[i & 1023];
            sol::participant_home(DIRS[i & 3], black_box(a), black_box(b), (i % 5) as i64).map_or(0, |x| x.len() as u64) }).sum())),
    ];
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
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
    }
}

/// Which problem codes the perf pool reaches (printed by `pool`).
fn pool_codes() {
    let mut seen = [0u64; 13];
    for p in problem_pool() { seen[hand_problem(&p) as usize] += 1; }
    println!("{seen:?}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "pool" => pool_codes(),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | pool"),
    }
}
