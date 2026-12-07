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

#[cfg(pruv_llvm)]
use sol::pruv_elements as abi;
#[cfg(not(pruv_llvm))]
use sol as abi;

fn optional_text(fields: &mut Fields<'_>) -> Option<String> {
    let mut lookahead = fields.clone();
    if lookahead.next() == Some("~") {
        fields.next();
        None
    } else {
        Some(text(fields))
    }
}

fn flag(mask: u32, bit: u32) -> bool {
    mask & (1 << bit) != 0
}

macro_rules! variants {
    ($name:ident, $kind:ident, $($variant:ident),+) => {
        macro_rules! $name {
            ($m:ident, $index:expr) => {{
                use $m::$kind::*;
                [$($variant),+].into_iter().nth($index).unwrap()
            }};
        }
    };
}

variants!(engine, Engine, Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor);
variants!(status, RowStatus, Checking, Failed, On, Off);
variants!(product, Product, Ollama, LmStudio, LlamaCpp, Vllm, Jan, Sglang, KoboldCpp, TgWebui, Lemonade);

macro_rules! scan {
    ($m:ident, $mask:expr) => {
        $m::ScanFacts {
            has_state: flag($mask, 0), asked: flag($mask, 1), pending: flag($mask, 2),
            failed: flag($mask, 3), err: flag($mask, 4), on: flag($mask, 5),
        }
    };
}

macro_rules! server_code {
    ($m:ident, $result:expr) => {
        match $result {
            $m::ServerName::Unknown => 0,
            $m::ServerName::Host => 1,
            $m::ServerName::Known(p) => 2 + p as usize,
        }
    };
}

const SERVER_NAMES: [&str; 11] = [
    "Unknown", "Host", "Known(Ollama)", "Known(LmStudio)", "Known(LlamaCpp)", "Known(Vllm)",
    "Known(Jan)", "Known(Sglang)", "Known(KoboldCpp)", "Known(TgWebui)", "Known(Lemonade)",
];

type Account = (usize, u32);
type Row = (usize, String, usize);
type Item = (String, String);

#[cfg(not(pruv_llvm))]
type SolVec<T> = Vec<T>;
#[cfg(pruv_llvm)]
type SolVec<T> = sol::pruv_owned::PruvOwned<T>;

#[cfg(pruv_llvm)]
use sol::pruv_owned::PruvElement as SolElement;
#[cfg(not(pruv_llvm))]
trait SolElement {}
#[cfg(not(pruv_llvm))]
impl<T> SolElement for T {}

fn sol_vec<T: SolElement>(items: impl ExactSizeIterator<Item = T>) -> SolVec<T> {
    let mut out = SolVec::with_capacity(items.len());
    for item in items {
        out.push(item);
    }
    out
}

#[cfg(pruv_llvm)]
fn sol_text(s: &str) -> sol::pruv_owned::PruvOwned<u8> {
    sol::pruv_owned::PruvOwned::from_slice(s.as_bytes())
}

#[cfg(not(pruv_llvm))]
fn sol_text(s: &str) -> String {
    s.to_owned()
}

macro_rules! accounts {
    ($m:ident, $input:expr) => {
        $input.iter().map(|&(engine, mask)| $m::AccountFacts {
            engine: engine!($m, engine), local: flag(mask, 0), has_base_url: flag(mask, 1),
        })
    };
}
macro_rules! rows {
    ($m:ident, $input:expr, $copy:expr) => {
        $input.iter().map(|(engine, account, status)| $m::RowFacts {
            engine: engine!($m, *engine), account: $copy(account), status: status!($m, *status),
        })
    };
}
macro_rules! items {
    ($m:ident, $input:expr, $copy:expr) => {
        $input.iter().map(|(label, id)| $m::Item { label: $copy(label), id: $copy(id) })
    };
}

fn hand_selected(rows: &Vec<hand::RowFacts>, pe: usize, picked: &Option<String>,
                 oe: usize, own: &Option<String>) -> Option<usize> {
    match hand::selected_row(rows, engine!(hand, pe), picked, engine!(hand, oe), own) {
        hand::SelectedRow::NoRow => None,
        hand::SelectedRow::At(index) => Some(index),
    }
}

fn sol_selected(rows: &SolVec<abi::RowFacts>, pe: usize, picked: &Option<String>,
                oe: usize, own: &Option<String>) -> Option<usize> {
    let (picked_engine, own_engine) = (engine!(sol, pe), engine!(sol, oe));
    match sol::selected_row(rows, picked_engine, picked, own_engine, own) {
        sol::SelectedRow::NoRow => None,
        sol::SelectedRow::At(index) => Some(usize::try_from(index).unwrap()),
    }
}

fn hand_server(mask: u32, code: Option<usize>) -> usize {
    server_code!(hand, hand::server_name(hand::HostFacts {
        parsed: flag(mask, 0), loopback: flag(mask, 1), product: code.map(|i| product!(hand, i)),
    }))
}

fn sol_server(mask: u32, code: Option<usize>) -> usize {
    let product = code.map(|i| product!(sol, i));
    let input = sol::HostFacts { parsed: flag(mask, 0), loopback: flag(mask, 1), product };
    server_code!(sol, sol::server_name(input))
}

fn sol_status(mask: u32) -> usize {
    let input = scan!(sol, mask);
    sol::row_status(input) as usize
}

fn sol_models(status: usize, models: &Vec<String>) -> Vec<String> {
    let status = status!(sol, status);
    sol::model_names(status, models)
}

fn refs(values: impl Iterator<Item = (usize, u32)>) -> String {
    values.map(|(engine, index)| format!("{engine}:{index}")).collect::<Vec<_>>().join(",")
}

fn sol_resolve(items: &SolVec<abi::Item>, name: &str) -> Option<String> {
    sol::resolve_id(items, name)
}

fn check(line: &str) -> (String, String) {
    let mut fields = line.split_whitespace();
    let result = match fields.next().unwrap() {
        "local_rows" => {
            let input: Vec<Account> = (0..number(&mut fields))
                .map(|_| (number(&mut fields), number(&mut fields))).collect();
            let hand = hand::local_rows(&accounts!(hand, input).collect());
            let pruv = sol::local_rows(&sol_vec(accounts!(abi, input)));
            // Match by reference because the LLVM ABI enum is not Copy.
            let pruv = pruv.as_slice().iter().map(|r| {
                use abi::Engine::*;
                let engine = match &r.engine {
                    Codex => 0, Claude => 1, Agy => 2, Grok => 3, Opencode => 4,
                    Kiro => 5, Qwen => 6, Gemini => 7, Copilot => 8, Cursor => 9,
                };
                (engine, r.index)
            });
            (refs(hand.into_iter().map(|r| (r.engine as usize, r.index))), refs(pruv))
        }
        "row_status" => {
            let mask = number(&mut fields);
            ((hand::row_status(scan!(hand, mask)) as usize).to_string(), sol_status(mask).to_string())
        }
        "server_name" => {
            let mask = number(&mut fields);
            let product = number::<usize>(&mut fields).checked_sub(1);
            (SERVER_NAMES[hand_server(mask, product)].into(), SERVER_NAMES[sol_server(mask, product)].into())
        }
        "selected_row" => {
            let rows: Vec<Row> = (0..number(&mut fields))
                .map(|_| (number(&mut fields), text(&mut fields), number(&mut fields))).collect();
            let (pe, picked) = (number(&mut fields), optional_text(&mut fields));
            let (oe, own) = (number(&mut fields), optional_text(&mut fields));
            let render = |at: Option<usize>| at.map_or_else(|| "-1".into(), |n| n.to_string());
            let hand = hand_selected(&rows!(hand, rows, String::clone).collect(), pe, &picked, oe, &own);
            let pruv = sol_selected(&sol_vec(rows!(abi, rows, sol_text)), pe, &picked, oe, &own);
            (render(hand), render(pruv))
        }
        "resolve_id" => {
            let items: Vec<Item> = (0..number(&mut fields))
                .map(|_| (text(&mut fields), text(&mut fields))).collect();
            let name = text(&mut fields);
            let render = |value: Option<String>| value.as_deref().map_or_else(|| "~".into(), hex);
            (render(hand::resolve_id(&items!(hand, items, String::clone).collect(), &name)),
             render(sol_resolve(&sol_vec(items!(abi, items, sol_text)), &name)))
        }
        "model_names" => {
            let status = number(&mut fields);
            let models = strings(&mut fields);
            (list(hand::model_names(status!(hand, status), &models)), list(sol_models(status, &models)))
        }
        "is_local_account" => {
            let mask = number(&mut fields);
            let (a, b, c, d) = (flag(mask, 0), flag(mask, 1), flag(mask, 2), flag(mask, 3));
            (u8::from(hand::is_local_account(a, b, c, d)).to_string(),
             u8::from(sol::is_local_account(a, b, c, d)).to_string())
        }
        other => panic!("unknown case {other}"),
    };
    assert!(fields.next().is_none(), "trailing fields in {line}");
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

fn selected_inputs() -> Vec<Vec<Row>> {
    (0..=64).flat_map(|n| (0..4).map(move |stage| {
        (0..n).map(|i| (i % 10, format!("account {i}"), if stage == 2 && i + 1 == n { 2 } else { 3 }))
            .collect()
    })).collect()
}

fn selection_weights<T>(rounds: usize, inputs: &[T],
                        select: impl Fn(&T, usize, &Option<String>, usize, &Option<String>) -> Option<usize>) {
    let keys: Vec<_> = (0usize..=64).map(|n| n.checked_sub(1).map(|i| format!("account {i}"))).collect();
    let stale = Some(String::from("stale"));
    measure(rounds, 100_000, |i| {
        let packet = i % inputs.len();
        let (n, stage) = (packet / 4, packet % 4);
        let engine = n.saturating_sub(1) % 10;
        let picked = if stage == 0 { &keys[n] } else { &stale };
        let own = if stage == 1 { &keys[n] } else { &None };
        select(&inputs[packet], engine, picked, engine, own).map_or(0, |at| at as u64 + 1)
    });
}

fn resolver_weights<T>(rounds: usize, inputs: &[T], resolve: impl Fn(&T, &str) -> Option<String>) {
    let names: Vec<_> = (0..=500).map(|n: usize|
        [format!("model {}", n.saturating_sub(1)), format!("id {}", n.saturating_sub(1))]).collect();
    measure(rounds, 100_000, |i| {
        let (n, query) = ((i / 3) % inputs.len(), i % 3);
        let name = if query == 2 { "missing" } else { &names[n][query] };
        resolve(&inputs[n], name).map_or(0, |id| id.len() as u64 + 1)
    });
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    let is_hand = lane == "hand";
    match cell {
        "selected_row" => {
            let inputs = selected_inputs();
            if is_hand {
                let inputs: Vec<_> = inputs.iter().map(|rows| rows!(hand, rows, String::clone).collect()).collect();
                selection_weights(rounds, &inputs, hand_selected);
            } else {
                let inputs: Vec<_> = inputs.iter().map(|rows| sol_vec(rows!(abi, rows, sol_text))).collect();
                selection_weights(rounds, &inputs, sol_selected);
            }
        }
        "resolve_id" => {
            let inputs: Vec<Vec<Item>> = (0..=500).map(|n|
                (0..n).map(|i| (format!("model {i}"), format!("id {i}"))).collect()).collect();
            if is_hand {
                let inputs: Vec<_> = inputs.iter().map(|items| items!(hand, items, String::clone).collect()).collect();
                resolver_weights(rounds, &inputs, hand::resolve_id);
            } else {
                let inputs: Vec<_> = inputs.iter().map(|items| sol_vec(items!(abi, items, sol_text))).collect();
                resolver_weights(rounds, &inputs, sol_resolve);
            }
        }
        "local_rows" => {
            let inputs: Vec<Vec<Account>> = (0..=64).map(|n|
                (0..n).map(|i| (i % 10, (i % 4) as u32)).collect()).collect();
            if is_hand {
                let inputs: Vec<_> = inputs.iter().map(|rows| accounts!(hand, rows).collect()).collect();
                measure(rounds, 100_000, |i| hand::local_rows(&inputs[i % inputs.len()]).len() as u64);
            } else {
                let inputs: Vec<_> = inputs.iter().map(|rows| sol_vec(accounts!(abi, rows))).collect();
                measure(rounds, 100_000, |i| sol::local_rows(&inputs[i % inputs.len()]).as_slice().len() as u64);
            }
        }
        "model_names" => {
            let inputs: Vec<Vec<String>> = (0..=500).map(|n|
                (0..n).map(|i| format!("model {i}")).collect()).collect();
            measure(rounds, 100_000, |i| {
                let status = i % 4;
                let models = &inputs[(i / 4) % inputs.len()];
                let out = if is_hand { hand::model_names(status!(hand, status), models) }
                    else { sol_models(status, models) };
                out.iter().map(|s| s.len() as u64 + 1).sum()
            });
        }
        "row_status" => measure(rounds, 1_000_000, |i| {
            let mask = (i % 64) as u32;
            if is_hand { hand::row_status(scan!(hand, mask)) as u64 }
            else { sol_status(mask) as u64 }
        }),
        "server_name" => {
            let operation = if is_hand { hand_server } else { sol_server };
            measure(rounds, 1_000_000, |i| operation((i % 4) as u32, ((i / 4) % 10).checked_sub(1)) as u64);
        }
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
