#![allow(dead_code, unused_imports)]
// LMAP-AH harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Bytes come hex-encoded (empty = "-").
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

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" { return Vec::new(); }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

// An owned Pruv string result: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py adds that impl, as bench/l3/paths).
// n() reads the length without a copy, so the perf lanes do not count a harness allocation.
trait Out { fn bytes(self) -> Vec<u8>; fn n(&self) -> usize; }
impl Out for String { fn bytes(self) -> Vec<u8> { self.into_bytes() } fn n(&self) -> usize { self.len() } }
@OUTIMPL@

fn hex(b: &[u8]) -> String {
    if b.is_empty() { return "-".into(); }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// One answer per case kind, the same text the Node judge prints.
macro_rules! show {
    ($m:ident, $n:ident) => {
        pub mod $n {
            use super::super::$m as m;
            use super::super::{hex, Out};
            pub fn sniff(b: &[u8]) -> String { m::sniff_font(b).to_string() }
            pub fn info(hn: bool, name: &[u8], ho: bool, os2: &[u8]) -> String {
                let info = m::read_font_info(hn, name, ho, os2);
                format!("{} {} {}", hex(&info.family.bytes()), info.weight, if info.italic { 1 } else { 0 })
            }
            pub fn sfnt(b: &[u8]) -> String {
                let t = m::sfnt_tables(b);
                let one = |has: bool, at: i64, len: i64| if has { format!("{at}:{len}") } else { "-".into() };
                format!("{} {}", one(t.has_name, t.name_at, t.name_len), one(t.has_os2, t.os2_at, t.os2_len))
            }
            pub fn woff2(b: &[u8]) -> String {
                if !m::woff2_ok(b) { return "null".into(); }
                let count = m::woff2_count(b);
                let mut s = format!("{} {} {}", m::woff2_data_at(b), m::woff2_data_length(b), count);
                for i in 0..count {
                    s += &format!(" {}:{}:{}", m::woff2_table(b, i, 0), m::woff2_table(b, i, 1), m::woff2_table(b, i, 2));
                }
                s
            }
        }
    };
}
mod show {
    show!(hand, hand);
    show!(sol, sol);
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "K" => { let b = unhex(w[1]); format!("{}|{}", show::hand::sniff(&b), show::sol::sniff(&b)) }
        "I" => {
            // I <has name 0/1> <name hex> <has os2 0/1> <os2 hex>
            let (hn, name, ho, os2) = (w[1] == "1", unhex(w[2]), w[3] == "1", unhex(w[4]));
            format!("{}|{}", show::hand::info(hn, &name, ho, &os2), show::sol::info(hn, &name, ho, &os2))
        }
        "S" => { let b = unhex(w[1]); format!("{}|{}", show::hand::sfnt(&b), show::sol::sfnt(&b)) }
        "W" => { let b = unhex(w[1]); format!("{}|{}", show::hand::woff2(&b), show::sol::woff2(&b)) }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf inputs (deterministic)
fn next(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn be16(v: &mut Vec<u8>, x: u64) { v.extend_from_slice(&(x as u16).to_be_bytes()); }
fn be32(v: &mut Vec<u8>, x: u64) { v.extend_from_slice(&(x as u32).to_be_bytes()); }

// A name table with 8 records: Mac Roman and UTF-16 copies of a family (ID 1) and a typographic family (ID 16),
// plus four other name IDs that are skipped. Strings are 24 characters.
fn name_table(s: &mut u64) -> Vec<u8> {
    let mut store: Vec<u8> = Vec::new();
    let mut recs: Vec<(u64, u64, u64, u64, u64)> = Vec::new();
    for k in 0..8u64 {
        let word: Vec<u8> = (0..24).map(|_| b'A' + (next(s) % 26) as u8).collect();
        let (platform, encoding, id) = match k { 0 => (1, 0, 1), 1 => (3, 1, 1), 2 => (1, 0, 16), 3 => (3, 1, 16),
                                                 _ => (3, 1, 2 + k) };
        let at = store.len() as u64;
        if platform == 1 { store.extend_from_slice(&word); } else { for c in &word { store.push(0); store.push(*c); } }
        recs.push((platform, encoding, id, store.len() as u64 - at, at));
    }
    let mut t = Vec::new();
    be16(&mut t, 0); be16(&mut t, recs.len() as u64); be16(&mut t, 6 + 12 * recs.len() as u64);
    for (p, e, id, len, at) in recs { be16(&mut t, p); be16(&mut t, e); be16(&mut t, 0x409); be16(&mut t, id); be16(&mut t, len); be16(&mut t, at); }
    t.extend_from_slice(&store);
    t
}

// An sfnt with 32 table records; name and OS/2 are the last two.
fn sfnt_file(s: &mut u64) -> Vec<u8> {
    let tags: [&[u8; 4]; 6] = [b"cmap", b"glyf", b"head", b"hmtx", b"loca", b"post"];
    let mut t = Vec::new();
    be32(&mut t, 0x00010000); be16(&mut t, 32); be16(&mut t, 0); be16(&mut t, 0); be16(&mut t, 0);
    let end = 12 + 32 * 16;
    for k in 0..32 {
        let tag: &[u8] = if k == 30 { b"name" } else if k == 31 { b"OS/2" } else { tags[(next(s) % 6) as usize] };
        t.extend_from_slice(tag); be32(&mut t, 0); be32(&mut t, end as u64 + k * 4); be32(&mut t, 4);
    }
    t.resize(end + 32 * 4, 0);
    t
}

// A woff2 header and 32 table directory entries: known tags (glyf/loca transformed), one arbitrary tag, base128 lengths.
fn woff2_file(s: &mut u64) -> Vec<u8> {
    let mut t = Vec::new();
    t.extend_from_slice(b"wOF2"); be32(&mut t, 0x00010000); be32(&mut t, 0); be16(&mut t, 32); be16(&mut t, 0);
    be32(&mut t, 0); be32(&mut t, 1234); t.resize(48, 0);
    for k in 0..32u64 {
        let known = if k == 7 { 63 } else { next(s) % 20 };
        t.push(known as u8);
        if known == 63 { t.extend_from_slice(b"Zzzz"); }
        let n = 1 + next(s) % 3;
        for j in 0..n { t.push(((next(s) % 128) as u8) | if j + 1 < n { 0x80 } else { 0 }); }
        if known == 10 || known == 11 { t.push(17); }
    }
    t
}

struct Inputs { heads: Vec<Vec<u8>>, names: Vec<Vec<u8>>, os2: Vec<u8>, sfnts: Vec<Vec<u8>>, woffs: Vec<Vec<u8>> }

fn perf_inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    const HEADS: [&[u8; 4]; 5] = [b"wOF2", b"OTTO", b"true", b"\0\x01\0\0", b"wOFF"];
    let heads = (0..n).map(|_| { let mut h = HEADS[(next(&mut s) % 5) as usize].to_vec(); h.resize(16, 0); h }).collect();
    let k = (n / 64).max(1);
    let names = (0..k).map(|_| name_table(&mut s)).collect();
    let mut os2 = vec![0u8; 96]; os2[4] = 2; os2[5] = 188; os2[63] = 1;
    let sfnts = (0..k).map(|_| sfnt_file(&mut s)).collect();
    let woffs = (0..k).map(|_| woff2_file(&mut s)).collect();
    Inputs { heads, names, os2, sfnts, woffs }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let x = perf_inputs(n);
    let lanes: [(&str, &dyn Fn() -> u64); 8] = [
        ("sniff_hand", &|| x.heads.iter().map(|b| (hand::sniff_font(black_box(b)) + 1) as u64).sum()),
        ("sniff_pruv", &|| x.heads.iter().map(|b| (sol::sniff_font(black_box(b)) + 1) as u64).sum()),
        ("family_hand", &|| x.names.iter().map(|b| hand::read_font_info(true, black_box(b), true, &x.os2).family.n() as u64).sum()),
        ("family_pruv", &|| x.names.iter().map(|b| sol::read_font_info(true, black_box(b), true, &x.os2).family.n() as u64).sum()),
        ("sfnt_hand", &|| x.sfnts.iter().map(|b| { let t = hand::sfnt_tables(black_box(b)); (t.name_at + t.os2_len) as u64 }).sum()),
        ("sfnt_pruv", &|| x.sfnts.iter().map(|b| { let t = sol::sfnt_tables(black_box(b)); (t.name_at + t.os2_len) as u64 }).sum()),
        ("woff2_hand", &|| x.woffs.iter().map(|b| (hand::woff2_data_at(black_box(b)) + hand::woff2_count(b)) as u64).sum()),
        ("woff2_pruv", &|| x.woffs.iter().map(|b| (sol::woff2_data_at(black_box(b)) + sol::woff2_count(b)) as u64).sum()),
    ];
    // hand and Pruv alternate per round so machine drift hits both lanes alike
    for pair in lanes.chunks(2) {
        for (_, f) in pair.iter() { black_box(f()); }
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64; 2];
        let mut sums = [0u64; 2];
        for _ in 0..rounds {
            for (k, (_, f)) in pair.iter().enumerate() {
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[k] = black_box(f());
                times[k].push(t.elapsed().as_nanos());
                allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for (k, (name, _)) in pair.iter().enumerate() {
            let m = median(std::mem::take(&mut times[k]));
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"check\":{}}}",
                m as f64 / n as f64, allocs[k] / rounds as u64, sums[k]);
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
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
