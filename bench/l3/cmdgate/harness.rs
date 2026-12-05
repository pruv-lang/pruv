#![allow(dead_code)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::hint::black_box;
use std::time::Instant;

trait Text { fn text(&self) -> &[u8]; }
impl Text for String { fn text(&self) -> &[u8] { self.as_bytes() } }
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    if h == "-" {
        return String::new();
    }
    let bytes = (0..h.len()).step_by(2)
        .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn list(codes: &[i64]) -> String {
    if codes.is_empty() {
        return "-".into();
    }
    codes.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn case(line: &str) {
    let words: Vec<_> = line.split_ascii_whitespace().collect();
    let flag = |k: usize| words[k] == "1";
    let index = || words[1].parse::<i64>().unwrap();
    macro_rules! evaluate {
        ($lane:ident) => {
            match words[0] {
                "T" => {
                    let id = $lane::command_id(index());
                    let bytes = id.text();
                    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                    let k = $lane::command_index(std::str::from_utf8(bytes).unwrap());
                    format!("{hex}|{k}")
                }
                "U" => u8::from($lane::command_usable(index(), flag(2), flag(3))).to_string(),
                "W" => u8::from($lane::needs_workspace(index())).to_string(),
                "A" => list($lane::usable_commands(flag(1), flag(2)).codes()),
                "E" => $lane::engine_name_code(&unhex(words[1])).to_string(),
                "O" => $lane::origin_code(&unhex(words[1])).to_string(),
                "B" => u8::from($lane::install_busy(flag(1), &unhex(words[2]), &unhex(words[3]))).to_string(),
                op => panic!("unknown case {op}"),
            }
        };
    }
    println!("{}\t{}", evaluate!(hand), evaluate!(sol));
}

fn perf(rounds: usize, cell: &str) {
    let sweeps = match cell {
        "M" => 16,
        "L" => 256,
        _ => panic!("unknown perf cell"),
    };
    let names = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini",
                 "copilot", "cursor", "none", "lair", "toString", "Codex", "codex\0", ""];
    macro_rules! measure {
        ($lane:ident, $op:expr) => {{
            let mut sum = 0i64;
            for k in 0..sweeps {
                let (web, remote) = black_box((k % 2 != 0, k % 4 >= 2));
                match $op {
                    "usable_commands" => {
                        let result = $lane::usable_commands(web, remote);
                        sum += black_box(result.codes()).iter().map(|i| i + 1).sum::<i64>();
                    }
                    "needs_workspace" => {
                        for i in 0..hand::command_count() {
                            sum += $lane::needs_workspace(black_box(i)) as i64;
                        }
                    }
                    "command_usable" => {
                        for i in 0..hand::command_count() {
                            sum += $lane::command_usable(black_box(i), web, remote) as i64;
                        }
                    }
                    "origin_code" => {
                        for i in 0..182 {
                            sum += $lane::origin_code(black_box(names[i % names.len()]));
                        }
                    }
                    _ => unreachable!(),
                }
            }
            black_box(sum)
        }};
    }
    for op in ["usable_commands", "needs_workspace", "command_usable", "origin_code"] {
        assert_eq!(measure!(hand, op), measure!(sol, op), "{op} checksum");
        let mut times = [Vec::new(), Vec::new()];
        for r in 0..rounds {
            for offset in 0..2 {
                let lane = (r + offset) % 2;
                let start = Instant::now();
                if lane == 0 {
                    measure!(hand, op);
                } else {
                    measure!(sol, op);
                }
                times[lane].push(start.elapsed().as_nanos());
            }
        }
        for lane in &mut times {
            lane.sort_unstable();
        }
        let hand = times[0][rounds / 2];
        let pruv = times[1][rounds / 2];
        println!("{op:<16} {cell} hand {hand:>10} ns  Pruv {pruv:>10} ns  ratio {:.3}",
                 pruv as f64 / hand.max(1) as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                case(line);
            }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
