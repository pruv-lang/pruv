#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-FH harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes in
// alternating rounds. run.py fills in the paths of the compiled Pruv module and the hand Rust. Pruv takes `&Vec<i64>` /
// `&Vec<bool>` on rs/rust and `&PruvOwned<i64>` / `&PruvOwned<bool>` on rs/llvm (`SolInts` / `SolBools`, filled in by
// run.py); `Vec<String>` columns go as `&Vec<String>` to both. Case lines are judge.mjs's (texts `-` for '' else the
// UTF-8 hex). The host flow below stands where the TS calls fs / valibot / sessionBlobName / Date.now, in the TS order;
// the same driver (a macro) runs over both modules.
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

fn unhexb(h: &str) -> Vec<u8> {
    if h == "-" { return Vec::new(); }
    (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()
}
fn unhex(h: &str) -> String { String::from_utf8(unhexb(h)).unwrap() }
fn hx(b: &[u8]) -> String { let mut o = String::new(); for c in b { o.push_str(&format!("{c:02x}")); } o }
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
impl Bytes for &str { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn hand_ints(v: &[i64]) -> Vec<i64> { v.to_vec() }
fn hand_bools(v: &[bool]) -> Vec<bool> { v.to_vec() }

struct Toks<'a>(std::vec::IntoIter<&'a str>);
impl<'a> Toks<'a> {
    fn w(&mut self) -> &'a str { self.0.next().unwrap() }
    fn s(&mut self) -> String { unhex(self.w()) }
    fn i(&mut self) -> i64 { self.w().parse().unwrap() }
    fn f(&mut self) -> f64 { self.w().parse().unwrap() }
    fn b(&mut self) -> bool { self.i() == 1 }
}

fn message(code: i64) -> String {
    match code {
        -1 => "transfer-invalid-size", -2 => "transfer-invalid-header", -3 => "transfer-invalid-blob",
        -4 => "transfer-duplicate-item", -5 => "transfer-invalid-file", _ => "host-guard",
    }.to_string()
}

macro_rules! driver {
    ($m:ident, $name:ident, $ints:ident, $bools:ident) => {
        mod $name {
            use super::*;
            fn open(t: &mut Toks) -> String {
                let id = t.s();
                let size = t.i();
                let prefix = unhexb(t.w());
                let kind = t.i();
                let counts: Vec<i64> = (0..7).map(|_| t.i()).collect();
                let nb = t.i();
                let (mut names, mut offsets, mut bytes, mut sess) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                for _ in 0..nb { names.push(t.s()); offsets.push(t.i()); bytes.push(t.i()); sess.push(t.b()); }
                let nn = t.i();
                let notes: Vec<String> = (0..nn).map(|_| t.s()).collect();
                let nc = t.i();
                let (mut ids, mut versions, mut fcounts, mut files) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                // `[...(manifest.notes ?? []), ...(manifest.boards?.[0]?.cards ?? [])]`: notes carry no files
                if counts[0] >= 0 { for n in &notes { ids.push(n.clone()); versions.push(0); fcounts.push(0); } }
                for _ in 0..nc {
                    let (cid, ver, nf) = (t.s(), t.i(), t.i());
                    let fs: Vec<String> = (0..nf).map(|_| t.s()).collect();
                    if counts[1] >= 1 { ids.push(cid); versions.push(ver); fcounts.push(nf); files.extend(fs); }
                }
                assert!(t.0.next().is_none());
                // packagePath -> safeId
                if !$m::safe_id(&id) { return "transfer-invalid-id".to_string(); }
                let h = $m::header_problem(size, &prefix);
                if h < 0 { return message(h); }
                // [host: readExact + JSON.parse + v.parse]
                if !$m::kind_ok(kind, &$ints(&counts), nb) { return "transfer-invalid-kind".to_string(); }
                let r = $m::blobs_problem(&names, &$ints(&offsets), &$ints(&bytes), &$bools(&sess), kind, size, h);
                if r < 0 { return message(r); }
                let r = $m::items_problem(&ids, &$ints(&versions), &$ints(&fcounts), &files);
                if r < 0 { return message(r); }
                format!("ok:{}", 12 + h)
            }
            // sweepTransferPackages over the case's tree: entries in readdir order, removals as judge.mjs writes them
            fn sweep(t: &mut Toks) -> String {
                let now = t.i();
                let mut ops: Vec<String> = Vec::new();
                for side in 0..2i64 {
                    let tag = if side == 0 { "in" } else { "out" };
                    let n = t.i();
                    for _ in 0..n {
                        let name = t.s();
                        let (kind, mtime) = (t.i(), t.f());
                        let mut kids: Vec<(String, Option<f64>)> = Vec::new();
                        if kind == 1 {
                            let k = t.i();
                            for _ in 0..k {
                                let c = t.s();
                                let w = t.w();
                                kids.push((c, if w == "T" { None } else { Some(w.parse().unwrap()) }));
                            }
                        }
                        if kind == 3 { continue; } // lstat throws: the catch skips the entry
                        if kind == 0 && $m::sweep_old(now, &$ints(&[mtime.floor() as i64])).codes()[0] == 1 {
                            ops.push(format!("r:{tag}/{}", hx(name.as_bytes())));
                        }
                        if $m::stage_dir(side, kind == 1, &name) {
                            for (c, m) in &kids {
                                let Some(m) = m else { break }; // the child's lstat throws: the outer catch ends the entry
                                if $m::sweep_old(now, &$ints(&[m.floor() as i64])).codes()[0] == 1 {
                                    ops.push(format!("r:{tag}/{}/{}", hx(name.as_bytes()), hx(c.as_bytes())));
                                }
                            }
                        }
                    }
                }
                assert!(t.0.next().is_none());
                if ops.is_empty() { "-".to_string() } else { ops.join(",") }
            }
            pub fn case(line: &str) -> String {
                let mut t = Toks(line.split(' ').collect::<Vec<_>>().into_iter());
                match t.w() {
                    "K" => format!("{},{},{},{}", String::from_utf8(Bytes::bytes(&$m::magic()).to_vec()).unwrap(), $m::max_bytes(),
                                   $m::max_header(), $m::keep_ms()),
                    "I" => { let s = t.s(); if $m::safe_id(&s) { "ok".to_string() } else { "transfer-invalid-id".to_string() } }
                    "P" => open(&mut t),
                    "W" => sweep(&mut t),
                    k => panic!("case kind {k}"),
                }
            }
        }
    };
}
driver!(hand, dh, hand_ints, hand_bools);
driver!(sol, ds, sol_ints, sol_bools);

// Deterministic perf input. L: blobs_problem over 100,000 blobs of a sessions package (names `s<i>`, sizes 0..63,
// header 4096) and safe_id over 100,000 ids (lengths 1..200, 1 in 16 with a bad byte at a random place). M:
// items_problem over 10,000 cards of 10 files each (`<id>/<version>-f<k>.png`, ids in mixed case, versions 0..10^9).
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    const IDCH: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-";
    let n = 100_000;
    let names: Vec<String> = (0..n).map(|i| format!("s{i}")).collect();
    let mut offsets = Vec::new();
    let mut sizes = Vec::new();
    let mut end = 0i64;
    for _ in 0..n { let b = pick(&mut s, 64) as i64; offsets.push(end); sizes.push(b); end += b; }
    let header = 4096i64;
    let size = 12 + header + end;
    let sess = vec![true; n];
    let (ho, hb, hs) = (hand_ints(&offsets), hand_ints(&sizes), hand_bools(&sess));
    let (so, sb, ss) = (sol_ints(&offsets), sol_ints(&sizes), sol_bools(&sess));
    let ids: Vec<String> = (0..n).map(|_| {
        let len = 1 + pick(&mut s, 200);
        let mut b: Vec<u8> = (0..len).map(|_| IDCH[pick(&mut s, IDCH.len())]).collect();
        if pick(&mut s, 16) == 0 { let at = pick(&mut s, len); b[at] = b"./ \n"[pick(&mut s, 4)]; }
        String::from_utf8(b).unwrap()
    }).collect();
    let items = 10_000;
    let mut cids = Vec::new();
    let mut vers = Vec::new();
    let mut files = Vec::new();
    for i in 0..items {
        let id = format!("Card-{i}-{}", ["ab", "CD", "eF"][i % 3]);
        let v = pick(&mut s, 1_000_000_001) as i64;
        for k in 0..10 { files.push(format!("{id}/{v}-f{k}.png")); }
        cids.push(id);
        vers.push(v);
    }
    let fc = vec![10i64; items];
    let (hv, hf) = (hand_ints(&vers), hand_ints(&fc));
    let (sv, sf) = (sol_ints(&vers), sol_ints(&fc));
    let (names, ids, cids, files) = (&names, &ids, &cids, &files);
    let (ho, hb, hs, so, sb, ss, hv, hf, sv, sf) = (&ho, &hb, &hs, &so, &sb, &ss, &hv, &hf, &sv, &sf);
    let pairs: Vec<(&str, Box<dyn Fn() -> u64 + '_>, Box<dyn Fn() -> u64 + '_>)> = match cell {
        "L" => vec![
            ("blobs", Box::new(move || hand::blobs_problem(black_box(names), ho, hb, hs, 2, size, header) as u64),
                      Box::new(move || sol::blobs_problem(black_box(names), so, sb, ss, 2, size, header) as u64)),
            ("safe_id", Box::new(move || ids.iter().map(|x| hand::safe_id(black_box(x)) as u64).sum()),
                        Box::new(move || ids.iter().map(|x| sol::safe_id(black_box(x)) as u64).sum())),
        ],
        "M" => vec![
            ("items", Box::new(move || hand::items_problem(black_box(cids), hv, hf, files) as u64),
                      Box::new(move || sol::items_problem(black_box(cids), sv, sf, files) as u64)),
        ],
        _ => panic!("cell {cell}"),
    };
    for (name, h, p) in pairs.iter() {
        black_box(h());
        black_box(p());
        let (mut th, mut tp) = (Vec::new(), Vec::new());
        let (mut ah, mut ap) = (0u64, 0u64);
        let (mut ch, mut cp) = (0u64, 0u64);
        for r in 0..rounds {
            for side in 0..2 {
                let hand_first = (r + side) % 2 == 0;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t0 = Instant::now();
                let c = black_box(if hand_first { h() } else { p() });
                let dt = t0.elapsed().as_nanos();
                let da = ALLOCS.load(Ordering::Relaxed) - a0;
                if hand_first { th.push(dt); ah += da; ch = c; } else { tp.push(dt); ap += da; cp = c; }
            }
        }
        for (lane, t, a, c) in [("hand", th, ah, ch), ("pruv", tp, ap, cp)] {
            println!("{{\"lane\":\"{name}_{lane}\",\"n\":\"{cell}\",\"median_ns\":{},\"allocs_per_round\":{},\"check\":{c}}}",
                     median(t), a / rounds as u64);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", dh::case(line), ds::case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
