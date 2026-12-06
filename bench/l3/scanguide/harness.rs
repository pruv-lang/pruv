#![allow(dead_code, unused_imports)]
// cases <file> prints hand<TAB>pruv. perf <rounds> <cell> emits one JSON row per lane.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/form.rs"] mod form;
    #[path = "@HAND@/winroot.rs"] mod winroot;
    #[path = "@HAND@/scan_broad.rs"] mod scan_broad;
    #[path = "@HAND@/scanguide.rs"] pub mod scanguide;
}
use hand::scanguide as hd;
use std::hint::black_box;
use std::time::Instant;

struct Rows {
    names: Vec<String>,
    stats: Vec<(bool, i64)>,
}

fn unhex(s: &str) -> String {
    let h = &s[1..];
    let bytes = (0..h.len()).step_by(2)
        .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn rows(s: &str) -> Rows {
    let mut out = Rows { names: Vec::new(), stats: Vec::new() };
    if s != "_" {
        for item in s.split(',') {
            let (name, rest) = item.split_once(':').unwrap();
            let (flag, number) = rest.split_once(':').unwrap();
            out.names.push(unhex(name));
            out.stats.push((flag == "1", number.parse().unwrap()));
        }
    }
    out
}

fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in s.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

macro_rules! record {
    ($m:ident, $rows:expr, $ext:literal) => {{
        let r = $rows;
        $m::record_candidates(&r.names, $ext, $m::files_max()).as_slice().iter().any(|&i| {
            let (file, size) = r.stats[i as usize];
            $m::record_found(file, size)
        })
    }};
}

macro_rules! scan {
    ($m:ident, $f:ident, $home:ident, $default:ident, $custom:ident, $agy:ident, $keys:ident) => {{
        let kiro = if $m::kiro_home_choice($f[2] == "1", $f[3].parse().unwrap()) == 0 {
            &$custom
        } else {
            &$default
        };
        let mut engines = Vec::new();
        if record!($m, kiro, ".jsonl") {
            engines.push("kiro");
        }
        if record!($m, &$agy, ".db") {
            engines.push("agy");
        }
        let mut folders = Vec::new();
        if $m::cache_ok($f[7] == "1", $f[8].parse().unwrap(), $m::cache_bytes_max()) && $f[9] == "1" {
            let platform = $f[0].parse().unwrap();
            let kept = $m::key_candidates(&$keys.names, $m::suggest_keys_max(), platform, &$home);
            for &i in kept.as_slice() {
                let (dir, link) = $keys.stats[i as usize];
                if $m::dir_keep(dir, link == 1) {
                    folders.push(hex(&$keys.names[i as usize]));
                }
            }
        }
        format!("{}|{}", engines.join(","), folders.join(","))
    }};
}

fn case(line: &str) -> String {
    let f: Vec<_> = line.split_whitespace().collect();
    assert_eq!(f.len(), 11);
    let home = unhex(f[1]);
    let default = rows(f[4]);
    let custom = rows(f[5]);
    let agy = rows(f[6]);
    let keys = rows(f[10]);
    format!("{}\t{}", scan!(hd, f, home, default, custom, agy, keys),
            scan!(sol, f, home, default, custom, agy, keys))
}

fn measure<F: FnMut() -> i64>(run: &mut F) -> (u128, i64) {
    let start = Instant::now();
    let check = black_box(run());
    (start.elapsed().as_nanos(), check)
}

fn smoke<H: FnMut() -> i64, P: FnMut() -> i64>(rounds: usize, n: usize, mut hand: H, mut pruv: P) {
    let mut h = Vec::with_capacity(rounds);
    let mut p = Vec::with_capacity(rounds);
    for i in 0..rounds {
        if i % 2 == 0 {
            h.push(measure(&mut hand));
            p.push(measure(&mut pruv));
        } else {
            p.push(measure(&mut pruv));
            h.push(measure(&mut hand));
        }
        assert_eq!(h[i].1, p[i].1, "perf checksum mismatch");
    }
    for (lane, mut rows) in [("hand", h), ("pruv", p)] {
        rows.sort_unstable();
        let (median, check) = rows[rounds / 2];
        println!(r#"{{"lane":"{lane}","n":{n},"median_ns":{median},"check":{check}}}"#);
    }
}

fn perf(rounds: usize, cell: &str) {
    assert!(rounds > 0);
    macro_rules! candidates {
        ($m:ident, $entry:ident, $input:ident, $repeat:expr, $($arg:expr),+) => {{
            || (0..$repeat).map(|_| {
                let result = $m::$entry(black_box(&$input), $(black_box($arg)),+);
                black_box(result.as_slice()).iter().sum::<i64>()
            }).sum()
        }};
    }
    macro_rules! tiny {
        ($m:ident) => {{
            || (0..100_000).map(|i| {
                i64::from(black_box($m::record_found(black_box(i % 2 == 0), black_box(i % 3 - 1))))
            }).sum()
        }};
    }
    match cell {
        "record_m" | "record_l" => {
            let n = if cell == "record_m" { 1000 } else { 50_000 };
            let names: Vec<_> = (0..n).map(|i| {
                let ext = if i % 257 == 0 { ".jsonl" } else { ".jsonx" };
                format!("record-é-{i}{ext}")
            }).collect();
            smoke(rounds, n, candidates!(hd, record_candidates, names, 30, ".jsonl", 200),
                             candidates!(sol, record_candidates, names, 30, ".jsonl", 200));
        }
        "key_l" => {
            let keys: Vec<_> = (0..10_000).map(|i| {
                let dir = if i % 2 == 0 { "Users" } else { "Projects" };
                format!(r"C:\{dir}\project-{i}")
            }).collect();
            smoke(rounds, keys.len(), candidates!(hd, key_candidates, keys, 30, 50, 0, r"C:\Users\me"),
                                     candidates!(sol, key_candidates, keys, 30, 50, 0, r"C:\Users\me"));
        }
        "tiny" => smoke(rounds, 100_000, tiny!(hd), tiny!(sol)),
        _ => panic!("unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                println!("{}", case(line));
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("expected cases or perf"),
    }
}
