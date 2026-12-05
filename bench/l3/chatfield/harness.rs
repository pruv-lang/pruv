#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

#[cfg(not(hand_only))]
use std::hint::black_box;
use std::io::{self, BufRead};
#[cfg(not(hand_only))]
use std::time::Instant;

fn decode(value: &str) -> String {
    let bytes = (1..value.len()).step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

trait TextBytes {
    fn bytes_ref(&self) -> &[u8];
}
impl TextBytes for String {
    fn bytes_ref(&self) -> &[u8] { self.as_bytes() }
}
#[cfg(llvm)]
impl TextBytes for pruv::pruv_owned::PruvOwned<u8> {
    fn bytes_ref(&self) -> &[u8] { self.as_slice() }
}

fn encode(value: &impl TextBytes) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in value.bytes_ref() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn flat(value: &[i64]) -> String {
    let fields: Vec<_> = value.iter().map(i64::to_string).collect();
    format!("v{}", fields.join(","))
}

fn vector<T>(value: &str, parse: impl Fn(&str) -> T) -> Vec<T> {
    if value == "v" { Vec::new() } else { value[1..].split(',').map(parse).collect() }
}

trait Numbers {
    fn from_vec(value: Vec<i64>) -> Self;
}
impl Numbers for Vec<i64> {
    fn from_vec(value: Vec<i64>) -> Self { value }
}
#[cfg(llvm)]
impl Numbers for pruv::pruv_owned::PruvOwned<i64> {
    fn from_vec(value: Vec<i64>) -> Self { Self::from_slice(&value) }
}

#[cfg(llvm)]
fn port_numbers(value: &Vec<i64>) -> pruv::pruv_owned::PruvOwned<i64> {
    pruv::pruv_owned::PruvOwned::from_slice(value)
}
#[cfg(all(not(llvm), not(hand_only)))]
fn port_numbers(value: &Vec<i64>) -> &Vec<i64> { value }

struct Input<'a>(std::str::Split<'a, char>);
impl Input<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> i64 { self.token().parse().unwrap() }
    fn text(&mut self) -> String { decode(self.token()) }
    fn numbers<T: Numbers>(&mut self) -> T { T::from_vec(vector(self.token(), |s| s.parse().unwrap())) }
    fn texts(&mut self) -> Vec<String> { vector(self.token(), decode) }
}

macro_rules! run_case {
    ($m:ident, $line:expr) => {{
        let mut input = Input($line.split('\t'));
        match input.token() {
            "same" => {
                let (a_start, a_end, a_n, a_id, a_title) =
                    (input.numbers(), input.numbers(), input.numbers(), input.texts(), input.texts());
                let (b_start, b_end, b_n, b_id, b_title) =
                    (input.numbers(), input.numbers(), input.numbers(), input.texts(), input.texts());
                u8::from($m::same_spans(&a_start, &a_end, &a_n, &a_id, &a_title,
                    &b_start, &b_end, &b_n, &b_id, &b_title)).to_string()
            }
            "pick" => $m::pick_number(&input.numbers()).to_string(),
            "title" => encode(&$m::visible_title(&input.text())),
            "numbers" => {
                let (kinds, texts, ids, used, known_n, known_id, known_title) =
                    (input.numbers(), input.texts(), input.texts(), input.numbers(),
                        input.numbers(), input.texts(), input.texts());
                flat($m::visible_numbers(&kinds, &texts, &ids, &used, &known_n, &known_id, &known_title).as_slice())
            }
            "value" => encode(&$m::visible_value(&input.numbers(), &input.texts(), &input.texts())),
            "spans" => flat($m::visible_spans(&input.numbers(), &input.texts(), &input.texts()).as_slice()),
            "shift" => flat($m::shift_plan(&input.numbers(), &input.numbers(),
                input.number(), input.number(), input.number()).as_slice()),
            "compare" => {
                let r = $m::compare_region(&input.text(), &input.text());
                flat(&[r.a, r.b, r.ins])
            }
            op => panic!("unknown operation {op}"),
        }
    }};
}

#[cfg(not(hand_only))]
fn time<T>(calls: usize, f: impl Fn() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..calls { black_box(f()); }
    start.elapsed().as_nanos()
}

#[cfg(not(hand_only))]
fn perf(cell: &str, rounds: usize) {
    macro_rules! measure {
        ($calls:expr, $fn:ident($($hand:expr),*), ($($port:expr),*)) => {{
            let mut hand = Vec::new();
            let mut pruv = Vec::new();
            for i in 0..rounds {
                let baseline = || time($calls, || hand::$fn($(black_box($hand)),*));
                let port = || time($calls, || pruv::$fn($(black_box($port)),*));
                let (h, p) = if i % 2 == 0 { (baseline(), port()) }
                    else { let p = port(); (baseline(), p) };
                hand.push(h);
                pruv.push(p);
            }
            hand.sort_unstable();
            pruv.sort_unstable();
            let (h, p) = (hand[rounds / 2], pruv[rounds / 2]);
            println!("{cell} {}: hand {h} ns, Pruv {p} ns, {:.2}x ({} calls)", stringify!($fn), p as f64 / h as f64, $calls);
        }};
    }
    match cell {
        "pick-M" => {
            let used: Vec<i64> = (1..=4096).collect();
            let port = port_numbers(&used);
            measure!(100, pick_number(&used), (&port));
        }
        "shift-L" => {
            let starts: Vec<i64> = (0..100_000).map(|i| 3 * i).collect();
            let ends = starts.iter().map(|i| i + 2).collect();
            let (ps, pe) = (port_numbers(&starts), port_numbers(&ends));
            measure!(25, shift_plan(&starts, &ends, 100_000, 200_000, 13), (&ps, &pe, 100_000, 200_000, 13));
        }
        "compare-L" => {
            let head = "é😀한".repeat(25_000);
            let tail = "한😀é".repeat(25_000);
            let p = format!("{head}😀a{tail}");
            let v = format!("{head}😁b{tail}");
            measure!(25, compare_region(p.as_str(), v.as_str()), (p.as_str(), v.as_str()));
        }
        "visible-M" => {
            let kinds: Vec<i64> = (0..2048).map(|i| i % 2).collect();
            let texts = kinds.iter().map(|_| "text é😀한".into()).collect();
            let labels = (0..1024).map(|i| format!("👍[{i}]")).collect();
            let pk = port_numbers(&kinds);
            measure!(100, visible_value(&kinds, &texts, &labels), (&pk, &texts, &labels));
            measure!(100, visible_spans(&kinds, &texts, &labels), (&pk, &texts, &labels));
        }
        _ => panic!("unknown cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(&args[2], args[3].parse().unwrap());
        return;
    }
    assert_eq!(args[1], "cases");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let expected = run_case!(hand, line);
        #[cfg(hand_only)]
        println!("{expected}");
        #[cfg(not(hand_only))]
        println!("{expected}\t{}", run_case!(pruv, line));
    }
}
