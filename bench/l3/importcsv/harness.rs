#![allow(dead_code, unused_imports)]
// LMAP-AI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The runner fills @SOL@ and @HAND@. Conversions between the hand and the Pruv types happen only here.
// Encodings (judge.mjs writes the same): text and bytes are hex, `-` is empty; a row is its cells as `.hex` each (`-`
// for a row with no cells); rows are `;`-joined after `R`; a mapPasswordRows result is `null` or `I` + items `;`-joined,
// an item `.url.username.password` + `.otpauth` or `!` when it has none.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

// An owned Pruv string result: String on rs/rust, PruvText on rs/llvm (run.py adds that impl, as bench/l3/paths).
trait Out { fn bytes(self) -> Vec<u8>; fn n(&self) -> usize; }
impl Out for String { fn bytes(self) -> Vec<u8> { self.into_bytes() } fn n(&self) -> usize { self.len() } }
@OUTIMPL@

fn unhex_bytes(h: &str) -> Vec<u8> {
    if h == "-" { return vec![]; }
    (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()
}
fn unhex(h: &str) -> String { String::from_utf8(unhex_bytes(h)).unwrap() }
fn hxb(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
fn hx(s: &str) -> String { hxb(s.as_bytes()) }

fn rows<'a>(rows: impl Iterator<Item = &'a Vec<String>>) -> String {
    let mut out = String::from("R");
    for (k, row) in rows.enumerate() {
        if k > 0 { out.push(';'); }
        for c in row { out.push('.'); out.push_str(&hx(c)); }
    }
    out
}

// `-` or `.hex.hex..` per row
fn parse_rows(ws: &[&str]) -> Vec<Vec<String>> {
    ws.iter().map(|w| if *w == "-" { vec![] } else {
        w[1..].split('.').map(|c| unhex(if c.is_empty() { "-" } else { c })).collect()
    }).collect()
}

fn login(url: &str, user: &str, pw: &str, otp: &Option<String>) -> String {
    let mut out = format!(".{}.{}.{}", hx(url), hx(user), hx(pw));
    match otp { Some(o) => { out.push('.'); out.push_str(&hx(o)); } None => out.push('!') }
    out
}

macro_rules! logins {
    ($v:expr) => {
        match $v {
            None => "null".to_string(),
            Some(items) => format!("I{}", items.iter()
                .map(|l| login(&l.url, &l.username, &l.password, &l.otpauth)).collect::<Vec<_>>().join(";")),
        }
    };
}

macro_rules! zip {
    ($m:ident, $v:expr) => {
        match $v {
            $m::ZipTotal::Damaged => "null".to_string(),
            $m::ZipTotal::Unknown => "inf".to_string(),
            $m::ZipTotal::Bytes(n) => n.to_string(),
        }
    };
}

// C hex        parseCsv(text)
// P n row*     mapPasswordRows(rows)
// Z hex        zipUncompressedTotal(bytes)
// B hex        looksBinary(bytes)
// S hex        safeDownloadName(name)
// K hex        completionBlockedName(path)
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let (h, p) = match w[0] {
        "C" => {
            let t = unhex(w[1]);
            (rows(hand::parse_csv(&t).iter().map(|r| &r.cells)), rows(sol::parse_csv(&t).iter().map(|r| &r.cells)))
        }
        "P" => {
            let table = parse_rows(&w[2..]);
            assert_eq!(table.len(), w[1].parse::<usize>().unwrap());
            let a: Vec<hand::Row> = table.iter().map(|r| hand::Row { cells: r.clone() }).collect();
            let b: Vec<sol::Row> = table.into_iter().map(|cells| sol::Row { cells }).collect();
            (logins!(hand::map_password_rows(&a)), logins!(sol::map_password_rows(&b)))
        }
        "Z" => { let b = unhex_bytes(w[1]); (zip!(hand, hand::zip_uncompressed_total(&b)), zip!(sol, sol::zip_uncompressed_total(&b))) }
        "B" => { let b = unhex_bytes(w[1]); (hand::looks_binary(&b).to_string(), sol::looks_binary(&b).to_string()) }
        "S" => { let t = unhex(w[1]); (hx(&hand::safe_download_name(&t)), hxb(&Out::bytes(sol::safe_download_name(&t)))) }
        "K" => { let t = unhex(w[1]); (hand::completion_blocked_name(&t).to_string(), sol::completion_blocked_name(&t).to_string()) }
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const WORD: [&str; 10] = ["https://example.com/login", "alice", "p@ss,word", "otpauth://totp/x?secret=AB", "설정",
    "say \"hi\"", "line\nbreak", "  padded  ", "", "bob@example.org"];

// one exported CSV of n rows (header + quoted / plain fields), its parsed rows, n download names and n paths
struct Inputs { csv: String, hand_rows: Vec<hand::Row>, pruv_rows: Vec<sol::Row>, names: Vec<String>, paths: Vec<String>, zip: Vec<u8> }

fn quote(f: &str) -> String {
    if f.contains([',', '"', '\n']) { format!("\"{}\"", f.replace('"', "\"\"")) } else { f.to_string() }
}

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut csv = String::from("\u{feff}name,url,username,password,note,otpauth\r\n");
    for _ in 0..n {
        let mut row = vec![];
        for _ in 0..6 { row.push(quote(WORD[(xs(&mut s) % 10) as usize])); }
        csv.push_str(&row.join(","));
        csv.push_str(if xs(&mut s) % 2 == 0 { "\r\n" } else { "\n" });
    }
    let hand_rows = hand::parse_csv(&csv);
    let pruv_rows: Vec<sol::Row> = hand_rows.iter().map(|r| sol::Row { cells: r.cells.clone() }).collect();
    let mut names = vec![];
    let mut paths = vec![];
    for i in 0..n {
        let r = xs(&mut s);
        let mut nm = String::new();
        if r % 3 == 0 { nm.push_str(" ..") }
        for j in 0..(1 + r % 40) { nm.push_str(WORD[((r >> (j % 50)) % 10) as usize]); nm.push(if j % 7 == 3 { '/' } else { '-' }); }
        nm.push_str(".pdf. ");
        names.push(nm);
        paths.push(format!("/home/u/proj{}/src/{}{}", i % 13, WORD[(r % 10) as usize].replace('\n', ""),
            [".ts", ".env.local", ".pem", "/secrets.yml", ".KEY", "/x.rs"][(r % 6) as usize]));
    }
    // a stored zip: n entries, then the central directory and the end record
    let mut zip = vec![0u8; 64];
    let cd = zip.len() as u32;
    for i in 0..n {
        let name = format!("f{i}.txt");
        let mut e = vec![0u8; 46];
        e[0..4].copy_from_slice(&0x02014b50u32.to_le_bytes());
        e[24..28].copy_from_slice(&((i as u32) * 37 + 5).to_le_bytes());
        e[28..30].copy_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&e);
        zip.extend_from_slice(name.as_bytes());
    }
    let mut eocd = vec![0u8; 22];
    eocd[0..4].copy_from_slice(&0x06054b50u32.to_le_bytes());
    eocd[10..12].copy_from_slice(&((n.min(65534)) as u16).to_le_bytes());
    eocd[16..20].copy_from_slice(&cd.to_le_bytes());
    zip.extend_from_slice(&eocd);
    Inputs { csv, hand_rows, pruv_rows, names, paths, zip }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! total {
    ($m:ident, $v:expr) => {
        match $v { $m::ZipTotal::Bytes(n) => n, _ => 0 }
    };
}

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    // each lane returns a checksum that must agree between hand and Pruv
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("csv_hand", Box::new(|| hand::parse_csv(black_box(&it.csv)).iter().map(|r| r.cells.len() as u64).sum())),
        ("csv_pruv", Box::new(|| sol::parse_csv(black_box(&it.csv)).iter().map(|r| r.cells.len() as u64).sum())),
        ("logins_hand", Box::new(|| hand::map_password_rows(black_box(&it.hand_rows))
            .map_or(0, |v| v.iter().map(|l| (l.url.len() + l.password.len()) as u64).sum()))),
        ("logins_pruv", Box::new(|| sol::map_password_rows(black_box(&it.pruv_rows))
            .map_or(0, |v| v.iter().map(|l| (l.url.len() + l.password.len()) as u64).sum()))),
        ("names_hand", Box::new(|| (0..n).map(|i| hand::safe_download_name(black_box(&it.names[i])).len() as u64).sum())),
        ("names_pruv", Box::new(|| (0..n).map(|i| Out::n(&sol::safe_download_name(black_box(&it.names[i]))) as u64).sum())),
        ("blocked_hand", Box::new(|| (0..n).map(|i| hand::completion_blocked_name(black_box(&it.paths[i])) as u64).sum())),
        ("blocked_pruv", Box::new(|| (0..n).map(|i| sol::completion_blocked_name(black_box(&it.paths[i])) as u64).sum())),
        ("zip_hand", Box::new(|| total!(hand, hand::zip_uncompressed_total(black_box(&it.zip))))),
        ("zip_pruv", Box::new(|| total!(sol, sol::zip_uncompressed_total(black_box(&it.zip))))),
    ];
    // hand and Pruv alternate within every round
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0, 0];
        black_box((pair[0].1)());
        black_box((pair[1].1)());
        for round in 0..rounds {
            for step in 0..2 {
                let k = (round + step) % 2;
                let t = Instant::now();
                sums[k] = black_box((pair[k].1)());
                times[k].push(t.elapsed().as_nanos());
            }
        }
        for (k, (name, f)) in pair.iter().enumerate() {
            // memory of one pass: allocation count and peak heap above the starting level
            let (a0, live) = (ALLOCS.load(Ordering::Relaxed), LIVE.load(Ordering::Relaxed));
            PEAK.store(live, Ordering::Relaxed);
            black_box(f());
            let (allocs, peak) = (ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - live);
            let m = median(times[k].clone());
            println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs\":{allocs},\"peak\":{peak},\"check\":{}}}", sums[k]);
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
