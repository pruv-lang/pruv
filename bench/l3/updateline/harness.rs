#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

#[cfg(pruv)]
use std::{hint::black_box, time::Instant};

#[derive(Clone, Copy)]
enum Lane {
    Hand,
    #[cfg(pruv)]
    Pruv,
}

// Serialize structs inside each lane so both nominal types stay local to their modules.
macro_rules! dispatch {
    ($lane:expr, $module:ident => $body:expr) => {{
        match $lane {
            Lane::Hand => { use hand as $module; $body }
            #[cfg(pruv)]
            Lane::Pruv => { use sol as $module; $body }
        }
    }};
}

fn decode(word: &str) -> String {
    let hex = &word[1..];
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

trait QuoteBytes {
    fn quote_bytes(&self) -> &[u8];
}

impl QuoteBytes for String {
    fn quote_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl QuoteBytes for sol::pruv_owned::PruvOwned<u8> {
    fn quote_bytes(&self) -> &[u8] { self.as_slice() }
}

fn encode(value: &impl QuoteBytes) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for byte in value.quote_bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn case(input: &str, lane: Lane) -> String {
    let w: Vec<_> = input.split_whitespace().collect();
    let n = |i: usize| w[i].parse::<i64>().unwrap();
    let b = |i| n(i) != 0;
    dispatch!(lane, m => match w[0] {
        "A" => {
            let ago = m::ago_unit(n(1));
            format!("{},{}", ago.unit, ago.count)
        }
        "R" => m::result_line(n(1), b(2), b(3), b(4)).to_string(),
        "L" => {
            let line = m::update_line(n(1), n(2), b(3), n(4), b(5), b(6), b(7), b(8),
                b(9), n(10), n(11), b(12), b(13));
            let line = m::with_restarting(line, b(14));
            format!("{},{},{},{},{},{}", line.text, line.tone, line.button, line.label, line.bar, line.percent)
        }
        "P" => m::percent(n(1), n(2)).to_string(),
        "Q" => encode(&m::shell_quote(&decode(w[1]))),
        "B" => m::base_name_start(&decode(w[1])).to_string(),
        _ => panic!("Unknown case {input}"),
    })
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    let text = "Lair 릴리스 / 'update' 🦀.deb ".repeat(128);
    for cell in ["update_line tiny", "shell_quote M"] {
        let iterations = if cell == "shell_quote M" { 2_000 } else { 100_000 };
        let sample = |lane| {
            let start = Instant::now();
            let mut sum = 0;
            for i in 0..iterations {
                let i = black_box(i);
                sum += dispatch!(lane, m => if cell == "shell_quote M" {
                    black_box(m::shell_quote(black_box(text.as_str()))).len() as i64
                } else {
                    black_box(m::update_line(i % 9, 0, i % 2 == 0, i % 3, true, false, false,
                        false, true, 100, i % 101, i % 2 == 0, false)).text
                });
            }
            (start.elapsed().as_nanos(), sum)
        };
        let (mut hand, mut pruv) = (Vec::new(), Vec::new());
        for round in 0..rounds {
            let (h, p) = if round % 2 == 0 {
                (sample(Lane::Hand), sample(Lane::Pruv))
            } else {
                let p = sample(Lane::Pruv);
                (sample(Lane::Hand), p)
            };
            assert_eq!(h.1, p.1);
            hand.push(h.0);
            pruv.push(p.0);
        }
        hand.sort_unstable();
        pruv.sort_unstable();
        let h = hand[rounds / 2];
        let p = pruv[rounds / 2];
        println!("{cell}: hand {h} ns, Pruv {p} ns / {iterations} calls, {:.3}x", p as f64 / h as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = case(line, Lane::Hand);
        #[cfg(pruv)]
        println!("{hand}|{}", case(line, Lane::Pruv));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
