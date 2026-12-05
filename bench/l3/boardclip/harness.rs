#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn bytes(word: &str) -> Vec<u8> {
    if word == "_" {
        return Vec::new();
    }
    (0..word.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect()
}

fn unpack(
    mime: i64,
    header_length: i64,
    size: i64,
    poster: i64,
    video: i64,
    frames: &[i64],
    signatures: &[Vec<u8>],
    check_length: impl FnOnce(&[u8], i64) -> i64,
    layout: impl FnOnce(i64, i64, &[i64], i64, i64) -> Vec<i64>,
    webp: impl FnOnce(&[u8]) -> bool,
    jpeg: impl Fn(&[u8]) -> bool,
    video_ok: impl FnOnce(i64, &[u8]) -> bool,
    video_variant: impl FnOnce(i64) -> i64,
    name: impl Fn(i64, i64) -> String,
) -> String {
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    let code = (|| {
        let header = (header_length as u32).to_le_bytes();
        let length = check_length(&header, size);
        if length == -2 {
            return 2;
        }
        if size >= 6 {
            reads.push("0:4".into());
        }
        if length == -1 {
            return 1;
        }
        reads.push(format!("4:{length}"));
        // U fixtures use a valid JSON header, passed as its decoded fields.
        let offsets = layout(length, poster, frames, video, size);
        if offsets[0] != 0 {
            return offsets[0];
        }
        reads.push(format!("{}:12", offsets[1]));
        if signatures[0].len() < 12 || !webp(&signatures[0]) {
            return 1;
        }
        for i in 0..frames.len() {
            reads.push(format!("{}:3", offsets[i + 2]));
            if signatures[i + 1].len() < 3 || !jpeg(&signatures[i + 1]) {
                return 1;
            }
        }
        let video_at = offsets[frames.len() + 2];
        let video_head = &signatures[frames.len() + 1];
        reads.push(format!("{video_at}:8"));
        if video_head.len() < 8 || !video_ok(mime, video_head) {
            return 1;
        }
        writes.push(format!("{}:{poster}:card/{}", offsets[1], name(1, 0)));
        for (i, length) in frames.iter().enumerate() {
            writes.push(format!("{}:{length}:card/{}", offsets[i + 2], name(1, 4 + i as i64)));
        }
        writes.push(format!("{video_at}:{video}:card/{}", name(1, video_variant(mime))));
        0
    })();
    format!("{code};{};{}", reads.join(","), writes.join(","))
}

macro_rules! text_result {
    (hand, $value:expr) => { $value };
    (pruv, $value:expr) => {{
        let value = $value;
        #[cfg(llvm_backend)]
        let value = String::from_utf8(value.as_slice().to_vec()).unwrap();
        value
    }};
}

macro_rules! vector_result {
    (hand, $value:expr) => { $value };
    (pruv, $value:expr) => {{
        let value = $value;
        #[cfg(llvm_backend)]
        let value = value.as_slice().to_vec();
        value
    }};
}

macro_rules! dispatch {
    ($lane:ident, $op:expr, $args:expr) => {{
        let args = $args;
        let n = |i: usize| args[i].parse::<i64>().unwrap();
        let f = |i: usize| args[i].parse::<f64>().unwrap();
        let b = |i: usize| n(i) != 0;
        match $op {
            "C" => [
                $lane::clip_max_ms, $lane::duration_slack_ms, $lane::image_max_side,
                $lane::thumb_max_bytes, $lane::video_max_bytes, $lane::frame_max_bytes,
                $lane::max_frames, $lane::header_max_bytes, $lane::bundle_max_bytes,
                $lane::max_safe_integer, $lane::scene_start, $lane::scene_change,
                $lane::scene_interval, $lane::scene_end,
            ][n(0) as usize]().to_string(),
            "N" => text_result!($lane, $lane::file_name(n(0), n(1))),
            "D" => $lane::duration_code(b(0), f(1)).to_string(),
            "H" => $lane::header_code(
                b(0), n(1), n(2), n(3), n(4), b(5), n(6), b(7), n(8),
                b(9), n(10), b(11), b(12), n(13),
            ).to_string(),
            "F" => $lane::frame_code(
                b(0), b(1), f(2), f(3), n(4), b(5), f(6), n(7), b(8),
            ).to_string(),
            "S" => {
                let head = bytes(args[0]);
                format!("{},{},{},{}", $lane::is_webp(&head) as u8, $lane::is_jpeg(&head) as u8,
                    $lane::is_ebml(&head) as u8, $lane::is_mp4(&head) as u8)
            }
            "V" => format!("{},{}", $lane::video_head_ok(n(0), &bytes(args[1])) as u8, $lane::video_variant(n(0))),
            "L" => $lane::header_len(&bytes(args[0]), n(1)).to_string(),
            "U" => {
                let frames: Vec<i64> = args[5].split(',').map(|s| s.parse().unwrap()).collect();
                let signatures: Vec<_> = args[6].split(',').map(bytes).collect();
                unpack(n(0), n(1), n(2), n(3), n(4), &frames, &signatures,
                    $lane::header_len,
                    |h, p, fs, v, s| vector_result!($lane, $lane::layout(h, p, fs, v, s)),
                    $lane::is_webp, $lane::is_jpeg, $lane::video_head_ok, $lane::video_variant,
                    |v, code| text_result!($lane, $lane::file_name(v, code)),
                )
            }
            _ => panic!("unknown fixture {}", $op),
        }
    }};
}

macro_rules! measure {
    ($lane:ident, $cell:expr, $count:expr) => {{
        let jpeg = [255, 216, 255];
        let webp = *b"RIFF....WEBP";
        let webm = [26, 69, 223, 163];
        let mp4 = *b"....ftyp";
        let frames = [1048576; 8];
        let start = Instant::now();
        match $cell {
            "signatures" => {
                for i in 0..$count {
                    black_box(match i % 4 {
                        0 => $lane::is_jpeg(black_box(&jpeg)),
                        1 => $lane::is_webp(black_box(&webp)),
                        2 => $lane::is_ebml(black_box(&webm)),
                        _ => $lane::is_mp4(black_box(&mp4)),
                    });
                }
            }
            "layout" => {
                for _ in 0..$count {
                    black_box($lane::layout(black_box(1024), 12, black_box(&frames), 12, 8389660));
                }
            }
            "frame_code" => {
                for i in 0..$count {
                    black_box($lane::frame_code(true, true, black_box((i % 4096) as f64),
                        1000.0, 0, true, 0.0, 3, true));
                }
            }
            _ => unreachable!(),
        }
        println!("{} {} {}", stringify!($lane), $cell, start.elapsed().as_nanos());
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "perf" {
        let rounds: usize = args[2].parse().unwrap();
        let count: usize = args[3].parse().unwrap();
        for cell in ["signatures", "layout", "frame_code"] {
            for round in 0..rounds {
                if round % 2 == 0 {
                    measure!(hand, cell, count);
                    measure!(pruv, cell, count);
                } else {
                    measure!(pruv, cell, count);
                    measure!(hand, cell, count);
                }
            }
        }
    } else {
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            let words: Vec<_> = line.split_ascii_whitespace().collect();
            let input = &words[1..];
            println!("{}|{}", dispatch!(hand, words[0], input), dispatch!(pruv, words[0], input));
        }
    }
}
