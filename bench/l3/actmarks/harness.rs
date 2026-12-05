#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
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

#[cfg(llvm)]
fn sol_key(path: &str) -> String { hex(sol::file_row_key(path).as_slice()) }
#[cfg(not(llvm))]
fn sol_key(path: &str) -> String { hex(sol::file_row_key(path).as_bytes()) }
fn hand_key(path: &str) -> String { hex(hand::file_row_key(path).as_bytes()) }

#[derive(Default)]
struct Batch {
    paths: Vec<String>,
    titles: Vec<String>,
    keys: Vec<String>,
    has_stat: Vec<i64>,
    added: Vec<i64>,
    removed: Vec<i64>,
}

macro_rules! collect {
    ($lane:ident, $batch:expr) => {{
        let b = $batch;
        $lane::collect_file_rows(&b.paths, &b.titles, &b.keys, &b.has_stat, &b.added, &b.removed)
    }};
}

fn number(words: &mut std::str::SplitAsciiWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn batch(words: &mut std::str::SplitAsciiWhitespace<'_>, op: &str) -> Batch {
    let mut batch = Batch::default();
    if op == "mismatch" {
        match number(words) {
            0 => batch.paths.push("/a".into()),
            1 => batch.titles.push("/a".into()),
            2 => batch.keys.push("a".into()),
            3 => batch.has_stat.push(1),
            4 => batch.added.push(1),
            5 => batch.removed.push(1),
            _ => unreachable!(),
        }
    } else {
        for _ in 0..number(words) {
            batch.paths.push(unhex(words.next().unwrap()));
            batch.titles.push(unhex(words.next().unwrap()));
            batch.keys.push(unhex(words.next().unwrap()));
            batch.has_stat.push(number(words));
            batch.added.push(number(words));
            batch.removed.push(number(words));
        }
    }
    batch
}

macro_rules! case {
    ($lane:ident, $key:ident, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let answer = match op {
            "path" => {
                let path = unhex(words.next().unwrap());
                let title = unhex(words.next().unwrap());
                let r = $lane::activity_path(&path, &title);
                format!("{} {} {}", r.code, r.start, r.end)
            }
            "key" => $key(&unhex(words.next().unwrap())),
            "rows" | "mismatch" => collect!($lane, &batch(&mut words, op)).as_slice()
                .iter().map(i64::to_string).collect::<Vec<_>>().join(" "),
            "order" => $lane::kind_order(number(&mut words)).to_string(),
            "open" => i64::from($lane::open_by_default(number(&mut words))).to_string(),
            "group" => $lane::kind_group(number(&mut words), number(&mut words), number(&mut words) != 0).to_string(),
            "mark" => $lane::mark_of(number(&mut words), number(&mut words), number(&mut words) != 0).to_string(),
            "dir" => $lane::dir_mark_of(number(&mut words)).to_string(),
            "rank" => $lane::rank(number(&mut words)).to_string(),
            "stronger" => $lane::stronger_dir(number(&mut words), number(&mut words)).to_string(),
            _ => panic!("unknown operation {op}"),
        };
        assert!(words.next().is_none(), "unused input in {}", $line);
        answer
    }};
}

fn smoke(label: &str, rounds: usize, hand: impl Fn(), pruv: impl Fn()) {
    let measure = |f: &dyn Fn()| {
        let start = Instant::now();
        f();
        start.elapsed().as_nanos()
    };
    let (mut h, mut p) = (Vec::new(), Vec::new());
    for round in 0..rounds {
        if round % 2 == 0 {
            h.push(measure(&hand));
            p.push(measure(&pruv));
        } else {
            p.push(measure(&pruv));
            h.push(measure(&hand));
        }
    }
    h.sort_unstable();
    p.sort_unstable();
    println!("{label}: hand={}ns pruv={}ns ratio={:.3}", h[rounds / 2], p[rounds / 2],
        p[rounds / 2] as f64 / h[rounds / 2].max(1) as f64);
}

macro_rules! scalar_work {
    ($lane:ident, group) => {{
        for i in 0..100_000 {
            black_box($lane::kind_group(black_box(i % 7), black_box(i % 4), black_box(i % 2 == 0)));
        }
    }};
    ($lane:ident, path, $titles:expr) => {{
        for i in 0..100_000 {
            black_box($lane::activity_path(black_box(""), black_box($titles[i % $titles.len()])));
        }
    }};
}

fn perf(rounds: usize) {
    let mut b = Batch::default();
    for i in 0..10_000 {
        let path = format!("/path/{}", i % 1000);
        b.keys.push(path.clone());
        b.paths.push(String::new());
        b.titles.push(format!("  {path}  "));
        b.has_stat.push(i64::from(i % 13 != 0));
        b.added.push(1);
        b.removed.push(2);
    }
    assert_eq!(collect!(hand, &b).as_slice(), collect!(sol, &b).as_slice());
    smoke("collect_file_rows L (10000 activities, 1000 paths)", rounds,
        || { black_box(collect!(hand, black_box(&b))); },
        || { black_box(collect!(sol, black_box(&b))); });
    smoke("kind_group M (100000 calls)", rounds,
        || scalar_work!(hand, group), || scalar_work!(sol, group));
    let titles = [" /src/lib.rs ", "C:\\path", "/a, b", "relative", "\u{feff}/a\u{200a}"];
    smoke("activity_path M (100000 calls)", rounds,
        || scalar_work!(hand, path, titles), || scalar_work!(sol, path, titles));
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("perf") {
        perf(std::env::args().nth(2).unwrap().parse().unwrap());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", case!(hand, hand_key, line), case!(sol, sol_key, line));
    }
}
