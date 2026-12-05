#[path = "hand/resultfacts.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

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

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_owned(); }
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {
        match $op {
            "failure" => println!("{}", $lane::failure_code(&$wire.string())),
            "auth" => println!("{}", $lane::auth_place_code($wire.flag())),
            "open" => println!("{}", $lane::plan_line_open(&$wire.string())),
            "long" => println!("{}", $lane::plan_is_long(&$wire.string())),
            "exit" => println!("{}", $lane::exit_code_label($wire.flag(), $wire.number())),
            "class" => println!("{}", $lane::command_class($wire.flag(), $wire.flag())),
            "relative" => {
                let path = $wire.string();
                let root = $wire.string();
                let start = $lane::relative_start(&path, &root) as usize;
                println!("{:?}", hex(&path[start..]));
            }
            "unfinished" => {
                let detail = $wire.string();
                let ranges = $lane::unfinished_ranges(&detail);
                let slices: Vec<_> = ranges.as_slice().chunks(2)
                    .map(|pair| hex(&detail[pair[0] as usize..pair[1] as usize])).collect();
                println!("{slices:?}");
            }
            "counts" => {
                let n = $wire.number();
                let (mut commands, mut declined, mut actions) = (Vec::new(), Vec::new(), Vec::new());
                for _ in 0..n {
                    commands.push($wire.flag());
                    declined.push($wire.flag());
                    actions.push($wire.flag());
                }
                let counts = $lane::command_counts(&commands, &declined, &actions);
                println!("{:?}", [counts.total, counts.ran, counts.looked, counts.declined]);
            }
            "files" => {
                let has_checkpoint = $wire.flag();
                let checkpoint: Vec<_> = (0..$wire.number()).map(|_| {
                    ($wire.string(), $wire.flag(), $wire.flag())
                }).collect();
                let changes: Vec<_> = (0..$wire.number()).map(|_| $wire.string()).collect();
                let (mut paths, mut changed) = (Vec::new(), Vec::new());
                for _ in 0..$wire.number() {
                    paths.push($wire.string());
                    changed.push($wire.flag());
                }
                let source = $lane::changed_source(has_checkpoint, changes.len() as i64);
                let (base, mut counted): (Vec<_>, Vec<_>) = match source {
                    0 => checkpoint.into_iter().map(|(path, added, removed)| {
                        (path, $lane::file_counted(source, added, removed))
                    }).unzip(),
                    1 => changes.into_iter().map(|path| {
                        (path, $lane::file_counted(source, false, false))
                    }).unzip(),
                    2 => (Vec::new(), Vec::new()),
                    _ => panic!("Invalid source code {source}"),
                };
                let outside = $lane::outside_indices(&base, &paths, &changed);
                counted.extend(outside.as_slice().iter().map(|_| $lane::file_counted(2, false, false)));
                println!("[{source},{counted:?},{:?}]", outside.as_slice());
            }
            _ => panic!("Unknown case {}", $op),
        }
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};
    let base: Vec<_> = (0..2000).map(|i| format!("/project/{i}")).collect();
    let paths: Vec<_> = (1900..2100).map(|i| format!("/project/{i}")).collect();
    let changed = vec![true; 200];
    let text = "😀".repeat(25_000);
    let commands: Vec<_> = (0..100_000).map(|i| i % 4 != 0).collect();
    let declined: Vec<_> = (0..100_000).map(|i| i % 7 == 0).collect();
    let actions: Vec<_> = (0..100_000).map(|i| i % 3 == 0).collect();

    fn elapsed(mut run: impl FnMut(), repeats: usize) -> f64 {
        let start = Instant::now();
        for _ in 0..repeats { run(); }
        start.elapsed().as_secs_f64()
    }
    fn measure(name: &str, rounds: usize, repeats: usize, mut hand: impl FnMut(), mut pruv: impl FnMut()) {
        let mut ratios = Vec::with_capacity(rounds);
        for round in 0..rounds {
            let (h,p) = if round % 2 == 0 {
                (elapsed(&mut hand, repeats), elapsed(&mut pruv, repeats))
            } else {
                let p = elapsed(&mut pruv, repeats);
                (elapsed(&mut hand, repeats), p)
            };
            ratios.push(p / h);
        }
        ratios.sort_by(f64::total_cmp);
        let median = (ratios[(rounds - 1) / 2] + ratios[rounds / 2]) / 2.0;
        println!("{name}: {median:.3}x median Pruv/hand");
    }
    macro_rules! timed {
        ($fn:ident, $repeats:expr, $($arg:expr),+) => {
            measure(stringify!($fn), rounds, $repeats,
                || { black_box(hand::$fn($(black_box($arg)),+)); },
                || { black_box(pruv::$fn($(black_box($arg)),+)); });
        }
    }
    timed!(outside_indices, 200, &base, &paths, &changed);
    timed!(plan_is_long, 10_000, &text);
    timed!(command_counts, 200, &commands, &declined, &actions);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().unwrap();
    let input = args.next().unwrap();
    #[cfg(not(hand_only))]
    if lane == "perf" {
        perf(input.parse().unwrap());
        return;
    }
    for line in std::fs::read_to_string(input).unwrap().lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        match lane.as_str() {
            "hand" => decide!(hand, op, wire),
            #[cfg(not(hand_only))]
            "pruv" => decide!(pruv, op, wire),
            _ => panic!("Unknown lane {lane}"),
        }
    }
}
