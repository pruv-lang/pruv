#![allow(dead_code, unused_imports)]
// LMAP-BC harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <entries> <question bytes>
// <clip bytes>` times both lanes. The compiled Pruv module and the hand Rust are the two `#[path]` mods. A `Vec<i64>`
// entry param is `&Vec<i64>` on rs/rust and `&PruvOwned<i64>` on rs/llvm and a `String` result is a `String` /
// `PruvOwned<u8>`, so run.py fills the SOLGLUE slot with the builder and the OUTIMPL slot with the llvm result impl.
// `Vec<String>` params are std on both backends.
// Line formats (texts hex UTF-8, `-` the empty text; a chunked text is `-` or `<hex>*<count>` joined by `,`):
//   C   Q <question chunks>   B <entries: `-` or `<item id>:<index>:<question chunks>:<answer>` joined by `/`>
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
impl Text for &str { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

// hand: the index column is built as a Vec and passed as `&[i64]`
fn hand_i(v: &[i64]) -> Vec<i64> { v.to_vec() }
@SOLGLUE@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { return "-".into(); } s.iter().map(|b| format!("{b:02x}")).collect() }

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

// the entry columns of a `B` line
struct Entries { ids: Vec<String>, indexes: Vec<i64>, questions: Vec<String>, answers: Vec<String> }
fn entries(t: &str) -> Entries {
    let mut e = Entries { ids: Vec::new(), indexes: Vec::new(), questions: Vec::new(), answers: Vec::new() };
    if t == "-" { return e; }
    for item in t.split('/') {
        let f: Vec<&str> = item.split(':').collect();
        assert_eq!(f.len(), 4);
        e.ids.push(unhex(f[0]));
        e.indexes.push(f[1].parse().unwrap());
        e.questions.push(text_of(f[2]));
        e.answers.push(unhex(f[3]));
    }
    e
}

// One case on one lane: `$m` the module, `$i` its index column builder. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $i:ident, $line:expr) => {{
        let mut t = $line.split(' ');
        match t.next().unwrap() {
            "C" => format!("{},{},{},{}", hx(Text::bytes(&$m::open())), hx(Text::bytes(&$m::close())), hx(Text::bytes(&$m::item_kind())),
                           $m::question_bytes()),
            "Q" => {
                let q = text_of(t.next().unwrap());
                hx($m::clip_question(&q).bytes())
            }
            "B" => {
                let e = entries(t.next().unwrap());
                let idx = $i(&e.indexes);
                hx($m::build_async_reply(&e.ids, &idx, &e.questions, &e.answers).bytes())
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// A question of about `bytes` bytes: chat text with line breaks, Korean, an emoji pair and a quote, so the CR/LF pass
// rewrites and the code point walk sees 1-4 byte chars.
fn question(bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 128);
    while s.len() < bytes {
        s.push_str("Which \"build\" target should I use?\r\n어느 빌드 대상을 쓸까요? 😀 options: debug / release\n");
    }
    s
}
// `n` entries: item ids `call_<k>`, indexes k, `q`-byte questions, short answers (every fifth blank, so dropped)
fn columns(n: usize, q: usize) -> Entries {
    let text = question(q);
    Entries {
        ids: (0..n).map(|k| format!("call_{k:06}")).collect(),
        indexes: (0..n as i64).collect(),
        questions: (0..n).map(|_| text.clone()).collect(),
        answers: (0..n).map(|k| if k % 5 == 4 { "  \n".to_string() } else { format!("  release \"{k}\" 빌드\n") }).collect(),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $i:ident, $e:expr, $c:expr, $reps_b:expr, $reps_c:expr, $tag:literal) => {{
        let e: &'static Entries = $e;
        let c: &'static String = $c;
        let (rb, rc): (usize, usize) = ($reps_b, $reps_c);
        let idx = Box::leak(Box::new($i(&e.indexes)));
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("build_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..rb {
                    let r = $m::build_async_reply(black_box(&e.ids), &*idx, &e.questions, &e.answers);
                    sum += r.bytes().len() as u64;
                }
                sum
            })),
            (format!("clip_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..rc {
                    let r = $m::clip_question(black_box(c.as_str()));
                    sum += r.bytes().len() as u64 + r.bytes()[r.bytes().len() - 1] as u64;
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, n: usize, qbytes: usize, cbytes: usize) {
    let e: &'static Entries = Box::leak(Box::new(columns(n, qbytes)));
    let c: &'static String = Box::leak(Box::new(question(cbytes)));
    // repeat the small cells so one round is about as long as the large one
    let (rb, rc) = ((10_000 / n).max(1), (1_048_576 / cbytes).max(1));
    let mut all = lanes!(hand, hand_i, e, c, rb, rc, "hand");
    all.extend(lanes!(sol, sol_i, e, c, rb, rc, "pruv"));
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
        let (calls, cell) = if name.starts_with("build") { (rb, format!("{n}e/{qbytes}b")) } else { (rc, format!("{cbytes}b")) };
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, hand_i, line), case!(sol, sol_i, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap(), args[5].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <entries> <question bytes> <clip bytes>"),
    }
}
