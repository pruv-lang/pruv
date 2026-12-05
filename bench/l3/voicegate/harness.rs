#[path = "@HAND@"]
mod hand;
@SOLUTION@
// An inout record is `sol::Gate` on rs/rust and `sol::pruv_elements::Gate` on rs/llvm, while `new_gate` returns
// `sol::Gate` on both (SPEC R-6p-15 bindings), so run.py fills @SOLGATE@ and both lanes copy the two fields.
type SolGate = @SOLGATE@;

use std::hint::black_box;
use std::time::Instant;

trait FromParts {
    fn from_parts(at: usize, count: i64) -> Self;
}
impl FromParts for hand::Gate {
    fn from_parts(at: usize, count: i64) -> Self {
        Self { at, count }
    }
}
@FROMSOL@

fn bits(s: &str) -> Vec<bool> {
    s.bytes().map(|b| b == b'1').collect()
}

fn cases(path: &str) {
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let (op, text) = line.split_once('|').unwrap();
        let mut answer = Vec::new();
        match op {
            "S" => {
                let new = sol::new_gate();
                let mut g = SolGate { at: new.at, count: new.count };
                let mut spoken = sol::new_ring();
                for c in text.chars() {
                    let head = if c == 'R' {
                        sol::reset(&mut g, &mut spoken[..]);
                        "-".to_string()
                    } else {
                        (sol::feed(&mut g, &mut spoken[..], c == '1') as u8).to_string()
                    };
                    let ring: String = spoken.iter().map(|v| v.to_string()).collect();
                    answer.push(format!("{head},{},{},{ring}", g.at, g.count));
                }
            }
            "W" => {
                for v in sol::run(&bits(text)).as_slice() {
                    answer.push(v.to_string());
                }
            }
            _ => panic!("Invalid case {line}"),
        }
        println!("{}", answer.join(" "));
    }
}

// smoke: `feed M` calls the entry once per frame on a long-lived gate; `run L` is one call over the whole signal.
fn smoke(rounds: usize) {
    let n = 1_000_000;
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let frames: Vec<bool> = (0..n)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % 100 < 55
        })
        .collect();

    macro_rules! lane {
        ($implementation:ident, $gate:ty) => {{
            let new = $implementation::new_gate();
            let mut g = <$gate>::from_parts(new.at, new.count);
            let mut spoken = $implementation::new_ring();
            let start = Instant::now();
            let mut hits: i64 = 0;
            for &v in black_box(&frames).iter() {
                hits += black_box($implementation::feed(&mut g, &mut spoken[..], black_box(v))) as i64;
            }
            let feed_ns = start.elapsed().as_nanos();
            let start = Instant::now();
            let out = black_box($implementation::run(black_box(&frames)));
            let run_ns = start.elapsed().as_nanos();
            let sum = out.as_slice().iter().fold(0_i64, |s, &v| s.wrapping_mul(31).wrapping_add(v));
            ([feed_ns, run_ns], [hits, sum])
        }};
    }

    for round in 0..rounds {
        let ((hand_ns, hand_sum), (pruv_ns, pruv_sum)) = if round % 2 == 0 {
            (lane!(hand, hand::Gate), lane!(sol, SolGate))
        } else {
            let pruv = lane!(sol, SolGate);
            (lane!(hand, hand::Gate), pruv)
        };
        assert_eq!(hand_sum, pruv_sum);
        for (i, name) in ["feed M", "run L"].iter().enumerate() {
            println!("round {} {name} hand={} ns Pruv={} ns ratio={:.3} checksum={}",
                round + 1, hand_ns[i], pruv_ns[i], pruv_ns[i] as f64 / hand_ns[i] as f64, hand_sum[i]);
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "smoke" => smoke(args[2].parse().unwrap()),
        mode => panic!("Unknown mode {mode}"),
    }
}
