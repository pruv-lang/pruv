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

// LLVM returns owned UTF-8 bytes through its Rust adapter.
trait Bytes {
    fn output_bytes(&self) -> &[u8];
}

impl Bytes for String {
    fn output_bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

@OUTIMPL@

fn encode(text: &impl Bytes) -> String {
    use std::fmt::Write;
    let mut output = String::from("x");
    for byte in text.output_bytes() {
        write!(output, "{byte:02x}").unwrap();
    }
    output
}

macro_rules! run_case {
    ($module:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let result = match input.0.next().unwrap() {
            "has_first_line" => $module::has_first_line(input.flag(), input.number()).to_string(),
            "first_line" => encode(&$module::first_line(&input.text(), input.flag(), input.number())),
            "head_kind" => $module::head_kind(&input.text()).to_string(),
            "head_branch" => encode(&$module::head_branch(&input.text())),
            "has_linked_gitdir" => $module::has_linked_gitdir(&input.text()).to_string(),
            "linked_gitdir" => encode(&$module::linked_gitdir(&input.text())),
            "repo_root" => encode(&$module::repo_root(&input.text(), input.number())),
            "repo_name" => encode(&$module::repo_name(&input.text(), input.number())),
            "repo_key" => encode(&$module::repo_key(&input.text(), input.number())),
            "verdict" => $module::verdict(input.number(), input.flag()).to_string(),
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
    let heads: Vec<_> = (0..100_000).map(|i| match i % 4 {
        0 => format!("ref: refs/heads/feature/{i}"),
        1 => format!("{i:040x}"),
        2 => "ref: refs/heads/".to_owned(),
        _ => format!("{i:039x}z"),
    }).collect();
    let paths: Vec<_> = (0..64).map(|i| {
        let (prefix, component) = if i % 2 == 0 { ("/", "directory/") } else { ("C:\\", "directory\\") };
        format!("{prefix}{}project-{i}.git.git", component.repeat(6000))
    }).collect();

    fn checksum(output: impl Bytes) -> i64 {
        black_box(output).output_bytes().iter().fold(0_i64, |sum, &byte| {
            sum.wrapping_mul(31).wrapping_add(i64::from(byte))
        })
    }

    macro_rules! branches {
        ($m:ident) => {
            black_box(&heads).iter().map(|text| checksum($m::head_branch(black_box(text))))
                .fold(0_i64, i64::wrapping_add)
        };
    }
    macro_rules! names {
        ($m:ident) => {
            black_box(&paths).iter().enumerate().map(|(i, text)| {
                checksum($m::repo_name(black_box(text), (i % 2) as i64))
            }).fold(0_i64, i64::wrapping_add)
        };
    }
    measure_cell("head_branch M", rounds, heads.len(), || branches!(hand), || branches!(sol));
    measure_cell("repo_name L", rounds, paths.len(), || names!(hand), || names!(sol));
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
