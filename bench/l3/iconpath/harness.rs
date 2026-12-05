#![allow(dead_code)]
#[cfg(not(hand_only))]
#[path = "@SOL@"] mod sol;
#[path = "hand/iconpath.rs"] mod hand;

use std::hint::black_box;
use std::time::{Duration, Instant};

fn decode(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn integer(words: &mut std::str::SplitAsciiWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

macro_rules! cases {
    ($lane:ident, $line:expr, $view:path) => {{
        let mut words = $line.split_ascii_whitespace();
        match words.next().unwrap() {
            "pack_name_ok" => $lane::pack_name_ok(&decode(words.next().unwrap_or(""))) as i64,
            "notice_name_ok" => $lane::notice_name_ok(&decode(words.next().unwrap_or(""))) as i64,
            "license_ok" => $lane::license_ok(&decode(words.next().unwrap_or(""))) as i64,
            "element_ok" => $lane::element_ok(&decode(words.next().unwrap_or(""))) as i64,
            "attr_code" => $lane::attr_code(&decode(words.next().unwrap_or(""))),
            "root_attr_ok" => $lane::root_attr_ok(integer(&mut words)) as i64,
            "icon_source_bytes" => $lane::icon_source_bytes(),
            "icon_elements" => $lane::icon_elements(),
            "icon_max_depth" => $lane::icon_max_depth(),
            "number_ok" => $lane::number_ok(&decode(words.next().unwrap_or(""))) as i64,
            "number_list_count" => $lane::number_list_count(&decode(words.next().unwrap_or(""))),
            "path_data_ok" => $lane::path_data_ok(&decode(words.next().unwrap_or(""))) as i64,
            "transform_ok" => $lane::transform_ok(&decode(words.next().unwrap_or(""))) as i64,
            "attr_ok" => {
                let code = integer(&mut words);
                $lane::attr_ok(code, &decode(words.next().unwrap_or(""))) as i64
            }
            "el_step" => {
                let left = integer(&mut words);
                let depth = integer(&mut words);
                let known = integer(&mut words) == 1;
                let group = integer(&mut words) == 1;
                let children = integer(&mut words) == 1;
                $lane::el_step(left, depth, known, group, children)
            }
            "tree" => {
                let mut left = $lane::icon_elements();
                while let Some(depth) = words.next() {
                    let depth = depth.parse().unwrap();
                    let tag = decode(words.next().unwrap());
                    let children = integer(&mut words) == 1;
                    left = $lane::el_step(left, depth, $lane::element_ok(&tag), tag == "g", children);
                    if left < 0 { break; }
                }
                left
            }
            "src_ok" => $lane::src_ok(integer(&mut words), integer(&mut words)) as i64,
            "view_box_ok" => {
                let mut next = || f64::from_bits(u64::from_str_radix(words.next().unwrap(), 16).unwrap());
                $view(next(), next(), next(), next())
            }
            op => panic!("unknown operation {op}"),
        }
    }};
}

fn hand_view(x: f64, y: f64, w: f64, h: f64) -> i64 {
    hand::view_box_ok(x, y, w, h) as i64
}

#[cfg(not(hand_only))]
fn sol_view(x: f64, y: f64, w: f64, h: f64) -> i64 {
    @VIEW@
}

const ATTRS: [(i64, &str); 10] = [
    (0, "-9.5e2"), (2, "-1"), (14, " .75 "), (16, "1.01"), (19, "#0aB"),
    (20, "currentColor"), (21, "round"), (27, "M0 0z"), (28, "1,2"), (30, "0 1 2"),
];

fn measure(work: impl FnOnce() -> u64) -> Duration {
    let start = Instant::now();
    black_box(work());
    start.elapsed()
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let mut path = String::from("M0 0");
    path.push_str(&"L1 2".repeat((16384 - path.len()) / 4));
    assert_eq!(path.len(), 16384);
    assert!(hand::path_data_ok(&path) && sol::path_data_ok(&path));

    macro_rules! path {
        ($lane:ident) => {{
            let mut accepted = 0;
            for _ in 0..256 {
                accepted += $lane::path_data_ok(black_box(path.as_str())) as u64;
            }
            assert_eq!(accepted, 256);
            accepted
        }};
    }
    macro_rules! attr {
        ($lane:ident) => {{
            let mut accepted = 0;
            for _ in 0..100_000 {
                for (code, value) in ATTRS {
                    accepted += $lane::attr_ok(black_box(code), black_box(value)) as u64;
                }
            }
            assert_eq!(accepted, 800_000);
            accepted
        }};
    }
    let bench = |label, hand: &dyn Fn() -> u64, pruv: &dyn Fn() -> u64| {
        let mut total = [Duration::ZERO; 2];
        for round in 0..rounds {
            for lane in [round % 2, 1 - round % 2] {
                total[lane] += measure(if lane == 0 { hand } else { pruv });
            }
        }
        println!("{label}: hand {:.3} ms, pruv {:.3} ms, pruv/hand {:.3}x",
            total[0].as_secs_f64() * 1000.0 / rounds as f64,
            total[1].as_secs_f64() * 1000.0 / rounds as f64,
            total[1].as_secs_f64() / total[0].as_secs_f64());
    };
    bench("L", &|| path!(hand), &|| path!(sol));
    bench("M", &|| attr!(hand), &|| attr!(sol));
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let input = args.next().unwrap();
    #[cfg(not(hand_only))]
    if lane == "perf" {
        perf(input.parse().unwrap());
        return;
    }
    let wire = std::fs::read_to_string(input).unwrap();
    for line in wire.lines() {
        let result = match lane.as_str() {
            "hand" => cases!(hand, line, hand_view),
            #[cfg(not(hand_only))]
            "pruv" => cases!(sol, line, sol_view),
            _ => panic!("unknown lane {lane}"),
        };
        println!("{result}");
    }
}
