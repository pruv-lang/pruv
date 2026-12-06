#![allow(dead_code)]
// LMAP-PX harness: one line per case on stdin, `hand|pruv` on stdout. Strings travel as hex ("-" is empty), f64 as
// 16 hex digits of the bit pattern, a name list as comma separated hex words ("-" is empty).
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

fn names(token: &str) -> Vec<String> {
    if token == "-" { return Vec::new(); }
    token.split(',').map(unhex).collect()
}

fn bits(token: &str) -> f64 { f64::from_bits(u64::from_str_radix(token, 16).unwrap()) }
fn out(value: f64) -> String { format!("{:016x}", value.to_bits()) }

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.num() != 0 }
    fn text(&mut self) -> String { unhex(self.word()) }
    fn float(&mut self) -> f64 { bits(self.word()) }
}

// A JPEG with one long APP1 segment before the SOF0, as base64 (4096 characters read, 3072 bytes).
fn jpeg_text(app_len: usize, width: u16, height: u16) -> String {
    let mut data = vec![0xff, 0xd8, 0xff, 0xe1, (app_len >> 8) as u8, app_len as u8];
    data.resize(2 + 2 + app_len, 7);
    data.extend_from_slice(&[0xff, 0xc0, 0, 17, 8, (height >> 8) as u8, height as u8, (width >> 8) as u8, width as u8, 3]);
    data.resize(3072, 0);
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for chunk in data.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]);
        for shift in [18, 12, 6, 0] { text.push(char::from(TABLE[((n >> shift) & 63) as usize])); }
    }
    text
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
            match input.word() {
                "shot_side_min" => $module::shot_side_min().to_string(),
                "shot_side_max" => $module::shot_side_max().to_string(),
                "shot_quality" => $module::shot_quality(input.flag()).to_string(),
                "emu_slack" => $module::emu_slack().to_string(),
                "text_chunk_max" => $module::text_chunk_max().to_string(),
                "jpeg_size" => $module::jpeg_size(&input.text()).to_string(),
                "jpeg_fit" => { let text = input.text(); $module::jpeg_fit(&text, input.num()).to_string() }
                "shot_side" => $module::shot_side(input.num(), input.num(), input.num()).to_string(),
                "emu_dsf_milli" => $module::emu_dsf_milli(input.num(), input.num(), input.num()).to_string(),
                "emu_keep" => $module::emu_keep(input.num(), input.num(), input.num(), input.num(), input.num(),
                    input.num()).to_string(),
                "input_flags" => $module::input_flags(input.num(), input.num(), input.num(), input.flag()).to_string(),
                "text_verdict" => { let text = input.text(); $module::text_verdict(&text, input.num()).to_string() }
                "text_chunk_end" => { let text = input.text(); $module::text_chunk_end(&text, input.num()).to_string() }
                "modifier_bits" => $module::modifier_bits(&names(input.word())).to_string(),
                "key_decision" => {
                    let (bits, has_text, mac) = (input.num(), input.flag(), input.flag());
                    $module::key_decision(bits, has_text, mac, &input.text()).to_string()
                }
                "click_count" => $module::click_count(input.num()).to_string(),
                "mouse_plan" => $module::mouse_plan(input.num(), input.num(), input.num()).to_string(),
                "finite_or_zero" => out($module::finite_or_zero(input.float())),
                "viewport_ok" => u8::from($module::viewport_ok(input.float(), input.float())).to_string(),
                "unit" => out($module::unit(input.float())),
                "unit_scale" => out($module::unit_scale(input.float(), input.float())),
                op @ ("pick_box" | "crop_css") => {
                    let a = [input.float(), input.float(), input.float(), input.float(), input.float(), input.float()];
                    let r = if op == "pick_box" { $module::pick_box(a[0], a[1], a[2], a[3], a[4], a[5]) }
                        else { $module::crop_css(a[0], a[1], a[2], a[3], a[4], a[5]) };
                    format!("{} {} {} {}", out(r.x), out(r.y), out(r.w), out(r.h))
                }
                op => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> f64 {
            let iterations: u32;
            let start;
            match cell {
                "jpeg_size-L" => {
                    let text = jpeg_text(2900, 1920, 1080);
                    iterations = 20_000;
                    start = Instant::now();
                    for _ in 0..iterations { black_box($module::jpeg_size(black_box(&text))); }
                }
                "shot_side-M" => {
                    iterations = 5_000_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($module::shot_side(black_box(1000 + i64::from(i & 1023)), black_box(700),
                            black_box(1000 + i64::from(i & 511))));
                    }
                }
                "text_verdict-L" => {
                    let unit = "abc\u{ed95}\u{ae00}d\u{1f600}ef";
                    let text = unit.repeat(100_000);
                    iterations = 50;
                    start = Instant::now();
                    for _ in 0..iterations { black_box($module::text_verdict(black_box(&text), 100_000_000)); }
                }
                "text_chunk_end-L" => {
                    let text = "abc\u{ed95}\u{ae00}d\u{1f600}ef".repeat(100_000);
                    iterations = 50;
                    start = Instant::now();
                    for _ in 0..iterations {
                        let mut at = 0;
                        while (at as usize) < text.len() { at = $module::text_chunk_end(black_box(&text), at); }
                        black_box(at);
                    }
                }
                "key_decision-S" => {
                    iterations = 5_000_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($module::key_decision(black_box(i64::from(i & 15)), black_box(true),
                            black_box(i & 16 != 0), black_box("Z")));
                    }
                }
                "mouse_plan-S" => {
                    iterations = 5_000_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        black_box($module::mouse_plan(black_box(i64::from(i % 3)), black_box(i64::from(i % 4)),
                            black_box(i64::from(i & 3) * 1000)));
                    }
                }
                "modifier_bits-S" => {
                    let list: Vec<String> = ["shift", "control", "alt", "meta"].map(String::from).to_vec();
                    iterations = 2_000_000;
                    start = Instant::now();
                    for _ in 0..iterations { black_box($module::modifier_bits(black_box(&list))); }
                }
                "pick_box-M" => {
                    iterations = 5_000_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        let step = f64::from(i & 255);
                        black_box($module::pick_box(black_box(step), black_box(20.0), black_box(300.0),
                            black_box(200.0), black_box(1280.0), black_box(720.0)));
                    }
                }
                "crop_css-M" => {
                    iterations = 5_000_000;
                    start = Instant::now();
                    for i in 0..iterations {
                        let step = f64::from(i & 255) / 256.0;
                        black_box($module::crop_css(black_box(step), black_box(0.1), black_box(0.5),
                            black_box(0.5), black_box(1280.0), black_box(720.0)));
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
