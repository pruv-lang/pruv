#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;
#[path = "hand/sendgates.rs"]
mod hand;

use std::str::SplitWhitespace;

fn decode(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn number(words: &mut SplitWhitespace<'_>) -> i64 {
    words.next().unwrap().parse().unwrap()
}

fn numbers(words: &mut SplitWhitespace<'_>, count: i64) -> Vec<i64> {
    (0..count).map(|_| number(words)).collect()
}

macro_rules! evaluate {
    ($lane:ident, $entry:expr, $words:expr) => {{
        let mut words = $words;
        macro_rules! int {
            () => { number(&mut words) };
        }
        macro_rules! flag {
            () => { int!() != 0 };
        }
        macro_rules! text {
            () => { decode(words.next().unwrap()) };
        }
        let result = match $entry {
            "attention_rank" => $lane::attention_rank(int!()).to_string(),
            "sort_attention" => {
                let count = int!();
                let kinds = numbers(&mut words, count);
                let times = numbers(&mut words, count);
                format!("{:?}", $lane::sort_attention(&kinds, &times).as_slice())
            }
            "hidden_ok" => $lane::hidden_ok(int!(), int!()).to_string(),
            "participant_code" => {
                let has_run_as = flag!();
                let has_participant = flag!();
                let person = text!();
                let owner = text!();
                let project = text!();
                let projects: Vec<String> = (0..int!()).map(|_| text!()).collect();
                $lane::participant_code(has_run_as, has_participant, &person, &owner, &project,
                    &projects, flag!(), flag!(), flag!(), flag!(), flag!()).to_string()
            }
            "from_schedule" => {
                let root = int!();
                let count = int!();
                let run = numbers(&mut words, count);
                let budget = numbers(&mut words, count);
                let starts = numbers(&mut words, count + 1);
                let edge_count = int!();
                let edges = numbers(&mut words, edge_count);
                $lane::from_schedule(&run, &budget, &starts, &edges, root).to_string()
            }
            op => panic!("unknown entry {op}"),
        };
        assert!(words.next().is_none());
        result
    }};
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::hint::black_box;
    use std::time::Instant;

    fn measure<T>(iterations: usize, mut call: impl FnMut(usize) -> T) -> f64 {
        let start = Instant::now();
        for i in 0..iterations {
            black_box(call(black_box(i)));
        }
        start.elapsed().as_secs_f64()
    }

    fn cell(name: &str, rounds: usize, mut hand: impl FnMut() -> f64, mut pruv: impl FnMut() -> f64) {
        let mut ratios = Vec::with_capacity(rounds);
        for round in 0..rounds {
            let (hand_seconds, pruv_seconds) = if round % 2 == 0 {
                (hand(), pruv())
            } else {
                let pruv_seconds = pruv();
                (hand(), pruv_seconds)
            };
            let ratio = pruv_seconds / hand_seconds;
            ratios.push(ratio);
            println!("{name} round {}: hand {:.3} ms, pruv {:.3} ms, pruv/hand {:.3}",
                round + 1, hand_seconds * 1000.0, pruv_seconds * 1000.0, ratio);
        }
        ratios.sort_by(f64::total_cmp);
        let median = (ratios[(rounds - 1) / 2] + ratios[rounds / 2]) / 2.0;
        println!("{name} median pruv/hand {median:.3}");
    }

    let kinds: Vec<_> = (0..1000).map(|i| i % 13).collect();
    let times: Vec<_> = (0..1000).map(|i| i * 3307 % 8191).collect();
    let run = vec![0; 10_000];
    let mut budget = vec![0; 10_000];
    budget[9999] = 1;
    let mut starts: Vec<_> = (0..10_000).collect();
    starts.push(9999);
    let edges: Vec<_> = (1..10_000).collect();
    let projects = vec![String::from("q"), String::from("p")];
    macro_rules! sort {
        ($lane:ident) => { $lane::sort_attention(black_box(&kinds), black_box(&times)) };
    }
    macro_rules! schedule {
        ($lane:ident) => {
            $lane::from_schedule(black_box(&run), &budget, &starts, &edges, black_box(0))
        };
    }
    macro_rules! cheap {
        ($lane:ident, $i:expr) => {
            ($lane::participant_code(true, true, black_box("alice"), "alice", "p",
                black_box(&projects), false, false, false, $i % 2 == 0, false),
             $lane::hidden_ok(($i % 3) as i64, ($i % 4) as i64))
        };
    }
    assert_eq!(sort!(hand).as_slice(), sort!(sol).as_slice());
    assert_eq!(schedule!(hand), schedule!(sol));
    for i in 0..12 {
        assert_eq!(cheap!(hand, i), cheap!(sol, i));
    }
    cell("sort_attention L (1,000 items)", rounds,
        || measure(400, |_| sort!(hand)), || measure(400, |_| sort!(sol)));
    cell("from_schedule M (10,000 nodes)", rounds,
        || measure(200, |_| schedule!(hand)), || measure(200, |_| schedule!(sol)));
    cell("participant_code + hidden_ok", rounds,
        || measure(200_000, |i| cheap!(hand, i)), || measure(200_000, |i| cheap!(sol, i)));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        return perf(args[2].parse().unwrap());
    }
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let mut words = line.split_whitespace();
        let entry = words.next().unwrap();
        let value = match args[1].as_str() {
            "hand" => evaluate!(hand, entry, words),
            #[cfg(not(hand_only))]
            "pruv" => evaluate!(sol, entry, words),
            mode => panic!("unknown mode {mode}"),
        };
        println!("{value}");
    }
}
