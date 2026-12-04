#![allow(dead_code, unused_imports)]
// LMAP-CW harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <calls>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Case lines (texts are `x<hex of UTF-8>`, options `-`):
//   V x<value>            valid_account_id         -> T / F
//   N x<value>            account_name             -> N / S<hex>
//   C e x<raw> <login> <except> <0|1> n (e x<id> x<name>)*n   check_account_name -> E1 / E2 / O<hex>
//   H x<data_dir> e x<id> account_home             -> E1 / O<hex>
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

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn opt(w: &str) -> Option<String> { if w == "-" { None } else { Some(unhex(w)) } }
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn res(r: Result<String, i64>) -> String { match r { Ok(s) => format!("O{}", hex(&s)), Err(e) => format!("E{e}") } }
fn name(r: Option<String>) -> String { match r { Some(s) => format!("S{}", hex(&s)), None => "N".into() } }
fn tf(b: bool) -> String { (if b { "T" } else { "F" }).into() }

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "V" => { let v = unhex(w[1]); format!("{}|{}", tf(hand::valid_account_id(&v)), tf(sol::valid_account_id(&v))) }
        "N" => { let v = unhex(w[1]); format!("{}|{}", name(hand::account_name(&v)), name(sol::account_name(&v))) }
        "H" => {
            let (d, e, id) = (unhex(w[1]), w[2].parse::<i64>().unwrap(), unhex(w[3]));
            format!("{}|{}", res(hand::account_home(&d, e, &id)), res(sol::account_home(&d, e, &id)))
        }
        "C" => {
            let e: i64 = w[1].parse().unwrap();
            let raw = unhex(w[2]);
            let (login, ex, exl) = (opt(w[3]), opt(w[4]), w[5] == "1");
            let n: usize = w[6].parse().unwrap();
            let (mut ae, mut ai, mut an) = (Vec::new(), Vec::new(), Vec::new());
            for k in 0..n {
                ae.push(w[7 + 3 * k].parse::<i64>().unwrap());
                ai.push(unhex(w[8 + 3 * k]));
                an.push(unhex(w[9 + 3 * k]));
            }
            format!("{}|{}", res(hand::check_account_name(e, &raw, &ae, &ai, &an, &login, &ex, exl)),
                res(sol::check_account_name(e, &raw, &ae, &ai, &an, &login, &ex, exl)))
        }
        _ => panic!("case kind {}", w[0]),
    }
}

// Deterministic perf input. Names are 1-40 chars of Hangul + ASCII (some with edge spaces); 8 accounts, 6 in the
// checked engine; a 1000-name pool is cycled for the call count. The account_name pool also has 20% misses: half with a
// control char inside, half 41 chars long.
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const CH: [&str; 12] = ["가", "나", "계", "정", "a", "B", "c", "D", "1", "_", "-", " "];

fn rname(s: &mut u64, len: usize) -> String {
    let mut t = String::new();
    for k in 0..len { let c = CH[pick(s, CH.len())]; t.push_str(if c == " " && (k == 0 || k + 1 == len) { "x" } else { c }); }
    if pick(s, 4) == 0 { t = format!("  {t}\t"); }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, calls: usize, rounds: usize, f: &dyn Fn() -> u64) {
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
    println!("{{\"lane\":\"{name}\",\"n\":{calls},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
}

fn perf(rounds: usize, calls: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let pool: Vec<String> = (0..1000).map(|_| { let l = 1 + pick(&mut s, 40); rname(&mut s, l) }).collect();
    let ae: Vec<i64> = vec![1, 1, 1, 0, 1, 1, 2, 1];
    let ai: Vec<String> = (0..8).map(|k| format!("acc_{:016x}", 0x1234_5678_9abc_def0u64 + k)).collect();
    let an: Vec<String> = (0..8).map(|k| hand::account_name(&pool[k * 97]).unwrap().to_uppercase()).collect();
    let login = Some(hand::account_name(&pool[5]).unwrap());
    let ex = Some(ai[2].clone());
    let misses: Vec<String> = (0..1000).map(|k| {
        let p = &pool[k];
        if k % 10 == 3 { format!("{p}\u{7}{p}") } else if k % 10 == 7 { "가a".repeat(20) + "z" } else { p.clone() }
    }).collect();
    let (p, m) = (&pool, &misses);
    let (ae, ai, an, login, ex) = (&ae, &ai, &an, &login, &ex);
    let check = |r: Result<String, i64>| match r { Ok(t) => t.len() as u64, Err(e) => 1000 * e as u64 };
    let some = |r: Option<String>| r.map_or(7, |t| t.len() as u64);
    time("check_hand", calls, rounds, &|| (0..calls).map(|k| check(hand::check_account_name(1, black_box(&p[k % 1000]), ae, ai, an, login, ex, false))).sum());
    time("check_pruv", calls, rounds, &|| (0..calls).map(|k| check(sol::check_account_name(1, black_box(&p[k % 1000]), ae, ai, an, login, ex, false))).sum());
    time("name_hand", calls, rounds, &|| (0..calls).map(|k| some(hand::account_name(black_box(&m[k % 1000])))).sum());
    time("name_pruv", calls, rounds, &|| (0..calls).map(|k| some(sol::account_name(black_box(&m[k % 1000])))).sum());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <calls>"),
    }
}
