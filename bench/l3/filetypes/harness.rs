#![allow(dead_code, unused_imports)]
// LMAP-CD harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result type.
// Encodings as judge.mjs: a text is the hex of its UTF-8 bytes (`-` = empty in case lines, '' in results), a kind its
// text, a bool 0 / 1.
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

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn st(t: &[u8]) -> String { String::from_utf8(t.to_vec()).unwrap() }

// E name | K name | Q value | M name query
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let a = unhex(w[1]);
    let (h, p) = match w[0] {
        "E" => (hx(hand::file_ext(&a).text()), hx(sol::file_ext(&a).text())),
        "K" => (st(hand::file_kind(&a).text()), st(sol::file_kind(&a).text())),
        "Q" => (hx(hand::normalize_query(&a).text()), hx(sol::normalize_query(&a).text())),
        "M" => {
            let q = unhex(w[2]);
            ((hand::matches_file_name(&a, &q) as u8).to_string(), (sol::matches_file_name(&a, &q) as u8).to_string())
        }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const EXTS: [&str; 71] = [
    "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "heic", "avif", "tiff", "tif", "jfif", "mp4", "mov", "webm",
    "mkv", "avi", "m4v", "ogv", "mp3", "wav", "m4a", "ogg", "flac", "aac", "opus", "oga", "weba", "md", "txt", "pdf",
    "docx", "doc", "csv", "xlsx", "xls", "rtf", "odt", "ppt", "pptx", "js", "ts", "jsx", "tsx", "py", "go", "rs", "rb",
    "java", "c", "cpp", "h", "hpp", "sh", "zsh", "bash", "json", "yaml", "yml", "toml", "html", "css", "scss", "sql",
    "xml", "php", "swift", "kt", "dart", "lua",
];
const STEMS: [&str; 8] = ["report", "IMG_2041", "결과-정리", "screen shot 2026-12-04", "main", "a", "archive.tar", "회의록 최종"];

// `n` file names: every table ext (some upper case), other exts, no dot, many dots, dot last
fn names(n: usize) -> Vec<String> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let stem = STEMS[(xs(&mut s) % STEMS.len() as u64) as usize];
        let name = match i % 10 {
            0 => stem.to_string(),
            1 => format!("{stem}."),
            2 => format!("{stem}.v2.final.bak"),
            3 => format!("{stem}.{}", EXTS[(xs(&mut s) % 71) as usize].to_uppercase()),
            4 => format!("{stem}.zip"),
            _ => format!("{stem}.{}", EXTS[(xs(&mut s) % 71) as usize]),
        };
        v.push(name);
    }
    v
}

// the queries, one per name in turn: empty, an ASCII hit, a Korean hit, a miss
const QUERIES: [&str; 4] = ["", "RePort", "정리", "zz-miss-query"];

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let (kn, kreps) = if cell == "M" { (names(100), 2000usize) } else { (names(100_000), 2usize) };
    let (mn, mreps) = if cell == "M" { (names(100), 2000usize) } else { (names(10_000), 20usize) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("kind_hand", Box::new(|| (0..kreps).map(|_| {
            black_box(&kn).iter().map(|x| hand::file_kind(x).text().len() as u64).sum::<u64>()
        }).sum())),
        ("kind_pruv", Box::new(|| (0..kreps).map(|_| {
            black_box(&kn).iter().map(|x| sol::file_kind(x).text().len() as u64).sum::<u64>()
        }).sum())),
        ("match_hand", Box::new(|| (0..mreps).map(|_| {
            black_box(&mn).iter().enumerate().map(|(i, x)| hand::matches_file_name(x, QUERIES[i % 4]) as u64).sum::<u64>()
        }).sum())),
        ("match_pruv", Box::new(|| (0..mreps).map(|_| {
            black_box(&mn).iter().enumerate().map(|(i, x)| sol::matches_file_name(x, QUERIES[i % 4]) as u64).sum::<u64>()
        }).sum())),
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
