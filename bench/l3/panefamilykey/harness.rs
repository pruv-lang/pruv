#[path = "hand/panefamilykey.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::str::SplitWhitespace;
use std::time::Instant;

fn hex(s: &str) -> String {
    if s.is_empty() { return "-".into(); }
    let mut encoded = String::new();
    for b in s.bytes() { write!(encoded, "{b:02x}").unwrap(); }
    encoded
}

trait TextResult {
    fn as_utf8(&self) -> &str;
}

impl TextResult for String {
    fn as_utf8(&self) -> &str { self.as_str() }
}

#[cfg(pruv_llvm)]
impl TextResult for solution::pruv_owned::PruvOwned<u8> {
    fn as_utf8(&self) -> &str { std::str::from_utf8(self.as_slice()).unwrap() }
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

fn column<T>(input: &mut SplitWhitespace<'_>, read: fn(&mut SplitWhitespace<'_>) -> T) -> Vec<T> {
    (0..int(input)).map(|_| read(input)).collect()
}

fn timed<T>(repeats: usize, mut f: impl FnMut() -> T) -> T {
    let start = Instant::now();
    for _ in 1..repeats { black_box(f()); }
    let value = black_box(f());
    if repeats > 0 {
        eprintln!("{}", start.elapsed().as_secs_f64() * 1e9 / repeats as f64);
    }
    value
}

macro_rules! dispatch {
    ($lane:ident, $input:ident, $repeats:ident, $op:ident) => {{
        match $op {
            "constants" => format!("{} {} {} {} {} {} {}",
                hex(&$lane::storage_key()), $lane::sets_max(), $lane::import_max(),
                $lane::name_max(), $lane::record_max(), hex(&$lane::default_ko()), hex(&$lane::default_en())),
            "clean" => {
                let name = text(&mut $input);
                hex(timed($repeats, || $lane::clean_set_name(black_box(&name))).as_utf8())
            }
            "legacy" => {
                let name = text(&mut $input);
                timed($repeats, || $lane::legacy_auto(black_box(&name))).to_string()
            }
            "identity" => {
                let id = text(&mut $input);
                let copy = int(&mut $input) != 0;
                let name = text(&mut $input);
                let layout_ok = int(&mut $input) != 0;
                let auto = int(&mut $input);
                let root = int(&mut $input);
                let kind = column(&mut $input, int);
                let left = column(&mut $input, int);
                let right = column(&mut $input, int);
                let dir = column(&mut $input, text);
                let size = column(&mut $input, text);
                let leaf = column(&mut $input, text);
                timed($repeats, || $lane::set_identity(black_box(&id), copy, &name, layout_ok,
                    auto, &kind, &left, &right, &dir, &size, &leaf, root))
                    .map_or_else(|| "none".into(), |key| hex(&key))
            }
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
            _ => panic!("unknown lane: {}", lane),
        };
        assert!(input.next().is_none());
        println!("{result}");
    }
}
