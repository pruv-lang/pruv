#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod pruv;
#[cfg(rust_radii)]
#[path = "@RADII@"]
mod radii;

use std::hint::black_box;
use std::time::Instant;

fn ideal(sigma: f64, count: i64) -> f64 {
    ((12.0 * sigma * sigma) / count as f64 + 1.0).sqrt()
}

macro_rules! lane {
    ($kernel:ident, $radii:ident, $case:ident, $perf:ident) => {
        fn $case(line: &str) -> String {
            let mut args = line.split_whitespace();
            let kind = args.next().unwrap();
            if kind == "r" {
                let sigma: f64 = args.next().unwrap().parse().unwrap();
                let count: i64 = args.next().unwrap().parse().unwrap();
                let mut radii = vec![-1; count as usize];
                $radii::box_radii(ideal(sigma, count), sigma, count, &mut radii);
                return format!("{radii:?}");
            }
            if kind == "c" || kind == "t" {
                let a = args.next().unwrap().parse().unwrap();
                let b = args.next().unwrap().parse().unwrap();
                return if kind == "c" {
                    $kernel::clamp_index(a, b).to_string()
                } else {
                    $kernel::round_channel(a, b).to_string()
                };
            }

            let width: i64 = args.next().unwrap().parse().unwrap();
            let height: i64 = args.next().unwrap().parse().unwrap();
            let param = args.next().unwrap();
            let pixels: Vec<u8> = args.map(|arg| arg.parse().unwrap()).collect();
            if width <= 0 || height <= 0 {
                return "null".into();
            }
            let len = (width * height * 4) as usize;
            let mut out = vec![0; len];
            let mut sums = vec![-12345; width as usize * 4];
            match kind {
                "h" => $kernel::box_horizontal(&pixels, &mut out, width, height, param.parse().unwrap()),
                "v" => $kernel::box_vertical(&pixels, &mut out, &mut sums, width, height, param.parse().unwrap()),
                "b" => {
                    let copied = len.min(pixels.len());
                    out[..copied].copy_from_slice(&pixels[..copied]);
                    let sigma: f64 = param.parse().unwrap();
                    if pixels.len() >= len && sigma.is_finite() && sigma > 0.0 {
                        let mut spare = vec![0; len];
                        let mut radii = [0; 3];
                        $radii::box_radii(ideal(sigma, 3), sigma, 3, &mut radii);
                        $kernel::blur_bitmap(&mut out, &mut spare, &mut sums, width, height, &radii);
                    }
                }
                _ => panic!("unknown case {kind}"),
            }
            format!("{out:?}")
        }

        fn $perf(cell: &str) -> u128 {
            let (width, height, sigma) = if cell == "blur_bitmap_M" {
                (256, 256, 4.0)
            } else {
                (1920, 1080, 20.0)
            };
            let len = (width * height * 4) as usize;
            let src: Vec<u8> = (0..len).map(|i| (i.wrapping_mul(73) ^ (i >> 7)) as u8).collect();
            let mut out = src.clone();
            let mut spare = vec![0; len];
            let mut sums = vec![0; width as usize * 4];
            let mut radii = [0; 3];
            hand::box_radii(ideal(sigma, 3), sigma, 3, &mut radii);
            let radius = radii[0];

            let start = Instant::now();
            match cell {
                "blur_bitmap_M" | "blur_bitmap_L" => {
                    $kernel::blur_bitmap(black_box(&mut out), &mut spare, &mut sums, width, height, &radii)
                }
                "box_horizontal_L" => $kernel::box_horizontal(black_box(&src), &mut out, width, height, radius),
                "box_vertical_L" => $kernel::box_vertical(black_box(&src), &mut out, &mut sums, width, height, radius),
                _ => panic!("unknown perf cell {cell}"),
            }
            let elapsed = start.elapsed().as_nanos();
            black_box(out);
            elapsed
        }
    };
}

lane!(hand, hand, case_hand, perf_hand);
#[cfg(rust_radii)]
lane!(pruv, radii, case_pruv, perf_pruv);
#[cfg(not(rust_radii))]
lane!(pruv, hand, case_pruv, perf_pruv);

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv[1] == "perf" {
        let rounds: usize = argv[2].parse().unwrap();
        for cell in ["blur_bitmap_L", "blur_bitmap_M", "box_horizontal_L", "box_vertical_L"] {
            for round in 0..rounds {
                let (hand, pruv) = if round % 2 == 0 {
                    (perf_hand(cell), perf_pruv(cell))
                } else {
                    let pruv = perf_pruv(cell);
                    (perf_hand(cell), pruv)
                };
                println!("{cell} {hand} {pruv}");
            }
        }
    } else {
        let case = match argv[1].as_str() {
            "hand" => case_hand,
            "pruv" => case_pruv,
            _ => panic!("unknown lane"),
        };
        for line in std::fs::read_to_string(&argv[2]).unwrap().lines() {
            println!("{}", case(line));
        }
    }
}
