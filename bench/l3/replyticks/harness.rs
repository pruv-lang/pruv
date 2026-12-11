use std::io::{self, BufRead};
use std::process::ExitCode;

#[cfg(not(generated))]
#[path = "@HAND@"]
mod implementation;

#[cfg(generated)]
#[path = "@GENERATED@"]
mod implementation;

use implementation::{reply_ticks, Tick};

fn input_bits(word: &str) -> u64 {
    assert_eq!(word.len(), 16);
    u64::from_str_radix(word, 16).expect("invalid hexadecimal float")
}

fn check(line: &str) -> (&str, Option<String>) {
    let mut words = line.split_ascii_whitespace();
    let name = words.next().expect("missing case name");
    let mut float = || f64::from_bits(input_bits(words.next().expect("missing scale field")));
    let (lo, hi, step) = (float(), float(), float());
    let ticks: usize = words.next().expect("missing interval count").parse().unwrap();

    let expected: Vec<(u64, u64)> = words
        .map(input_bits)
        .collect::<Vec<_>>()
        .chunks_exact(2)
        .map(|pair| (pair[0], pair[1]))
        .collect();
    assert_eq!(line.split_ascii_whitespace().count(), 5 + 2 * (ticks + 1));
    assert_eq!(expected.len(), ticks + 1);

    let actual = reply_ticks(lo, hi, step, ticks);
    if actual.len() != expected.len() {
        return (
            name,
            Some(format!("{} ticks, got {}", expected.len(), actual.len())),
        );
    }
    for (index, (Tick { value, y }, &(want_value, want_y))) in
        actual.iter().zip(&expected).enumerate()
    {
        let (got_value, got_y) = (value.to_bits(), y.to_bits());
        if !value.is_finite() || !y.is_finite() || (got_value, got_y) != (want_value, want_y) {
            return (
                name,
                Some(format!(
                    "tick {index} ({want_value:016x}, {want_y:016x}), got ({got_value:016x}, {got_y:016x})"
                )),
            );
        }
    }
    (name, None)
}

fn main() -> ExitCode {
    let mut count = 0;
    let mut differences = 0;
    for line in io::stdin().lock().lines() {
        let line = line.expect("could not read fixtures");
        let (name, difference) = check(&line);
        count += 1;
        if let Some(detail) = difference {
            println!("{name}: expected {detail}");
            differences += 1;
        }
    }
    println!("{count} complete results, {differences} differences");
    if differences == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
