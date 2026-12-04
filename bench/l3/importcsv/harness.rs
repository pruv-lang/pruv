#![allow(dead_code, unused_imports)]
// LMAP-AI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@ (everything above the ENTRIES line on rs/llvm: zip / looksBinary / safeDownloadName
// / completionBlockedName) and @TXT@ (parse_csv and map_password_rows, whose signatures hold Vec<String>: the same file on
// rs/rust, a stub on rs/llvm where they wait, so TXT_WAIT is true). The hand Rust is @HAND@.
// Encodings (judge.mjs writes the same): text and bytes are hex, `-` is empty; a row is its cells as `.hex` each (`-`
// for a row with no cells); rows are `;`-joined after `R`; a mapPasswordRows result is `null` or `I` + items `;`-joined,
// an item `.url.username.password` + `.otpauth` or `!` when it has none.
#[path = "@SOL@"] mod sol;
#[path = "@TXT@"] mod txt;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

const TXT_WAIT: bool = @TXTWAIT@;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

// An owned Pruv string result: String on rs/rust, PruvOwned<u8> on rs/llvm (run.py adds that impl, as bench/l3/paths).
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

fn rows(cells: &[String], ends: &[i64]) -> String {
    let mut out = String::from("R");
    let mut start = 0usize;
    for (k, &e) in ends.iter().enumerate() {
        if k > 0 { out.push(';'); }
        for c in &cells[start..e as usize] { out.push('.'); out.push_str(&hx(c)); }
        start = e as usize;
    }
    out
}

// `-` or `.hex.hex..` per row -> flat cells + row ends
fn parse_rows(ws: &[&str]) -> (Vec<String>, Vec<i64>) {
    let (mut cells, mut ends) = (vec![], vec![]);
    for w in ws {
        if *w != "-" {
            for c in w[1..].split('.') { cells.push(unhex(if c.is_empty() { "-" } else { c })); }
        }
        ends.push(cells.len() as i64);
    }
    (cells, ends)
}

fn logins(found: bool, url: &[String], user: &[String], pw: &[String], otp: &[String], has: &[bool]) -> String {
    if !found { return "null".into(); }
    let mut out = String::from("I");
    for k in 0..url.len() {
        if k > 0 { out.push(';'); }
        out.push_str(&format!(".{}.{}.{}", hx(&url[k]), hx(&user[k]), hx(&pw[k])));
        if has[k] { out.push('.'); out.push_str(&hx(&otp[k])); } else { out.push('!'); }
    }
    out
}

fn zip(v: i64) -> String {
    match v { -1 => "null".into(), -2 => "inf".into(), _ => v.to_string() }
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
            let a = hand::parse_csv(&t);
            (rows(&a.cells, &a.ends), if TXT_WAIT { "wait".into() } else { let b = txt::parse_csv(&t); rows(&b.cells, &b.ends) })
        }
        "P" => {
            let (cells, ends) = parse_rows(&w[2..]);
            assert_eq!(ends.len(), w[1].parse::<usize>().unwrap());
            let a = hand::map_password_rows(&cells, &ends);
            let h = logins(a.found, &a.url, &a.username, &a.password, &a.otpauth, &a.has_otp);
            (h, if TXT_WAIT { "wait".into() } else {
                let b = txt::map_password_rows(&cells, &ends);
                logins(b.found, &b.url, &b.username, &b.password, &b.otpauth, &b.has_otp)
            })
        }
        "Z" => { let b = unhex_bytes(w[1]); (zip(hand::zip_uncompressed_total(&b)), zip(sol::zip_uncompressed_total(&b))) }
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
struct Inputs { csv: String, cells: Vec<String>, ends: Vec<i64>, names: Vec<String>, paths: Vec<String>, zip: Vec<u8> }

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
    let parsed = hand::parse_csv(&csv);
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
    Inputs { csv, cells: parsed.cells, ends: parsed.ends, names, paths, zip }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize) {
    let it = inputs(n);
    let mut lanes: Vec<(&str, Box<dyn Fn() -> u64>)> = vec![
        ("csv_hand", Box::new(|| hand::parse_csv(black_box(&it.csv)).cells.len() as u64)),
        ("logins_hand", Box::new(|| hand::map_password_rows(black_box(&it.cells), &it.ends).url.len() as u64)),
        ("names_hand", Box::new(|| (0..n).map(|i| hand::safe_download_name(black_box(&it.names[i])).len() as u64).sum())),
        ("blocked_hand", Box::new(|| (0..n).map(|i| hand::completion_blocked_name(black_box(&it.paths[i])) as u64).sum())),
        ("zip_hand", Box::new(|| hand::zip_uncompressed_total(black_box(&it.zip)) as u64)),
        ("names_pruv", Box::new(|| (0..n).map(|i| Out::n(&sol::safe_download_name(black_box(&it.names[i]))) as u64).sum())),
        ("blocked_pruv", Box::new(|| (0..n).map(|i| sol::completion_blocked_name(black_box(&it.paths[i])) as u64).sum())),
        ("zip_pruv", Box::new(|| sol::zip_uncompressed_total(black_box(&it.zip)) as u64)),
    ];
    if !TXT_WAIT {
        lanes.push(("csv_pruv", Box::new(|| txt::parse_csv(black_box(&it.csv)).cells.len() as u64)));
        lanes.push(("logins_pruv", Box::new(|| txt::map_password_rows(black_box(&it.cells), &it.ends).url.len() as u64)));
    }
    for (name, f) in lanes.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / n as f64);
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
