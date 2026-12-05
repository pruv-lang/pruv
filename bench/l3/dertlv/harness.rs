#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::time::{Duration, Instant};

fn cells(values: &[i64]) -> String {
    if values.is_empty() { return "-".into(); }
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

macro_rules! answer {
    ($m:ident, $op:expr, $buf:expr, $a:expr, $b:expr, $c:expr) => {
        match $op {
            "read" => $m::read_tlv($buf, $a as _)
                .map(|t| format!("{},{},{},{}", t.tag, t.start, t.end, t.next)),
            "children" => $m::children($buf, $a as _, $b as _).map(|values| cells(values.as_slice())),
            "tag" => {
                let code = $m::expect_tag($a != 0, $b, $c);
                if code == 0 { Ok("0".into()) } else { Err(code) }
            }
            "oid" => $m::oid_string($buf, $a as _, $b as _),
            "int" => Ok($m::int_value($buf, $a as _, $b as _).to_string()),
            _ => panic!("unknown case operation"),
        }.unwrap_or_else(|code| format!("E{code}"))
    };
}

fn cases(path: &str) {
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let mut words = line.split_whitespace();
        let op = words.next().unwrap();
        let hex = words.next().unwrap();
        let buf: Vec<u8> = if hex == "-" { Vec::new() } else {
            (0..hex.len()).step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
        };
        let mut number = || words.next().map_or(0, |word| word.parse::<i64>().unwrap());
        let (a, b, c) = (number(), number(), number());
        let rust = answer!(hand, op, &buf, a, b, c);
        #[cfg(hand_only)]
        println!("{rust}");
        #[cfg(not(hand_only))]
        println!("{rust}\t{}", answer!(sol, op, &buf, a, b, c));
    }
}

#[cfg(not(hand_only))]
fn timed(iterations: usize, mut call: impl FnMut() -> u64) -> (Duration, u64) {
    let start = Instant::now();
    let mut checksum = 0u64;
    for _ in 0..iterations {
        checksum = checksum.wrapping_add(black_box(call()));
    }
    (start.elapsed(), checksum)
}

#[cfg(not(hand_only))]
fn paired(name: &str, rounds: usize, iterations: usize,
          mut hand: impl FnMut() -> u64, mut pruv: impl FnMut() -> u64) {
    let mut hand_times = Vec::new();
    let mut pruv_times = Vec::new();
    let mut checksum = None;
    for round in 0..rounds {
        let ((ht, hc), (pt, pc)) = if round % 2 == 0 {
            (timed(iterations, &mut hand), timed(iterations, &mut pruv))
        } else {
            let p = timed(iterations, &mut pruv);
            (timed(iterations, &mut hand), p)
        };
        assert_eq!(hc, pc, "{name} round {round}");
        assert_eq!(*checksum.get_or_insert(hc), hc);
        hand_times.push(ht);
        pruv_times.push(pt);
    }
    let median = |times: &mut [Duration]| {
        times.sort_unstable();
        let mid = times.len() / 2;
        (times[mid].as_secs_f64() + times[(times.len() - 1) / 2].as_secs_f64()) / 2.0
    };
    let h = median(&mut hand_times);
    let p = median(&mut pruv_times);
    println!("{name}: Pruv/hand {:.3} ({:.3}/{:.3} ms), checksum {}",
             p / h, p * 1000.0, h * 1000.0, checksum.unwrap());
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let list = [4, 1, 7, 5, 0].repeat(120_000);
    let mut oid = vec![42];
    oid.extend([0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x09].repeat(128));
    let mut long = vec![4, 0x84, 0, 0, 0x10, 0];
    long.resize(4102, 0);
    macro_rules! child {
        ($m:ident) => {{
            let rows = black_box($m::children(black_box(list.as_slice()),
                black_box(0), black_box(list.len() as _)).unwrap());
            let rows = rows.as_slice();
            rows.len() as u64 + rows[0] as u64 + *rows.last().unwrap() as u64
        }};
    }
    macro_rules! dotted {
        ($m:ident) => {{
            let out = black_box($m::oid_string(black_box(oid.as_slice()),
                black_box(0), black_box(oid.len() as _)).unwrap());
            out.len() as u64 + u64::from(out.as_bytes()[out.len() - 1])
        }};
    }
    macro_rules! tlv {
        ($m:ident) => {{
            let t = black_box($m::read_tlv(black_box(long.as_slice()), black_box(0)).unwrap());
            u64::from(t.tag as u8) + t.start as u64 + t.end as u64 + t.next as u64
        }};
    }
    paired("children_plan L", rounds, 8, || child!(hand), || child!(sol));
    paired("oid_string M", rounds, 2_000, || dotted!(hand), || dotted!(sol));
    paired("read_tlv M", rounds, 1_000_000, || tlv!(hand), || tlv!(sol));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("unknown harness mode"),
    }
}
