#![allow(dead_code, unused_imports)]
// LMAP-EI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (takes_image on 100,000 names (L); acp_pick: 1,000 (M) / 100,000 (L) calls over 12 attachments; attachment_notice:
// 10,000 calls over 8 attachments (L)). The compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL
// adds the rs/llvm result types (`PruvOwned<u8>`, `PruvOwned<i64>`). The host half of acpImageBlocks is here
// (`blocks!`): per attachment acp_step, then for a copy take it, for a file skip when open fails, read
// min(avail, min(stat, max_bytes) + 1) bytes and ask acp_after_read. Case encodings as judge.mjs.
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
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm); an int list: `Vec<i64>` or `PruvOwned<i64>`.
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".to_string() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn num(w: &str) -> i64 { w.parse().unwrap() }
fn b(x: bool) -> i64 { x as i64 }
fn join(v: &[String]) -> String { if v.is_empty() { "-".to_string() } else { v.join(",") } }

const NOTICE: &str = "Attached: ";
const NOTICE_AI: &str = "AI 첨부: ";

struct File { name: String, size: i64, copy: i64, stat: i64, avail: i64 }

macro_rules! blocks {
    ($m:ident, $e:expr, $f:expr) => {{
        let (e, f): (i64, &[File]) = ($e, $f);
        let mut out: Vec<String> = Vec::new();
        let mut total: i64 = 0;
        for (i, x) in f.iter().enumerate() {
            let length = if x.copy >= 0 { x.copy } else { x.size };
            let step = $m::acp_step(e, out.len() as i64, total, &x.name, length);
            if step == -2 { break; }
            if step < 0 { continue; }
            if x.copy >= 0 {
                total += x.copy;
                out.push(format!("{i}:{step}:{}", x.copy));
                continue;
            }
            if x.avail < 0 { continue; }
            let read = x.avail.min(x.stat.min($m::max_bytes(e)) + 1);
            if $m::acp_after_read(e, total, x.stat, read) == 1 {
                total += read;
                out.push(format!("{i}:{step}:{read}"));
            }
        }
        join(&out)
    }};
}

macro_rules! fields {
    ($m:ident, $e:expr) => {{
        let e = $e;
        format!("{}/{}/{}/{}/{}", $m::max_bytes(e), $m::max_total(e), $m::max_count(e), b($m::by_path(e)), b($m::sure_vision(e)))
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "F" => {
            let e = num(w[1]);
            format!("{}\t{}", fields!(hand, e), fields!(sol, e))
        }
        "I" => {
            let (e, name) = (num(w[1]), text(w[2]));
            let h = format!("{}{}{}", b(hand::takes_image(e, &name)), b(hand::skips_ocr(e, &name)), hand::image_mime(e, &name));
            let s = format!("{}{}{}", b(sol::takes_image(e, &name)), b(sol::skips_ocr(e, &name)), sol::image_mime(e, &name));
            format!("{h}\t{s}")
        }
        "P" => {
            let (e, n) = (num(w[1]), num(w[2]) as usize);
            assert_eq!(w.len(), 3 + 5 * n);
            let f: Vec<File> = (0..n).map(|i| {
                let p = &w[3 + 5 * i..8 + 5 * i];
                File { name: text(p[0]), size: num(p[1]), copy: num(p[2]), stat: num(p[3]), avail: num(p[4]) }
            }).collect();
            format!("{}\t{}", blocks!(hand, e, &f), blocks!(sol, e, &f))
        }
        "Q" => {
            let (e, n) = (num(w[1]), num(w[2]) as usize);
            assert_eq!(w.len(), 3 + 2 * n);
            let names: Vec<String> = (0..n).map(|i| text(w[3 + 2 * i])).collect();
            let sizes: Vec<i64> = (0..n).map(|i| num(w[4 + 2 * i])).collect();
            let fmt = |v: &[i64]| join(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
            format!("{}\t{}", fmt(hand::acp_pick(e, &names, &sizes).codes()), fmt(sol::acp_pick(e, &names, &sizes).codes()))
        }
        "N" => {
            let (clips, n) = (text(w[1]), num(w[2]) as usize);
            assert_eq!(w.len(), 3 + 4 * n);
            let names: Vec<String> = (0..n).map(|i| text(w[3 + 4 * i])).collect();
            let paths: Vec<String> = (0..n).map(|i| text(w[4 + 4 * i])).collect();
            let modes: Vec<i64> = (0..n).map(|i| num(w[5 + 4 * i])).collect();
            let ai: Vec<i64> = (0..n).map(|i| num(w[6 + 4 * i])).collect();
            let h = hand::attachment_notice(&names, &paths, &modes, &ai, NOTICE, NOTICE_AI, &clips);
            let s = sol::attachment_notice(&names, &paths, &modes, &ai, NOTICE, NOTICE_AI, &clips);
            format!("{}\t{}", hex(h.bytes()), hex(s.bytes()))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const STEMS: [&str; 6] = ["screenshot-2026-12-05", "장면 01", "IMG_4821", "notes", "a.b.c", "export/frame-0001"];
const EXTS: [&str; 10] = [".png", ".PNG", ".jpg", ".jpeg", ".webp", ".gif", ".txt", ".pdf", "", ".JpEg"];

fn name(s: &mut u64) -> String {
    format!("{}{}", STEMS[(xs(s) % 6) as usize], EXTS[(xs(s) % 10) as usize])
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let m = cell == "M";
    let mut s = 0x9E3779B97F4A7C15u64;
    // takes_image: 100,000 names (L only) over the 6 engines
    let names: &'static [String] = Box::leak((0..4096).map(|_| name(&mut s)).collect::<Vec<_>>().into_boxed_slice());
    // acp_pick: 64 sets of 12 attachments, sizes 0..6 MB (some over the caps)
    let picks: &'static [(Vec<String>, Vec<i64>)] = Box::leak((0..64).map(|_| {
        let n: Vec<String> = (0..12).map(|_| name(&mut s)).collect();
        let z: Vec<i64> = (0..12).map(|_| (xs(&mut s) % 6_000_000) as i64).collect();
        (n, z)
    }).collect::<Vec<_>>().into_boxed_slice());
    // attachment_notice: 64 sets of 8 attachments, paths of ~60 bytes, every 3rd one ai, a clips text on half
    let notes: &'static [(Vec<String>, Vec<String>, Vec<i64>, Vec<i64>, String)] = Box::leak((0..64).map(|k| {
        let n: Vec<String> = (0..8).map(|_| name(&mut s)).collect();
        let p: Vec<String> = n.iter().map(|x| format!("/Users/someone/Library/Application Support/Lair/att/{x}")).collect();
        let md: Vec<i64> = (0..8).map(|_| (xs(&mut s) % 2) as i64).collect();
        let ai: Vec<i64> = (0..8).map(|i| (i % 3 == 2) as i64).collect();
        let c = if k % 2 == 0 { "clip-01 (12.5s, 3 frames)\n0:01.2 f.png scene".to_string() } else { String::new() };
        (n, p, md, ai, c)
    }).collect::<Vec<_>>().into_boxed_slice());
    let (calls, takes, notices) = if m { (1_000, 0, 0) } else { (100_000, 100_000, 10_000) };
    type F = Box<dyn Fn() -> u64>;
    let take = |pruv: bool| -> F {
        Box::new(move || (0..takes).map(|r| {
            let (e, x) = black_box(((r % 6 + 1) as i64, &names[r % names.len()]));
            (if pruv { sol::takes_image(e, x) } else { hand::takes_image(e, x) }) as u64
        }).sum())
    };
    let pick = |pruv: bool| -> F {
        Box::new(move || (0..calls).map(|r| {
            let (e, (n, z)) = black_box(((r % 6 + 1) as i64, &picks[r % picks.len()]));
            if pruv { sol::acp_pick(e, n, z).codes().iter().sum::<i64>() as u64 } else { hand::acp_pick(e, n, z).iter().sum::<i64>() as u64 }
        }).sum())
    };
    let notice = |pruv: bool| -> F {
        Box::new(move || (0..notices).map(|r| {
            let (n, p, md, ai, c) = black_box(&notes[r % notes.len()]);
            if pruv { sol::attachment_notice(n, p, md, ai, NOTICE, NOTICE_AI, c).bytes().len() as u64 }
            else { hand::attachment_notice(n, p, md, ai, NOTICE, NOTICE_AI, c).bytes().len() as u64 }
        }).sum())
    };
    let mut lanes: Vec<(&str, F)> = vec![("pick_hand", pick(false)), ("pick_pruv", pick(true))];
    if !m {
        lanes.push(("takes_hand", take(false)));
        lanes.push(("takes_pruv", take(true)));
        lanes.push(("notice_hand", notice(false)));
        lanes.push(("notice_pruv", notice(true)));
    }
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
            let (name, md, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{md},\"allocs_per_round\":{al},\"check\":{sum}}}");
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
