#[path = "@HAND@"]
mod hand;
#[cfg(port_lane)]
#[path = "@PORT@"]
mod port;

use std::io::{self, BufRead};

struct Input {
    available: f64,
    widths: Vec<f64>,
}

fn decode(value: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(value, 16).unwrap())
}

fn read_input(line: &str) -> Input {
    let mut fields = line.split_whitespace();
    Input {
        available: decode(fields.next().unwrap()),
        widths: fields.map(decode).collect(),
    }
}

fn hand_call(input: &Input) -> u8 {
    u8::from(hand::fits(&input.widths, input.available))
}

#[cfg(port_lane)]
fn port_call(input: &Input) -> u8 {
    u8::from(port::fits(&input.widths, input.available))
}

fn compare(cases: &[Input], call: impl Fn(&Input) -> u8) {
    for case in cases {
        println!("{}", call(case));
    }
}

fn main() {
    let cases: Vec<Input> = io::stdin().lock().lines()
        .map(|line| read_input(&line.unwrap())).collect();
    match std::env::args().nth(1).as_deref() {
        Some("hand") => compare(&cases, hand_call),
        #[cfg(port_lane)]
        Some("port") => compare(&cases, port_call),
        _ => panic!("expected hand or port"),
    }
}
