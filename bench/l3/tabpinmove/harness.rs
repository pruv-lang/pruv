#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::fmt::{Display, Write};
use std::hint::black_box;
use std::time::Instant;

struct Words<'a>(std::str::SplitWhitespace<'a>);

impl Words<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> i64 { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool { self.number() == 1 }
    fn vector<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.number()).map(|_| read(self)).collect()
    }
    fn ints(&mut self) -> Vec<i64> { self.vector(Self::number) }
    fn flags(&mut self) -> Vec<bool> { self.vector(Self::flag) }
    fn urls(&mut self) -> Vec<String> { self.vector(|words| unhex(words.token())) }
}

fn unhex(value: &str) -> String {
    if value == "-" { return String::new(); }
    let bytes = (0..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(value: &str) -> String {
    if value.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in value.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn show<T: Display>(values: &[T]) -> String {
    format!("[{}]", values.iter().map(ToString::to_string).collect::<Vec<_>>().join(","))
}

macro_rules! evaluate {
    ($lane:ident, $line:expr) => {{
        let mut words = Words($line.split_whitespace());
        let answer = match words.token() {
            "C" => show(&[$lane::max_tabs_per_project(), $lane::max_tabs()]),
            "L" => {
                let (projects, orders, project) = (words.ints(), words.ints(), words.number());
                show($lane::project_order(&projects, &orders, project).as_slice())
            }
            "P" => {
                let (orders, closed, force, disposed) =
                    (words.ints(), words.flags(), words.number(), words.flag());
                show($lane::place_changed(&orders, &closed, force, disposed).as_slice())
            }
            "S" => $lane::move_slot(words.flag(), words.number(), words.number(), words.number()).to_string(),
            "I" => show($lane::pin_plan(&words.flags(), words.number(), words.flag()).as_slice()),
            "M" => show($lane::move_plan(&words.flags(), words.number(), words.number()).as_slice()),
            "A" => $lane::add_order(&words.ints(), words.number()).to_string(),
            "T" => {
                let (projects, agent, project, restoring) =
                    (words.ints(), words.flags(), words.number(), words.flag());
                $lane::limit_code(&projects, &agent, project, restoring).to_string()
            }
            "V" => {
                let (agent, web, pinned) = (words.flags(), words.flags(), words.flags());
                let (current, left, saved) = (words.urls(), words.urls(), words.urls());
                let saved_pins = words.ints();
                let saved_pins = if words.flag() { &[][..] } else { saved_pins.as_slice() };
                let kept = $lane::save_plan(&agent, &web);
                let pins = $lane::save_pins(&agent, &web, &pinned);
                let mut next: Vec<String> = kept.as_slice().iter()
                    .map(|&i| current[i as usize].clone()).collect();
                let appended = $lane::left_new(&next, &left);
                next.extend(appended.as_slice().iter().map(|&i| left[i as usize].clone()));
                let value = if $lane::same_saved(&next, &saved, pins.as_slice(), saved_pins) {
                    "same".into()
                } else {
                    format!("{} {}", show(&next.iter().map(|url| hex(url)).collect::<Vec<_>>()),
                            show(pins.as_slice()))
                };
                format!("{} {} {} {value}", show(kept.as_slice()), show(pins.as_slice()),
                        show(appended.as_slice()))
            }
            _ => panic!("unknown case"),
        };
        assert!(words.0.next().is_none());
        answer
    }};
}

fn measure<T>(reps: usize, mut f: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..reps { black_box(f()); }
    start.elapsed().as_secs_f64() * 1e9 / reps as f64
}

#[cfg(not(hand_only))]
fn perf(rounds: usize, cell: &str) {
    let pinned = [true, true, true, true, false, false, false, false, false, false, false, false];
    let projects = [0; 24];
    let orders: Vec<i64> = (0..24).rev().collect();
    let next: Vec<String> = (0..8).map(|i| format!("https://example.test/a/long/path/page-{i}")).collect();
    let saved = next.clone();
    let pins = [0, 1, 2];
    let saved_pins = pins;
    macro_rules! sample {
        ($lane:ident) => {
            match cell {
                "move_plan-M" => measure(10_000, || $lane::move_plan(black_box(&pinned), black_box(5), black_box(-20))),
                "project_order-L" => measure(10_000, || $lane::project_order(black_box(&projects), black_box(&orders), black_box(0))),
                "same_saved-M" => measure(10_000, || $lane::same_saved(
                    black_box(&next), black_box(&saved), black_box(&pins), black_box(&saved_pins))),
                _ => panic!("unknown perf cell"),
            }
        };
    }
    for round in 0..rounds {
        let (hand_ns, pruv_ns) = if round % 2 == 0 {
            (sample!(hand), sample!(sol))
        } else {
            let pruv_ns = sample!(sol);
            (sample!(hand), pruv_ns)
        };
        println!("{hand_ns} {pruv_ns}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                print!("{}", evaluate!(hand, line));
                #[cfg(not(hand_only))]
                print!("|{}", evaluate!(sol, line));
                println!();
            }
        }
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("unknown mode"),
    }
}
