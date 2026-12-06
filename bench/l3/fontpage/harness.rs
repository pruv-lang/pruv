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

trait KeyBytes {
    fn key_bytes(&self) -> &[u8];
}

impl KeyBytes for String {
    fn key_bytes(&self) -> &[u8] { self.as_bytes() }
}

#[cfg(pruv_llvm)]
impl KeyBytes for sol::pruv_owned::PruvOwned<u8> {
    fn key_bytes(&self) -> &[u8] { self.as_slice() }
}

fn encode_key(key: impl KeyBytes) -> String {
    use std::fmt::Write;
    let mut result = String::from("x");
    for byte in key.key_bytes() {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let result = match input.0.next().unwrap() {
            "page_start" => $module::page_start(input.number(), input.flag()).to_string(),
            "page_size" => $module::page_size(input.number(), input.flag()).to_string(),
            "page_next" => $module::page_next(input.number(), input.number(), input.number()).to_string(),
            "font_key" => encode_key($module::font_key(&input.text())),
            entry @ ("font_has" | "absent") => {
                let key = input.text();
                let mut installed = Vec::new();
                while input.0.clone().next().is_some() {
                    installed.push(input.text());
                }
                if entry == "font_has" {
                    $module::font_has(&installed, &key).to_string()
                } else {
                    $module::absent(&installed, &key).to_string()
                }
            }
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
    let pages: Vec<_> = (0..200_000).map(|i| {
        let total: i64 = i % 1_001;
        let start = (i * 17) % 1_101;
        let size = 1 + i % 500;
        (start, size.min((total - start).max(0)), total)
    }).collect();
    let families: Vec<_> = (0..5_000).map(|i| format!("Family {i:04}")).collect();
    let keys = [" family 4999 ", "Missing"];
    macro_rules! pages {
        ($m:ident) => {
            black_box(&pages).iter().map(|&(start, shown, total)| {
                $m::page_next(start, shown, total)
            }).sum()
        };
    }
    macro_rules! fonts {
        ($m:ident) => {
            black_box(&keys).iter().map(|key| $m::font_has(black_box(&families), key)).sum()
        };
    }
    measure_cell("page_next M", rounds, pages.len(), || pages!(hand), || pages!(sol));
    measure_cell("font_has L (smoke)", rounds, keys.len(), || fonts!(hand), || fonts!(sol));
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
