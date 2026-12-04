#![allow(dead_code, unused_imports)]
// LMAP-AV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <bytes> <chunk> <entries>` times
// both lanes. The compiled Pruv module is @SOL@, the hand Rust @HAND@. A Pruv `String` result is a std String on rs/rust
// and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait (run.py fills @OUTIMPL@ with the llvm impl). Vec<String>
// params are `&Vec<String>` and Vec<String> / Option<String> results std types on both backends.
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

fn hex_list(h: &str) -> Vec<String> {
    if h == "-" { return Vec::new(); }
    h.split(',').map(|k| unhex(if k.len() == 1 { "-" } else { &k[1..] })).collect()
}

// One case on one lane. Forms (judge.mjs prints the same):
// C                     MAX_LINE
// S <chunk>..           createAgyParser: per push `L<line dig>,..|<buffer dig>|<overflow 0/1>`, then `E<line dig>` or `N`
//                       for end(), all joined by `;`
// K <hex>               agyActivityKind: the kind's index in WORKER_ACTIVITY_KINDS
// D <lang> <hex> <hex>  deniedName({ action, displayName }): hex
// N <lang> <acts> <names>  deniedNote: hex (a list is `-` or `k<hex>` items joined by `,`)
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        match w[0] {
            "C" => format!("{}", $m::max_line()),
            "S" => {
                let mut out: Vec<String> = Vec::new();
                let mut buffer = String::new();
                let mut overflow = false;
                for c in &w[1..] {
                    let chunk = text_of(c);
                    let lines = $m::push_lines(&buffer, &chunk, overflow);
                    let rest = text($m::push_rest(&buffer, &chunk, overflow));
                    overflow = $m::push_overflow(&buffer, &chunk, overflow);
                    buffer = rest;
                    out.push(format!("L{}|{}|{}", lines.iter().map(|l| dig(l.as_bytes())).collect::<Vec<_>>().join(","),
                        dig(buffer.as_bytes()), overflow as u8));
                }
                out.push(match $m::end_line(&buffer, overflow) { None => "N".into(), Some(l) => format!("E{}", dig(l.as_bytes())) });
                out.join(";")
            }
            "K" => format!("{}", $m::agy_activity_kind(&unhex(w[1]))),
            "D" => hx(text($m::denied_name(&unhex(w[2]), &unhex(w[3]), w[1].parse().unwrap())).as_bytes()),
            "N" => {
                let (acts, names) = (hex_list(w[2]), hex_list(w[3]));
                hx(text($m::denied_note(&acts, &names, w[1].parse().unwrap())).as_bytes())
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// `bytes` of agy stream-json: step_update lines of 150..600 bytes (Hangul text deltas, tool calls) and a result line.
fn stream(bytes: usize) -> String {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut out = String::with_capacity(bytes + 1024);
    while out.len() < bytes {
        let r = xs(&mut s);
        match r % 3 {
            0 => out.push_str("{\"event\":\"step_update\",\"step_update\":{\"step_type\":\"agent_response\",\"text_delta\":\"파일을 읽고 고칠 곳을 찾는다. "),
            1 => out.push_str("{\"event\":\"step_update\",\"step_update\":{\"step_type\":\"tool\",\"tool_name\":\"view_file\",\"tool_info\":{\"parameters\":{\"AbsolutePath\":\"/work/src/"),
            _ => out.push_str("  {\"event\":\"step_update\",\"step\":{\"id\":\"s"),
        }
        for _ in 0..(r >> 8) % 12 { out.push_str("lorem ipsum 글자 "); }
        out.push_str("\"}}}\n");
        if r % 17 == 0 { out.push_str("\r\n\n"); }
    }
    out
}

const ACTS: [&str; 12] = ["write_to_file", "run_command", "read_url_content", "view_file", "mcp_call", "grep_search",
    "replace_file_content", "unknown_tool", "browser_open", "", "delete_path", "Codebase_Index"];

// n denied items: known actions, empty display names, and about 40 names nothing matches (the order they first come).
fn denied(n: usize) -> (Vec<String>, Vec<String>) {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let (mut a, mut d) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for _ in 0..n {
        let r = xs(&mut s);
        a.push(ACTS[(r % 12) as usize].to_string());
        d.push(match (r >> 8) % 4 { 0 => String::new(), 1 => format!("도구 {}", (r >> 16) % 40), 2 => format!("Tool_{}", (r >> 16) % 40), _ => "Run Command".into() });
    }
    (a, d)
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $chunks:expr, $acts:expr, $names:expr, $tag:literal) => {{
        let chunks: &'static Vec<String> = $chunks;
        let (acts, names): (&'static Vec<String>, &'static Vec<String>) = ($acts, $names);
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("push_{}", $tag), Box::new(move || {
                let (mut sum, mut buffer) = (0u64, String::new());
                for c in chunks.iter() {
                    let lines = $m::push_lines(black_box(&buffer), c, false);
                    sum += lines.len() as u64 + lines.iter().map(|l| l.len() as u64).sum::<u64>();
                    buffer = text($m::push_rest(&buffer, c, false));
                }
                sum + buffer.len() as u64
            })),
            (format!("note_{}", $tag), Box::new(move || {
                text($m::denied_note(black_box(acts), names, 1)).len() as u64 + text($m::denied_note(acts, names, 0)).len() as u64
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, bytes: usize, chunk: usize, entries: usize) {
    let all_text = stream(bytes);
    let mut chunks = Vec::new();
    let mut at = 0;
    while at < all_text.len() {
        let mut end = (at + chunk).min(all_text.len());
        while !all_text.is_char_boundary(end) { end += 1; }
        chunks.push(all_text[at..end].to_string());
        at = end;
    }
    let chunks: &'static Vec<String> = Box::leak(Box::new(chunks));
    let (a, d) = denied(entries);
    let (acts, names): (&'static Vec<String>, &'static Vec<String>) = (Box::leak(Box::new(a)), Box::leak(Box::new(d)));
    let mut all = lanes!(hand, chunks, acts, names, "hand");
    all.extend(lanes!(sol, chunks, acts, names, "pruv"));
    for (name, f) in all.iter() {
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
        let n = if name.starts_with("push") { format!("{bytes}b/{chunk}b") } else { format!("{entries}e") };
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}\",\"median_ns\":{},\"allocs_per_round\":{allocs},\"check\":{sum}}}", median(times));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", case!(hand, line), case!(sol, line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap(), args[5].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <bytes> <chunk> <entries>"),
    }
}
