#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"] mod sol;

use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

#[derive(Default)]
struct Rows {
    kinds: Vec<i64>,
    session: Vec<String>,
    delegation: Vec<String>,
    provider: Vec<String>,
    base_url: Vec<String>,
    title: Vec<String>,
}

impl Rows {
    fn push(&mut self, kind: i64, [session, delegation, provider, base_url, title]: [String; 5]) {
        self.kinds.push(kind);
        self.session.push(session);
        self.delegation.push(delegation);
        self.provider.push(provider);
        self.base_url.push(base_url);
        self.title.push(title);
    }
}

fn unhex(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(keys: Vec<String>) -> String {
    let mut out = String::new();
    for (i, key) in keys.into_iter().enumerate() {
        if i > 0 { out.push(','); }
        for byte in key.bytes() { write!(&mut out, "{byte:02x}").unwrap(); }
    }
    out
}

macro_rules! keys {
    ($lane:ident, $kinds:expr, $rows:expr) => {
        $lane::row_keys($kinds, &$rows.session, &$rows.delegation,
                        &$rows.provider, &$rows.base_url, &$rows.title)
    }
}

#[cfg(llvm)]
fn llvm_kinds(rows: &Rows) -> sol::pruv_owned::PruvOwned<i64> {
    sol::pruv_owned::PruvOwned::from_slice(&rows.kinds)
}

fn case(line: &str) {
    let mut words = line.split_whitespace();
    match words.next().unwrap() {
        "L" => {
            let has = words.next().unwrap() == "1";
            let percent = words.next().unwrap().parse().unwrap();
            print!("{}", hand::level_of(has, percent));
            #[cfg(not(hand_only))]
            print!("|{}", sol::level_of(has, percent));
        }
        "F" => {
            let has_gpu = words.next().unwrap() == "1";
            let gpu = words.next().unwrap().parse().unwrap();
            let has_size = words.next().unwrap() == "1";
            let size = words.next().unwrap().parse().unwrap();
            let h = hand::model_fit(has_gpu, gpu, has_size, size);
            print!("{} {}", h.kind, h.percent);
            #[cfg(not(hand_only))]
            {
                let s = sol::model_fit(has_gpu, gpu, has_size, size);
                print!("|{} {}", s.kind, s.percent);
            }
        }
        "K" => {
            let n: usize = words.next().unwrap().parse().unwrap();
            let mut rows = Rows::default();
            for _ in 0..n {
                let kind = words.next().unwrap().parse().unwrap();
                rows.push(kind, std::array::from_fn(|_| unhex(words.next().unwrap())));
            }
            print!("{}", encode(keys!(hand, &rows.kinds, rows)));
            #[cfg(llvm)]
            let kinds = &llvm_kinds(&rows);
            #[cfg(not(llvm))]
            let kinds = &rows.kinds;
            #[cfg(not(hand_only))]
            print!("|{}", encode(keys!(sol, kinds, rows)));
        }
        _ => panic!("unknown case"),
    }
    assert!(words.next().is_none());
    println!();
}

fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..reps { black_box(f()); }
    start.elapsed().as_secs_f64() * 1e9 / reps as f64
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, cell: &str) {
    let mut rows = Rows::default();
    let (n, groups) = match cell {
        "M" => (20, 18),
        "L" => (200, 12),
        "tiny" => (0, 0),
        _ => panic!("unknown cell"),
    };
    for i in 0..n {
        let id = i % groups;
        rows.push(id % 5, [format!("s{id}"), format!("d{id}"), "provider".into(),
                           "http://localhost".into(), format!("model {id}")]);
    }
    #[cfg(llvm)]
    let kinds = &llvm_kinds(&rows);
    #[cfg(not(llvm))]
    let kinds = &rows.kinds;
    assert_eq!(keys!(hand, &rows.kinds, rows), keys!(sol, kinds, rows));
    for round in 0..rounds {
        let hand = || {
            if n == 0 {
                // Cross-object tiny cell (LMAPHB-P1).
                measure(200_000, || hand::model_fit(black_box(true), black_box(29), black_box(true), black_box(200)))
            } else {
                measure(1_000, || keys!(hand, black_box(&rows.kinds), black_box(&rows)))
            }
        };
        let pruv = || {
            if n == 0 {
                measure(200_000, || sol::model_fit(black_box(true), black_box(29), black_box(true), black_box(200)))
            } else {
                measure(1_000, || keys!(sol, black_box(kinds), black_box(&rows)))
            }
        };
        let (h, p) = if round % 2 == 0 { (hand(), pruv()) } else {
            let p = pruv();
            (hand(), p)
        };
        println!("{h} {p}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() { case(line); }
        }
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("unknown mode"),
    }
}
