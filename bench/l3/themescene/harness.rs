#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    hint::black_box,
    io::{self, BufRead, Write},
    time::Instant,
};

fn bytes(s: &str) -> Vec<u8> {
    let hex = s.strip_prefix('s').unwrap();
    assert_eq!(hex.len() % 2, 0);
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}
fn text(s: &str) -> String {
    String::from_utf8(bytes(s)).unwrap()
}
fn payload(n: usize, seed: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 37 + seed) as u8).collect()
}

// Fixture construction and output serialization are outside the timed region.
fn measure<T>(smoke: bool, mut call: impl FnMut() -> T, serialize: impl FnOnce(T) -> Vec<u8>) {
    if smoke {
        let start = Instant::now();
        for _ in 0..5000 {
            black_box(call());
        }
        println!("{}", start.elapsed().as_nanos());
    } else {
        let data = serialize(call());
        let mut out = io::stdout().lock();
        out.write_all(&(data.len() as u32).to_be_bytes()).unwrap();
        out.write_all(&data).unwrap();
    }
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut items = line.split_ascii_whitespace().skip(1);
        match items.next().unwrap() {
            "P" => {
                let s = text(items.next().unwrap());
                measure(
                    smoke,
                    || {
                        (
                            is_scene_entry(black_box(&s)),
                            is_scene_path(black_box(&s)),
                            scene_extension(black_box(&s)),
                        )
                    },
                    |(a, b, ext)| {
                        let mut v = vec![a as u8, b as u8];
                        v.extend_from_slice(ext.as_bytes());
                        v
                    },
                );
            }
            "C" => {
                let paths: Vec<_> = items.map(text).collect();
                measure(
                    smoke,
                    || claim_paths(black_box(&paths)),
                    |v| v.into_iter().map(u8::from).collect(),
                );
            }
            "R" => {
                let raw = text(items.next().unwrap());
                measure(
                    smoke,
                    || read_theme_scene(black_box(&raw)),
                    |r| {
                        let Some(s) = r else { return vec![b'-'] };
                        let layer = match s.layer {
                            ThemeSceneLayer::Back => "back",
                            ThemeSceneLayer::Front => "front",
                        };
                        let mut row = format!("{} {}", s.entry, layer).into_bytes();
                        for f in s.files {
                            write!(row, " {} {} {}", f.path, f.file, f.bytes).unwrap();
                        }
                        row
                    },
                );
            }
            "E" => {
                let mut files = Vec::new();
                while let Some(path) = items.next() {
                    let n = items.next().unwrap().parse().unwrap();
                    files.push(SceneBundleFile {
                        path: text(path),
                        bytes: payload(n, files.len()),
                    });
                }
                measure(smoke, || encode_scene_bundle(black_box(&files)), |v| v);
            }
            "D" => {
                let mut data = bytes(items.next().unwrap());
                let size = items.next().unwrap().parse().unwrap();
                data.extend(payload(size, 0));
                measure(
                    smoke,
                    || decode_scene_bundle(black_box(&data)),
                    |r| {
                        let Some(files) = r else { return vec![b'-'] };
                        let mut row = Vec::new();
                        for f in files {
                            write!(row, "{} {} ", f.path, f.bytes.len()).unwrap();
                            row.extend_from_slice(&f.bytes);
                        }
                        row
                    },
                );
            }
            _ => unreachable!(),
        }
    }
}
