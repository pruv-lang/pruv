#[cfg_attr(pruv, path = "@SOL@")]
#[cfg_attr(not(pruv), path = "@HAND@")]
mod implementation;
#[cfg(pruv)]
#[path = "@HAND@"]
mod hand;

trait MessageBytes {
    fn message_bytes(&self) -> &[u8];
}

impl MessageBytes for String {
    fn message_bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

#[cfg(llvm)]
impl MessageBytes for implementation::pruv_owned::PruvOwned<u8> {
    fn message_bytes(&self) -> &[u8] {
        self.as_slice()
    }
}

fn decode(hex: &str) -> String {
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn case_result(line: &str) {
    let fields: Vec<_> = line.split('\t').collect();
    let flag = |field| match field {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {field}"),
    };
    match fields.as_slice() {
        ["kind", backup, has_error, kind, confirmed] => println!("{}", implementation::closed_backup_kind(
            flag(backup), flag(has_error), &decode(kind), flag(confirmed),
        )),
        ["source", kind, detail_nonempty] => println!("{}", implementation::closed_backup_cause_source(
            kind.parse().unwrap(), flag(detail_nonempty),
        )),
        ["message", has_error, error, kind, folder, deleted, has_detail, detail, confirmed] => {
            let result = implementation::closed_request_message(
                flag(has_error), &decode(error), &decode(kind), &decode(folder),
                flag(deleted), flag(has_detail), &decode(detail), flag(confirmed),
            );
            use std::fmt::Write;
            let bytes = result.message_bytes();
            let mut hex = String::with_capacity(2 * bytes.len());
            for byte in bytes {
                write!(hex, "{byte:02x}").unwrap();
            }
            // Frame empty messages as nonempty rows.
            println!("m{hex}");
        }
        _ => panic!("invalid case {line:?}"),
    }
}

#[cfg(pruv)]
fn sample_message<T: MessageBytes>(
    folders: &[String],
    evaluate: fn(bool, &str, &str, &str, bool, bool, &str, bool) -> T,
) -> (f64, u64) {
    use std::{hint::black_box, time::Instant};

    let start = Instant::now();
    let mut checksum = 0u64;
    for i in 0..1_000_000 {
        let kind = ["aborted", "aborted", "failed", "unknown", "x", ""][i % 6];
        let result = evaluate(i % 5 != 0, "오류", black_box(kind),
                              black_box(&folders[i % folders.len()]), i % 2 == 0,
                              i % 3 == 0, "detail", i % 7 != 0);
        for byte in black_box(result.message_bytes()) {
            checksum = checksum.wrapping_mul(31).wrapping_add(u64::from(*byte));
        }
        checksum = checksum.wrapping_add(1);
    }
    (start.elapsed().as_nanos() as f64, black_box(checksum))
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    type Kind = fn(bool, bool, &str, bool) -> i64;

    let folders: Vec<_> = (0..256).map(|i| format!("백업 {i:03} {}", "f".repeat(189))).collect();
    assert!(folders.iter().all(|folder| folder.len() == 200));

    let sample_kind = |evaluate: Kind| {
        let cases = ["aborted", "failed", "unknown", "x", ""];
        let start = Instant::now();
        let checksum = (0..1024).map(|i| {
            let kind = black_box(cases[i % cases.len()]);
            evaluate(black_box(i % 3 != 0), black_box(i % 7 != 0), kind, black_box(i % 2 == 0))
        }).sum::<i64>();
        (start.elapsed().as_nanos() as f64, black_box(checksum as u64))
    };
    bench(rounds, 1_000_000, "closed_request_message M",
          || sample_message(&folders, hand::closed_request_message),
          || sample_message(&folders, implementation::closed_request_message));
    bench(rounds, 1024, "closed_backup_kind tiny",
          || sample_kind(hand::closed_backup_kind),
          || sample_kind(implementation::closed_backup_kind));
}

#[cfg(pruv)]
fn bench(rounds: usize, calls: usize, label: &str,
         sample_hand: impl Fn() -> (f64, u64), sample_pruv: impl Fn() -> (f64, u64)) {
    assert!(rounds > 0);
    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let (hand, pruv) = if round % 2 == 0 {
            let hand = sample_hand();
            (hand, sample_pruv())
        } else {
            let pruv = sample_pruv();
            (sample_hand(), pruv)
        };
        assert_eq!(hand.1, pruv.1, "{label}, round {round}");
        hand_times.push(hand.0);
        pruv_times.push(pruv.0);
    }
    let median_per_call = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / (2.0 * calls as f64)
    };
    let hand_ns = median_per_call(hand_times);
    let pruv_ns = median_per_call(pruv_times);
    println!("{label} (smoke): hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x",
             pruv_ns / hand_ns);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                case_result(line);
            }
        }
        #[cfg(pruv)]
        [_, mode, rounds] if mode == "perf" => perf(rounds.parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds> with Pruv bindings"),
    }
}
