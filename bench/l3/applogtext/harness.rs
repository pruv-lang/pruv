#![allow(dead_code, unused_imports)]
// LMAP-DB harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <calls>` times both lanes. The
// compiled Pruv module is @SOL@, the hand Rust @HAND@. A Pruv `String` result is a std String on rs/rust and a
// PruvOwned<u8> on rs/llvm, read through the `Bytes` trait (run.py fills @OUTIMPL@ with the llvm impl); a `str` result
// is read the same way. Vec<String> params are `&Vec<String>` and Vec<String> / Option<String> results std types on both.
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

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
impl Bytes for &str { fn bytes(&self) -> &[u8] { str::as_bytes(self) } }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }

// A text as the case writes it: `-` or chunks `<hex>*<count>` joined by `+`, each chunk repeated count times.
fn text_of(t: &str) -> String {
    let mut s = String::new();
    if t == "-" { return s; }
    for chunk in t.split('+') {
        let (h, k) = chunk.split_once('*').unwrap();
        let piece = unhex(h);
        for _ in 0..k.parse::<usize>().unwrap() { s.push_str(&piece); }
    }
    s
}

// A text as the judge prints it: hex up to 64 bytes, else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig).
fn dig(b: &[u8]) -> String {
    if b.len() <= 64 { return hx(b); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}

fn digs(v: &[String]) -> String { v.iter().map(|l| dig(l.as_bytes())).collect::<Vec<_>>().join(",") }

// One case on one lane. Forms (judge.mjs prints the same):
// C                        MAX_LINE|LOG_FILES joined by `,`|LogSource names joined by `,`
// P <hex>                  logDirectory: hex
// B <source> <at> <text>   logLine body as appended: dig ('' when nothing is written)
// D <at> <n>,..            the dropped notice after failed writes of n lines each: hex
// S <chunk>..              logStream: per write `L<line dig>,..|<rest dig>`, then `E<line dig>` or `N` for end(), by `;`
// T <cut 0/1> <text>       readEnd's text lines: digs by `,` (the judge's file holds junk before the text when cut)
// R <count> <file>..       readLogTail lines for lair.log, lair.1.log, lair.2.log (`!` = no file): digs by `,`
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        match w[0] {
            "C" => {
                let files: Vec<String> = (0..$m::log_file_count()).map(|i| text($m::log_file(i))).collect();
                let names: Vec<String> = (0..5).map(|i| text($m::source_name(i))).collect();
                format!("{}|{}|{}", $m::max_line(), files.join(","), names.join(","))
            }
            "P" => hx(text($m::log_directory(&unhex(w[1]))).as_bytes()),
            "B" => dig(text($m::log_body(w[1].parse().unwrap(), &unhex(w[2]), &text_of(w[3]))).as_bytes()),
            "D" => {
                let n: i64 = w[2].split(',').map(|k| k.parse::<i64>().unwrap()).sum();
                hx(text($m::dropped_notice(&unhex(w[1]), n)).as_bytes())
            }
            "S" => {
                let mut out: Vec<String> = Vec::new();
                let mut rest = String::new();
                for c in &w[1..] {
                    let chunk = text_of(c);
                    let lines = $m::stream_lines(&rest, &chunk);
                    rest = text($m::stream_rest(&rest, &chunk));
                    out.push(format!("L{}|{}", digs(&lines), dig(rest.as_bytes())));
                }
                out.push(match $m::stream_end(&rest) { None => "N".into(), Some(l) => format!("E{}", dig(l.as_bytes())) });
                out.join(";")
            }
            "T" => digs(&$m::tail_lines(&text_of(w[2]), w[1] == "1")),
            "R" => {
                let count: i64 = w[1].parse().unwrap();
                let mut lines: Vec<String> = Vec::new();
                for f in &w[2..] {
                    if *f == "!" { continue; }
                    let file_lines = $m::tail_lines(&text_of(f), false);
                    lines = $m::tail_merge(&lines, &file_lines, count);
                }
                digs(&lines)
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const WORDS: [&str; 10] = ["backend ", "요청을 ", "처리했어 ", "ok ", "😀 ", "error: ", "경로 ", "/tmp/x ", "글자 ", "id=42 "];

// One logLine text: 1..20 lines mixing CRLF / LF, trailing spaces, about one line in sixteen 1,990..2,100 UTF-16 units
// with Hangul and emoji around the cut.
fn log_text(s: &mut u64) -> String {
    let r = xs(s);
    let n = 1 + (r % 20) as usize;
    let mut out = String::new();
    for k in 0..n {
        let r = xs(s);
        if r % 16 == 0 {
            let want = 1990 + (r >> 8) % 111;
            let mut units = 0;
            while units + 4 < want {
                match (r >> 20).wrapping_add(units) % 3 { 0 => { out.push('a'); units += 1; } 1 => { out.push('가'); units += 1; } _ => { out.push('😀'); units += 2; } }
            }
        } else {
            for _ in 0..1 + (r >> 8) % 12 { out.push_str(WORDS[((r >> 16) as usize + out.len()) % 10]); }
        }
        if r % 3 == 0 { out.push_str("  \t"); }
        if k + 1 < n { out.push_str(if r % 2 == 0 { "\r\n" } else { "\n" }); }
    }
    out
}

// the same text in random pieces cut at char boundaries
fn pieces(t: &str, s: &mut u64) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < t.len() {
        let mut end = (at + 1 + (xs(s) % 400) as usize).min(t.len());
        while !t.is_char_boundary(end) { end += 1; }
        out.push(t[at..end].to_string());
        at = end;
    }
    out
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $texts:expr, $chunks:expr, $calls:expr, $tag:literal) => {{
        let calls: usize = $calls;
        let texts: &'static Vec<String> = $texts;
        let chunks: &'static Vec<Vec<String>> = $chunks;
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("body_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    let t = &texts[k % texts.len()];
                    sum += text($m::log_body((k % 5) as i64, black_box("2026-12-05 10:11:12.345"), t)).len() as u64;
                }
                sum
            })),
            (format!("lines_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for k in 0..calls {
                    let cs = &chunks[k % chunks.len()];
                    let mut rest = String::new();
                    for c in cs.iter() {
                        let lines = $m::stream_lines(black_box(&rest), c);
                        sum += lines.len() as u64 + lines.iter().map(|l| l.len() as u64).sum::<u64>();
                        rest = text($m::stream_rest(&rest, c));
                    }
                    sum += rest.len() as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, calls: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    // a pool of 8,192 texts reused round-robin keeps the L cell's input small; every call still runs on its own
    let texts: Vec<String> = (0..calls.min(8192)).map(|_| log_text(&mut s)).collect();
    let chunks: Vec<Vec<String>> = texts.iter().map(|t| pieces(t, &mut s)).collect();
    let texts: &'static Vec<String> = Box::leak(Box::new(texts));
    let chunks: &'static Vec<Vec<String>> = Box::leak(Box::new(chunks));
    let mut all = lanes!(hand, texts, chunks, calls, "hand");
    all.extend(lanes!(sol, texts, chunks, calls, "pruv"));
    // hand and Pruv rounds alternate so load drift hits both lanes alike
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); all.len()];
    let mut allocs = vec![0u64; all.len()];
    let mut sums = vec![0u64; all.len()];
    for (k, (_, f)) in all.iter().enumerate() { sums[k] = black_box(f()); }
    for _ in 0..rounds {
        for (k, (_, f)) in all.iter().enumerate() {
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            sums[k] = black_box(f());
            times[k].push(t.elapsed().as_nanos());
            allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for (k, (name, _)) in all.iter().enumerate() {
        println!("{{\"lane\":\"{name}\",\"n\":\"{calls}\",\"median_ns\":{},\"allocs_per_round\":{},\"check\":{}}}",
            median(times[k].clone()), allocs[k] / rounds as u64, sums[k]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", case!(hand, line), case!(sol, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <calls>"),
    }
}
