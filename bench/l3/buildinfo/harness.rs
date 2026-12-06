#[path = "hand/buildinfo.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    let bytes = (0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! decide {
    ($lane:ident, $line:expr) => {{
        let mut words = $line.split_whitespace();
        let kind = words.next().unwrap();
        let mut next = || words.next().unwrap();
        let answer = match kind {
            "root" => $lane::root_verdict(&decode(next()), &decode(next())),
            "build" | "abi" => $lane::build_verdict(
                next().parse().unwrap(), next().parse().unwrap(), next().parse().unwrap(),
            ),
            "install" => $lane::install_split(&decode(next())),
            "current" => $lane::current_target(&decode(next())),
            _ => panic!("unknown entry {kind}"),
        };
        assert!(words.next().is_none());
        answer
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    let data = std::fs::read_to_string(&args[2]).unwrap();
    for line in data.lines() {
        let answer = match args[1].as_str() {
            "hand" => decide!(hand, line),
            #[cfg(not(hand_only))]
            "pruv" => decide!(pruv, line),
            _ => panic!("unknown lane {}", args[1]),
        };
        println!("{answer}");
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    fn time(n: usize, mut decide: impl FnMut(usize) -> i64) -> (f64, i64) {
        let start = Instant::now();
        let mut sum = 0;
        for i in 0..n {
            sum += black_box(decide(black_box(i)));
        }
        (start.elapsed().as_secs_f64(), black_box(sum))
    }

    macro_rules! cell {
        ($name:expr, $n:expr, |$lane:ident, $i:ident| $body:expr) => {{
            for round in 0..rounds {
                let hand = |$i: usize| { use crate::hand as $lane; $body };
                let pruv = |$i: usize| { use crate::pruv as $lane; $body };
                let ((h, hs), (p, ps)) = if round % 2 == 0 {
                    let h = time($n, hand);
                    (h, time($n, pruv))
                } else {
                    let p = time($n, pruv);
                    (time($n, hand), p)
                };
                assert_eq!(hs, ps);
                println!("{} round {}: hand {:.6}s Pruv {:.6}s {:.2}x", $name, round + 1, h, p, p/h);
            }
        }};
    }

    let fields: Vec<_> = (0..100_000).map(|i| {
        let edges = [i64::MIN, -1, 0, 1, i64::MAX];
        ((i % 3) as i64, edges[(i / 3) % 5], edges[(i / 15) % 5])
    }).collect();
    let long = "판😀".repeat(2048);
    let targets = [format!("///versions//{long}//"), format!("versions/{long}/extra")];
    let roots = [format!("/설치//versions/{long}//"), format!("/설치/versionS/{long}")];
    cell!("build_verdict M", fields.len(), |lane, i| {
        let (flags, release, store) = fields[i];
        lane::build_verdict(flags, release, store)
    });
    cell!("current_target L", 2000, |lane, i| lane::current_target(targets[i % 2].as_str()));
    cell!("install_split L", 2000, |lane, i| lane::install_split(roots[i % 2].as_str()));
    cell!("root_verdict tiny", 2_000_000, |lane, i| {
        lane::root_verdict(["dist", "Dist"][i % 2], black_box("app"))
    });
}
