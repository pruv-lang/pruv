#![allow(dead_code, unused_imports)]
// LMAP-FE harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Case lines (texts are `x<hex of UTF-8>`):
//   H <0|1> x<host>                                   host_of                 -> S<hex>
//   A e kind x<base> <0|1>                            account_completion_url  -> O<hex> / E<n>
//   D x<url>                                          direct_api_base         -> S<hex>
//   S o en fmt so ms x<model> sk as x<acc> ok         setting_kind            -> 0 / 1 / 2
//   B f x<prefix> x<suffix>                           completion_prompt + completion_suffix + stop_markers + max_tokens
//                                                     -> P<hex> <S<hex>|-> <hex,hex..> 128
//   C f x<text> x<suffix>                             clean_completion        -> S<hex>
//   F kind status                                     failure_code            -> M<n>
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
// rs/llvm hands owned text back as PruvOwned<u8> (run.py adds that impl when the emitted module has it); rs/rust as String.
trait Text { fn text(self) -> String; }
impl Text for String { fn text(self) -> String { self } }
//@OWNED@
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn res(r: Result<String, i64>) -> String { match r { Ok(s) => format!("O{}", hex(&s)), Err(e) => format!("E{e}") } }
fn num(w: &str) -> i64 { w.parse().unwrap() }
fn b(w: &str) -> bool { w == "1" }

type Body = (String, Option<String>, Vec<String>, i64);
fn body(r: Body) -> String {
    let stop: Vec<String> = r.2.iter().map(|s| hex(s)).collect();
    format!("P{} {} {} {}", hex(&r.0), r.1.map_or("-".to_string(), |s| format!("S{}", hex(&s))), stop.join(","), r.3)
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "H" => { let h = unhex(w[2]); format!("S{}|S{}", hex(&hand::host_of(b(w[1]), &h)), hex(&sol::host_of(b(w[1]), &h).text())) }
        "A" => {
            let (e, k, base, m) = (num(w[1]), num(w[2]), unhex(w[3]), b(w[4]));
            format!("{}|{}", res(hand::account_completion_url(e, k, &base, m)), res(sol::account_completion_url(e, k, &base, m)))
        }
        "D" => { let u = unhex(w[1]); format!("S{}|S{}", hex(&hand::direct_api_base(&u)), hex(&sol::direct_api_base(&u).text())) }
        "S" => {
            let (model, acc) = (unhex(w[6]), unhex(w[9]));
            let h = hand::setting_kind(b(w[1]), b(w[2]), num(w[3]), b(w[4]), b(w[5]), &model, num(w[7]), b(w[8]), &acc, b(w[10]));
            let s = sol::setting_kind(b(w[1]), b(w[2]), num(w[3]), b(w[4]), b(w[5]), &model, num(w[7]), b(w[8]), &acc, b(w[10]));
            format!("{h}|{s}")
        }
        "B" => {
            let (f, p, s) = (num(w[1]), unhex(w[2]), unhex(w[3]));
            let h = (hand::completion_prompt(f, &p, &s), hand::completion_suffix(f, &s), hand::stop_markers(f), hand::max_tokens());
            let o = (sol::completion_prompt(f, &p, &s).text(), sol::completion_suffix(f, &s), sol::stop_markers(f), sol::max_tokens());
            format!("{}|{}", body(h), body(o))
        }
        "C" => {
            let (f, t, s) = (num(w[1]), unhex(w[2]), unhex(w[3]));
            format!("S{}|S{}", hex(&hand::clean_completion(&t, f, &s)), hex(&sol::clean_completion(&t, f, &s).text()))
        }
        "F" => { let (k, s) = (num(w[1]), num(w[2])); format!("M{}|M{}", hand::failure_code(k, s), sol::failure_code(k, s)) }
        _ => panic!("case kind {}", w[0]),
    }
}

// Deterministic perf input: code-like lines (ASCII, Hangul comments, `<` compares, CRLF on a third of the lines).
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
const LINES: [&str; 8] = [
    "    let total = items.iter().map(|x| x.len()).sum::<usize>();", "    if a < b && c <= d { return a; }",
    "    // 합계를 다시 센다 — 빈 줄은 건너뛴다", "  const value = await fetchJson(url, { timeout: 30_000 });",
    "", "\t\tresult.push_str(&format!(\"{}<{}>\", k, v));", "  }", "    return { ok: true, text: '완성' };",
];
fn code(s: &mut u64, bytes: usize) -> String {
    let mut t = String::with_capacity(bytes + 128);
    while t.len() < bytes {
        t.push_str(LINES[pick(s, LINES.len())]);
        t.push_str(if pick(s, 3) == 0 { "\r\n" } else { "\n" });
    }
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

// Cells: clean_L one 1 MiB text (suffix format, all 20 markers; one marker 200 bytes before the end, the suffix's first
// line only after it), clean_M 10,000 calls over a pool of 64 texts of 2 KiB (formats 0..4 cycled), prompt_L
// completion_prompt with 192 KiB prefix + 64 KiB suffix (formats 1..4 cycled, 64 calls a round).
fn perf(rounds: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut big = code(&mut s, 1 << 20);
    let mut e = big.len() - 200;
    while !big.is_char_boundary(e) { e -= 1; }
    big.truncate(e);
    big.push_str("<|endoftext|>");
    big.push_str("    let tail = next_value(cursor);\n");
    let big_suffix = "\n  \t  let tail = next_value(cursor);\n}\n".to_string();
    let pool: Vec<String> = (0..64).map(|_| code(&mut s, 2048)).collect();
    let suffixes: Vec<String> = (0..64).map(|k| if k % 4 == 0 { String::new() } else { LINES[k % 8].to_string() + "\r\n}" }).collect();
    let prefix = code(&mut s, 192 << 10);
    let suffix = code(&mut s, 64 << 10);
    let (big, bs, pool, sx, prefix, suffix) = (&big, &big_suffix, &pool, &suffixes, &prefix, &suffix);
    time("clean_L_hand", 1, rounds, &|| hand::clean_completion(black_box(big), 0, bs).len() as u64);
    time("clean_L_pruv", 1, rounds, &|| sol::clean_completion(black_box(big), 0, bs).len() as u64);
    time("clean_M_hand", 10000, rounds, &|| (0..10000).map(|k| hand::clean_completion(black_box(&pool[k % 64]), (k % 5) as i64, &sx[k % 64]).len() as u64).sum());
    time("clean_M_pruv", 10000, rounds, &|| (0..10000).map(|k| sol::clean_completion(black_box(&pool[k % 64]), (k % 5) as i64, &sx[k % 64]).len() as u64).sum());
    time("prompt_L_hand", 64, rounds, &|| (0..64).map(|k| hand::completion_prompt(1 + (k % 4) as i64, black_box(prefix), suffix).len() as u64).sum());
    time("prompt_L_pruv", 64, rounds, &|| (0..64).map(|k| sol::completion_prompt(1 + (k % 4) as i64, black_box(prefix), suffix).len() as u64).sum());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
