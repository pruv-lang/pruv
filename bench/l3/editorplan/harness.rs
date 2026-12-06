#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn number(value: &str) -> i64 { value.parse().unwrap() }
fn flag(value: &str) -> bool { value == "1" }
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".to_string(); }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
// A String result is a String on rs/rust and PruvOwned<u8> on rs/llvm (Vec<String> is read through `as_slice()`).
trait Text { fn bytes(&self) -> &[u8]; }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn string(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn ints(value: &str) -> Vec<i64> {
    if value == "-" { return Vec::new(); }
    value.split(',').map(|x| x.parse().unwrap()).collect()
}

// O: the route code and the argv (hex, comma separated) for one editor-open request. The host passes the line only
// for the routes that print it.
macro_rules! open_out {
    ($m:ident, $w:expr) => {{
        let w: &Vec<&str> = $w;
        let id = string(w[1]);
        let (found, has_exe, has_app) = (flag(w[2]), flag(w[3]), flag(w[4]));
        let (style, line_given, line) = (number(w[5]), flag(w[6]), number(w[7]));
        let (app, abs) = (string(w[8]), string(w[9]));
        let kind = $m::editor_kind(&id);
        let route = $m::open_route(kind, found, has_exe, has_app, style, line_given, line);
        let value = if matches!(route, 6 | 8 | 9) { line } else { 0 };
        let argv = $m::open_argv(route, &app, &abs, value);
        let texts: Vec<String> = argv.as_slice().iter().map(|a| hex(a.bytes())).collect();
        format!("{route};{}", if texts.is_empty() { "-".to_string() } else { texts.join(",") })
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split('\t').collect();
    match w[0] {
        "O" => format!("{}|{}", open_out!(hand, &w), open_out!(sol, &w)),
        "J" => {
            let name = string(w[1]);
            format!("{}|{}", hex(hand::jetbrains_id(&name).bytes()), hex(sol::jetbrains_id(&name).bytes()))
        }
        "M" => format!("{}|{}", hand::mac_line_flag(number(w[1]), flag(w[2])), sol::mac_line_flag(number(w[1]), flag(w[2]))),
        "F" => format!("{}|{}", hand::first_existing(&ints(w[1])), sol::first_existing(&ints(w[1]))),
        _ => panic!("unknown case {}", w[0]),
    }
}

fn measure(name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    for _ in 0..rounds {
        let start = Instant::now();
        sum = 0;
        for _ in 0..calls { sum += black_box(call()); }
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    let median = samples[rounds / 2];
    println!("{{\"lane\":\"{name}\",\"calls\":{calls},\"median_ns\":{median},\"check\":{sum}}}");
}

fn perf(rounds: usize) {
    // M: 100k route / line combinations folded into a length sum; L: 1 MiB of mixed JetBrains names, one call per name;
    // tiny: the route ladder on small scalars (the LMAPJE-P1 shape, smoke only).
    let names: Vec<String> = (0..16_384).map(|i| match i % 4 {
        0 => "IntelliJ IDEA  Ultimate\tEdition x1".repeat(2),
        1 => "PyCharm Professional Edition   NEW".repeat(2),
        2 => "Android Studio \u{c9}\u{4e2d} Beta  ".repeat(2),
        _ => "RustRover".repeat(7),
    }).collect();
    macro_rules! lanes {
        ($m:ident) => {
            measure(concat!("open_argv_M_", stringify!($m)), rounds, 20, || {
                let mut sum = 0i64;
                for i in 0..100_000i64 {
                    let route = 6 + i % 5;
                    let argv = $m::open_argv(black_box(route), black_box("/Applications/WebStorm.app"), black_box("/home/u/proj/src/main.rs"), black_box(1 + i));
                    let a = argv.as_slice();
                    sum += a.len() as i64 + a.last().map_or(0, |x| x.bytes().len() as i64);
                }
                sum
            });
            measure(concat!("jetbrains_id_L_", stringify!($m)), rounds, 10, || {
                let mut sum = 0i64;
                for name in &names { sum += $m::jetbrains_id(black_box(name)).bytes().len() as i64; }
                sum
            });
            measure(concat!("open_route_tiny_", stringify!($m)), rounds, 2_000_000, || {
                let r = $m::open_route(black_box(0), black_box(true), black_box(true), black_box(false), black_box(0), black_box(true), black_box(7));
                r + $m::mac_line_flag(black_box(1), black_box(false))
            });
        };
    }
    lanes!(hand);
    lanes!(sol);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases | perf <rounds>"),
    }
}
