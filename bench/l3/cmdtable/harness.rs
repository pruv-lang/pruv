#![allow(dead_code, unused_imports)]
// LMAP-DG harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result types
// (`PruvOwned<u8>`, `PruvOwned<i64>`). Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1, an index list is the
// indices joined by `,` (`-` empty).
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

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm).
trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
/// An index list: `Vec<i64>` (hand, rs/rust) or `PruvOwned<i64>` (rs/llvm).
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn list<C: Codes>(c: &C) -> String {
    let v = c.codes();
    if v.is_empty() { "-".to_string() } else { v.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(",") }
}
fn b(x: bool) -> u8 { x as u8 }

// N | G | T i | I name | A runs | M mode
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "N" => (hand::command_count().to_string(), sol::command_count().to_string()),
        "G" => {
            let hg: Vec<String> = (0..hand::group_order_count()).map(|k| format!("{}:{}", hand::group_order_at(k), hx(hand::group_name(hand::group_order_at(k)).as_bytes()))).collect();
            let sg: Vec<String> = (0..sol::group_order_count()).map(|k| format!("{}:{}", sol::group_order_at(k), hx(sol::group_name(sol::group_order_at(k)).text()))).collect();
            (hg.join(","), sg.join(","))
        }
        "T" => {
            let i: i64 = w[1].parse().unwrap();
            (format!("{}|{}|{}|{}|{}|{}|{}|{}|{}", hx(hand::command_id(i).as_bytes()), hand::command_group(i), hand::command_runs(i),
                     hand::command_target(i), b(hand::command_web(i)), hand::command_ai(i), b(hand::command_key_owner_renderer(i)),
                     b(hand::command_has_menu_label(i)), b(hand::command_guest_hidden(i))),
             format!("{}|{}|{}|{}|{}|{}|{}|{}|{}", hx(sol::command_id(i).text()), sol::command_group(i), sol::command_runs(i),
                     sol::command_target(i), b(sol::command_web(i)), sol::command_ai(i), b(sol::command_key_owner_renderer(i)),
                     b(sol::command_has_menu_label(i)), b(sol::command_guest_hidden(i))))
        }
        "I" => { let n = unhex(w[1]); (hand::command_index(&n).to_string(), sol::command_index(&n).to_string()) }
        "A" => { let r: i64 = w[1].parse().unwrap(); (list(&hand::commands_run_by(r)), list(&sol::commands_run_by(r))) }
        "M" => { let m: i64 = w[1].parse().unwrap(); (list(&hand::menu_command_ids(m)), list(&sol::menu_command_ids(m))) }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// the ids a lookup sees: every table id, and unknown ids (one byte off, prefix-only, suffixed, inherited keys); n
// drawn from that pool (about one unknown in four)
fn names(n: usize) -> Vec<String> {
    let mut pool: Vec<String> = Vec::new();
    let mut s: u64 = 0x9E3779B97F4A7C15;
    for i in 0..hand::command_count() {
        let id = hand::command_id(i);
        pool.push(id.clone());
        pool.push(id.clone());
        pool.push(id.clone());
        let mut v = id.clone().into_bytes();
        let k = (xs(&mut s) % v.len() as u64) as usize;
        v[k] ^= 1;
        let unknown = match i % 3 { 0 => String::from_utf8(v).unwrap(), 1 => id[..id.len() - 1].to_string(), _ => format!("{id}x") };
        pool.push(unknown);
    }
    for u in ["", "toString", "__proto__", "constructor", "hasOwnProperty", "valueOf", "SETTINGS", "role:undo", "-"] {
        pool.push(u.to_string());
    }
    (0..n).map(|_| pool[(xs(&mut s) % pool.len() as u64) as usize].clone()).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// index cell: M 10,000 calls, L 1,000,000 calls; menu cell: M 10,000 calls, L 1,000,000 calls (both modes alternate)
fn perf(rounds: usize, cell: &str) {
    let n = if cell == "M" { 10_000usize } else { 1_000_000usize };
    let ns = names(n);
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("index_hand", Box::new(|| ns.iter().map(|x| hand::command_index(black_box(x)) as u64).fold(0u64, |a, x| a.wrapping_add(x)))),
        ("index_pruv", Box::new(|| ns.iter().map(|x| sol::command_index(black_box(x)) as u64).fold(0u64, |a, x| a.wrapping_add(x)))),
        ("menu_hand", Box::new(|| (0..n).map(|k| { let r = hand::menu_command_ids(black_box((k % 2) as i64)); r.codes().iter().sum::<i64>() as u64 }).sum())),
        ("menu_pruv", Box::new(|| (0..n).map(|k| { let r = sol::menu_command_ids(black_box((k % 2) as i64)); r.codes().iter().sum::<i64>() as u64 }).sum())),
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
