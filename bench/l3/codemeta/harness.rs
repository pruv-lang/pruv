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

use implementation::*;

fn unhex(token: &str) -> String {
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

type Tokens<'a> = std::str::SplitAsciiWhitespace<'a>;

fn take<'a>(tokens: &mut Tokens<'a>) -> &'a str {
    tokens.next().expect("missing case token")
}

// Host mirror, not part of the port. The case encoder supplies JSON probes.
// Read the single field first, then traverse groups in the pinned TS order.
fn meta(tokens: &mut Tokens<'_>) -> Option<String> {
    fn read_field(tokens: &mut Tokens<'_>, count: &mut i64) -> Option<i64> {
        let is_object = flag(take(tokens));
        let e_is_int = flag(take(tokens));
        let e = number(take(tokens));
        let sig = take(tokens);
        let sig_is_string = sig != "-";
        let units = if sig_is_string { sig_units(&unhex(&sig[1..])) } else { 0 };
        if code_field_ok(is_object, e_is_int, e, *count, sig_is_string, units) == 0 {
            return None;
        }
        *count += 1;
        Some(e)
    }

    let is_object = flag(take(tokens));
    let is_array = flag(take(tokens));
    let group_count = number(take(tokens));
    if groups_len_ok(is_object, is_array, group_count) == 0 {
        return None;
    }
    let mut count = 0;
    let single = if flag(take(tokens)) { Some(read_field(tokens, &mut count)?) } else { None };
    let mut sizes = Vec::new();
    for _ in 0..group_count {
        let is_array = flag(take(tokens));
        let len = number(take(tokens));
        if group_shape_ok(is_array, len) == 0 {
            return None;
        }
        for _ in 0..len {
            read_field(tokens, &mut count)?;
        }
        sizes.push(len.to_string());
    }
    if meta_final_ok(count, single.is_some(), group_count) == 0 {
        return None;
    }
    assert!(tokens.next().is_none());
    let single_e = single.map_or_else(|| "-".to_owned(), |e| e.to_string());
    Some(format!("{count};{single_e};{}", sizes.join(",")))
}

fn case_result(row: &str) -> String {
    let mut tokens = row.split_ascii_whitespace();
    let entry = take(&mut tokens);
    if entry == "meta" {
        return meta(&mut tokens).unwrap_or_else(|| "null".to_owned());
    }
    let result = match entry {
        "signature_limit" => signature_limit(),
        "fill_fields_limit" => fill_fields_limit(),
        "sig_units" => sig_units(&unhex(&take(&mut tokens)[1..])),
        "max_length_known" => max_length_known(
            flag(take(&mut tokens)), flag(take(&mut tokens)), flag(take(&mut tokens)),
        ),
        "option_count" => option_count(
            flag(take(&mut tokens)), flag(take(&mut tokens)), number(take(&mut tokens)),
        ),
        "pick_code_fields" => {
            let has_single = flag(take(&mut tokens));
            let max_known = flag(take(&mut tokens));
            let single_max = number(take(&mut tokens));
            let digits = number(take(&mut tokens));
            let lens: Vec<_> = tokens.by_ref().map(number).collect();
            pick_code_fields(has_single, max_known, single_max, digits, &lens)
        }
        "need_kinds_mask" => need_kinds_mask(number(take(&mut tokens)), number(take(&mut tokens))),
        _ => panic!("invalid case entry: {entry}"),
    };
    assert!(tokens.next().is_none());
    result.to_string()
}

#[cfg(pruv)]
fn measure<T>(
    cell: &str, inputs: &[T], rounds: usize,
    hand: impl Fn(&T) -> i64, pruv: impl Fn(&T) -> i64,
) {
    use std::{hint::black_box, time::Instant};

    fn sample<T>(inputs: &[T], evaluate: &impl Fn(&T) -> i64) -> (f64, i64) {
        let start = Instant::now();
        let checksum = inputs.iter().map(|input| evaluate(black_box(input))).sum::<i64>();
        (start.elapsed().as_nanos() as f64, black_box(checksum))
    }

    let mut hand_times = Vec::with_capacity(rounds);
    let mut pruv_times = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let (hand_result, pruv_result) = if round % 2 == 0 {
            (sample(inputs, &hand), sample(inputs, &pruv))
        } else {
            let pruv_result = sample(inputs, &pruv);
            (sample(inputs, &hand), pruv_result)
        };
        assert_eq!(hand_result.1, pruv_result.1, "{cell}, round {round}");
        hand_times.push(hand_result.0);
        pruv_times.push(pruv_result.0);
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
    let mut seed = 0x330f069fu32;
    let mut next = |limit| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) % limit
    };
    let forms: Vec<_> = (0..250_000).map(|i| {
        let digits = i64::from(next(9) + 1);
        let lens = (0..=next(12)).map(|_| i64::from(next(9) + 1)).collect::<Vec<_>>();
        (i % 3 != 0, i % 5 != 0, i64::from(next(11)) - 1, digits, lens)
    }).collect();
    measure("pick_code_fields M", &forms, rounds,
        |&(has, known, max, digits, ref lens)| hand::pick_code_fields(has, known, max, digits, lens),
        |&(has, known, max, digits, ref lens)| pick_code_fields(has, known, max, digits, lens));

    let signatures: Vec<_> = (0..128).map(|i| format!("{}😀", "a".repeat(99_936 + i))).collect();
    measure("sig_units L", &signatures, rounds,
        |sig| hand::sig_units(sig), |sig| sig_units(sig));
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
