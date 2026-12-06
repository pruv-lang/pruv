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
        ["max_addresses"] => max_addresses(),
        ["address_keep", string, origin] => address_keep(flag(string), flag(origin)),
        ["kept_count", count] => kept_count(number(count)),
        ["log_cut_len", text] => log_cut_len(&unhex(text)),
        ["valid_port", integer, port, fallback] => valid_port(flag(integer), number(port), number(fallback)),
        ["app_own_port", integer, value] => app_own_port(flag(integer), number(value)),
        ["loopback_host", host] => loopback_host(&unhex(host)),
        ["domain_ok", domain] => domain_ok(&unhex(domain)),
        ["oidc_issuer_code", parse, issuer, search, hash, username, password, protocol, packaged, hostname] =>
            oidc_issuer_code(flag(parse), issuer_units(&unhex(issuer)), flag(search), flag(hash),
                flag(username), flag(password), number(protocol), flag(packaged), &unhex(hostname)),
        ["issuer_units", text] => issuer_units(&unhex(text)),
        ["text_units_capped", text, cap] => text_units_capped(&unhex(text), number(cap)),
        [entry, client, label, count, domains @ ..] if *entry == "oidc_text_code" || *entry == "oidc_domains" => {
            let code = oidc_text_code(text_units_capped(&unhex(client), 200),
                text_units_capped(&unhex(label), 40), number(count));
            if code == 0 && domains.iter().any(|domain| domain_ok(&unhex(domain)) == 0) {
                return 4;
            }
            code
        }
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
    let longs: Vec<_> = (0..256).map(|i| {
        let a = "a".repeat(63);
        let last = format!("{i:03}{}", "z".repeat(58));
        let mut host = format!("{a}.{a}.{a}.{last}");
        if i % 2 == 0 { host.replace_range(247..248, "_"); }
        assert_eq!(host.len(), 253);
        host
    }).collect();
    let long_inputs: Vec<_> = (0..16_384).map(|i| longs[i % longs.len()].as_str()).collect();
    measure("domain_ok L", &long_inputs, rounds, hand::domain_ok, implementation::domain_ok);

    let short_hosts: Vec<_> = (0..1_000_000).map(|i| {
        let label = if i % 2 == 0 { "bad_" } else { "host" };
        format!("{label}{i}.test")
    }).collect();
    let short_inputs: Vec<_> = short_hosts.iter().map(String::as_str).collect();
    measure("domain_ok M", &short_inputs, rounds, hand::domain_ok, implementation::domain_ok);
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
