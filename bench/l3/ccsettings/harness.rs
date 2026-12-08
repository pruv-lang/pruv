#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;

mod rust_storage {
    pub fn text(value: String) -> String { value }
    pub fn optional(value: Option<String>) -> Option<String> { value }
    pub fn vector<T>(values: Vec<T>) -> Vec<T> { values }
    pub fn record_format<T>(value: T) -> T { value }
}

mod hand_lane {
    pub use super::{hand::*, rust_storage::*};
}

#[cfg(not(llvm))]
mod pruv_lane {
    pub use super::{rust_storage::*, sol::*};
}

#[cfg(llvm)]
mod pruv_lane {
    // Entry arguments like Option<String> and &[String] use Rust types.
    // Owned fields within their ABI records use PruvOwned and PruvOption.
    pub use super::sol::{
        address, completion_active, completion_blocked_name, completion_mark, completion_open,
        completion_shown, current_setting, disabled, discard_form, draft_dirty, form_of_setting,
        load_disabled, model_list, provider_list, status_pick, usable_accounts, Format,
    };
    pub use super::sol::pruv_elements::{Account, DirtyIn, Engine, ModelsIn};
    use super::sol::{pruv_elements::PruvOption, pruv_owned::PruvOwned};

    pub fn text(value: String) -> PruvOwned<u8> {
        PruvOwned::from_str(&value)
    }

    pub fn optional(value: Option<String>) -> PruvOption<PruvOwned<u8>> {
        match value {
            Some(value) => PruvOption::Some(text(value)),
            None => PruvOption::None,
        }
    }

    pub fn vector<T: super::sol::pruv_owned::PruvElement>(values: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(values.len());
        for value in values {
            out.push(value);
        }
        out
    }

    pub fn record_format(value: Format) -> super::sol::pruv_elements::Format {
        use super::sol::pruv_elements::Format as Field;
        match value {
            Format::Suffix => Field::Suffix,
            Format::Qwen => Field::Qwen,
            Format::Codellama => Field::Codellama,
            Format::Deepseek => Field::Deepseek,
            Format::Starcoder => Field::Starcoder,
        }
    }
}

#[cfg(not(llvm))]
use sol as pruv_output;
#[cfg(llvm)]
use sol::pruv_elements as pruv_output;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Packet<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Packet<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn count(&mut self) -> usize { self.word().parse().unwrap() }
    fn bit(&mut self) -> bool { self.word() == "1" }
    fn opt(&mut self) -> Option<String> {
        let word = self.word();
        if word == "-" { return None; }
        let hex = word.strip_prefix('x').unwrap();
        let bytes = (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        Some(String::from_utf8(bytes).unwrap())
    }
    fn text(&mut self) -> String { self.opt().unwrap() }
    fn texts(&mut self) -> Vec<String> { (0..self.count()).map(|_| self.text()).collect() }
}
trait Text {
    fn as_text(&self) -> &str;
}
impl Text for String {
    fn as_text(&self) -> &str { self }
}
#[cfg(llvm)]
impl Text for sol::pruv_owned::PruvOwned<u8> {
    // Timed code must not pay a UTF-8 scan on this lane only; the hand lane's String is not scanned and cases compare against hand output.
    fn as_text(&self) -> &str { unsafe { std::str::from_utf8_unchecked(self.as_slice()) } }
}

fn hex(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2 + 1);
    out.push('x');
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

trait Output {
    fn encode(&self) -> String;
    fn digest(&self) -> u64;
}
fn digest(value: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    hash.finish()
}
impl Output for bool {
    fn encode(&self) -> String { u8::from(*self).to_string() }
    fn digest(&self) -> u64 { digest(self) }
}
impl Output for String {
    fn encode(&self) -> String { hex(self) }
    fn digest(&self) -> u64 { digest(self) }
}
impl Output for Option<String> {
    fn encode(&self) -> String { self.as_deref().map_or_else(|| "-".into(), hex) }
    fn digest(&self) -> u64 { digest(self) }
}
#[cfg(llvm)]
impl Output for sol::pruv_owned::PruvOwned<u8> {
    fn encode(&self) -> String { hex(self.as_text()) }
    fn digest(&self) -> u64 { digest(self.as_text()) }
}

macro_rules! text_option {
    ($value:expr, $option:ident) => {
        match $value {
            $option::Some(text) => Some(text.as_text()),
            $option::None => None,
        }
    };
}

#[cfg(llvm)]
use sol::pruv_elements::PruvOption;
#[cfg(llvm)]
impl Output for PruvOption<sol::pruv_owned::PruvOwned<u8>> {
    fn encode(&self) -> String { text_option!(self, PruvOption).map_or_else(|| "-".into(), hex) }
    fn digest(&self) -> u64 { digest(text_option!(self, PruvOption)) }
}

impl Output for Vec<String> {
    fn encode(&self) -> String {
        let mut out = self.len().to_string();
        for text in self { write!(out, " {}", hex(text)).unwrap(); }
        out
    }
    fn digest(&self) -> u64 { digest(self) }
}

macro_rules! output_types {
    ($lane:ident, $option:ident) => {
        impl Output for $lane::Mark {
            fn encode(&self) -> String {
                let kind = match self.kind {
                    $lane::MarkKind::Hidden => "Hidden",
                    $lane::MarkKind::Blocked => "Blocked",
                    $lane::MarkKind::NotReady => "NotReady",
                    $lane::MarkKind::Failure => "Failure",
                    $lane::MarkKind::Fine => "Fine",
                };
                format!("{kind} {} {} {}", self.problem.encode(), self.host.encode(), self.model.encode())
            }
            fn digest(&self) -> u64 {
                // Hash the hand enum's discriminant on both lanes.
                let kind = match self.kind {
                    $lane::MarkKind::Hidden => hand::MarkKind::Hidden,
                    $lane::MarkKind::Blocked => hand::MarkKind::Blocked,
                    $lane::MarkKind::NotReady => hand::MarkKind::NotReady,
                    $lane::MarkKind::Failure => hand::MarkKind::Failure,
                    $lane::MarkKind::Fine => hand::MarkKind::Fine,
                };
                digest((
                    std::mem::discriminant(&kind),
                    text_option!(&self.problem, $option),
                    text_option!(&self.host, $option),
                    text_option!(&self.model, $option),
                ))
            }
        }
        impl Output for $lane::FormOut {
            fn encode(&self) -> String {
                let format = match self.format {
                    $lane::Format::Suffix => "suffix",
                    $lane::Format::Qwen => "qwen",
                    $lane::Format::Codellama => "codellama",
                    $lane::Format::Deepseek => "deepseek",
                    $lane::Format::Starcoder => "starcoder",
                };
                format!("{} {} {} {format}", self.provider.encode(), self.base_url.encode(), self.model.encode())
            }
            fn digest(&self) -> u64 {
                let format = match self.format {
                    $lane::Format::Suffix => hand::Format::Suffix,
                    $lane::Format::Qwen => hand::Format::Qwen,
                    $lane::Format::Codellama => hand::Format::Codellama,
                    $lane::Format::Deepseek => hand::Format::Deepseek,
                    $lane::Format::Starcoder => hand::Format::Starcoder,
                };
                digest((
                    self.provider.as_text(),
                    self.base_url.as_text(),
                    self.model.as_text(),
                    std::mem::discriminant(&format),
                ))
            }
        }
        impl Output for $lane::Cur {
            fn encode(&self) -> String {
                match self {
                    $lane::Cur::NeedModel => "NeedModel -".into(),
                    $lane::Cur::NeedAddress => "NeedAddress -".into(),
                    $lane::Cur::Address(text) => format!("Address {}", text.encode()),
                    $lane::Cur::Account(text) => format!("Account {}", text.encode()),
                }
            }
            fn digest(&self) -> u64 {
                match self {
                    $lane::Cur::NeedModel => digest(0u8),
                    $lane::Cur::NeedAddress => digest(1u8),
                    $lane::Cur::Address(text) => digest((2u8, text.as_text())),
                    $lane::Cur::Account(text) => digest((3u8, text.as_text())),
                }
            }
        }
    };
}
output_types!(hand, Option);
#[cfg(not(llvm))]
output_types!(pruv_output, Option);
#[cfg(llvm)]
output_types!(pruv_output, PruvOption);

macro_rules! operation {
    ($lane:ident, $line:expr, $method:ident) => {{
        let mut p = Packet($line.split_whitespace());
        let parse_format = |word| match word {
            "suffix" => $lane::Format::Suffix,
            "qwen" => $lane::Format::Qwen,
            "codellama" => $lane::Format::Codellama,
            "deepseek" => $lane::Format::Deepseek,
            "starcoder" => $lane::Format::Starcoder,
            _ => panic!("bad format {word}"),
        };
        let entry = p.word();
        match entry {
            "address" => Box::new(move || $lane::address().$method()),
            "blocked" => {
                let path = p.text();
                Box::new(move || $lane::completion_blocked_name(&path).$method())
            }
            "shown" => {
                let (local, remote, supports, view) = (p.bit(), p.bit(), p.bit(), p.bit());
                Box::new(move || $lane::completion_shown(local, remote, supports, view).$method())
            }
            "open" => {
                let (local, shown, input) = (p.bit(), p.bit(), p.bit());
                Box::new(move || $lane::completion_open(local, shown, input).$method())
            }
            "active" => {
                let (open, ready, enabled, path) = (p.bit(), p.bit(), p.bit(), p.text());
                Box::new(move || $lane::completion_active(open, ready, enabled, &path).$method())
            }
            "mark" => {
                let (open, enabled, path, ready) = (p.bit(), p.bit(), p.text(), p.bit());
                let (failure, problem, host, model) = (p.opt(), p.opt(), p.text(), p.text());
                Box::new(move || $lane::completion_mark(open, enabled, &path, ready, &failure, &problem, &host, &model).$method())
            }
            "accounts" => {
                let accounts: Vec<_> = (0..p.count()).map(|_| $lane::Account {
                    engine: match p.word() {
                        "codex" => $lane::Engine::Codex,
                        "grok" => $lane::Engine::Grok,
                        "claude" => $lane::Engine::Claude,
                        engine => panic!("bad engine {engine}"),
                    },
                    id: $lane::text(p.text()), local: p.bit(), custom: p.bit(), messages: p.bit(),
                    models: $lane::vector(p.texts().into_iter().map($lane::text).collect()),
                }).collect();
                let accounts = $lane::vector(accounts);
                Box::new(move || $lane::usable_accounts(black_box(&accounts)).$method())
            }
            "form" | "discard" => {
                let has = entry == "form" || p.bit();
                let (account, id, url, model) = (p.bit(), p.text(), p.opt().unwrap_or_default(), p.text());
                let format = parse_format(p.word());
                if entry == "form" {
                    Box::new(move || $lane::form_of_setting(account, &id, &url, &model, format).$method())
                } else {
                    Box::new(move || $lane::discard_form(has, account, &id, &url, &model, format).$method())
                }
            }
            "dirty" => {
                let input = $lane::DirtyIn {
                    edited: p.bit(), has: p.bit(), s_account: p.bit(), s_id: $lane::text(p.text()),
                    s_address: $lane::optional(p.opt()), s_model: $lane::text(p.text()),
                    s_format: $lane::record_format(parse_format(p.word())),
                    f_provider: $lane::text(p.text()), f_address: $lane::text(p.text()),
                    f_model: $lane::text(p.text()),
                    f_format: $lane::record_format(parse_format(p.word())),
                    address_id: $lane::text(p.text()),
                };
                Box::new(move || $lane::draft_dirty(black_box(&input)).$method())
            }
            "current" => {
                let (provider, model, url, address) = (p.text(), p.text(), p.text(), p.text());
                Box::new(move || $lane::current_setting(black_box(&provider), &model, &url, &address).$method())
            }
            "providers" => {
                let (provider, ids) = (p.text(), p.texts());
                Box::new(move || $lane::provider_list(&ids, &provider).$method())
            }
            "models" => {
                let input = $lane::ModelsIn {
                    current: $lane::optional(p.opt()),
                    listed: $lane::vector(p.texts().into_iter().map($lane::text).collect()),
                };
                Box::new(move || $lane::model_list(black_box(&input)).$method())
            }
            "disabled" => {
                let (snapshot, backend, busy, input) = (p.bit(), p.bit(), p.bit(), p.bit());
                Box::new(move || $lane::disabled(snapshot, backend, busy, input).$method())
            }
            "load" => {
                let (disabled, url) = (p.bit(), p.text());
                Box::new(move || $lane::load_disabled(disabled, &url).$method())
            }
            "status" => {
                let (text, enabled, ready, problem) = (p.text(), p.bit(), p.bit(), p.opt());
                Box::new(move || $lane::status_pick(&text, enabled, ready, &problem).$method())
            }
            _ => panic!("bad entry {entry}"),
        }
    }};
}

fn perf(rounds: usize, calls: usize, cell: &str, lane: &str) {
    let input = std::fs::read_to_string(format!("perf-{cell}.txt")).unwrap();
    let operations: Vec<Box<dyn Fn() -> u64>> = input.lines().map(|line| {
        let operation: Box<dyn Fn() -> u64> = match lane {
            "hand" => operation!(hand_lane, line, digest),
            "pruv" => operation!(pruv_lane, line, digest),
            _ => panic!("bad lane {lane}"),
        };
        operation
    }).collect();
    assert!(!operations.is_empty() && calls > 0 && rounds > 0);
    let mut times = Vec::with_capacity(rounds);
    let mut allocs = Vec::with_capacity(rounds);
    let mut check = 0u64;
    for _ in 0..rounds {
        let before = ALLOCS.load(Relaxed);
        let start = Instant::now();
        for i in 0..calls {
            check = check.wrapping_add(black_box(operations[i % operations.len()]()));
        }
        times.push(start.elapsed().as_nanos());
        allocs.push(ALLOCS.load(Relaxed) - before);
    }
    times.sort_unstable();
    allocs.sort_unstable();
    println!("{{\"median_ns\":{},\"allocs_per_round\":{},\"check\":{check}}}", times[rounds / 2], allocs[rounds / 2]);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let h: Box<dyn Fn() -> String> = operation!(hand_lane, line, encode);
                let p: Box<dyn Fn() -> String> = operation!(pruv_lane, line, encode);
                println!("{}|{}", h(), p());
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4], &args[5]),
        mode => panic!("bad mode {mode}"),
    }
}
