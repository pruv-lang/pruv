#[path = "hand/projfilesin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn int(&mut self) -> i64 { self.0.next().unwrap().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() == 1 }
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" { return String::new(); }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn strings(&mut self) -> Vec<String> { (0..self.int()).map(|_| self.string()).collect() }
    fn ints(&mut self) -> Vec<i64> { (0..self.int()).map(|_| self.int()).collect() }
}

macro_rules! targets {
    ($m:ident, $w:ident) => {
        $m::replace_targets_verdict($w.flag(), $w.int(), &$w.strings(), &$w.strings(),
                                   &$w.ints(), &$w.ints(), &$w.ints(), &$w.ints(), &$w.strings())
    };
}

macro_rules! verdict {
    ($m:ident, $input:expr) => {{
        let mut w = Wire($input.split_whitespace());
        match w.0.next().unwrap() {
            "action-ok" => i64::from($m::action_ok(w.flag(), w.int(), w.int())),
            "glob" => $m::glob_code(w.flag(), w.flag(), &w.string()),
            "budget" => i64::from($m::budget_ok(w.flag(), w.int())),
            "match" => i64::from($m::match_ok(w.int(), w.int(), w.int(), &w.string())),
            "flat" => targets!($m, w),
            "action" => {
                let record = w.flag();
                let kind = w.int();
                let mask = match kind {
                    0 | 1 => $m::list_dir_verdict(w.flag(), &w.string(), w.flag(), &w.string()),
                    2 => $m::read_text_verdict(w.flag(), &w.string(), w.flag(), &w.string()),
                    3 => $m::write_text_verdict(w.flag(), &w.string(), w.flag(), &w.string(), w.flag(), &w.string(), w.flag(), &w.string()),
                    4 => $m::search_verdict(w.flag(), &w.string(), w.flag(), &w.string(), w.flag(), w.flag(), &w.string(), w.flag(), w.flag(), &w.string(), w.flag(), w.int()),
                    5 => $m::quick_open_verdict(w.flag(), &w.string(), w.flag(), &w.string(), w.flag(), w.int()),
                    6 => $m::create_verdict(w.flag(), &w.string(), w.flag(), &w.string(), w.flag()),
                    7 => $m::rename_verdict(w.flag(), &w.string(), w.flag(), &w.string(), w.flag(), &w.string()),
                    8 => $m::trash_verdict(w.flag(), &w.string(), w.flag(), &w.string(), w.flag(), w.flag(), &w.string()),
                    9 => {
                        let ft = w.flag();
                        let folder = w.string();
                        let mode = w.int();
                        let head = $m::replace_head_verdict(ft, &folder, mode, w.flag(), &w.string(), w.flag(), &w.string(), w.flag(), w.flag(), &w.string(), w.flag(), w.flag(), &w.string());
                        if head >= 0 && mode == 1 && targets!($m, w) < 0 { -1 } else { head }
                    }
                    10 => $m::exists_verdict(w.flag(), &w.string(), w.flag(), w.int(), &w.strings()),
                    11 => $m::scripts_verdict(w.flag(), &w.string()),
                    _ => -1,
                };
                if $m::action_ok(record, kind, mask) { mask } else { -1 }
            }
            op => panic!("Unknown operation: {op}"),
        }
    }};
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    fn measure(n: usize, f: &impl Fn() -> i64) -> f64 {
        let start = Instant::now();
        for _ in 0..n { black_box(f()); }
        start.elapsed().as_secs_f64()
    }

    fn compare(name: &str, rounds: usize, n: usize, hand: impl Fn() -> i64, pruv: impl Fn() -> i64) {
        assert_eq!(hand(), pruv());
        for round in 0..rounds {
            let (h, p);
            if round % 2 == 0 {
                h = measure(n, &hand);
                p = measure(n, &pruv);
            } else {
                p = measure(n, &pruv);
                h = measure(n, &hand);
            }
            println!("smoke, loaded / {name} / round {}: {:.3}x Pruv/hand", round + 1, p / h);
        }
    }

    let text = "x".repeat(1024 * 1024);
    compare("text_ok L (1 MiB write-text payload)", rounds, 8,
        || i64::from(hand::text_ok(black_box(&text), 2097152, true)),
        || i64::from(pruv::text_ok(black_box(&text), 2097152, true)));
    let paths = vec!["folder/file".to_owned(); 128];
    let versions = vec!["a1".repeat(32); 128];
    let counts = vec![16; 128];
    let lines = vec![1; 2048];
    let starts = vec![0; 2048];
    let ends = vec![4; 2048];
    let texts = vec!["test".to_owned(); 2048];
    macro_rules! medium {
        ($lane:ident) => {
            || $lane::replace_targets_verdict(true, 128, black_box(&paths), black_box(&versions),
                black_box(&counts), black_box(&lines), black_box(&starts), black_box(&ends), black_box(&texts))
        };
    }
    compare("replace targets M", rounds, 100, medium!(hand), medium!(pruv));
    compare("scripts verdict tiny", rounds, 400_000,
        || hand::scripts_verdict(true, black_box("p")),
        || pruv::scripts_verdict(true, black_box("p")));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    let input = std::fs::read_to_string(&args[2]).unwrap();
    for line in input.lines() {
        let result = match args[1].as_str() {
            "hand" => verdict!(hand, line),
            #[cfg(not(hand_only))]
            "pruv" => verdict!(pruv, line),
            other => panic!("Unknown lane: {other}"),
        };
        println!("{result}");
    }
}
