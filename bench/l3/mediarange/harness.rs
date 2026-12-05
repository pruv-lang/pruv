#[path = "hand/mediarange.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

enum Input {
    Range { header: String, present: bool, size: i64 },
    Container { bytes: Vec<u8>, media: i64 },
}

fn decode(hex: &str) -> Vec<u8> {
    if hex == "-" { return Vec::new(); }
    assert_eq!(hex.len() % 2, 0);
    (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn parse(line: &str) -> Input {
    let mut fields = line.split_ascii_whitespace();
    let input = match fields.next().unwrap() {
        "range" => Input::Range {
            present: fields.next().unwrap() == "1",
            size: fields.next().unwrap().parse().unwrap(),
            header: String::from_utf8(decode(fields.next().unwrap())).unwrap(),
        },
        "container" => Input::Container {
            media: fields.next().unwrap().parse().unwrap(),
            bytes: decode(fields.next().unwrap()),
        },
        other => panic!("unknown operation {other}"),
    };
    assert!(fields.next().is_none());
    input
}

enum Output {
    Range([i64; 4]),
    Container(i64),
}

impl Output {
    fn fold(&self, sum: u64) -> u64 {
        let fields = match self {
            Self::Range(fields) => fields.as_slice(),
            Self::Container(code) => std::slice::from_ref(code),
        };
        fields.iter().fold(sum, |sum, &value| sum.wrapping_mul(1099511628211) ^ value as u64)
    }

    fn print(self) {
        match self {
            Self::Range([ok, start, end, partial]) => println!("{ok} {start} {end} {partial}"),
            Self::Container(code) => println!("{code}"),
        }
    }
}

macro_rules! lane {
    ($name:ident, $implementation:ident) => {
        fn $name(input: &Input) -> Output {
            match input {
                Input::Range { header, present, size } => {
                    let range = $implementation::byte_range(header.as_str(), *present, *size);
                    Output::Range([i64::from(range.ok), range.start, range.end, i64::from(range.partial)])
                }
                Input::Container { bytes, media } => {
                    Output::Container($implementation::container_type(bytes.as_slice(), *media))
                }
            }
        }
    };
}
lane!(hand_case, hand);
#[cfg(not(hand_only))]
lane!(pruv_case, solution);

fn main() {
    let mut args = std::env::args().skip(1);
    let call = match args.next().as_deref() {
        Some("hand") => hand_case,
        #[cfg(not(hand_only))]
        Some("pruv") => pruv_case,
        _ => panic!("expected a lane"),
    };
    let repeats = args.next().map(|value| value.parse::<u64>().unwrap());
    let mut lines = io::stdin().lock().lines().map(Result::unwrap);
    if let Some(repeats) = repeats {
        assert!(repeats > 0);
        let input = parse(&lines.next().unwrap());
        assert!(lines.next().is_none());
        let mut checksum = 0;
        let start = Instant::now();
        for _ in 0..repeats {
            let output = black_box(call(black_box(&input)));
            checksum = output.fold(checksum);
        }
        eprintln!("{}", start.elapsed().as_nanos() as f64 / repeats as f64);
        println!("{}", black_box(checksum));
    } else {
        for line in lines {
            call(&parse(&line)).print();
        }
    }
}
