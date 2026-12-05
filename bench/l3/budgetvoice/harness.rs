#[path = "hand/budgetvoice.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::time::Instant;

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::new();
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

trait TextResult {
    fn bytes(&self) -> &[u8];
}

impl TextResult for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl TextResult for solution::pruv_owned::PruvOwned<u8> {
    fn bytes(&self) -> &[u8] { self.as_slice() }
}

fn text(input: &mut SplitWhitespace<'_>) -> String {
    let word = input.next().unwrap();
    if word == "-" { return String::new(); }
    assert_eq!(word.len() % 2, 0);
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn int(input: &mut SplitWhitespace<'_>) -> i64 {
    input.next().unwrap().parse().unwrap()
}

fn timed<T>(repeats: usize, mut call: impl FnMut() -> T) -> T {
    let start = Instant::now();
    for _ in 1..repeats { black_box(call()); }
    let value = black_box(call());
    if repeats > 0 {
        eprintln!("{}", start.elapsed().as_secs_f64() * 1e9 / repeats as f64);
    }
    value
}

macro_rules! dispatch {
    ($lane:ident, $input:ident, $repeats:ident, $op:ident) => {{
        let mut read = || int(&mut $input);
        match $op {
            "minutes" | "parts" => {
                let full = read() != 0;
                let unlimited = read() != 0;
                let active = read();
                let now = read();
                let present = read() != 0;
                let since = text(&mut $input);
                let since = present.then_some(since);
                if $op == "minutes" {
                    $lane::budget_shown_minutes(active, &since, now).to_string()
                } else {
                    let [d, c, r, k, t, f, y, lm, ld, lc, lr, lk] =
                        std::array::from_fn(|_| int(&mut $input));
                    let result = timed($repeats, || $lane::budget_parts(black_box(full), unlimited,
                        active, black_box(&since), now, d, c, r, k, t, f, y, lm, ld, lc, lr, lk));
                    result.as_slice().iter().map(i64::to_string).collect::<Vec<_>>().join(",")
                }
            }
            "default" => $lane::budget_default_size(read() != 0, read() != 0).to_string(),
            "text" => {
                let value = text(&mut $input);
                timed($repeats, || $lane::speech_lang_of_text(black_box(&value))).to_string()
            }
            "ui" => $lane::speech_lang_of_ui(read()).to_string(),
            "notice" => {
                let ui = read();
                $lane::speech_lang_for_notice(&text(&mut $input), ui).to_string()
            }
            "setting" => {
                let ui = read();
                let has = read() != 0;
                $lane::speech_lang_of_setting(has, &text(&mut $input), ui).to_string()
            }
            "speech" => hex($lane::speech_text(read(), read()).bytes()),
            "hint" => {
                let lang = read();
                let terms = text(&mut $input);
                hex(timed($repeats, || $lane::speech_hint(black_box(lang), black_box(&terms))).bytes())
            }
            "probe" => hex($lane::ko_voice_probe().bytes()),
            _ => panic!("unknown operation: {}", $op),
        }
    }};
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let repeats = args.next().map_or(0, |n| n.parse().unwrap());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut input = line.split_whitespace();
        let op = input.next().unwrap();
        let result = match lane.as_str() {
            "hand" => dispatch!(hand, input, repeats, op),
            #[cfg(not(hand_only))]
            "pruv" => dispatch!(solution, input, repeats, op),
            _ => panic!("unknown lane: {lane}"),
        };
        println!("{result}");
    }
}
