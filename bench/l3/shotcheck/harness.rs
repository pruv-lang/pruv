#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn decode(token: &str) -> Vec<u8> {
    if token == "-" { return Vec::new(); }
    (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i+2], 16).unwrap()).collect()
}

fn encode(bytes: &[u8]) -> String {
    const HEX: &[u8] = b"0123456789abcdef";
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 15)]));
    }
    out
}

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn float(&mut self) -> f64 { self.word().parse().unwrap() }
    fn flag(&mut self) -> bool { self.num() != 0 }
    fn bytes(&mut self) -> Vec<u8> { decode(self.word()) }
    fn padded(&mut self) -> Vec<u8> {
        let (prefix, length) = self.word().split_once(':').unwrap();
        let mut bytes = decode(prefix);
        bytes.resize(length.parse().unwrap(), 0);
        bytes
    }
}

macro_rules! lane {
    ($module:ident, $case:ident, $bench:ident) => {
        fn $case(line: &str) -> String {
            let mut input = Input(line.split_whitespace());
            match input.word() {
                "strip_pixels" => $module::strip_pixels().to_string(),
                "board_image_max_bytes" => $module::board_image_max_bytes().to_string(),
                "board_image_max_side" => $module::board_image_max_side().to_string(),
                "board_image_max_pixels" => $module::board_image_max_pixels().to_string(),
                "board_thumb_max_bytes" => $module::board_thumb_max_bytes().to_string(),
                "png_signature" => encode(&$module::png_signature()),
                "crc32" => $module::crc32(&input.bytes()).to_string(),
                "png_chunk" => {
                    let kind = String::from_utf8(input.bytes()).unwrap();
                    encode(&$module::png_chunk(&kind, &input.bytes()))
                }
                "filter_strip" => encode(&$module::filter_strip(input.num(), &input.bytes())),
                "png_ihdr" => encode(&$module::png_ihdr(input.num(), input.num())),
                "png_file" => encode(&$module::png_file(input.num(), input.num(), &input.bytes())),
                "rows_complete" => u8::from($module::rows_complete(input.num(), input.num())).to_string(),
                "dip_rows" => $module::dip_rows(input.num(), input.float()).to_string(),
                "bitmap_rows" => $module::bitmap_rows(input.num(), input.num()).to_string(),
                "valid_accelerator" => {
                    let text = String::from_utf8(input.bytes()).unwrap();
                    u8::from($module::valid_accelerator(&text)).to_string()
                }
                "parse_shot" => {
                    let original = input.padded();
                    let thumb = input.padded();
                    $module::parse_shot(&original, &thumb, input.flag(), input.flag(), input.flag(),
                        input.flag(), input.num(), input.num()).to_string()
                }
                "parse_region" => {
                    let region = $module::parse_region(input.flag(), input.flag(), input.float(),
                        input.float(), input.float(), input.float(), input.float(), input.float());
                    let bits = [region.x, region.y, region.w, region.h].map(f64::to_bits);
                    if !region.ok && bits == [0; 4] { return "0".into(); }
                    format!("{} {:016x} {:016x} {:016x} {:016x}",
                        u8::from(region.ok), bits[0], bits[1], bits[2], bits[3])
                }
                op => panic!("unknown operation {op}"),
            }
        }

        fn $bench(cell: &str) -> f64 {
            let iterations;
            let start;
            match cell {
                "crc32-L" => {
                    let bytes = vec![19; 4 * 1024 * 1024];
                    iterations = 8;
                    start = Instant::now();
                    for _ in 0..iterations { black_box($module::crc32(black_box(&bytes))); }
                }
                "filter_strip-L" => {
                    let bytes = vec![19; 4_000_000];
                    iterations = 8;
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::filter_strip(black_box(1000), black_box(&bytes)));
                    }
                }
                "valid_accelerator-M" => {
                    iterations = 20_000;
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::valid_accelerator(black_box("Ctrl+Shift+MediaPlayPause")));
                    }
                }
                "parse_shot-M" => {
                    let mut original = vec![0; 256 * 1024];
                    original[..8].copy_from_slice(&$module::png_signature());
                    let mut thumb = vec![0; 16 * 1024];
                    thumb[..12].copy_from_slice(b"RIFF0000WEBP");
                    iterations = 20_000;
                    start = Instant::now();
                    for _ in 0..iterations {
                        black_box($module::parse_shot(black_box(&original), black_box(&thumb),
                            true, true, true, true, black_box(1920), black_box(1080)));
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
        println!("{}", bench(&args[3]));
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}|{}", hand_case(&line), pruv_case(&line));
    }
}
