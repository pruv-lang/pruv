#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-BP harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result type
// (`PruvOwned<u8>`). Encodings as judge.mjs: text hex (`-` empty), bool 0 / 1, a text list `-` or `k<hex>` items joined
// by `,`, an error `E|<key>`.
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
impl Text for &str { fn text(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn bytes(h: &str) -> Vec<u8> {
    if h == "-" { return Vec::new(); }
    (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()
}
fn unhex(h: &str) -> String { String::from_utf8(bytes(h)).unwrap() }
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn lst(v: &[String]) -> String {
    if v.is_empty() { return "-".to_string(); }
    v.iter().map(|s| format!("k{}", s.bytes().map(|b| format!("{b:02x}")).collect::<String>())).collect::<Vec<_>>().join(",")
}
fn names(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}
fn b(s: &str) -> bool { s == "1" }

const U: &str = "desktopSystem.update.";
// the TS error key of a code (header_verdict / octal / checksum_ok / add_total / header_mode)
fn err(code: i64) -> String {
    let k = match code {
        -1 => "tarUnsupported", -2 => "tarUnreadable", -3 => "tarTooLarge", -4 => "entryKindBad", -5 => "tarTopFolder",
        -11 => "packageUnsafe:desktopSystem.update.entryOddChar", -12 => "packageUnsafe:desktopSystem.update.entryAbsolute",
        -13 => "packageUnsafe:desktopSystem.update.entryParent", -14 => "packageUnsafe:desktopSystem.update.entryOddPart",
        _ => panic!("code {code}"),
    };
    format!("E|{U}{k}")
}
fn reason(code: i64) -> String {
    match code {
        0 => "null".to_string(),
        1 => format!("{U}entryOddChar"), 2 => format!("{U}entryAbsolute"), 3 => format!("{U}entryParent"),
        4 => format!("{U}entryOddPart"),
        _ => panic!("reason {code}"),
    }
}

// one case for module `$m` (hand or sol): the composition the TS loop does around one call of each entry
macro_rules! one {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        match w[0] {
            "K" => format!("{}|{}|{}|{}", $m::block_size(), $m::max_bytes(), $m::max_entries(), $m::max_long_name()),
            "T" => {
                let blk = bytes(w[1]);
                hx($m::field_text(&blk, w[2].parse().unwrap(), w[3].parse().unwrap()).text())
            }
            "O" => {
                let v = $m::octal(&bytes(w[1]), w[2].parse().unwrap(), w[3].parse().unwrap());
                if v < 0 { err(v) } else { v.to_string() }
            }
            "C" => { let v = $m::checksum_ok(&bytes(w[1])); if v < 0 { err(v) } else { v.to_string() } }
            "H" => {
                let blk = bytes(w[1]);
                let (zeros, lh, long, entries, th, top, total) = (w[2].parse::<i64>().unwrap(), b(w[3]), unhex(w[4]),
                    w[5].parse::<i64>().unwrap(), b(w[6]), unhex(w[7]), w[8].parse::<i64>().unwrap());
                let v = $m::header_verdict(&blk, zeros, lh, &long, entries, th, &top);
                if v < 0 {
                    err(v)
                } else if v <= 1 {
                    format!("Z|{}|{}", zeros + 1, v)
                } else if v == 2 {
                    let size = $m::header_size(&blk);
                    format!("L|{}|{}", size, $m::body_pad(size))
                } else {
                    let name = $m::header_name(&blk, lh, &long);
                    let name = name.text();
                    let first = if th { top.as_bytes().to_vec() } else {
                        $m::top_part(std::str::from_utf8(name).unwrap()).text().to_vec()
                    };
                    if v == 3 {
                        format!("D|{}|{}|{}", hx(name), hx(&first), entries + 1)
                    } else {
                        let size = $m::header_size(&blk);
                        let t = $m::add_total(total, size);
                        let mode = $m::header_mode(&blk);
                        if t < 0 { err(t) } else if mode < 0 { err(mode) } else {
                            format!("F|{}|{}|{}|{}|{}|{}|{}", hx(name), hx(&first), entries + 1, t, size, $m::body_pad(size), mode)
                        }
                    }
                }
            }
            "B" => hx($m::long_name_text(&bytes(w[1])).text()),
            "N" => {
                let name = unhex(w[1]);
                let parts = $m::parts_of(&name);
                let has = $m::frameworks_root_has(&parts);
                format!("{}|{}|{}|{}|{}", reason($m::bad_entry_name(&name)), $m::has_non_ascii(&name) as u8, lst(&parts),
                        has as u8, lst(&$m::frameworks_root(&parts)))
            }
            "P" => {
                let parts = names(w[1]);
                format!("{}|{}", $m::frameworks_root_has(&parts) as u8, lst(&$m::frameworks_root(&parts)))
            }
            _ => panic!("bad case {:?}", w),
        }
    }};
}

// K | T block start length | O block start length | C block | H block zeros long_has long entries top_has top total
// | B body | N name | P parts
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    format!("{}\t{}", one!(hand, &w), one!(sol, &w))
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

fn put(b: &mut [u8], at: usize, v: &[u8]) { b[at..at + v.len()].copy_from_slice(v); }

// a ustar file / directory header under `app-1.2/`: posix magic, a prefix on every 4th, mode 755 on every 3rd
fn header_of(i: u64, s: &mut u64) -> Vec<u8> {
    let mut b = vec![0u8; 512];
    let dir = i % 7 == 0;
    let depth = 1 + xs(s) % 4;
    let mut name = String::from("app-1.2");
    for d in 0..depth { name.push_str(&format!("/{}{}", ["lib", "share", "bin", "res", "locale"][(xs(s) % 5) as usize], d)); }
    name.push_str(&format!("/file-{i}.{}", ["so", "png", "json", "txt"][(xs(s) % 4) as usize]));
    if dir { name.push('/'); }
    if i % 4 == 1 {
        let cut = name.find('/').unwrap();
        put(&mut b, 345, &name.as_bytes()[..cut]);
        put(&mut b, 0, &name.as_bytes()[cut + 1..]);
    } else {
        put(&mut b, 0, name.as_bytes());
    }
    put(&mut b, 100, if i % 3 == 0 { b"0000755\0" } else { b"0000644\0" });
    put(&mut b, 108, b"0001750\0");
    put(&mut b, 116, b"0001750\0");
    let size = if dir { 0 } else { xs(s) % 2_000_000 };
    put(&mut b, 124, format!("{size:011o}\0").as_bytes());
    put(&mut b, 136, b"14712345670\0");
    b[156] = if dir { b'5' } else { b'0' };
    put(&mut b, 257, b"ustar\x0000");
    let sum: u64 = b.iter().enumerate().map(|(k, &x)| if (148..156).contains(&k) { 32 } else { x as u64 }).sum();
    put(&mut b, 148, format!("{sum:06o}\0 ").as_bytes());
    b
}

// an entry name as a zip / tar update holds them: a top folder, 1..6 parts, sometimes a trailing '/'
fn name_of(i: u64, s: &mut u64) -> String {
    let mut name = String::from("Lair.app/Contents");
    for d in 0..(1 + xs(s) % 6) { name.push_str(&format!("/{}{}", ["Frameworks", "Resources", "MacOS", "lib", "x.framework"][(xs(s) % 5) as usize], d)); }
    name.push_str(&format!("/entry-{i}.dat"));
    if i % 9 == 0 { name.push('/'); }
    name
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// M: 1 header block / 1 entry name, 1000 calls per round. L: 10,000 header blocks (a 5 MB header stream) / 10,000
// entry names, each once per round.
fn perf(rounds: usize, cell: &str) {
    let (n, reps) = if cell == "M" { (1u64, 1000usize) } else { (10_000u64, 1usize) };
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let blocks: Vec<Vec<u8>> = (0..n).map(|i| header_of(i + 1, &mut s)).collect();
    let names: Vec<String> = (0..n).map(|i| name_of(i + 1, &mut s)).collect();
    let top = "app-1.2";
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("header_hand", Box::new(|| (0..reps).map(|_| blocks.iter().enumerate().map(|(k, blk)|
            hand::header_verdict(black_box(blk), 0, false, "", k as i64, true, top) as u64).sum::<u64>()).sum())),
        ("header_pruv", Box::new(|| (0..reps).map(|_| blocks.iter().enumerate().map(|(k, blk)|
            sol::header_verdict(black_box(blk), 0, false, "", k as i64, true, top) as u64).sum::<u64>()).sum())),
        ("names_hand", Box::new(|| (0..reps).map(|_| names.iter().map(|nm|
            hand::bad_entry_name(black_box(nm)) as u64 + hand::parts_of(black_box(nm)).len() as u64).sum::<u64>()).sum())),
        ("names_pruv", Box::new(|| (0..reps).map(|_| names.iter().map(|nm|
            sol::bad_entry_name(black_box(nm)) as u64 + sol::parts_of(black_box(nm)).len() as u64).sum::<u64>()).sum())),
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
