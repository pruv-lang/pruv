#![allow(dead_code, unused_imports)]
// LMAP-AU harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <prompt bytes> <servers>` times
// both lanes. The compiled Pruv module and the hand Rust are the two `#[path]` mods. A `Vec<bool>` entry param is
// `&Vec<bool>` on rs/rust and `&PruvOwned<bool>` on rs/llvm and a `String` result is a `String` / `PruvOwned<u8>`, so
// run.py fills the SOLGLUE slot with the builder and the OUTIMPL slot with the llvm result impl. `Vec<String>` params
// and results are std on both backends.
// Line formats (texts hex UTF-8, `-` the empty text):
//   C   P <prompt chunks>   F <description chunks>
//   M <reference> <candidates: `-` or `<id>:<label>` joined by `/`> <all: `-` or `<id>:<label>:<slug>` joined by `/`>
//   G <has> <enabled> <engines: 9 digits 0|1> <id> <scope> <scope project> <engine> <mcpOff: `-` or `x<hex>` joined by
//     `/`> <has project> <project>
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

// A text result on a lane, as bytes.
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

// hand: the bool slice is built as a Vec and passed as `&[bool]`
fn hand_b(v: &[bool]) -> Vec<bool> { v.to_vec() }
@SOLGLUE@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { return "-".into(); } s.iter().map(|b| format!("{b:02x}")).collect() }

// A text as the case writes it: `-` or chunks `<hex>*<count>` joined by `,`, each chunk repeated count times.
fn text_of(t: &str) -> String {
    let mut s = String::new();
    if t == "-" { return s; }
    for chunk in t.split(',') {
        let (h, k) = chunk.split_once('*').unwrap();
        let piece = unhex(h);
        for _ in 0..k.parse::<usize>().unwrap() { s.push_str(&piece); }
    }
    s
}

// a record list `-` or items joined by `/`, fields by `:` -> one column per field
fn columns(t: &str, fields: usize) -> Vec<Vec<String>> {
    let mut cols = vec![Vec::new(); fields];
    if t == "-" { return cols; }
    for item in t.split('/') {
        let f: Vec<&str> = item.split(':').collect();
        assert_eq!(f.len(), fields);
        for k in 0..fields { cols[k].push(if f[k].is_empty() { String::new() } else { unhex(f[k]) }); }
    }
    cols
}
fn words(t: &str) -> Vec<String> {
    if t == "-" { return Vec::new(); }
    t.split('/').map(|w| if w.len() == 1 { String::new() } else { unhex(&w[1..]) }).collect()
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
}

// One case on one lane: `$m` the module, `$b` its bool list builder. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $b:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "C" => format!("{},{},{}", $m::gateway_name_limit(), $m::gateway_description_chars(), $m::gateway_tool_limit()),
            "P" => {
                let prompt = text_of(t.next());
                let r = $m::pinned_server_ids(&prompt);
                format!("{}|{}", r.len(), r.join(","))
            }
            "M" => {
                let reference = unhex(t.next());
                let c = columns(t.next(), 2);
                let a = columns(t.next(), 3);
                $m::match_server(&reference, &c[0], &c[1], &a[0], &a[1], &a[2]).to_string()
            }
            "G" => {
                let (has, enabled) = (t.flag(), t.flag());
                let engines: Vec<bool> = t.next().bytes().map(|b| b == b'1').collect();
                let id = unhex(t.next());
                let scope = t.int();
                let sp = unhex(t.next());
                let engine = t.int();
                let off = words(t.next());
                let hp = t.flag();
                let project = unhex(t.next());
                let engines = $b(&engines);
                $m::gateway_reason(has, enabled, &engines, &id, scope, &sp, engine, &off, hp, &project).to_string()
            }
            "F" => {
                let d = text_of(t.next());
                hx($m::first_line_of(&d).bytes())
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// A prompt of about `bytes` bytes: chat text with mentions of 64 distinct server ids (escaped names, a broken mention,
// a `@[` that is not one), so the dedupe list stays at 64.
fn prompt(bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 256);
    let mut k = 0usize;
    while s.len() < bytes {
        s.push_str("Please check @[Docs \\[beta\\] 서버](mcp:srv-");
        s.push_str(&format!("{:08}", k % 64));
        s.push_str(") and the @[GitHub](mcp:short) note, then email me@[host] about ");
        s.push_str("@[Linear](mcp:linear-workspace-");
        s.push_str(&format!("{:04}", (k * 7) % 64));
        s.push_str(") 결과를 정리해 줘.\n");
        k += 1;
    }
    s
}
// `n` registered servers, every one a candidate: ids `srv-<k>`, labels `Server <k> tools`, slugs `server_<k>`.
struct Servers { ids: Vec<String>, labels: Vec<String>, slugs: Vec<String> }
fn servers(n: usize) -> Servers {
    Servers {
        ids: (0..n).map(|k| format!("srv-{k:08}")).collect(),
        labels: (0..n).map(|k| format!("Server {k} tools")).collect(),
        slugs: (0..n).map(|k| format!("server_{k}")).collect(),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $p:expr, $sv:expr, $last:expr, $part:expr, $reps_p:expr, $reps_m:expr, $tag:literal) => {{
        let p: &'static String = $p;
        let sv: &'static Servers = $sv;
        let (last, part): (&'static String, &'static String) = ($last, $part);
        let (rp, rm): (usize, usize) = ($reps_p, $reps_m);
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("pinned_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..rp {
                    let r = $m::pinned_server_ids(black_box(p.as_str()));
                    sum += r.len() as u64 + r.last().map(|x| x.len() as u64).unwrap_or(0);
                }
                sum
            })),
            // the last server by its label in another case (all four exact scans, then the candidate id scan) and
            // a part of the last label (four misses, then the onlyMatch scan)
            (format!("match_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..rm {
                    let a = $m::match_server(black_box(last.as_str()), &sv.ids, &sv.labels, &sv.ids, &sv.labels, &sv.slugs);
                    let b = $m::match_server(black_box(part.as_str()), &sv.ids, &sv.labels, &sv.ids, &sv.labels, &sv.slugs);
                    sum += (a + 2 * b + 3) as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, bytes: usize, n: usize) {
    let p: &'static String = Box::leak(Box::new(prompt(bytes)));
    let sv: &'static Servers = Box::leak(Box::new(servers(n)));
    let last: &'static String = Box::leak(Box::new(format!("SERVER {} TOOLS", n - 1)));
    let part: &'static String = Box::leak(Box::new(format!("{} tools", n - 1)));
    // repeat the small cells so one round is about as long as the large one
    let (rp, rm) = ((4_194_304 / bytes).max(1), (10_000 / n).max(1));
    let mut all = lanes!(hand, p, sv, last, part, rp, rm, "hand");
    all.extend(lanes!(sol, p, sv, last, part, rp, rm, "pruv"));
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
        let calls = if name.starts_with("pinned") { rp } else { rm };
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{bytes}b/{n}s\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, hand_b, line), case!(sol, sol_b, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <prompt bytes> <servers>"),
    }
}
