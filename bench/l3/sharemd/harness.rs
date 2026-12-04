#![allow(dead_code, unused_imports)]
// LMAP-BW harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <M|L>` times both lanes.
// The compiled Pruv module and hand Rust are the SOL / HAND path slots; the OUTIMPL slot adds the rs/llvm result type
// (`PruvOwned<u8>`). Encodings as judge.mjs: a token list is `k` + hex per token joined by `,` (`-` empty); a decode is
// `1|<hex>` / `0|-`.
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
impl Text for Vec<u8> { fn text(&self) -> &[u8] { self.as_slice() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".to_string() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }
fn lst(v: &[String]) -> String {
    if v.is_empty() { return "-".to_string(); }
    v.iter().map(|s| format!("k{}", s.bytes().map(|b| format!("{b:02x}")).collect::<String>())).collect::<Vec<_>>().join(",")
}

// B text | I text | U text | S text
fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let t = unhex(w[1]);
    let (h, p) = match w[0] {
        "B" => (lst(&hand::markdown_blocks(&t)), lst(&sol::markdown_blocks(&t))),
        "I" => (lst(&hand::inline_spans(&t)), lst(&sol::inline_spans(&t))),
        "U" => (format!("{}|{}", hand::base64url_ok(&t) as u8, hx(&hand::base64url_to_bytes(&t))),
                format!("{}|{}", sol::base64url_ok(&t) as u8, hx(sol::base64url_to_bytes(&t).text()))),
        "S" => (format!("{}|{}", hand::base64_ok(&t) as u8, hx(&hand::base64_to_bytes(&t))),
                format!("{}|{}", sol::base64_ok(&t) as u8, hx(sol::base64_to_bytes(&t).text()))),
        _ => panic!("bad case {line}"),
    };
    format!("{h}\t{p}")
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

// a reply of `n` lines: paragraphs with inline code / strong / links, headings, bullet and ordered lists, tables, fenced
// code blocks (some in Korean), blank lines between blocks, CR LF line ends on a few lines
fn reply_of(n: usize) -> String {
    let mut s: u64 = 0x5EED_1234_ABCD_0001;
    let mut t = String::new();
    let mut lines = 0;
    let paras = ["이 함수는 `markdown_blocks` 로 줄을 나누고 **굵게** 표시를 남긴다.", "See [the docs](https://example.com/docs) for more.",
        "A plain sentence with several words in it, and a comma.", "값은 `x + 1` 이고 **두 번째** 줄로 이어진다."];
    while lines < n {
        match xs(&mut s) % 6 {
            0 => { t.push_str("## 결과 정리\n"); lines += 1; }
            1 => { for k in 0..3 { t.push_str(&format!("- 항목 {k} with `code` and **bold**\n")); } lines += 3; }
            2 => { for k in 1..4 { t.push_str(&format!("{k}. step {k}: run [it](https://x.dev/{k})\n")); } lines += 3; }
            3 => { t.push_str("| 이름 | 값 |\n|---|---|\n| a | 1 |\n"); lines += 3; }
            4 => { t.push_str("```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n"); lines += 5; }
            _ => {
                for _ in 0..2 { t.push_str(paras[(xs(&mut s) % 4) as usize]); t.push_str(if xs(&mut s) % 5 == 0 { "\r\n" } else { "\n" }); }
                lines += 2;
            }
        }
        t.push('\n');
        lines += 1;
    }
    t
}

// `n` lines of inline text: code spans, strong runs and links between plain words
fn inline_of(n: usize) -> String {
    let mut s: u64 = 0xC0DE_F00D_0000_0007;
    let words = ["plain ", "`code` ", "**strong** ", "[label](https://a.b/c) ", "한글 단어 ", "a*b ", "x` ", "(paren) "];
    let mut t = String::new();
    for k in 0..n {
        if k > 0 { t.push('\n'); }
        for _ in 0..10 { t.push_str(words[(xs(&mut s) % words.len() as u64) as usize]); }
    }
    t
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// blocks: `markdown_blocks` over a reply (M 40 lines, 1000 per round; L 10,000 lines, once per round).
// inline: `inline_spans` over a text (M 1 line, 10,000 per round; L 10,000 lines, once per round).
fn perf(rounds: usize, cell: &str) {
    let m = cell == "M";
    let reply = reply_of(if m { 40 } else { 10_000 });
    let text = inline_of(if m { 1 } else { 10_000 });
    let (br, ir) = if m { (1000usize, 10_000usize) } else { (1, 1) };
    let lanes: Vec<(&str, Box<dyn Fn() -> u64 + '_>)> = vec![
        ("blocks_hand", Box::new(|| (0..br).map(|_| hand::markdown_blocks(black_box(&reply)).len() as u64).sum())),
        ("blocks_pruv", Box::new(|| (0..br).map(|_| sol::markdown_blocks(black_box(&reply)).len() as u64).sum())),
        ("inline_hand", Box::new(|| (0..ir).map(|_| hand::inline_spans(black_box(&text)).len() as u64).sum())),
        ("inline_pruv", Box::new(|| (0..ir).map(|_| sol::inline_spans(black_box(&text)).len() as u64).sum())),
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
