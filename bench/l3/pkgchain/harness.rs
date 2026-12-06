#![allow(dead_code, unused_imports)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Wire<'a>(std::str::SplitWhitespace<'a>);
impl Wire<'_> {
    fn word(&mut self) -> &str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn text(&mut self) -> String {
        let s = self.word();
        if s == "-" { return String::new(); }
        String::from_utf8((0..s.len()).step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()).unwrap()
    }
    fn list<T>(&mut self, read: fn(&mut Self) -> T) -> Vec<T> {
        (0..self.num()).map(|_| read(self)).collect()
    }
}
fn hex(s: &[u8]) -> String {
    if s.is_empty() { return "-".into(); }
    s.iter().map(|b| format!("{b:02x}")).collect()
}
fn nums(xs: impl IntoIterator<Item = i64>) -> String {
    xs.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")
}
struct Dirs {
    first: Vec<i64>, count: Vec<i64>, error: Vec<i64>, dropped: Vec<i64>,
    kind: Vec<i64>, skip: Vec<i64>,
}
impl Dirs {
    fn read(w: &mut Wire<'_>) -> Self {
        Self {
            first: w.list(Wire::num), count: w.list(Wire::num),
            error: w.list(Wire::num), dropped: w.list(Wire::num),
            kind: w.list(Wire::num), skip: w.list(Wire::num),
        }
    }
}
macro_rules! only {
    ($m:ident, $folder:expr, $path:expr, $known:expr, $d:ident) => {
        {
            let none = vec![-1; $d.kind.len()];
            let rows = $m::tree_new(&$d.first, &$d.count, &$d.error, &$d.dropped, &$d.kind,
                                    &$d.skip, &none, &none);
            $m::only_dir($folder, $path, $known, &rows)
        }
    };
}
macro_rules! chain {
    ($m:ident, $op:ident, [$($head:expr),+], $d:ident, $paths:expr, $child:expr, $pre:expr) => {{
        let rows = $m::tree_new(&$d.first, &$d.count, &$d.error, &$d.dropped, &$d.kind,
                                &$d.skip, $child, $pre);
        $m::$op($($head),+, &rows, $paths)
    }};
    ($m:ident, $op:ident, [$($head:expr),+], $rows:ident, $paths:expr) => {
        $m::$op($($head),+, &$rows, $paths)
    };
}
macro_rules! note {
    (hand, $($arg:expr),+) => { hand::note_changed($($arg),+) };
    (sol, $($arg:expr),+) => {{
        #[cfg(not(llvm))]
        { sol::note_changed($($arg),+) }
        #[cfg(llvm)]
        { note_off($($arg),+) }
    }};
}
#[cfg(llvm)]
fn note_off(_: &[String], _: &[i64], _: &[String], _: &mut [i64],
            _: &mut [i64], _: i64, _: i64) -> i64 {
    unreachable!("LMAPHM-G1")
}
macro_rules! label_bytes {
    (hand, $value:expr) => { $value.as_bytes() };
    (sol, $value:expr) => {{
        #[cfg(not(llvm))]
        { $value.as_bytes() }
        #[cfg(llvm)]
        { $value.as_slice() }
    }};
}
macro_rules! lane {
    ($name:ident, $bench:ident, $m:ident, $note_off:expr) => {
        fn $name(line: &str) -> String {
            let mut w = Wire(line.split_whitespace());
            let op = w.word().to_owned();
            match op.as_str() {
                "max" => $m::chain_max().to_string(),
                "touch" => i64::from($m::touches(&w.text(), &w.text())).to_string(),
                "root" => i64::from($m::is_source_root(&w.text(), &w.text())).to_string(),
                "under" => i64::from($m::under_source_root(&w.text(), &w.text())).to_string(),
                "listing" => $m::listing(w.num(), w.num()).to_string(),
                "since" => i64::from($m::changed_since(&w.text(), w.num(),
                    &w.list(Wire::text), &w.list(Wire::num))).to_string(),
                "note" => {
                    if $note_off { return "off".into(); }
                    let paths = w.list(Wire::text);
                    let slots = w.list(Wire::num);
                    let reads = w.list(Wire::text);
                    let mut reads_seq = w.list(Wire::num);
                    let mut changed = w.list(Wire::num);
                    let change_seq = w.num();
                    let read_seq = w.num();
                    let next = note!($m, &paths, &slots, &reads, &mut reads_seq, &mut changed, change_seq, read_seq);
                    nums([change_seq + 1, next].into_iter().chain(reads_seq).chain(changed))
                }
                "only" => {
                    let (folder, path, known) = (w.text(), w.text(), w.num());
                    let dirs = Dirs::read(&mut w);
                    only!($m, &folder, &path, known, dirs).to_string()
                }
                "chain" | "extended" | "end" => {
                    let (folder, packages) = (w.text(), w.num() != 0);
                    let from = if op == "chain" { String::new() } else { w.text() };
                    let index = w.num();
                    let dirs = Dirs::read(&mut w);
                    let paths = w.list(Wire::text);
                    let child = w.list(Wire::num);
                    let pre = w.list(Wire::num);
                    match op.as_str() {
                        "chain" => nums(chain!($m, chain_of, [&folder, packages, index], dirs,
                            &paths, &child, &pre).as_slice().iter().copied()),
                        "extended" => nums(chain!($m, extended_chain, [&folder, packages, &from, index],
                            dirs, &paths, &child, &pre).as_slice().iter().copied()),
                        _ => chain!($m, chain_end, [&folder, packages, &from, index], dirs,
                            &paths, &child, &pre).to_string(),
                    }
                }
                "label" => {
                    let label = $m::chain_label(&w.list(Wire::num), &w.list(Wire::text));
                    hex(label_bytes!($m, label))
                }
                _ => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> f64 {
            let runs = 20_000;
            let start;
            match cell {
                "chain_of" => {
                    let n = 21 * 64;
                    let dirs = Dirs {
                        first: (1..=n).map(|i| if i % 21 == 0 { 0 } else { i }).collect(),
                        count: vec![1; n as usize], error: vec![0; n as usize],
                        dropped: vec![0; n as usize], kind: vec![0; n as usize],
                        skip: vec![0; n as usize],
                    };
                    let paths: Vec<_> = (0..n).map(|i| format!("src/main/java/g{}{}", i / 21,
                        "/p".repeat((i % 21) as usize))).collect();
                    let child: Vec<_> = (0..n).collect();
                    let pre = vec![-1; n as usize];
                    let tree = $m::tree_new(&dirs.first, &dirs.count, &dirs.error, &dirs.dropped,
                                            &dirs.kind, &dirs.skip, &child, &pre);
                    start = Instant::now();
                    for i in 0..runs {
                        black_box(chain!($m, chain_of, [black_box(""), true, black_box((i % 64) * 21)],
                            tree, &paths));
                    }
                }
                "is_source_root" => {
                    let paths: Vec<_> = (0..256).map(|i| format!("workspace/{i}/SRC/TEST/{}",
                        ["KOTLIN", "SCALA", "JAVA", "NOPE"][i % 4])).collect();
                    start = Instant::now();
                    for i in 0..runs {
                        black_box($m::is_source_root("", black_box(&paths[i as usize % paths.len()])));
                    }
                }
                "note_changed" => {
                    assert!(!$note_off);
                    let paths = vec!["d0".into(), "new".into()];
                    let slots = [0, 220];
                    let reads: Vec<_> = (0..32).map(|i| format!("d{i}/child")).collect();
                    let old = [200; 221];
                    let mut changed = old;
                    let mut reads_seq = [0; 32];
                    start = Instant::now();
                    for _ in 0..runs {
                        changed.copy_from_slice(black_box(&old));
                        black_box(note!($m, &paths, &slots, &reads, &mut reads_seq, &mut changed,
                            black_box(300), 40));
                        black_box(&changed);
                        black_box(&reads_seq);
                    }
                }
                "chain_label" => {
                    let names = vec!["app".into(), "é".into(), "".into(), "views".into()];
                    let chain = [0, 1, 2, 3];
                    start = Instant::now();
                    for _ in 0..runs {
                        black_box($m::chain_label(black_box(&chain), &names));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            start.elapsed().as_secs_f64() * 1e9 / runs as f64
        }
    };
}
lane!(hand_case, hand_bench, hand, false);
lane!(pruv_case, pruv_bench, sol, cfg!(llvm));

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let cell = &args[3];
        let sample = match args[2].as_str() {
            "hand" => hand_bench(cell),
                        "pruv" => pruv_bench(cell),
            _ => panic!("unknown lane"),
        };
        println!("{sample}");
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = hand_case(&line);
                println!("{hand}|{}", pruv_case(&line));
    }
}
