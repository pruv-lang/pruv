#![allow(dead_code, unused_imports)]
// LMAP-BD harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes. The
// compiled Pruv module and the hand Rust are the two `#[path]` mods. A `Vec<bool>` entry param is `&Vec<bool>` on
// rs/rust and `&PruvOwned<bool>` on rs/llvm and a `String` result is a `String` / `PruvOwned<u8>`, so run.py fills the
// SOLGLUE slot with the builder and the OUTIMPL slot with the llvm result impl. `Vec<String>` params and results are
// std on both backends.
// Line formats (texts as chunks `<hex>*<count>` joined by `,`, `-` the empty text; lists `-` or `x<hex>` joined by `/`):
//   T   L|S|R|N|Q|K|W <text>   C <line> <start> <end>
//   E <replacement> <matched> <byte index> <line> <groups> <group_has: `-` or digits 0|1> <has_named> <names> <named>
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
fn list(v: &[String]) -> String { format!("{}|{}", v.len(), v.iter().map(|s| hx(s.as_bytes())).collect::<Vec<_>>().join(",")) }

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
fn words(t: &str) -> Vec<String> {
    if t == "-" { return Vec::new(); }
    t.split('/').map(|w| if w.len() == 1 { String::new() } else { unhex(&w[1..]) }).collect()
}
fn flags(t: &str) -> Vec<bool> { if t == "-" { Vec::new() } else { t.bytes().map(|b| b == b'1').collect() } }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
}

// One case on one lane: `$m` the module, `$b` its bool list builder. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $b:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "T" => $m::line_text().to_string(),
            "L" => list(&$m::split_glob_list(&text_of(t.next()))),
            "S" => hx($m::glob_source(&text_of(t.next())).bytes()),
            "R" => {
                let p = text_of(t.next());
                if $m::glob_regex_empty(&p) { "0".to_string() } else {
                    format!("2|{}|{}", hx($m::glob_regex_file(&p).bytes()), hx($m::glob_regex_dir(&p).bytes()))
                }
            }
            "N" => { let s = text_of(t.next()); format!("{}/{}", list(&$m::split_lines_lines(&s)), list(&$m::split_lines_seps(&s))) }
            "Q" => hx($m::literal_source(&text_of(t.next())).bytes()),
            "E" => {
                let rep = text_of(t.next());
                let matched = text_of(t.next());
                let index = t.int();
                let line = text_of(t.next());
                let groups = words(t.next());
                let has = $b(&flags(t.next()));
                let has_named = t.int() != 0;
                let names = words(t.next());
                let named = words(t.next());
                hx($m::expand_replacement(&rep, &matched, index, &line, &groups, &has, has_named, &names, &named).bytes())
            }
            "C" => {
                let line = text_of(t.next());
                let (start, end) = (t.int(), t.int());
                format!("{}|{}", $m::clip_line_offset(&line, start, end), hx($m::clip_line_text(&line, start, end).bytes()))
            }
            "K" => (if $m::check_name(&text_of(t.next())) { "1" } else { "0" }).to_string(),
            "W" => { let p = text_of(t.next()); format!("{}/{}", $m::write_parts_code(&p), list(&$m::write_parts(&p))) }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
// `n` include globs with nested braces, `,`-joined (the include box text)
fn globs(n: usize) -> String {
    let mut s = String::new();
    for k in 0..n {
        if k > 0 { s.push_str(", "); }
        match k % 4 {
            0 => s.push_str(&format!("src/**/{{a{k},b{{c,d}},e}}/*.ts")),
            1 => s.push_str(&format!("./docs/[!.]*{k}/**")),
            2 => s.push_str(&format!("**/node_modules/{{x,y{{z,w{{q,r}}}}}}{k}?.js")),
            _ => s.push_str(&format!("build{k}/{{out,dist}}/**/*.{{map,d.ts}}")),
        }
    }
    s
}
// about `bytes` of file text: mixed `\n` / `\r\n` lines with Korean text, a lone `\r`, an empty line
fn text(bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 128);
    let mut k = 0usize;
    while s.len() < bytes {
        s.push_str(&format!("    let value{k} = compute(\"검색 결과\", {k});"));
        s.push_str(if k % 3 == 0 { "\r\n" } else { "\n" });
        if k % 17 == 0 { s.push_str("// a\rb\n\n"); }
        k += 1;
    }
    s
}
// one long line of about `bytes` (a minified file), with emoji
fn long_line(bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 64);
    while s.len() < bytes { s.push_str("var a=1;b(\"😀 값\");"); }
    s
}
// a replacement with `tokens` `$` tokens of every kind
fn replacement(tokens: usize) -> String {
    let kinds = ["$1", "$&", "x$$y", "$`", "$'", "$<name>", "$12", "$0", "$<", "-"];
    let mut s = String::new();
    for k in 0..tokens { s.push_str(kinds[k % kinds.len()]); s.push_str("ab"); }
    s
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

struct Data { globs: String, items: Vec<String>, text: String, line: String, rep: String, eline: String,
              groups: Vec<String>, has: Vec<bool>, names: Vec<String>, named: Vec<String> }

macro_rules! lanes {
    ($m:ident, $b:ident, $d:expr, $tag:literal) => {{
        let d: &'static Data = $d;
        let has: &'static _ = Box::leak(Box::new($b(&d.has)));
        let v: Vec<(String, Box<dyn Fn() -> u64>)> = vec![
            (format!("split_{}", $tag), Box::new(move || {
                let r = $m::split_glob_list(black_box(d.globs.as_str()));
                r.len() as u64 + r.last().map(|x| x.len() as u64).unwrap_or(0)
            })),
            (format!("source_{}", $tag), Box::new(move || {
                let mut sum = 0u64;
                for g in d.items.iter() { sum += $m::glob_source(black_box(g.as_str())).bytes().len() as u64; }
                sum
            })),
            (format!("lines_{}", $tag), Box::new(move || {
                let a = $m::split_lines_lines(black_box(d.text.as_str()));
                let b = $m::split_lines_seps(black_box(d.text.as_str()));
                (a.len() + b.len() + a.last().map(|x| x.len()).unwrap_or(0)) as u64
            })),
            (format!("clip_{}", $tag), Box::new(move || {
                let n = d.line.len() as i64;
                let t = $m::clip_line_text(black_box(d.line.as_str()), n - 400, n - 390);
                let o = $m::clip_line_offset(black_box(d.line.as_str()), n - 400, n - 390);
                t.bytes().len() as u64 + o as u64
            })),
            (format!("expand_{}", $tag), Box::new(move || {
                let r = $m::expand_replacement(black_box(d.rep.as_str()), "match", 4, d.eline.as_str(), &d.groups, has,
                                               true, &d.names, &d.named);
                r.bytes().len() as u64
            })),
        ];
        v
    }};
}

fn perf(rounds: usize, cell: &str) {
    let (nglobs, bytes, tokens) = if cell == "M" { (20, 65_536, 1) } else { (2_000, 4_194_304, 10_000) };
    let globs = globs(nglobs);
    let items = hand::split_glob_list(&globs);
    let d: &'static Data = Box::leak(Box::new(Data {
        items, globs, text: text(bytes), line: long_line(bytes), rep: replacement(tokens),
        eline: "the match is here".to_string(),
        groups: (1..=12).map(|k| format!("g{k}")).collect(), has: (1..=12).map(|k| k % 5 != 0).collect(),
        names: vec!["first".into(), "second".into(), "name".into()], named: vec!["F".into(), "S".into(), "N".into()],
    }));
    let mut all = lanes!(hand, hand_b, d, "hand");
    all.extend(lanes!(sol, sol_b, d, "pruv"));
    // repeat the M cell so one round is not too short
    let reps = if cell == "M" { 64 } else { 1 };
    for (name, f) in all.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            for _ in 0..reps { sum = black_box(f()); }
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / (rounds * reps) as u64;
        let m = median(times) / reps as u128;
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"allocs_per_call\":{allocs},\"check\":{sum}}}");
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
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
