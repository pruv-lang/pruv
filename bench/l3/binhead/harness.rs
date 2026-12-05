#[path = "hand/binhead.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "solution.rs"]
mod solution;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

struct Case {
    bytes: Vec<u8>,
    wants: Option<u8>,
}

impl Case {
    fn parse(line: &str) -> Self {
        let mut tokens = line.split_ascii_whitespace();
        let wants = match tokens.next().unwrap() {
            "zip" => Some(tokens.next().unwrap().parse().unwrap()),
            "image" => None,
            other => panic!("unknown operation {other}"),
        };
        let hex = tokens.next().unwrap();
        assert!(tokens.next().is_none());
        let bytes = if hex == "-" {
            Vec::new()
        } else {
            assert_eq!(hex.len() % 2, 0);
            (0..hex.len()).step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect()
        };
        Self { bytes, wants }
    }
}

enum Output {
    Zip([i64; 9]),
    Image([i64; 3]),
}

impl Output {
    fn fields(&self) -> &[i64] {
        match self {
            Self::Zip(fields) => fields,
            Self::Image(fields) => fields,
        }
    }
}

macro_rules! lane {
    ($name:ident, $port:ident) => {
        fn $name(case: &Case) -> Output {
            if let Some(mask) = case.wants {
                let zip = $port::zip64_extra(
                    &case.bytes, mask & 1 != 0, mask & 2 != 0, mask & 4 != 0, mask & 8 != 0,
                );
                Output::Zip([
                    zip.status, i64::from(zip.has_size), zip.size,
                    i64::from(zip.has_csize), zip.csize, i64::from(zip.has_offset), zip.offset,
                    i64::from(zip.has_disk), zip.disk,
                ])
            } else {
                let size = $port::read_size(&case.bytes);
                Output::Image([i64::from(size.found), size.width, size.height])
            }
        }
    };
}

lane!(hand_case, hand);
#[cfg(not(hand_only))]
lane!(pruv_case, solution);

fn main() {
    let mut args = std::env::args().skip(1);
    let invoke = match args.next().as_deref() {
        Some("hand") => hand_case,
        #[cfg(not(hand_only))]
        Some("pruv") => pruv_case,
        _ => panic!("expected hand or pruv"),
    };
    let mut lines = io::stdin().lock().lines().map(Result::unwrap);
    if let Some(count) = args.next() {
        let count: u64 = count.parse().unwrap();
        assert!(count > 0);
        let case = Case::parse(&lines.next().unwrap());
        assert!(lines.next().is_none());
        let start = Instant::now();
        let mut checksum = 0u64;
        for _ in 0..count {
            let output = black_box(invoke(black_box(&case)));
            for &field in output.fields() {
                checksum = checksum.wrapping_mul(1099511628211) ^ field as u64;
            }
        }
        eprintln!("{}", start.elapsed().as_nanos() as f64 / count as f64);
        println!("{}", black_box(checksum));
    } else {
        for line in lines {
            let output = invoke(&Case::parse(&line));
            let mut fields = output.fields().iter();
            print!("{}", fields.next().unwrap());
            for field in fields {
                print!(" {field}");
            }
            println!();
        }
    }
}
