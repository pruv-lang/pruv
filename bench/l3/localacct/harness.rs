#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Case packets use decimal facts and hex UTF-8. The dash encodes an empty string.
type Fields<'a> = std::str::SplitWhitespace<'a>;

fn number<T: std::str::FromStr>(fields: &mut Fields<'_>) -> T {
    fields.next().unwrap().parse().ok().unwrap()
}

fn text(fields: &mut Fields<'_>) -> String {
    let token = fields.next().unwrap();
    if token == "-" {
        return String::new();
    }
    assert_eq!(token.len() % 2, 0);
    String::from_utf8((0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn strings(fields: &mut Fields<'_>) -> Vec<String> {
    (0..number(fields)).map(|_| text(fields)).collect()
}

fn hex(text: &str) -> String {
    if text.is_empty() {
        return "-".into();
    }
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn list(values: Vec<String>) -> String {
    values.iter().map(|s| hex(s)).collect::<Vec<_>>().join(",")
}

fn optional(value: Option<impl std::fmt::Debug>) -> String {
    value.map_or_else(|| "-".into(), |v| format!("{v:?}"))
}

macro_rules! facts {
    ($m:ident, $name:ident, $mask:expr, $($field:ident: $bit:literal),+) => {
        $m::$name { $($field: ($mask & (1 << $bit)) != 0),+ }
    };
}

macro_rules! form {
    ($m:ident, $mask:expr) => {
        facts!($m, FormFacts, $mask, ready: 0, has_server: 1, manual: 2, typed_same: 3)
    };
}

macro_rules! row {
    ($m:ident, $mask:expr) => {
        facts!($m, RowFacts, $mask, has_state: 0, pending: 1, asked: 2, failed: 3, err: 4, on: 5)
    };
}

// key 0 is `product === undefined` (None), 1..9 the products in enum order
macro_rules! product {
    ($key:path, $some:path, $none:expr, $n:expr) => {{
        use $key::*;
        match $n {
            0 => $none,
            n => $some([Ollama, LmStudio, LlamaCpp, Vllm, Jan, Sglang, KoboldCpp, TgWebui, Lemonade].into_iter().nth(n - 1).unwrap()),
        }
    }};
}

fn suffixes(values: impl IntoIterator<Item = (bool, u32)>) -> String {
    values.into_iter().map(|(numbered, n)| format!("{}:{n}", u8::from(numbered)))
        .collect::<Vec<_>>().join(",")
}

#[cfg(not(pruv_llvm))]
fn sol_servers(keys: &[usize]) -> Vec<sol::Server> {
    keys.iter().map(|&n| sol::Server { product: product!(sol::LocalProduct, Some, None, n) }).collect()
}
#[cfg(pruv_llvm)]
fn sol_servers(keys: &[usize]) -> sol::pruv_owned::PruvOwned<sol::pruv_elements::Server> {
    use sol::pruv_elements::{LocalProduct, PruvOption, Server};
    let mut input = sol::pruv_owned::PruvOwned::with_capacity(keys.len());
    for &n in keys {
        input.push(Server { product: product!(LocalProduct, PruvOption::Some, PruvOption::None, n) });
    }
    input
}

fn hand_servers(keys: &[usize]) -> Vec<hand::Server> {
    keys.iter().map(|&n| hand::Server { product: product!(hand::LocalProduct, Some, None, n) }).collect()
}

fn sol_suffixes(keys: &[usize]) -> String {
    suffixes(sol::name_suffixes(&sol_servers(keys)).as_slice().iter().map(|s| (s.numbered, s.n)))
}

#[cfg(not(pruv_llvm))]
type SolRows = Vec<sol::AccountUrl>;
#[cfg(pruv_llvm)]
type SolRows = sol::pruv_owned::PruvOwned<sol::pruv_elements::AccountUrl>;

fn sol_rows(rows: &[hand::AccountUrl]) -> SolRows {
    #[cfg(not(pruv_llvm))]
    {
        rows.iter().map(|r| sol::AccountUrl { local: r.local, base_url: r.base_url.clone() }).collect()
    }
    #[cfg(pruv_llvm)]
    {
        let mut input = SolRows::with_capacity(rows.len());
        for r in rows {
            input.push(sol::pruv_elements::AccountUrl {
                local: r.local,
                base_url: sol::pruv_owned::PruvOwned::from_str(&r.base_url),
            });
        }
        input
    }
}

fn sol_toggle(text: &str, name: &str, on: bool) -> String {
    let out = sol::toggle_model_text(text, name, on);
    #[cfg(pruv_llvm)]
    let out = out.into_string().unwrap();
    out
}

fn check(line: &str) -> (String, String) {
    let mut fields = line.split_whitespace();
    let op = fields.next().unwrap();
    let result = match op {
        "product_of" => {
            let (host, path, port) = (text(&mut fields), text(&mut fields), text(&mut fields));
            (hand::product_of(&host, &path, &port).to_string(), sol::product_of(&host, &path, &port).to_string())
        }
        "product_kind" => {
            let (host, port) = (text(&mut fields), text(&mut fields));
            (optional(hand::product_kind(&host, &port)), optional(sol::product_kind(&host, &port)))
        }
        "name_suffixes" => {
            let keys: Vec<usize> = (0..number(&mut fields)).map(|_| number(&mut fields)).collect();
            (suffixes(hand::name_suffixes(&hand_servers(&keys)).into_iter().map(|s| (s.numbered, s.n))), sol_suffixes(&keys))
        }
        "parse_names" => {
            let input = text(&mut fields);
            (list(hand::parse_names(&input)), list(sol::parse_names(&input)))
        }
        "toggle_model_text" => {
            let (input, name) = (text(&mut fields), text(&mut fields));
            let on = number::<u8>(&mut fields) == 1;
            (hex(&hand::toggle_model_text(&input, &name, on)), hex(&sol_toggle(&input, &name, on)))
        }
        "local_choice" => {
            let mask: u32 = number(&mut fields);
            let (models, picked) = (strings(&mut fields), strings(&mut fields));
            (optional(hand::local_choice(form!(hand, mask), &models, &picked)),
             optional(sol::local_choice(form!(sol, mask), &models, &picked)))
        }
        "picked_models" => {
            let (models, picked) = (strings(&mut fields), strings(&mut fields));
            (list(hand::picked_models(&models, &picked)), list(sol::picked_models(&models, &picked)))
        }
        "default_name_index" => {
            let (base, taken) = (text(&mut fields), strings(&mut fields));
            (hand::default_name_index(&base, &taken).to_string(), sol::default_name_index(&base, &taken).to_string())
        }
        "account_urls" => {
            let rows = (0..number(&mut fields)).map(|_| hand::AccountUrl {
                local: number::<u8>(&mut fields) == 1,
                base_url: text(&mut fields),
            }).collect::<Vec<_>>();
            (list(hand::account_urls(&rows)), list(sol::account_urls(&sol_rows(&rows))))
        }
        "scan_batch" => {
            let max = number(&mut fields);
            let (urls, asked) = (strings(&mut fields), strings(&mut fields));
            (list(hand::scan_batch(&urls, &asked, max)), list(sol::scan_batch(&urls, &asked, max)))
        }
        "row_status" => {
            let mask: u32 = number(&mut fields);
            (format!("{:?}", hand::row_status(row!(hand, mask))),
             format!("{:?}", sol::row_status(row!(sol, mask))))
        }
        "scan_max_urls" => (hand::scan_max_urls().to_string(), sol::scan_max_urls().to_string()),
        _ => panic!("unknown case {op}"),
    };
    assert!(fields.next().is_none());
    result
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> u64) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        let allocations = ALLOCS.load(Relaxed);
        samples.push((ns, allocations));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum}");
}

fn text_weight(list: &[String]) -> u64 {
    list.iter().map(|s| s.len() as u64 + 1).sum()
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    let is_hand = lane == "hand";
    match cell {
        "parse_names" | "toggle_model_text" => {
            let inputs: Vec<String> = (1..=200).map(|n| {
                (0..n).map(|i| format!(" \tmodel {}\r\n", i % 61)).collect()
            }).collect();
            measure(rounds, 100_000, |i| {
                let text = &inputs[i % inputs.len()];
                if cell == "parse_names" {
                    let out = if is_hand { hand::parse_names(text) } else { sol::parse_names(text) };
                    text_weight(&out)
                } else {
                    let on = i % 3 != 0;
                    let out = if is_hand { hand::toggle_model_text(text, "model 17", on) }
                        else { sol_toggle(text, "model 17", on) };
                    out.len() as u64
                }
            });
        }
        "default_name_index" => {
            let inputs: Vec<Vec<String>> = (0..=64).map(|n| {
                (1..=n).map(|i| if i == 1 { "lm studio".into() } else { format!("lm studio {i}") }).collect()
            }).collect();
            measure(rounds, 100_000, |i| {
                let taken = &inputs[i % inputs.len()];
                let n = if is_hand { hand::default_name_index("LM Studio", taken) }
                    else { sol::default_name_index("LM Studio", taken) };
                u64::from(n)
            });
        }
        "account_urls" => {
            let hand_inputs: Vec<Vec<_>> = (0..=200).map(|n| (0..n).map(|i| hand::AccountUrl {
                local: i % 3 != 0,
                base_url: if i % 7 == 0 { String::new() } else { format!("http://localhost:{}", 2100 + i % 79) },
            }).collect()).collect();
            if is_hand {
                measure(rounds, 100_000, |i| text_weight(&hand::account_urls(&hand_inputs[i % hand_inputs.len()])));
            } else {
                let inputs: Vec<_> = hand_inputs.iter().map(|rows| sol_rows(rows)).collect();
                measure(rounds, 100_000, |i| text_weight(&sol::account_urls(&inputs[i % inputs.len()])));
            }
        }
        "scan_batch" => {
            let inputs: Vec<Vec<String>> = (0..=40).map(|n| {
                (0..n).map(|i| format!("http://localhost:{}", 2100 + i)).collect()
            }).collect();
            let asked = inputs[40].iter().step_by(3).cloned().collect();
            measure(rounds, 100_000, |i| {
                let urls = &inputs[i % inputs.len()];
                let max = (i % 21) as u32;
                let out = if is_hand { hand::scan_batch(urls, &asked, max) }
                    else { sol::scan_batch(urls, &asked, max) };
                text_weight(&out)
            });
        }
        "product_of" => {
            let hosts = ["LOCALHOST", "[::1]", "127.0.0.1", "remote"];
            let ports = ["11434", "1234", "9931", "8080", "8000", "1337", "30000", "5001", "5000", "13305", ""];
            let operation = if is_hand { hand::product_of } else { sol::product_of };
            measure(rounds, 1_000_000, |i| {
                operation(hosts[i % hosts.len()], if i % 5 == 0 { "/v1" } else { "/" }, ports[i % ports.len()]) as u64
            });
        }
        "name_suffixes" => {
            // 0..=64 servers, a mix of None and repeated products
            let keys: Vec<Vec<usize>> = (0..=64).map(|n| (0..n).map(|i| (i * 7 + n) % 10).collect()).collect();
            if is_hand {
                let inputs: Vec<_> = keys.iter().map(|k| hand_servers(k)).collect();
                measure(rounds, 100_000, |i| hand::name_suffixes(&inputs[i % inputs.len()]).iter().map(|s| u64::from(s.n)).sum());
            } else {
                let inputs: Vec<_> = keys.iter().map(|k| sol_servers(k)).collect();
                measure(rounds, 100_000, |i| sol::name_suffixes(&inputs[i % inputs.len()]).as_slice().iter().map(|s| u64::from(s.n)).sum());
            }
        }
        "row_status" => measure(rounds, 1_000_000, |i| {
            let mask = (i % 64) as u32;
            if is_hand { hand::row_status(row!(hand, mask)) as u64 }
            else { sol::row_status(row!(sol, mask)) as u64 }
        }),
        _ => panic!("unknown perf cell {cell}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        other => panic!("unknown mode {other}"),
    }
}
