#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::{fmt::Write, hint::black_box, time::Instant};

trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
@OUTIMPL@

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" { return Vec::new(); }
    (0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes { write!(out, "{b:02x}").unwrap(); }
    out
}

fn list(codes: &[i64]) -> String {
    codes.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn indexed(b: &[u8], plan: &[i64], duplicate: bool, layout: impl FnOnce(&[u8], &[i64], &[u8]) -> String) -> String {
    if plan[0] != 0 {
        if duplicate { return format!("{}|N", plan[0]); }
        return "N|N".into();
    }
    let duration = (plan[4] as f64).to_be_bytes();
    format!("{}|{}", list(plan), layout(b, plan, &duration))
}

fn assemble(b: &[u8], plan: &[i64], core: &[u8]) -> String {
    if core.is_empty() { return String::new(); }
    let mut out = Vec::with_capacity(plan[1] as usize + core.len() + (plan[3] - plan[2]) as usize);
    out.extend_from_slice(&b[..plan[1] as usize]);
    out.extend_from_slice(core);
    out.extend_from_slice(&b[plan[2] as usize..plan[3] as usize]);
    hex(&out)
}

fn evaluate(line: &str) -> (String, String) {
    let mut words = line.split_ascii_whitespace();
    let op = words.next().unwrap();
    let arg = words.next().unwrap();
    let nums: Vec<i64> = words.map(|x| x.parse().unwrap()).collect();
    match op {
        "W" => {
            let n = arg.parse().unwrap();
            let width = nums[0];
            return (hand::size_bytes(n, width as usize).len().to_string(), sol::size_width(n, width).to_string());
        }
        "Z" => {
            let n = arg.parse().unwrap();
            let width = nums[0];
            return (hex(hand::size_bytes(n, width as usize).as_slice()), hex(sol::size_bytes(n, width).as_slice()));
        }
        "C" => {
            let shift = arg.parse().unwrap();
            return (hex(hand::build_cues(&nums, shift).as_slice()), hex(sol::build_cues(&nums, shift).as_slice()));
        }
        "G" => {
            let scale = arg.parse().unwrap();
            return (hand::cue_gap(scale).to_string(), sol::cue_gap(scale).to_string());
        }
        _ => {}
    }
    let b = unhex(arg);
    macro_rules! lane {
        ($m:ident) => {{
            match op {
                "H" | "X" => {
                    let h = $m::ebml_header(&b, nums[0] as _);
                    format!("{},{},{},{}", h.status, h.id, h.hdr, h.size)
                }
                "S" | "Q" => {
                    let result = $m::scan_clusters(&b, nums[0] as _, nums[1] as _, nums[2] as _, nums[3], $m::cue_gap(nums[4]));
                    list(result.codes())
                }
                "T" | "K" => $m::find_video_track(&b, nums[0] as _, nums[1] as _, nums[2] as _).to_string(),
                "I" | "D" => indexed(&b, $m::head_plan(&b).codes(), op == "D", |b, plan, duration| {
                    let core = $m::layout(b, plan, duration);
                    assemble(b, plan, core.as_slice())
                }),
                _ => unreachable!(),
            }
        }};
    }
    (lane!(hand), lane!(sol))
}

fn perf(rounds: usize, line: &str) {
    let mut words = line.split_ascii_whitespace();
    let cell = words.next().unwrap();
    let b = unhex(words.next().unwrap());
    let iterations: usize = words.next().unwrap().parse().unwrap();
    let cue_rows: Vec<i64> = words.map(|x| x.parse().unwrap()).collect();
    macro_rules! measure {
        ($m:ident) => {{
            for _ in 0..iterations {
                let b = black_box(b.as_slice());
                match cell {
                    "header" => {
                        black_box($m::ebml_header(b, black_box(0)));
                    }
                    "tracks" => {
                        black_box($m::find_video_track(b, black_box(0), b.len() as _, black_box(0)));
                    }
                    "cues-M" | "cues-L" => {
                        black_box($m::build_cues(black_box(cue_rows.as_slice()), black_box(-200)));
                    }
                    "scan" => {
                        black_box($m::scan_clusters(b, black_box(0), b.len() as _, 0, 1, black_box(1)));
                    }
                    _ => unreachable!(),
                }
            }
        }};
    }
    let mut times = [Vec::new(), Vec::new()];
    for round in 0..rounds {
        for offset in 0..2 {
            let i = (round + offset) % 2;
            let start = Instant::now();
            if i == 0 { measure!(hand); } else { measure!(sol); }
            times[i].push(start.elapsed().as_nanos());
        }
    }
    for t in &mut times { t.sort_unstable(); }
    let hand = times[0][rounds / 2];
    let pruv = times[1][rounds / 2];
    println!("{cell} hand={hand} ns Pruv={pruv} ns Pruv/hand={:.3}", pruv as f64 / hand.max(1) as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read_to_string(&args[2]).unwrap();
    for line in input.lines() {
        if args[1] == "perf" {
            perf(args[3].parse().unwrap(), line);
        } else {
            let (hand, pruv) = evaluate(line);
            println!("{hand}\t{pruv}");
        }
    }
}
