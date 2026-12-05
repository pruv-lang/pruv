#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

trait TextOutput {
    fn bytes(&self) -> &[u8];
}
impl TextOutput for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}
#[cfg(llvm)]
impl TextOutput for sol::pruv_owned::PruvOwned<u8> {
    fn bytes(&self) -> &[u8] { self.as_slice() }
}

fn hex(value: &impl TextOutput) -> String {
    let bytes = value.bytes();
    if bytes.is_empty() { return "-".to_owned(); }
    let mut result = String::with_capacity(2 * bytes.len());
    for byte in bytes { write!(result, "{byte:02x}").unwrap(); }
    result
}

fn unhex(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

#[derive(Default)]
struct Tree {
    roots: i64,
    selected: i64,
    kind: Vec<i64>,
    first: Vec<i64>,
    count: Vec<i64>,
    text: Vec<String>,
    colspan: Vec<String>,
    rowspan: Vec<String>,
    href: Vec<String>,
    numbers: Vec<i64>,
}

fn read_tree(mut words: impl Iterator<Item = impl AsRef<str>>) -> Tree {
    let mut num = || words.next().unwrap().as_ref().parse::<i64>().unwrap();
    let mut tree = Tree { roots: num(), ..Tree::default() };
    let n = num();
    tree.selected = num();
    for _ in 0..n {
        let mut num = || words.next().unwrap().as_ref().parse::<i64>().unwrap();
        tree.kind.push(num());
        tree.first.push(num());
        tree.count.push(num());
        tree.numbers.push(num());
        tree.text.push(unhex(words.next().unwrap().as_ref()));
        tree.colspan.push(unhex(words.next().unwrap().as_ref()));
        tree.rowspan.push(unhex(words.next().unwrap().as_ref()));
        tree.href.push(unhex(words.next().unwrap().as_ref()));
    }
    assert!(words.next().is_none());
    tree
}

macro_rules! render {
    ($lane:ident, $tree:expr) => {{
        let t = $tree;
        $lane::render_html(t.roots, &t.kind, &t.first, &t.count, &t.text,
                          &t.colspan, &t.rowspan, &t.href, &t.numbers)
    }};
}

macro_rules! case {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        match words.next().unwrap() {
            "tree" | "shape" => {
                let t = if $line == "shape" {
                    Tree { roots: 1, selected: 0, kind: vec![1], ..Tree::default() }
                } else { read_tree(words) };
                let mut fields = Vec::new();
                for skip in [false, true] {
                    fields.push(hex(&$lane::inline_text(&t.kind, &t.first, &t.count, &t.text, t.selected, skip)));
                }
                fields.push(hex(&render!($lane, &t)));
                let blocks = $lane::collect_blocks(t.roots, &t.kind, &t.first, &t.count, &t.text);
                let pairs: &[i64] = blocks.as_slice();
                assert_eq!(pairs.len() % 2, 0);
                fields.push((pairs.len() / 2).to_string());
                for pair in pairs.chunks_exact(2) {
                    fields.push(pair[0].to_string());
                    fields.push(pair[1].to_string());
                    fields.push(hex(&$lane::block_text(&t.kind, &t.first, &t.count, &t.text, pair[0], pair[1])));
                }
                fields.join(" ")
            }
            op => {
                let s = unhex(words.next().unwrap());
                match op {
                    "decode" => hex(&$lane::decode_entities(&s)),
                    "escapeHtml" => hex(&$lane::escape_html(&s)),
                    "escapeAttr" => hex(&$lane::escape_attr(&s)),
                    "collapse" => hex(&$lane::collapse_text(&s)),
                    _ => panic!("unknown operation {op}"),
                }
            }
        }
    }};
}

fn smoke<H: TextOutput, P: TextOutput>(
    label: &str, rounds: usize, hand: impl Fn() -> H, pruv: impl Fn() -> P,
) {
    assert_eq!(hand().bytes(), pruv().bytes(), "{label}");
    let measure = |f: &dyn Fn()| {
        let start = Instant::now();
        f();
        start.elapsed().as_nanos()
    };
    let hand_round = || { black_box(hand()); };
    let pruv_round = || { black_box(pruv()); };
    let (mut h, mut p) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        if round % 2 == 0 {
            h.push(measure(&hand_round));
            p.push(measure(&pruv_round));
        } else {
            p.push(measure(&pruv_round));
            h.push(measure(&hand_round));
        }
    }
    h.sort_unstable();
    p.sort_unstable();
    println!("{label} hand={}ns pruv={}ns ratio={:.3}", h[rounds / 2], p[rounds / 2],
             p[rounds / 2] as f64 / h[rounds / 2].max(1) as f64);
}

fn perf(rounds: usize) {
    const N: usize = 50_000;
    let mut t = Tree { roots: (N / 2) as i64, ..Tree::default() };
    for i in 0..N {
        let root = i < N / 2;
        t.kind.push(if root { 1 } else { 0 });
        t.first.push(if root { (N / 2 + i) as i64 } else { N as i64 });
        t.count.push(i64::from(root));
        t.numbers.push(if root { (i + 1) as i64 } else { 0 });
        t.text.push(if root { String::new() } else { "한글 <&> content".into() });
        t.colspan.push(String::new());
        t.rowspan.push(String::new());
        t.href.push(String::new());
    }
    smoke("render_html L 50000 nodes", rounds, || render!(hand, black_box(&t)), || render!(sol, black_box(&t)));
    const M: usize = 4 * 1024 * 1024;
    let string_cell = |pattern: &str| {
        assert!(pattern.is_ascii());
        let mut text = pattern.repeat(M / pattern.len());
        text.push_str(&pattern[..M % pattern.len()]);
        text
    };
    let escape = string_cell("plain text and <&> marks   ");
    let decode = string_cell("plain &amp; &#x41; &unknown; ok ");
    smoke("escape_html M 4 MiB", rounds, || hand::escape_html(black_box(&escape)),
          || sol::escape_html(black_box(&escape)));
    smoke("decode_entities M 4 MiB", rounds, || hand::decode_entities(black_box(&decode)),
          || sol::decode_entities(black_box(&decode)));
}

fn main() {
        if std::env::args().nth(1).as_deref() == Some("perf") {
        perf(std::env::args().nth(2).unwrap().parse().unwrap());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = case!(hand, line);
                println!("{hand}|{}", case!(sol, line));
    }
}
