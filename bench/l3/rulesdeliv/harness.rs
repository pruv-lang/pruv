#![allow(dead_code, unused_imports, unused_assignments)]
// LMAP-DE harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust @HAND@. A Pruv String result is read through @SB@ (`.as_bytes()` on
// rs/rust, `.as_slice()` of the PruvOwned<u8> an rs/llvm entry returns). The `Vec<bool>` turn_has_version param goes
// through bv() (a Vec on rs/rust, a PruvOwned<bool> on rs/llvm, `--cfg llvm`).
// Line formats (text `x<hex>`, so the empty text is `x`; an optional text is `-` or a text):
//   L <has_binding> <last_turn_id> <turns>
//   N <delivery> <has_binding> <thread_id> <last_turn_id> <turns>
//   P <delivery> <has_binding> <thread_id> <last_turn_id> <turns> <current_version>
//   K|I <language> <app_actions> <memory> <web> <codex>
// turns: `-` or `<id>:<status>:<narration>:<version>` joined by `,` (version an optional text).
// Output: L / N `0|1`; P `1|0|u`; K the key hex; I `<omitted>|<base key hex or ->|<b|n>` (the judge's form).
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

#[cfg(llvm)]
type Bools = sol::pruv_owned::PruvOwned<bool>;
#[cfg(llvm)]
fn bv(v: &Vec<bool>) -> Bools { sol::pruv_owned::PruvOwned::from_slice(v) }
#[cfg(not(llvm))]
type Bools = Vec<bool>;
#[cfg(not(llvm))]
fn bv(v: &Vec<bool>) -> Bools { v.clone() }

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn ounhex(h: &str) -> Option<String> { if h == "-" { None } else { Some(unhex(h)) } }
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn int(w: &str) -> i64 { w.parse().unwrap() }
fn flag(w: &str) -> bool { w == "1" }
fn b(v: bool) -> String { (v as u8).to_string() }

// the per-field turn params (LMAPAM-P1)
struct Turns { ids: Vec<String>, status: Vec<i64>, narration: Vec<i64>, version: Vec<String>, has_version: Vec<bool>, hv: Bools }

fn turns(h: &str) -> Turns {
    let mut t = Turns { ids: vec![], status: vec![], narration: vec![], version: vec![], has_version: vec![], hv: bv(&vec![]) };
    if h != "-" {
        for item in h.split(',') {
            let w: Vec<&str> = item.split(':').collect();
            t.ids.push(unhex(w[0]));
            t.status.push(int(w[1]));
            t.narration.push(int(w[2]));
            let v = ounhex(w[3]);
            t.has_version.push(v.is_some());
            t.version.push(v.unwrap_or_default());
        }
    }
    t.hv = bv(&t.has_version);
    t
}

fn pending(r: i64) -> String { match r { 1 => "1".into(), 0 => "0".into(), -1 => "u".into(), x => format!("?{x}") } }

fn info(mask: i64, base: String) -> String {
    let omitted = match mask { 0 => "-", 1 => "memory", 2 => "web", 3 => "memory+web", _ => "?" };
    if mask == 0 { format!("{omitted}|-|n") } else { format!("{omitted}|{base}|b") }
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "L" => {
            let (hb, last, t) = (flag(w[1]), ounhex(w[2]), turns(w[3]));
            format!("{}\t{}", b(hand::last_request_delivered(hb, &last, &t.ids, &t.narration)),
                    b(sol::last_request_delivered(hb, &last, &t.ids, &t.narration)))
        }
        "N" => {
            let (d, hb, th, last, t) = (int(w[1]), flag(w[2]), ounhex(w[3]), ounhex(w[4]), turns(w[5]));
            format!("{}\t{}", b(hand::narration_delivered(d, hb, &th, &last, &t.ids, &t.narration)),
                    b(sol::narration_delivered(d, hb, &th, &last, &t.ids, &t.narration)))
        }
        "P" => {
            let (d, hb, th, last, t, cur) = (int(w[1]), flag(w[2]), ounhex(w[3]), ounhex(w[4]), turns(w[5]), unhex(w[6]));
            format!("{}\t{}",
                    pending(hand::app_rules_pending(d, hb, &th, &last, &t.ids, &t.status, &t.narration, &t.version, &t.has_version, &cur)),
                    pending(sol::app_rules_pending(d, hb, &th, &last, &t.ids, &t.status, &t.narration, &t.version, &t.hv, &cur)))
        }
        "K" => {
            let (l, aa, m, web, cx) = (int(w[1]), flag(w[2]), int(w[3]), int(w[4]), flag(w[5]));
            format!("{}\t{}", hx(hand::rules_key(l, aa, m, web, cx).as_bytes()), hx(sol::rules_key(l, aa, m, web, cx)@SB@))
        }
        "I" => {
            // the host builds `base` with rules_key(language, app_actions, absent, absent, codex) when the mask is not 0
            let (l, aa, m, web, cx) = (int(w[1]), flag(w[2]), int(w[3]), int(w[4]), flag(w[5]));
            format!("{}\t{}", info(hand::omitted_mask(m, web), hx(hand::rules_key(l, aa, -1, -1, cx).as_bytes())),
                    info(sol::omitted_mask(m, web), hx(sol::rules_key(l, aa, -1, -1, cx)@SB@)))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(s: &mut u64) -> String {
    let (a, b) = (xs(s), xs(s));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

// one pending call: delivery, binding, turn list (0..200 UUID turns), the last turn at a random position or missing,
// version match / mismatch / absent
struct Call { d: i64, hb: bool, th: Option<String>, last: Option<String>, t: Turns, cur: String }

const POOL: usize = 256;

fn pool() -> Vec<Call> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let cur = "0123456789ab".to_string();
    let mut calls = Vec::new();
    for _ in 0..POOL {
        let r = xs(&mut s);
        let n = (r % 201) as usize;
        let mut t = Turns { ids: vec![], status: vec![], narration: vec![], version: vec![], has_version: vec![], hv: bv(&vec![]) };
        for _ in 0..n {
            let q = xs(&mut s);
            t.ids.push(uuid(&mut s));
            t.status.push((q % 3) as i64);
            t.narration.push(((q >> 4) % 3) as i64 - 1);
            let v = (q >> 8) % 3;
            t.has_version.push(v != 2);
            t.version.push(match v { 0 => cur.clone(), 1 => "ba9876543210".to_string(), _ => String::new() });
        }
        t.hv = bv(&t.has_version);
        // the last turn: a random recorded turn, or an id that is not there
        let last = if n > 0 && (r >> 16) % 8 != 0 {
            let k = ((r >> 20) as usize) % n;
            // pin the found turn to a delivering record half the time so every branch runs
            if (r >> 28) % 2 == 0 { t.status[k] = 0; t.narration[k] = 1; t.has_version[k] = true; t.version[k] = cur.clone(); }
            Some(t.ids[k].clone())
        } else {
            Some(uuid(&mut s))
        };
        t.hv = bv(&t.has_version);
        let hb = (r >> 32) % 16 != 0;
        let th = if (r >> 36) % 16 == 0 { None } else { Some(uuid(&mut s)) };
        calls.push(Call { d: 2 + ((r >> 40) % 2) as i64, hb, th, last, t, cur: cur.clone() });
    }
    calls
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let calls = pool();
    let cp = &calls;
    let keys: Vec<(i64, bool, i64, i64, bool)> = (0..64).map(|i| ((i & 1) as i64, i & 2 != 0, ((i >> 2) % 3) as i64 - 1, ((i >> 4) % 3) as i64 - 1, i & 32 != 0)).collect();
    let kp = &keys;
    let lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("pending_hand", Box::new(move || (0..n).map(|i| {
            let c = black_box(&cp[i % POOL]);
            hand::app_rules_pending(c.d, c.hb, &c.th, &c.last, &c.t.ids, &c.t.status, &c.t.narration, &c.t.version, &c.t.has_version, &c.cur) as u64
        }).sum())),
        ("pending_pruv", Box::new(move || (0..n).map(|i| {
            let c = black_box(&cp[i % POOL]);
            sol::app_rules_pending(c.d, c.hb, &c.th, &c.last, &c.t.ids, &c.t.status, &c.t.narration, &c.t.version, &c.t.hv, &c.cur) as u64
        }).sum())),
        ("key_hand", Box::new(move || (0..n).map(|i| {
            let (l, aa, m, w, cx) = *black_box(&kp[i % 64]);
            hand::rules_key(l, aa, m, w, cx).as_bytes().len() as u64
        }).sum())),
        ("key_pruv", Box::new(move || (0..n).map(|i| {
            let (l, aa, m, w, cx) = *black_box(&kp[i % 64]);
            sol::rules_key(l, aa, m, w, cx)@SB@.len() as u64
        }).sum())),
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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
