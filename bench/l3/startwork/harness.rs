#![allow(dead_code, unused_imports)]
#[cfg(hand_lane)]
#[path = "@HAND@"]
mod api;
#[cfg(not(hand_lane))]
#[path = "@SOL@"]
mod api;

use api::{Delay, ScanState, Verdict};
#[cfg(pruv_llvm)]
use api::pruv_elements::*;
#[cfg(not(pruv_llvm))]
use api::*;
#[cfg(pruv_llvm)]
use api::pruv_owned::PruvOwned as Native;
#[cfg(not(pruv_llvm))]
type Native<T> = Vec<T>;
#[cfg(pruv_llvm)]
type Text = api::pruv_owned::PruvText;
#[cfg(not(pruv_llvm))]
type Text = String;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::{Duration, Instant};

#[cfg(pruv_llvm)]
use api::pruv_owned::PruvElement as SolElement;
#[cfg(not(pruv_llvm))]
trait SolElement {}
#[cfg(not(pruv_llvm))]
impl<T> SolElement for T {}

#[cfg(pruv_llvm)]
fn vector<T: SolElement>(length: usize, values: impl Iterator<Item = T>) -> Native<T> {
    let mut out = Native::with_capacity(length.max(1));
    for value in values { out.push(value); }
    out
}
#[cfg(not(pruv_llvm))]
fn vector<T>(_: usize, values: impl Iterator<Item = T>) -> Native<T> { values.collect() }

#[cfg(pruv_llvm)]
fn text_value(source: String) -> Text { Native::from_str(&source) }
#[cfg(not(pruv_llvm))]
fn text_value(source: String) -> Text { source }

#[cfg(pruv_llvm)]
fn bytes(text: &Text) -> &[u8] { text.as_slice() }
#[cfg(not(pruv_llvm))]
fn bytes(text: &Text) -> &[u8] { text.as_bytes() }

fn hex(bytes: &[u8]) -> String {
    let mut out = String::from("s");
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

struct Tokens<'a>(std::str::Split<'a, char>);
impl<'a> Tokens<'a> {
    fn next(&mut self) -> &'a str { self.0.next().unwrap() }
    fn number<T: std::str::FromStr>(&mut self) -> T { self.next().parse().ok().unwrap() }
    fn flag(&mut self) -> bool {
        match self.next() { "0" => false, "1" => true, _ => panic!("invalid flag") }
    }
    fn stamp(&mut self) -> Option<i64> { self.next().parse().ok() }
    fn string(&mut self) -> String {
        let data = self.next().strip_prefix('s').unwrap().as_bytes();
        assert_eq!(data.len() % 2, 0);
        String::from_utf8(data.chunks_exact(2).map(|pair|
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect()).unwrap()
    }
    fn list<T: SolElement>(&mut self, mut item: impl FnMut(&mut Self) -> T) -> Native<T> {
        let count = self.number();
        vector(count, (0..count).map(|_| item(self)))
    }
    fn engine(&mut self) -> Engine {
        match self.number::<u8>() {
            0 => Engine::Claude, 1 => Engine::Codex, 2 => Engine::Grok,
            3 => Engine::Opencode, 4 => Engine::Qwen, _ => panic!("invalid engine"),
        }
    }
    fn engines(&mut self) -> Native<EngineValue> {
        self.list(|p| EngineValue { engine: p.engine() })
    }
    fn rows(&mut self) -> Native<ScanRow> {
        self.list(|p| {
            let id = text_value(p.string());
            let stamp = p.stamp();
            #[cfg(pruv_llvm)]
            let stamp = match stamp { Some(ms) => PruvOption::Some(ms), None => PruvOption::None };
            let other = p.flag();
            let broad = p.flag();
            let name = text_value(p.string());
            let last_at = text_value(p.string());
            let branch = text_value(p.string());
            let engines = p.list(|p| EngineCount { engine: p.engine(), count: p.number(), approx: p.flag() });
            ScanRow { id, stamp, other, broad, engines, name, last_at, branch }
        })
    }
}

enum Case {
    Order(Native<ScanRow>, Native<EngineValue>, Option<String>),
    Fill(Native<EngineState>, Option<Native<EngineValue>>),
    Upsert(Option<(Native<ScanRow>, Native<ScanRow>)>),
    Delay(bool, ScanState),
    Signature(Native<ScanRow>, u32, String, String, String),
    Judge(Native<RunItem>),
}

enum Output {
    Order(Native<Position>, Visible),
    Fill(Confirmed),
    Upsert(Native<ScanRow>),
    Delay(Delay),
    Signature(Text),
    Judge(Verdict),
}

impl Case {
    fn read(line: &str) -> Self {
        let mut p = Tokens(line.split('\t'));
        let case = match p.next() {
            "order_m" | "order_l" => {
                let rows = p.rows();
                let engines = p.engines();
                let picked = p.string();
                Self::Order(rows, engines, (!picked.is_empty()).then_some(picked))
            }
            "fill_confirmed" => Self::Fill(
                p.list(|p| EngineState { engine: p.engine(), probed: p.flag(), installed: p.flag() }),
                Some(p.engines())),
            "upsert_rows" => Self::Upsert(Some((p.rows(), p.rows()))),
            "scan_delay" => Self::Delay(p.flag(), match p.number::<u8>() {
                0 => ScanState::Running, 1 => ScanState::Paused, 2 => ScanState::Idle,
                _ => panic!("invalid state"),
            }),
            "signature" => Self::Signature(p.rows(), p.number(), p.string(), p.string(), p.string()),
            "judge" => Self::Judge(p.list(|p| RunItem {
                kind: match p.number::<u8>() {
                    0 => ItemKind::Thread, 1 => ItemKind::Project, 2 => ItemKind::Other,
                    _ => panic!("invalid kind"),
                },
                outcome: match p.number::<u8>() {
                    0 => Outcome::Imported, 1 => Outcome::Already, 2 => Outcome::NeedsAction,
                    3 => Outcome::Failed, 4 => Outcome::Other, _ => panic!("invalid outcome"),
                },
                has_session: p.flag(), has_reason: p.flag(),
            })),
            op => panic!("invalid operation {op}"),
        };
        assert!(p.0.next().is_none());
        case
    }

    fn takes_input(&self) -> bool { matches!(self, Self::Fill(..) | Self::Upsert(..)) }

    fn call(&mut self) -> Output {
        match self {
            Self::Order(rows, confirmed, picked) => {
                let order = api::order_rows(rows);
                let shown = api::visible_rows(rows, &order, confirmed, picked);
                Output::Order(order, shown)
            }
            Self::Fill(states, old) => Output::Fill(api::fill_confirmed(states, old.take().unwrap())),
            Self::Upsert(args) => {
                let (rows, incoming) = args.take().unwrap();
                Output::Upsert(api::upsert_rows(rows, incoming))
            }
            Self::Delay(more, state) => Output::Delay(api::scan_delay(*more, *state)),
            Self::Signature(rows, shown, language, picked, key) =>
                Output::Signature(api::signature(rows, *shown, language, picked, key)),
            Self::Judge(items) => Output::Judge(api::judge(items)),
        }
    }
}

fn engine_tag(engine: &Engine) -> u8 {
    match engine {
        Engine::Claude => 0, Engine::Codex => 1, Engine::Grok => 2,
        Engine::Opencode => 3, Engine::Qwen => 4,
    }
}
fn positions(values: &Native<Position>) -> String {
    values.as_slice().iter().map(|p| p.index.to_string()).collect::<Vec<_>>().join(",")
}

impl Output {
    fn encode(self) -> String {
        match self {
            Self::Order(order, shown) =>
                format!("{}\t{}\t{}", positions(&order), positions(&shown.positions), u8::from(shown.keep_picked)),
            Self::Fill(confirmed) => {
                let tags = confirmed.engines.as_slice().iter().map(|e| engine_tag(&e.engine).to_string());
                format!("{}\t{}", u8::from(confirmed.changed), tags.collect::<Vec<_>>().join(","))
            }
            Self::Upsert(rows) => {
                let mut out = rows.len().to_string();
                for row in rows.as_slice() {
                    #[cfg(pruv_llvm)]
                    let stamp = match &row.stamp { PruvOption::Some(ms) => Some(*ms), PruvOption::None => None };
                    #[cfg(not(pruv_llvm))]
                    let stamp = row.stamp;
                    let stamp = stamp.map_or_else(|| "-".to_owned(), |ms| ms.to_string());
                    write!(out, "\t{}\t{stamp}\t{}\t{}\t{}\t{}\t{}\t{}",
                        hex(bytes(&row.id)), u8::from(row.other), u8::from(row.broad),
                        hex(bytes(&row.name)), hex(bytes(&row.last_at)), hex(bytes(&row.branch)),
                        row.engines.len()).unwrap();
                    for entry in row.engines.as_slice() {
                        write!(out, "\t{}\t{}\t{}", engine_tag(&entry.engine), entry.count, u8::from(entry.approx)).unwrap();
                    }
                }
                out
            }
            Self::Delay(delay) => match delay {
                Delay::FullPage => "50", Delay::Running => "500",
                Delay::Paused => "5000", Delay::Idle => "60000",
            }.to_owned(),
            Self::Signature(value) => hex(bytes(&value)),
            Self::Judge(verdict) => verdict_text(verdict),
        }
    }
}

#[cfg(hand_lane)]
fn verdict_text(v: Verdict) -> String {
    match v {
        Verdict::Success { index } => format!("o{index}"),
        Verdict::NeedsAction { index } => format!("n{index}"),
        Verdict::Failed { index } => format!("f{index}"),
        Verdict::NoReason => "-".into(),
    }
}
#[cfg(not(hand_lane))]
fn verdict_text(v: Verdict) -> String {
    match v {
        Verdict::Success(index) => format!("o{index}"),
        Verdict::NeedsAction(index) => format!("n{index}"),
        Verdict::Failed(index) => format!("f{index}"),
        Verdict::NoReason => "-".into(),
    }
}

fn smoke(input: &str, iterations: usize) -> f64 {
    let mut case = Case::read(input);
    let mut elapsed = Duration::ZERO;
    if case.takes_input() {
        // Recreate consumed inputs outside the timed batch. Include output destruction in every lane.
        const BATCH: usize = 16;
        for start in (0..iterations).step_by(BATCH) {
            let mut batch: Vec<_> = (start..iterations.min(start + BATCH)).map(|_| Case::read(input)).collect();
            let clock = Instant::now();
            for item in &mut batch { drop(black_box(black_box(item).call())); }
            elapsed += clock.elapsed();
        }
    } else {
        let clock = Instant::now();
        for _ in 0..iterations { drop(black_box(black_box(&mut case).call())); }
        elapsed = clock.elapsed();
    }
    elapsed.as_secs_f64() * 1e9 / iterations as f64
}

fn main() {
    let mut args = std::env::args().skip(1);
    let input = io::stdin().lock();
    match args.next().as_deref() {
        Some("cases") => {
            for line in input.lines() { println!("{}", Case::read(&line.unwrap()).call().encode()); }
        }
        Some("perf") => {
            let iterations = args.next().unwrap().parse().unwrap();
            let mut lines = input.lines();
            println!("{:.6}", smoke(&lines.next().unwrap().unwrap(), iterations));
            assert!(lines.next().is_none());
        }
        _ => panic!("expected cases or perf"),
    }
}
