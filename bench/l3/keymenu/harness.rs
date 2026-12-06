#![allow(dead_code, unused_mut, unused_variables, unused_parens, unused_imports, while_true)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

#[cfg(not(hand_only))]
type PruvWords = @WORDS@;

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".into(); }
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}
fn words(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")
}
fn text(value: &Option<String>) -> String {
    value.as_deref().map(hex).unwrap_or_else(|| "~".into())
}
type Fields<'a> = std::str::SplitWhitespace<'a>;
fn number(fields: &mut Fields) -> i64 {
    fields.next().unwrap().parse().unwrap()
}
fn string(fields: &mut Fields) -> String {
    let word = fields.next().unwrap();
    if word == "-" { return String::new(); }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn list<T>(fields: &mut Fields, parse: impl Fn(&mut Fields) -> T) -> Vec<T> {
    (0..number(fields)).map(|_| parse(fields)).collect()
}

enum Case {
    Build(bool, bool, Vec<i64>, Vec<i64>, Vec<String>),
    Accel(bool, String),
    Lookup(String, Vec<String>, Vec<i64>, Vec<String>, Vec<i64>, i64),
}

enum Answer {
    Build(hand::Tables),
    Accel(Option<String>),
    Lookup(Vec<i64>),
    #[cfg(not(hand_only))]
    PruvBuild(sol::Tables),
    #[cfg(not(hand_only))]
    PruvLookup(PruvWords),
}
impl Answer {
    fn print(self) {
        match self {
            Self::Build(t) => println!("{}|{}", words(&t.found), words(&t.menu)),
            Self::Accel(s) => println!("{}", text(&s)),
            Self::Lookup(v) => println!("{}", words(&v)),
            #[cfg(not(hand_only))]
            Self::PruvBuild(t) => println!("{}|{}", words(t.found.as_slice()), words(t.menu.as_slice())),
            #[cfg(not(hand_only))]
            Self::PruvLookup(v) => println!("{}", words(v.as_slice())),
        }
    }
}
impl Case {
    fn parse(line: &str) -> Self {
        let f = &mut line.split_whitespace();
        match f.next().unwrap() {
            "build" => Self::Build(number(f) != 0, number(f) != 0,
                list(f, number), list(f, number), list(f, string)),
            "accel" => Self::Accel(number(f) != 0, string(f)),
            "lookup" => Self::Lookup(string(f), list(f, string), list(f, number),
                list(f, string), list(f, number), number(f)),
            _ => panic!("unknown case"),
        }
    }
    fn run(&self, pruv: bool) -> Answer {
        #[cfg(not(hand_only))]
        if pruv {
            return match self {
                Self::Build(web, mac, flags, offs, keys) =>
                    Answer::PruvBuild(sol::build_table(flags, offs, keys, *web, *mac)),
                Self::Accel(mac, value) => Answer::Accel(sol::accel_concrete(value, *mac)),
                Self::Lookup(value, keys, direct, menu_keys, menu, same) =>
                    Answer::PruvLookup(sol::commands_on(value, keys, direct, menu_keys, menu, *same)),
            };
        }
        assert!(!pruv, "Pruv backend unavailable");
        match self {
            Self::Build(web, mac, flags, offs, keys) =>
                Answer::Build(hand::build_table(flags, offs, keys, *web, *mac)),
            Self::Accel(mac, value) => Answer::Accel(hand::accel_concrete(value, *mac)),
            Self::Lookup(value, keys, direct, menu_keys, menu, same) =>
                Answer::Lookup(hand::commands_on(value, keys, direct, menu_keys, menu, *same)),
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().expect("hand, pruv or perf");
    let stdin = io::stdin().lock();
    let cases = stdin.lines().map(|line| Case::parse(&line.unwrap()));
    if lane != "perf" {
        for case in cases { case.run(lane == "pruv").print(); }
        return;
    }
    let rounds: usize = args.next().unwrap().parse().unwrap();
    let cells = ["build_table M", "build_table L", "commands_on M miss",
        "commands_on M hit", "accel_concrete M"];
    let repetitions = [100, 20, 2000, 2000, 2000];
    for ((name, repeats), case) in cells.into_iter().zip(repetitions).zip(cases) {
        black_box(case.run(false));
        black_box(case.run(true));
        let mut total = [0.0; 2];
        for round in 0..rounds {
            for offset in 0..2 {
                let side = (round + offset) % 2;
                let start = Instant::now();
                for _ in 0..repeats {
                    black_box(black_box(&case).run(side == 1));
                }
                total[side] += start.elapsed().as_secs_f64();
            }
        }
        let scale = 1e6 / (rounds * repeats) as f64;
        println!("{name}: hand {:.2} us, Pruv {:.2} us, {:.2}x",
            total[0] * scale, total[1] * scale, total[1] / total[0]);
    }
}
