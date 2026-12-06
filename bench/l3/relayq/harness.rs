#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn number(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.number() != 0
    }

    fn text(&mut self) -> String {
        let hex = self.0.next().unwrap().strip_prefix('x').unwrap().as_bytes();
        assert_eq!(hex.len() % 2, 0);
        let bytes = hex.chunks_exact(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        String::from_utf8(bytes).unwrap()
    }
}

trait PreviewBytes {
    fn preview_bytes(&self) -> &[u8];
}

impl PreviewBytes for String {
    fn preview_bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

#[cfg(pruv_llvm)]
impl PreviewBytes for sol::pruv_owned::PruvOwned<u8> {
    fn preview_bytes(&self) -> &[u8] {
        self.as_slice()
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::from("x");
    for byte in bytes {
        write!(&mut result, "{byte:02x}").unwrap();
    }
    result
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let result = match input.0.next().unwrap() {
            "remote_text_total_max" => $module::remote_text_total_max().to_string(),
            "code_points" => $module::code_points(&input.text()).to_string(),
            "merge_verdict" => $module::merge_verdict(
                input.flag(), input.flag(), input.flag(), input.flag(),
                input.number(), input.number(), input.number(),
            ).to_string(),
            "preview" => hex($module::preview(&input.text(), input.number()).preview_bytes()),
            "preview_cut" => $module::preview_cut(&input.text(), input.number()).to_string(),
            "is_release" => $module::is_release(input.number(), input.number()).to_string(),
            entry => panic!("unknown entry {entry}"),
        };
        assert!(input.0.next().is_none());
        result
    }};
}

#[cfg(pruv)]
fn measure_cell(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> i64, pruv: impl Fn() -> i64) {
    use std::time::Instant;
    fn sample(run: &impl Fn() -> i64) -> (f64, i64) {
        let start = Instant::now();
        let checksum = std::hint::black_box(run());
        (start.elapsed().as_nanos() as f64, checksum)
    }

    assert!(rounds > 0);
    let mut hand_times = Vec::new();
    let mut pruv_times = Vec::new();
    for round in 0..rounds {
        let (hand_sample, pruv_sample) = if round % 2 == 0 {
            let hand_sample = sample(&hand);
            (hand_sample, sample(&pruv))
        } else {
            let pruv_sample = sample(&pruv);
            (sample(&hand), pruv_sample)
        };
        assert_eq!(hand_sample.1, pruv_sample.1, "{name}, round {round}");
        hand_times.push(hand_sample.0 / calls as f64);
        pruv_times.push(pruv_sample.0 / calls as f64);
    }
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / 2.0
    };
    let hand_ns = median(hand_times);
    let pruv_ns = median(pruv_times);
    println!("{name}: hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x", pruv_ns / hand_ns);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::hint::black_box;
    let text = "aé🙂z".repeat(125_000);
    let previews = [80, 400_000, 500_000];
    for max in previews {
        assert_eq!(hand::preview(&text, max).preview_bytes(), sol::preview(&text, max).preview_bytes());
    }
    let tuples: Vec<_> = (0..100_000).map(|i| {
        (i & 1 != 0, i & 2 != 0, i & 4 != 0, i & 8 != 0, i % 20_002, i % 3, 20_000)
    }).collect();
    macro_rules! merges {
        ($m:ident) => {
            black_box(&tuples).iter().map(|&(has_last, started, last_text, input_text, count, added, max)| {
                $m::merge_verdict(has_last, started, last_text, input_text, count, added, max)
            }).sum()
        };
    }
    macro_rules! previews {
        ($m:ident) => {
            black_box(&previews).iter().map(|&max| {
                black_box($m::preview(black_box(&text), max)).len() as i64
            }).sum()
        };
    }
    measure_cell("code_points L", rounds, 1,
        || hand::code_points(black_box(&text)), || sol::code_points(black_box(&text)));
    measure_cell("merge_verdict M (smoke)", rounds, tuples.len(), || merges!(hand), || merges!(sol));
    measure_cell("preview L", rounds, previews.len(), || previews!(hand), || previews!(sol));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                let expected = run_case!(hand, line);
                #[cfg(pruv)]
                println!("{}|{}", expected, run_case!(sol, line));
                #[cfg(not(pruv))]
                println!("{}", expected);
            }
        }
        #[cfg(pruv)]
        [_, mode, rounds] if mode == "perf" => perf(rounds.parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds> with Pruv bindings"),
    }
}
