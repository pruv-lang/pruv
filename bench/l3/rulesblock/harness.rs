#![allow(dead_code, unused_imports)]
// LMAP-AB harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// Compiled Pruv module: @SOL@ (root.pruv, or a stub that panics when the back end cannot build it: HAVE = false and
// every line prints `wait`). Hand Rust: @HAND@. The hash crate `rulesha` comes in through `--extern`.
// Case line: `<op> <hex a> <hex b>` (`~` = empty). Canonical lines as judge.mjs prints them.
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

const HAVE: bool = @HAVE@;

// Pruv String results: std String on rs/rust, `PruvOwned<u8>` on rs/llvm (run.py adds that impl there).
trait Bytes { fn b(&self) -> Vec<u8>; }
impl Bytes for String { fn b(&self) -> Vec<u8> { self.as_bytes().to_vec() } }
@LLVM_BYTES@

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> String {
    if s == "~" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

fn res_line(r: Result<String, i64>) -> String {
    match r { Ok(s) => format!("O{}", hex(s.as_bytes())), Err(c) => format!("E{c}") }
}

fn hand_find(a: &str) -> String {
    let k = hand::find_block(a);
    match k.code {
        0 => format!("B {} {} {} {} {} {}", k.start_line, k.end_line, hex(k.marker_hash.as_bytes()), hex(k.body.as_bytes()),
            hex(k.start_text.as_bytes()), hex(k.end_text.as_bytes())),
        1 => "N".into(),
        c => format!("E{c}"),
    }
}

// The Pruv driver gives the code and the two line numbers through `pos`, the four texts one by one.
fn sol_find(a: &str) -> String {
    let mut pos = [0i64; 2];
    let code = sol::find_block_code(a, &mut pos);
    match code {
        0 => format!("B {} {} {} {} {} {}", pos[0], pos[1], hex(&sol::find_block_text(a, 0).b()),
            hex(&sol::find_block_text(a, 1).b()), hex(&sol::find_block_text(a, 2).b()),
            hex(&sol::find_block_text(a, 3).b())),
        1 => "N".into(),
        c => format!("E{c}"),
    }
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let a = unhex(w[1]);
    let b = unhex(w[2]);
    let (h, s) = match w[0] {
        "F" => (hand_find(&a), if HAVE { sol_find(&a) } else { String::new() }),
        "A" => (res_line(hand::apply_block(&a, &b)), if HAVE { res_line(sol::apply_block(&a, &b)) } else { String::new() }),
        "R" => (res_line(hand::remove_block(&a)), if HAVE { res_line(sol::remove_block(&a)) } else { String::new() }),
        "D" => ((hand::block_edited(&a, &b) as u8).to_string(), if HAVE { (sol::block_edited(&a, &b) as u8).to_string() } else { String::new() }),
        "Z" => (hex(hand::normalize_body(&a).as_bytes()), if HAVE { hex(&sol::normalize_body(&a).b()) } else { String::new() }),
        "H" => (hex(hand::block_hash(&a).as_bytes()), if HAVE { hex(&sol::block_hash(&a).b()) } else { String::new() }),
        _ => panic!("bad case {line}"),
    };
    format!("{}|{}", h, if HAVE { s } else { "wait".into() })
}

// Deterministic perf input: a rules file of n lines (front matter, prose, a block of n/4 lines in the middle), the
// newline kind CRLF for odd seeds; the new body is the old one with one line changed (apply replaces the block).
fn perf_text(n: usize, crlf: bool) -> (String, String) {
    let nl = if crlf { "\r\n" } else { "\n" };
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut word = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    let mut body = String::new();
    for i in 0..n / 4 {
        if i > 0 { body.push('\n'); }
        let x = word();
        body.push_str(&format!("- rule {i}: keep {} lines short ({:x})", x % 97, x >> 40));
    }
    let mut t = String::from("---");
    t.push_str(nl); t.push_str("title: rules"); t.push_str(nl); t.push_str("---"); t.push_str(nl);
    for i in 0..n * 3 / 8 { let x = word(); t.push_str(&format!("prose line {i} {:x}", x)); t.push_str(nl); }
    t.push_str(&format!("<!-- lair:rules:start v1 hash={} — managed -->", hand::block_hash(&body)));
    t.push_str(nl);
    t.push_str(&body.replace('\n', nl)); t.push_str(nl);
    t.push_str(hand::RULES_END); t.push_str(nl);
    for i in 0..n * 3 / 8 { let x = word(); t.push_str(&format!("tail line {i} {:x}", x)); t.push_str(nl); }
    let newer = body.replacen("keep", "make", 1);
    (t, newer)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let (t, newer) = perf_text(n, true);
    let edited = t.replacen("prose line 0", "prose line zero", 1).replacen("- rule 0", "- rule 00", 1);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = Vec::new();
    lanes.push(("find_hand", Box::new(|| { let k = hand::find_block(black_box(&t)); (k.code as u64) + k.body.len() as u64 })));
    lanes.push(("apply_hand", Box::new(|| hand::apply_block(black_box(&t), black_box(&newer)).map(|s| s.len()).unwrap_or(0) as u64)));
    lanes.push(("remove_hand", Box::new(|| hand::remove_block(black_box(&t)).map(|s| s.len()).unwrap_or(0) as u64)));
    lanes.push(("edited_hand", Box::new(|| hand::block_edited(black_box(&t), black_box(&edited)) as u64)));
    if HAVE {
        lanes.push(("find_pruv", Box::new(|| { let mut p = [0i64; 2]; let c = sol::find_block_code(black_box(&t), &mut p); (c + p[1]) as u64 })));
        lanes.push(("apply_pruv", Box::new(|| sol::apply_block(black_box(&t), black_box(&newer)).map(|s| s.len()).unwrap_or(0) as u64)));
        lanes.push(("remove_pruv", Box::new(|| sol::remove_block(black_box(&t)).map(|s| s.len()).unwrap_or(0) as u64)));
        lanes.push(("edited_pruv", Box::new(|| sol::block_edited(black_box(&t), black_box(&edited)) as u64)));
    }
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
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"bytes\":{},\"median_ns\":{m},\"allocs_per_round\":{allocs},\"check\":{sum}}}", t.len());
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
