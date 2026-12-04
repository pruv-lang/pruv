#![allow(dead_code, unused_imports)]
// LMAP-DK harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (clip_order on 1,000 (M) / 100,000 (L) attachments over 1-50 clips, scenes and sheets mixed; stamp on 10,000 (M) /
// 1,000,000 (L) ms values over -10 h..10 h). The compiled Pruv module and hand Rust are the SOL / HAND path slots;
// OUTIMPL adds the rs/llvm result types (`PruvOwned<u8>`, `PruvOwned<i64>`). The host half of clipNotice is here
// (`notice!`): it flattens the attachments into clip_id / is_scene / sort_key, walks the returned order and writes the
// engineText lines with the marker texts of judge.mjs's stub; the Pruv / hand module supplies the order, the stamps,
// the duration texts and the frame lines. Encodings as judge.mjs.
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
fn utf8(b: &[u8]) -> &str { std::str::from_utf8(b).unwrap() }

struct Cell { number: i64, ms: i64, kind: String, path: String }
struct Att { t: u8, clip: String, key: i64, dur: i64, name: String, video: String, card: String, kind: String, cells: Vec<Cell> }

// A n, then per attachment: t clip key dur name video card kind ncells [number ms kind path]*
fn atts(w: &[&str]) -> Vec<Att> {
    let n: usize = w[1].parse().unwrap();
    let mut p = 2;
    let mut out = Vec::new();
    for _ in 0..n {
        let nc: usize = w[p + 8].parse().unwrap();
        let mut cells = Vec::new();
        for c in 0..nc {
            let b = p + 9 + 4 * c;
            cells.push(Cell { number: w[b].parse().unwrap(), ms: w[b + 1].parse().unwrap(), kind: text(w[b + 2]), path: text(w[b + 3]) });
        }
        out.push(Att { t: w[p].as_bytes()[0], clip: text(w[p + 1]), key: w[p + 2].parse().unwrap(), dur: w[p + 3].parse().unwrap(),
                       name: text(w[p + 4]), video: text(w[p + 5]), card: text(w[p + 6]), kind: text(w[p + 7]), cells });
        p += 9 + 4 * nc;
    }
    assert_eq!(p, w.len());
    out
}

// The host's per-field flattening (LMAPAM-P1): "" = no clip id (a file without scene / sheet, or without clipId).
fn fields(a: &[Att]) -> (Vec<String>, Vec<i64>, Vec<i64>) {
    let ids = a.iter().map(|x| if x.t == b'n' { String::new() } else { x.clip.clone() }).collect();
    let is_scene = a.iter().map(|x| (x.t == b'f') as i64).collect();
    let key = a.iter().map(|x| match x.t { b'f' => x.key, b's' => x.cells[0].number, _ => 0 }).collect();
    (ids, is_scene, key)
}

macro_rules! notice {
    ($m:ident, $a:expr) => {{
        let a: &[Att] = $a;
        let (ids, is_scene, key) = fields(a);
        let order = $m::clip_order(&ids, &is_scene, &key);
        let mut groups: Vec<String> = Vec::new();
        for g in order.codes().split(|&x| x == -1) {
            if g.is_empty() { continue; }
            let members: Vec<&Att> = g[1..].iter().map(|&i| &a[i as usize]).collect();
            let mut lines: Vec<String> = Vec::new();
            if g[0] == 1 {
                let cells: Vec<&Cell> = members.iter().flat_map(|s| s.cells.iter()).collect();
                lines.push(format!("SH {} {} {}", utf8($m::seconds_tenths(members[0].dur).bytes()), cells.len(), members.len()));
                for c in &cells {
                    lines.push(format!("C {} {} k:{} {}", c.number, utf8($m::stamp(c.ms).bytes()), c.kind, c.path));
                }
            } else {
                lines.push(format!("H {} {}", utf8($m::seconds_tenths(members[0].dur).bytes()), members.len()));
                for f in &members {
                    let kind = format!("k:{}", f.kind);
                    lines.push(utf8($m::frame_line(f.key, &f.name, &kind).bytes()).to_string());
                }
            }
            if let Some(v) = members.iter().find(|x| !x.video.is_empty()) { lines.push(format!("V {}", v.video)); }
            if let Some(v) = members.iter().find(|x| !x.card.is_empty()) { lines.push(format!("M {}", v.card)); }
            if g[0] == 1 { lines.push("S".to_string()); }
            groups.push(lines.join("\n"));
        }
        groups.join("\n")
    }};
}

// T ms (stamp) | A ... (clipNotice)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "T" => {
            let ms: i64 = w[1].parse().unwrap();
            format!("{}\t{}", hex(hand::stamp(ms).bytes()), hex(sol::stamp(ms).bytes()))
        }
        "A" => {
            let a = atts(&w);
            format!("{}\t{}", hex(notice!(hand, &a).as_bytes()), hex(notice!(sol, &a).as_bytes()))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `n` attachments over `clips` clips (1-50): ~30 % of clips are sheet groups (sheets and a few frames), the rest
// frame groups; every 16th attachment has no clip id.
fn inputs(n: usize, clips: u64, seed: u64) -> (Vec<String>, Vec<i64>, Vec<i64>) {
    let mut s = seed;
    let (mut ids, mut sc, mut key) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let c = xs(&mut s) % clips;
        let sheet_group = c % 10 < 3;
        if i % 16 == 15 { ids.push(String::new()); } else { ids.push(format!("clip-{c:02}-a1b2c3d4")); }
        sc.push(if sheet_group && xs(&mut s) % 4 != 0 { 0 } else { 1 });
        key.push((xs(&mut s) % 36_000_000) as i64);
    }
    (ids, sc, key)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let m = cell == "M";
    let (n, calls) = if m { (1_000, 200) } else { (100_000, 2) };
    let sets: &'static [(Vec<String>, Vec<i64>, Vec<i64>)] =
        Box::leak((1..=4u64).map(|k| inputs(n, [1, 7, 23, 50][k as usize - 1], 0x9E3779B97F4A7C15 ^ k)).collect::<Vec<_>>().into_boxed_slice());
    let stamps = if m { 10_000 } else { 1_000_000 };
    let mut s = 0x2545F4914F6CDD1Du64;
    let ms: &'static [i64] = Box::leak((0..4096).map(|_| (xs(&mut s) % 72_000_001) as i64 - 36_000_000).collect::<Vec<_>>().into_boxed_slice());
    type F = Box<dyn Fn() -> u64>;
    let order = |pruv: bool| -> F {
        Box::new(move || (0..calls).map(|r| {
            let (ids, sc, key) = black_box(&sets[r % sets.len()]);
            if pruv { sol::clip_order(ids, sc, key).codes().iter().sum::<i64>() as u64 } else { hand::clip_order(ids, sc, key).iter().sum::<i64>() as u64 }
        }).sum())
    };
    let stamp = |pruv: bool| -> F {
        Box::new(move || (0..stamps).map(|r| {
            let x = black_box(ms[r % ms.len()]);
            if pruv { sol::stamp(x).bytes().len() as u64 } else { hand::stamp(x).bytes().len() as u64 }
        }).sum())
    };
    let lanes: Vec<(&str, F)> = vec![
        ("order_hand", order(false)), ("order_pruv", order(true)),
        ("stamp_hand", stamp(false)), ("stamp_pruv", stamp(true)),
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
