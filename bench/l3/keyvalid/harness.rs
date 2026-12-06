// LMAP-OL harness. The runner fills the paths to the compiled and hand modules.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn unhex(hex: &str) -> String {
    if hex == "-" {
        return String::new();
    }
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn bit(word: &str) -> bool {
    match word {
        "0" => false,
        "1" => true,
        _ => panic!("invalid boolean {word}"),
    }
}

macro_rules! verdict {
    ($m:ident, $words:expr) => {{
        match $words {
            ["C"] => format!("{}|{}|{}", $m::provider_key_max(),
                $m::participant_key_min(), $m::participant_key_max()),
            ["S", ok, linux, basic, threw] =>
                $m::key_status_code(bit(ok), bit(linux), bit(basic), bit(threw)).to_string(),
            [kind, hex] => {
                let value = unhex(hex);
                let code = match *kind {
                    "A" => i64::from($m::valid_account_id(&value)),
                    "P" => i64::from($m::valid_person(&value)),
                    "V" => $m::valid_provider(&value),
                    "L" => $m::valid_slot(&value),
                    "E" => $m::person_end(&value),
                    "K" => $m::clean_provider_key(&value),
                    "Q" => $m::clean_participant_key(&value),
                    _ => panic!("unknown case kind {kind}"),
                };
                code.to_string()
            }
            _ => panic!("invalid case row {:?}", $words),
        }
    }};
}

fn xs(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn participant_keys(count: usize) -> Vec<String> {
    let mut state = 0x9E3779B97F4A7C15;
    let alphabet = ['a', 'Z', '9', 'é', '결', '😀'];
    let controls = ['\0', '\u{7f}', '\u{85}', '\u{2028}', '\u{2029}'];
    (0..count).map(|_| {
        let config = xs(&mut state) as usize;
        let target = 20 + config % 381;
        let mut remaining = target;
        let mut value = String::with_capacity(target);
        while remaining > 0 {
            let random = xs(&mut state) as usize;
            let mut ch = alphabet[random % alphabet.len()];
            if config % 16 == 0 && remaining == target / 2 {
                ch = controls[random % controls.len()];
            }
            if ch.len_utf16() > remaining {
                ch = 'a';
            }
            value.push(ch);
            remaining -= ch.len_utf16();
        }
        value
    }).collect()
}

fn identifier_pool() -> Vec<(String, String, String)> {
    let mut state = 0xD1B54A32D192ED03;
    (0..256).map(|i| {
        let random = xs(&mut state);
        let mut person = format!("{:08x}-abcd-ABCD-1234-{:012x}", random as u32, random >> 16);
        let mut account = format!("acc_{random:016x}");
        if i % 7 == 0 {
            person.pop();
        }
        if i % 5 == 0 {
            account.push('g');
        }
        let provider = ["anthropic", "openai", "openai:x"][i % 3];
        let slot = format!("{person}:{provider}");
        (person, account, slot)
    }).collect()
}

fn time_pair(rounds: usize, cell: &str, lanes: [&dyn Fn() -> u64; 2]) {
    assert!(rounds > 0);
    let mut times = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
    let mut allocs = [0, 0];
    let checks = lanes.map(|lane| black_box(lane()));
    assert_eq!(checks[0], checks[1], "cell {cell} warmup sums");
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let before = ALLOCS.load(Ordering::Relaxed);
            let start = Instant::now();
            let sum = black_box(lanes[lane]());
            let elapsed = start.elapsed().as_nanos();
            allocs[lane] += ALLOCS.load(Ordering::Relaxed) - before;
            times[lane].push(elapsed);
            assert_eq!(sum, checks[lane], "cell {cell} round {round} sum");
        }
    }
    for (i, name) in ["keyvalid_hand", "keyvalid_pruv"].iter().enumerate() {
        times[i].sort_unstable();
        let median = times[i][rounds / 2];
        let allocs = allocs[i] / rounds as u64;
        let sum = checks[i];
        println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{median},\"allocs_per_round\":{allocs},\"check\":{sum}}}");
    }
}

fn perf(rounds: usize, cell: &str) {
    match cell {
        "S" => {
            let key = "a".repeat(4096);
            time_pair(rounds, cell, [
                &|| (0..10_000).map(|_| hand::clean_provider_key(black_box(key.as_str())) as u64).sum(),
                &|| (0..10_000).map(|_| sol::clean_provider_key(black_box(key.as_str())) as u64).sum(),
            ]);
        }
        "M" => {
            let keys = participant_keys(100_000);
            time_pair(rounds, cell, [
                &|| keys.iter().map(|key| hand::clean_participant_key(black_box(key.as_str())) as u64).sum(),
                &|| keys.iter().map(|key| sol::clean_participant_key(black_box(key.as_str())) as u64).sum(),
            ]);
        }
        "L" => {
            let pool = identifier_pool();
            macro_rules! sum_ids {
                ($m:ident) => {
                    (0..512).map(|_| pool.iter().map(|(person, account, slot)| {
                        $m::valid_person(black_box(person.as_str())) as u64
                            + $m::valid_account_id(black_box(account.as_str())) as u64
                            + $m::valid_slot(black_box(slot.as_str())) as u64
                    }).sum::<u64>()).sum()
                };
            }
            time_pair(rounds, cell, [&|| sum_ids!(hand), &|| sum_ids!(sol)]);
        }
        _ => panic!("invalid perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, file] if mode == "cases" => {
            for line in std::fs::read_to_string(file).unwrap().lines() {
                let words: Vec<_> = line.split_whitespace().collect();
                let hand = verdict!(hand, words.as_slice());
                let pruv = verdict!(sol, words.as_slice());
                println!("{hand}\t{pruv}");
            }
        }
        [mode, rounds, cell] if mode == "perf" => perf(rounds.parse().unwrap(), cell),
        _ => panic!("usage: cases <file> | perf <rounds> <S|M|L>"),
    }
}
