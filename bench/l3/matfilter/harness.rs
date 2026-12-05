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
                "filter" => {
                    let query = wire.string();
                    let kind = wire.number();
                    let base = $lane::base_filter();
                    let search = $lane::search_filter_codes(kind);
                    println!("[[{},{},{}],[{},{},{}],{},{:?}]", base.source, base.kind, base.hide_broken,
                        search.source, search.kind, search.hide_broken, $lane::filtering(&query, kind),
                        hex(&$lane::search_key(&query, kind)));
                }
                "types" => {
                    let name = wire.string();
                    println!("[{:?},{:?}]", hex(&$lane::file_ext(&name)), hex(&$lane::file_kind(&name)));
                }
                "kind" => println!("{}", $lane::kind_matches(wire.number(), wire.number(), &wire.string())),
                "visible" => {
                    let query = wire.string();
                    let kind = wire.number();
                    let current = wire.flag();
                    let n = wire.number();
                    let names: Vec<_> = (0..n).map(|_| wire.string()).collect();
                    let item_kinds: Vec<_> = (0..n).map(|_| wire.number()).collect();
                    let indexes = $lane::visible_indexes(&names, &item_kinds, &query, kind, current);
                    println!("{:?}", indexes.as_slice());
                }
                "bucket" => println!("{}", $lane::bucket_of(wire.number(), wire.flag())),
                "last" => {
                    let (last, filtering, group, active) = (wire.flag(), wire.flag(), wire.flag(), wire.flag());
                    println!("[{},{}]", $lane::placeholder_needed(last, filtering, group, active),
                        $lane::last_fields_applied(last, filtering, group, active));
                }
                "shown" => println!("{}", $lane::group_shown(wire.number(), wire.number())),
                "problem" => println!("{}", $lane::problem_code(wire.number(), wire.flag(), wire.flag(),
                    wire.number(), wire.flag(), wire.flag(), &wire.string(), wire.flag(), wire.number())),
                "relative" => println!("{:?}", hex(&$lane::relative_in(&wire.string(), &wire.string()))),
                "version" => println!("{}", $lane::version_eligible(wire.number(), wire.flag(), wire.flag(),
                    wire.flag(), wire.number())),
                "version_key" => println!("{:?}", hex(&$lane::version_key(&wire.string(), &wire.string(), &wire.string()))),
                op => panic!("unknown operation {op}"),
            }
        }
    };
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let names: Vec<_> = (0..100_000).map(|i| {
        if i % 2 == 0 { format!("Report-{i}.pdf") } else { format!("Photo-{i}.png") }
    }).collect();
    let kinds: Vec<_> = (0..100_000).map(|i| (i % 3 != 0) as i64).collect();
    macro_rules! visible {
        ($lane:ident) => {{
            let (query, kind, current) = black_box(("report", 2, false));
            let indexes = $lane::visible_indexes(black_box(&names), black_box(&kinds), query, kind, current);
            black_box(indexes.as_slice()).len()
        }};
    }
    macro_rules! relative {
        ($lane:ident) => {{
            let mut bytes = 0;
            for _ in 0..100_000 {
                let (root, path) = black_box(("C:\\work\\자료\\", "C:\\work\\자료\\out\\v2/status.txt"));
                let value = $lane::relative_in(root, path);
                bytes += black_box(value.bytes()).len();
            }
            bytes
        }};
    }
    let cells: [(&str, [&dyn Fn() -> usize; 2]); 2] = [
        ("visible_indexes L", [&|| visible!(hand), &|| visible!(pruv)]),
        ("relative_in M", [&|| relative!(hand), &|| relative!(pruv)]),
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
