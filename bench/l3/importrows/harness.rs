#![allow(dead_code)]
// Integer tokens are decimal, strings are UTF-8 hex, and "-" represents the empty string.
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn unhex(token: &str) -> String {
    if token == "-" { return String::new(); }
    let bytes: Vec<u8> = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}


// A String result is a String on rs/rust and a PruvOwned<u8> on rs/llvm; both are read as bytes.
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@

fn hex<T: Text>(text: &T) -> String {
    use std::fmt::Write;
    let text = text.bytes();
    if text.is_empty() { return "-".into(); }
    let mut encoded = String::new();
    for byte in text { write!(&mut encoded, "{byte:02x}").unwrap(); }
    encoded
}

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.num() != 0 }
    fn text(&mut self) -> String { unhex(self.word()) }
}

// Peak resident set of this process (Linux VmHWM); 0 elsewhere, where the runner falls back to the child's rusage.
fn peak_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).map(|l| l.split_whitespace().nth(1).unwrap().parse().unwrap()))
        .unwrap_or(0)
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident) => {
        fn $case(line: &str) -> String {
            let mut input = Input(line.split_whitespace());
            let output = match input.word() {
                "num_of" => $module::num_of(input.num(), input.num()).to_string(),
                "same_site_code" => $module::same_site_code(input.num()).to_string(),
                "firefox_same_site" => $module::firefox_same_site(input.flag(), input.num(), input.num()).to_string(),
                "chromium_has_domain" => u8::from($module::chromium_has_domain(&input.text())).to_string(),
                "chromium_cookie_url" => hex(&$module::chromium_cookie_url(
                    &input.text(), &input.text(), input.flag(), input.num())),
                "epoch_gap" => $module::epoch_gap().to_string(),
                "chromium_expiry" => $module::chromium_expiry(input.num()).to_string(),
                "cookie_version" => $module::cookie_version(input.flag(), &input.text(), input.num()).to_string(),
                "firefox_expiry" => $module::firefox_expiry(input.num(), input.num()).to_string(),
                "firefox_row_code" => $module::firefox_row_code(
                    input.num(), input.num(), input.num(), &input.text(), input.num()).to_string(),
                "firefox_has_domain" => u8::from($module::firefox_has_domain(&input.text())).to_string(),
                "firefox_path_default" => u8::from($module::firefox_path_default(input.flag(), &input.text())).to_string(),
                "firefox_url" => hex(&$module::firefox_url(&input.text(), input.flag(), input.num())),
                op => panic!("unknown operation {op}"),
            };
            assert!(input.0.next().is_none());
            output
        }

        fn $bench(cell: &str) -> f64 {
            let iterations: u32;
            let start;
            match cell {
                "chromium_cookie_url-M" => {
                    let host = format!("{}예.example", ".".repeat(96));
                    let path = "길".repeat(128);
                    iterations = 100_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($module::chromium_cookie_url(black_box(&host), black_box(&path),
                            black_box(i & 1 != 0), black_box(0)));
                    }
                }
                "firefox_row_code-M" => {
                    let origin = format!("^{}partitionKey=1&user%43ontextId=2", "unknown=값&".repeat(128));
                    iterations = 20_000;
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::firefox_row_code(black_box(9000), black_box(16),
                            black_box(8999), black_box(&origin), black_box(0)));
                    }
                }
                "same_site_code-tiny" => {
                    iterations = 5_000_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($module::same_site_code(black_box(i64::from(i % 5) - 1)));
                    }
                }
                _ => panic!("unknown cell {cell}"),
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations)
        }
    };
}

lane!(hand, hand_case, hand_bench);
lane!(sol, pruv_case, pruv_bench);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        let bench = match args[2].as_str() {
            "hand" => hand_bench,
            "pruv" => pruv_bench,
            _ => panic!("unknown lane"),
        };
        let ns = bench(&args[3]);
        println!("{} {}", ns, peak_kib());
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
