#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

use std::hint::black_box;
use std::time::Instant;

trait Text {
    fn bytes(&self) -> &[u8];
}

impl Text for String {
    fn bytes(&self) -> &[u8] { self.as_bytes() }
}

@OUTIMPL@

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn number(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() == 1
    }

    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
}

fn hex(value: &impl Text) -> String {
    value.bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

macro_rules! cases {
    ($lane:ident, $input:expr) => {
        for line in $input.lines() {
            let mut wire = Wire(line.split_whitespace());
            match wire.0.next().unwrap() {
                "files" => {
                    let n = wire.number();
                    let attachments: Vec<_> = (0..n).map(|_| wire.number()).collect();
                    let results: Vec<_> = (0..n).map(|_| wire.number()).collect();
                    println!("{}", $lane::has_files(&attachments, &results));
                }
                "key" => {
                    let value = $lane::item_key(wire.flag(), &wire.string(), &wire.string(),
                        &wire.string(), &wire.string(), &wire.string(), &wire.string());
                    println!("{:?}", hex(&value));
                }
                "broken" => println!("{}", $lane::broken_code(wire.flag(), wire.flag())),
                "item" => {
                    let via = wire.number();
                    let change = wire.number();
                    let result = wire.flag();
                    let reference = wire.flag();
                    let changed = wire.flag();
                    let unused = wire.flag();
                    let loose = wire.flag();
                    let steer = wire.flag();
                    let turn = wire.flag();
                    let origin = $lane::origin_codes(via, !result, reference, changed, change);
                    let jump = $lane::steer_jump_applies(unused, via, steer, turn);
                    let context = $lane::context_code(unused, loose, result);
                    let follow = $lane::show_follow_up(unused, result, reference);
                    let target = $lane::target_code(via, result, turn, loose);
                    println!("[{origin},{jump},{context},{follow},{target}]");
                }
                "thumb" => println!("{}", $lane::wants_thumb(wire.flag(), wire.flag(), &wire.string())),
                "types" => {
                    let name = wire.string();
                    println!("[{:?},{:?}]", hex(&$lane::file_ext(&name)), hex(&$lane::file_kind(&name)));
                }
                op => panic!("unknown operation {op}"),
            }
        }
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let attachments = vec![0; 100_000];
    let results = vec![0; 100_000];
    macro_rules! key {
        ($lane:ident) => {{
            let mut total = 0;
            for _ in 0..100_000 {
                let (session, turn, kind, attachment, path) =
                    black_box(("session-42", "turn-12", "attachment", "a123", "/회의/notes.pdf"));
                let value = $lane::item_key(false, "", session, turn, kind, attachment, path);
                total += black_box(value.bytes()).len();
            }
            total
        }};
    }
    macro_rules! scan {
        ($lane:ident) => {
            $lane::has_files(black_box(&attachments), black_box(&results)) as usize
        };
    }
    let cells: [(&str, [ &dyn Fn() -> usize; 2]); 2] = [
        ("item_key M", [&|| key!(hand), &|| key!(pruv)]),
        ("has_files L", [&|| scan!(hand), &|| scan!(pruv)]),
    ];
    for (name, lanes) in cells {
        let expected = lanes[0]();
        assert_eq!(lanes[1](), expected, "{name} warmup");
        let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        for round in 0..rounds {
            for offset in 0..2 {
                let lane = (round + offset) % 2;
                let start = Instant::now();
                let check = black_box(lanes[lane]());
                times[lane].push(start.elapsed().as_nanos());
                assert_eq!(check, expected, "{name} checksum");
            }
        }
        let [hand, pruv] = times.map(|mut series| {
            series.sort_unstable();
            series[rounds / 2]
        });
        println!("{name}: median pruv {pruv} ns, hand {hand} ns, ratio {:.3}",
            pruv as f64 / hand.max(1) as f64);
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" => cases!(hand, std::fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "pruv" => cases!(pruv, std::fs::read_to_string(&args[2]).unwrap()),
        #[cfg(not(hand_only))]
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: hand|pruv <cases> | perf <rounds>"),
    }
}
