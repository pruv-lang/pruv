#[cfg_attr(pruv, path = "@SOL@")]
#[cfg_attr(not(pruv), path = "@HAND@")]
mod implementation;
#[cfg(pruv)]
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

// Counts allocations and tracks the peak live heap bytes, so the perf smoke can report memory next to time.
struct Counting;
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        if new_size >= layout.size() {
            let live = LIVE.fetch_add(new_size - layout.size(), Ordering::Relaxed) + new_size - layout.size();
            PEAK.fetch_max(live, Ordering::Relaxed);
        } else {
            LIVE.fetch_sub(layout.size() - new_size, Ordering::Relaxed);
        }
        System.realloc(ptr, layout, new_size)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// (allocations, peak live bytes above the start) of one pass of `pass`.
#[cfg(pruv)]
fn memory_of(pass: impl FnOnce()) -> (usize, usize) {
    let start_live = LIVE.load(Ordering::Relaxed);
    PEAK.store(start_live, Ordering::Relaxed);
    let start = ALLOCATIONS.load(Ordering::Relaxed);
    pass();
    (ALLOCATIONS.load(Ordering::Relaxed) - start, PEAK.load(Ordering::Relaxed) - start_live)
}

fn unhex(token: &str) -> String {
    if token == "-" {
        return String::new();
    }
    assert_eq!(token.len() % 2, 0);
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn flag(token: &str) -> bool {
    match token {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag {token}"),
    }
}

fn number(token: &str) -> i64 {
    token.parse().unwrap()
}

fn case_result(row: &str) -> i64 {
    use implementation::*;
    let words: Vec<_> = row.split_ascii_whitespace().collect();
    match words.as_slice() {
        ["max_sock_path", darwin] => max_sock_path(flag(darwin)),
        ["max_line"] => max_line(),
        ["request_line_ok", line] => request_line_ok(&unhex(line)),
        ["sock_path_ok", socket, darwin] => sock_path_ok(&unhex(socket), flag(darwin)),
        ["action_code", action] => action_code(&unhex(action)),
        ["nonce_ok", has, nonce, boot] => nonce_ok(flag(has), &unhex(nonce), &unhex(boot)),
        ["reason_cut_len", reason] => reason_cut_len(&unhex(reason)),
        ["reason_cut_split", reason] => i64::from(reason_cut_split(&unhex(reason))),
        ["address_units", address] => address_units(&unhex(address)),
        ["addresses_ok", array, count, strings, units] =>
            addresses_ok(flag(array), number(count), flag(strings), number(units)),
        ["manage_dir_code", symlink, dir, mode, uid, matched] =>
            manage_dir_code(flag(symlink), flag(dir), number(mode), flag(uid), flag(matched)),
        ["socket_file_code", symlink, mode, uid, matched] =>
            socket_file_code(flag(symlink), number(mode), flag(uid), flag(matched)),
        ["request_field_ok", has_action, action, has_nonce, nonce, boot] =>
            request_field_ok(flag(has_action), &unhex(action), flag(has_nonce), &unhex(nonce), &unhex(boot)),
        ["forget_code", has, forget] => forget_code(flag(has), &unhex(forget)),
        _ => panic!("invalid case row: {row}"),
    }
}

#[cfg(pruv)]
fn measure(
    cell: &str, inputs: &[&str], rounds: usize,
    hand: fn(&str) -> i64, pruv: fn(&str) -> i64,
) {
    use std::{hint::black_box, time::Instant};

    let sample = |evaluate: fn(&str) -> i64| {
        let start = Instant::now();
        let checksum = inputs.iter().map(|input| evaluate(black_box(input))).sum::<i64>();
        (start.elapsed().as_nanos() as f64, black_box(checksum))
    };
    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let (hand_sample, pruv_sample) = if round % 2 == 0 {
            (sample(hand), sample(pruv))
        } else {
            let pruv_sample = sample(pruv);
            (sample(hand), pruv_sample)
        };
        assert_eq!(hand_sample.1, pruv_sample.1, "{cell}, round {round}");
        hand_times.push(hand_sample.0);
        pruv_times.push(pruv_sample.0);
    }
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        (times[(rounds - 1) / 2] + times[rounds / 2]) / (2.0 * inputs.len() as f64)
    };
    let hand_ns = median(hand_times);
    let pruv_ns = median(pruv_times);
    println!("{cell} (smoke): hand {hand_ns:.2} ns/call, Pruv {pruv_ns:.2} ns/call, {:.3}x",
        pruv_ns / hand_ns);
    let mem_hand = memory_of(|| { black_box(inputs.iter().map(|input| hand(black_box(input))).sum::<i64>()); });
    let mem_pruv = memory_of(|| { black_box(inputs.iter().map(|input| pruv(black_box(input))).sum::<i64>()); });
    println!("{cell} memory (smoke): hand {} allocs / {} peak bytes, Pruv {} allocs / {} peak bytes",
        mem_hand.0, mem_hand.1, mem_pruv.0, mem_pruv.1);
}

#[cfg(pruv)]
fn perf(rounds: usize) {
    assert!(rounds > 0);
    let reasons: Vec<_> = (0..128).map(|i| {
        let prefix = "é".repeat(198 + i % 4);
        format!("{prefix}😀{}", "x".repeat(65_536 - prefix.len() - 4))
    }).collect();
    let reason_inputs: Vec<_> = (0..16_384).map(|i| reasons[i % reasons.len()].as_str()).collect();
    measure("reason_cut_len L", &reason_inputs, rounds, hand::reason_cut_len, implementation::reason_cut_len);

    let names = ["status", "device-permission", "pair", "maintenance-cancel", "address-remove",
        "statuz", "device-permissions", "", "maintenance_xancel", "미등록"];
    let action_inputs: Vec<_> = (0..1_000_000).map(|i| names[i % names.len()]).collect();
    measure("action_code M", &action_inputs, rounds, hand::action_code, implementation::action_code);
}

fn main() {
    use std::io::{BufRead, Write};

    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, mode, file] if mode == "cases" => {
            let input = std::io::BufReader::new(std::fs::File::open(file).unwrap());
            let mut output = std::io::BufWriter::new(std::io::stdout().lock());
            for row in input.lines() {
                writeln!(output, "{}", case_result(&row.unwrap())).unwrap();
            }
            output.flush().unwrap();
        }
        #[cfg(pruv)]
        [_, mode, rounds] if mode == "perf" => perf(rounds.parse().unwrap()),
        _ => panic!("expected cases <file> or perf <rounds> with Pruv bindings"),
    }
}
