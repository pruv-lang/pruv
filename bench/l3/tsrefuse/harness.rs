#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;

use std::fmt::Write;

struct Input<'a>(std::str::SplitWhitespace<'a>);

impl Input<'_> {
    fn token(&mut self) -> &str {
        self.0.next().expect("missing case argument")
    }

    fn number(&mut self) -> i64 {
        self.token().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            token => panic!("invalid flag {token}"),
        }
    }

    fn text(&mut self) -> String {
        let hex = self.token().strip_prefix('x').unwrap().as_bytes();
        let pairs = hex.chunks_exact(2);
        assert!(pairs.remainder().is_empty());
        let bytes = pairs.map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
        }).collect();
        String::from_utf8(bytes).unwrap()
    }
}

trait Bytes { fn u8s(&self) -> &[u8]; }
impl Bytes for String { fn u8s(&self) -> &[u8] { self.as_bytes() } }
#[cfg(llvm)]
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn u8s(&self) -> &[u8] { self.as_slice() } }

fn encode(text: &[u8]) -> String {
    let mut hex = String::with_capacity(1 + 2 * text.len());
    hex.push('S');
    for byte in text.iter().copied() {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

macro_rules! case_result {
    ($implementation:ident, $line:expr) => {{
        let mut input = Input($line.split_whitespace());
        let number = match input.0.next().unwrap() {
            "system_code_shape" => $implementation::system_code_shape(&input.text()),
            "code_missing" => $implementation::code_missing(&input.text()),
            "refusal_kind" => $implementation::refusal_kind(input.flag(), input.flag(), &input.text()),
            "lower_rules" => $implementation::lower_rules(&input.text(), input.number()),
            "phone_lower" => $implementation::phone_lower(
                &input.text(), input.flag(), input.flag(), input.number(),
            ),
            "owner_verdict" => $implementation::owner_verdict(
                input.flag(), input.flag(), input.flag(), input.flag(), input.flag(),
                input.flag(), &input.text(),
            ),
            "owner_login" => {
                let login = $implementation::owner_login(&input.text());
                assert!(input.0.next().is_none());
                return encode(login.u8s());
            }
            entry => panic!("unexpected entry {entry}"),
        };
        assert!(input.0.next().is_none());
        number.to_string()
    }};
}

fn hand_case(line: &str) -> String {
    case_result!(hand, line)
}

#[cfg(pruv)]
fn pruv_case(line: &str) -> String {
    case_result!(sol, line)
}

#[cfg(pruv)]
fn measure(name: &str, rounds: usize, calls: usize, hand: impl Fn() -> u64, pruv: impl Fn() -> u64) {
    use std::{hint::black_box, time::Instant};

    fn sample(work: &impl Fn() -> u64) -> (f64, u64) {
        let start = Instant::now();
        let checksum = black_box(work());
        (start.elapsed().as_nanos() as f64, checksum)
    }

    assert!(rounds > 0);
    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let (h, p) = if round % 2 == 0 {
            let h = sample(&hand);
            (h, sample(&pruv))
        } else {
            let p = sample(&pruv);
            (sample(&hand), p)
        };
        assert_eq!(h.1, p.1, "{name}, round {round}");
        hand_times.push(h.0);
        pruv_times.push(p.0);
    }
    let median_per_call = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / (2.0 * calls as f64)
    };
    let hand_ns = median_per_call(hand_times);
    let pruv_ns = median_per_call(pruv_times);
    println!("{name}: hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x", pruv_ns / hand_ns);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::hint::black_box;
    let codes = ["ENOENT", "ERR_FS_EISDIR", "ERRAB", "ERR_A", "eAB", "EABé", "E123", "rejected"];
    let mixed: Vec<_> = (0..100_000).map(|i| codes[i % codes.len()]).collect();
    let padding = " \t\r\n".repeat(8192);
    let logins = [
        format!("{padding}{}{padding}", "AZ@EXAMPLE.COM".repeat(4096)),
        format!("{padding}{}{padding}", "Another.Login".repeat(4096)),
    ];
    let shapes = |check: fn(&str) -> i64| {
        black_box(&mixed).iter().map(|code| check(code) as u64).sum()
    };
    fn login_checksum<T: Bytes>(logins: &[String], normalize: fn(&str) -> T) -> u64 {
        black_box(logins).iter().fold(0u64, |sum, text| {
            normalize(text).u8s().iter().copied().fold(sum, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            })
        })
    }
    measure("system_code_shape M", rounds, mixed.len(),
        || shapes(hand::system_code_shape), || shapes(sol::system_code_shape));
    measure("owner_login L", rounds, logins.len(),
        || login_checksum(&logins, hand::owner_login), || login_checksum(&logins, sol::owner_login));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                #[cfg(pruv)]
                println!("{}|{}", hand_case(line), pruv_case(line));
                #[cfg(not(pruv))]
                println!("{}", hand_case(line));
            }
        }
        #[cfg(pruv)]
        [_, mode, rounds] if mode == "perf" => perf(rounds.parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds> with Pruv bindings"),
    }
}
