#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

use std::{hint::black_box, time::Instant};

trait Text {
    fn bytes(&self) -> &[u8];
}
impl Text for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}
#[cfg(pruv_llvm)]
impl Text for sol::pruv_owned::PruvOwned<u8> {
    fn bytes(&self) -> &[u8] { self.as_slice() }
}

fn text(token: &str) -> String {
    let hex = token.strip_prefix('s').unwrap();
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8] = b"0123456789abcdef";
    let mut out = String::with_capacity(1 + 2 * bytes.len());
    out.push('s');
    for &byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 15) as usize] as char);
    }
    out
}

fn list(paths: &[String]) -> String {
    let mut out = String::from("v");
    for (i, path) in paths.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&hex(path.as_bytes()));
    }
    out
}

macro_rules! case_result {
    ($module:ident, $line:expr) => {{
        let tokens: Vec<_> = $line.split('\t').collect();
        match tokens.as_slice() {
            ["cloudflare_dir_of", dir, win] => hex($module::cloudflare_dir_of(&text(dir), *win == "1").bytes()),
            ["cloudflare_home_of", dir, win] => hex($module::cloudflare_home_of(&text(dir), *win == "1").bytes()),
            ["app_binary_path", dir, win] => hex($module::app_binary_path(&text(dir), *win == "1").bytes()),
            ["system_candidates", path, win, pf, pf86] => {
                list(&$module::system_candidates(&text(path), *win == "1", &text(pf), &text(pf86)))
            }
            ["tail_cap", prev, chunk] => hex($module::tail_cap(&text(prev), &text(chunk)).bytes()),
            ["pick_index", app, oks @ ..] => {
                let flags: Vec<i64> = oks.iter().map(|flag| flag.parse().unwrap()).collect();
                $module::pick_index(app.parse().unwrap(), &flags).to_string()
            }
            _ => panic!("invalid case"),
        }
    }};
}

const CELLS: &[&str] = &["system_candidates M", "tail_cap L", "app_binary_path tiny"];

fn summarize(bytes: &[u8]) -> u64 {
    let mut value = bytes.len() as u64;
    if let (Some(first), Some(last)) = (bytes.first(), bytes.last()) {
        value = value * 257 + u64::from(*first) * 31 + u64::from(*last);
    }
    value
}

fn measure(rounds: usize, calls: usize, mut call: impl FnMut(usize) -> u64) -> (f64, u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0;
    for _ in 0..rounds {
        let mut sum = 0u64;
        let start = Instant::now();
        for i in 0..calls {
            sum = sum.wrapping_mul(257).wrapping_add(black_box(call(i)));
        }
        samples.push(start.elapsed().as_nanos());
        checksum = black_box(sum);
    }
    samples.sort_unstable();
    (samples[rounds / 2] as f64 / calls as f64, checksum)
}

macro_rules! perf {
    ($module:ident, $cell:expr, $rounds:expr) => {{
        match $cell {
            "system_candidates M" => {
                let paths: Vec<_> = (0..16).map(|seed| {
                    (0..1024).map(|i| format!("/opt/group-{}/bin", (i + seed) % 64))
                        .collect::<Vec<_>>().join(":")
                }).collect();
                measure($rounds, paths.len() * 8, |i| {
                    let result = $module::system_candidates(black_box(&paths[i % paths.len()]), false, "", "");
                    black_box(&result).iter().fold(0u64, |sum, path| {
                        sum.wrapping_mul(257).wrapping_add(summarize(path.as_bytes()))
                    })
                })
            }
            "tail_cap L" => {
                let prev = "a".repeat(65536);
                let chunk = "0123456789abcdef".repeat(65536);
                measure($rounds, 256, |_| {
                    let result = $module::tail_cap(black_box(&prev), black_box(&chunk));
                    summarize(black_box(result.bytes()))
                })
            }
            "app_binary_path tiny" => {
                let dirs = [("/a", false), ("C:\\a\\", true), ("/a/", false), ("D:\\b", true)];
                measure($rounds, 100_000, |i| {
                    let (dir, win) = black_box(dirs[i % dirs.len()]);
                    let result = $module::app_binary_path(dir, win);
                    summarize(black_box(result.bytes()))
                })
            }
            _ => panic!("invalid cell"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                #[cfg(not(pruv))]
                let value = case_result!(hand, line);
                #[cfg(pruv)]
                let value = case_result!(sol, line);
                println!("{value}");
            }
        }
        "cells" => {
            for cell in CELLS {
                println!("{cell}");
            }
        }
        "perf" => {
            let rounds: usize = args[2].parse().unwrap();
            let cell = args[3].as_str();
            let implementation = args[4].as_str();
            let (ns, checksum) = match implementation {
                "hand" => perf!(hand, cell, rounds),
                #[cfg(pruv)]
                "pruv" => perf!(sol, cell, rounds),
                _ => panic!("invalid implementation"),
            };
            println!("{cell} {implementation} {ns:.3} {checksum}");
        }
        _ => panic!("expected cases, cells or perf"),
    }
}
