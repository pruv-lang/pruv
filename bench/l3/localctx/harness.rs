// Host side of the localctx bench: one case per stdin line to the hand code and the Pruv binding (`hand|pruv`),
// `bench <lane> <cell>` for the smoke cells and `mem <lane> <cell>` for their allocations. The integer codes of
// the case protocol live only here and in judge.mjs.
#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
        PEAK.fetch_max(live, Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

fn decode(token: &str) -> String {
    if token == "-" { return String::new(); }
    let bytes = (0..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn num(&mut self) -> i64 { self.word().parse().unwrap() }
    fn text(&mut self) -> String { decode(self.word()) }
    // `_` is an empty list, `~` an absent field.
    fn list<T>(&mut self, item: impl Fn(&str) -> T) -> Vec<Option<T>> {
        let word = self.word();
        if word == "_" { return Vec::new(); }
        word.split(',').map(|x| if x == "~" { None } else { Some(item(x)) }).collect()
    }
}

fn csv(values: &[String]) -> String { values.join(",") }

macro_rules! lane {
    ($name:ident, $module:ident) => {
        mod $name {
            use super::{black_box, csv, decode, Input};
            use super::$module as m;
            use m::{LocalEngine, LocalModelWarn, RunningModel};

            const ENGINES: [Option<LocalEngine>; 4] =
                [None, Some(LocalEngine::Claude), Some(LocalEngine::Codex), Some(LocalEngine::Other)];

            fn warn(value: Option<LocalModelWarn>) -> i64 {
                match value {
                    None => 0,
                    Some(LocalModelWarn::ContextUnknown) => 1,
                    Some(LocalModelWarn::ContextTight) => 2,
                    Some(LocalModelWarn::ContextSmall) => 3,
                }
            }
            fn found(value: Option<u64>) -> String { value.map_or("-1".into(), |v| v.to_string()) }

            fn context(c: usize) -> String {
                let limits = m::local_limits(c);
                let declared = m::claude_declared_context(c);
                let mut values = vec![
                    limits.compact.to_string(), limits.output.to_string(), limits.compact_percent.to_string(),
                    i64::from(m::light_context(c)).to_string(), m::tool_burst(c).to_string(),
                    m::light_compact_at(c).to_string(), m::base_load_tokens(c).to_string(),
                    if c == 0 { "skip".into() } else { m::compact_percent_of(c).to_string() },
                ];
                values.extend([
                    i64::from(declared.is_some()), declared.unwrap_or(-1),
                    m::light_bash_output_chars(c), i64::from(m::context_too_tight(c)), m::claude_tool_output_tokens(c),
                    m::local_compact_tokens(12345, Some(c)), m::local_compact_tokens(-10000, Some(c)),
                    m::local_compact_tokens(12345, None), i64::from(m::local_light_run(Some(c))),
                    i64::from(m::local_light_run(None)),
                ].map(|v| v.to_string()));
                for engine in ENGINES {
                    values.extend([
                        m::engine_compact_at(engine, c), m::context_room(engine, c),
                        i64::from(m::context_fits(engine, c)), warn(m::context_warn(Some(c), engine)),
                        warn(m::context_warn(None, engine)),
                    ].map(|v| v.to_string()));
                }
                csv(&values)
            }

            pub fn evaluate(line: &str) -> String {
                let mut input = Input(line.split_whitespace());
                match input.word() {
                    "constants" => csv(&[m::output_cap(), m::engine_base(), m::min_room(), m::reserve_cap(),
                        m::compact_buffer(), m::full_base(), m::light_base(), m::warn_threshold() as i64,
                        m::max_safe()].map(|v| v.to_string())),
                    "recommended" => csv(&ENGINES.map(|e| m::recommended_context(e).to_string())),
                    "context" => context(input.num() as usize),
                    "parameters" => found(m::num_ctx_of(&input.text())),
                    "key" => i64::from(m::context_length_key(&input.text())).to_string(),
                    "tool" => {
                        let name = input.text();
                        let keep = input.num() != 0;
                        csv(&[m::light_tool_kept(&name, keep), m::light_claude_tool_disallowed(&name)]
                            .map(|v| i64::from(v).to_string()))
                    }
                    "positive" => found(m::positive(input.num())),
                    "running" => {
                        let model = input.text();
                        let names = input.list(decode);
                        let models = input.list(decode);
                        let contexts = input.list(|x| x.parse::<i64>().unwrap());
                        assert!(names.len() == models.len() && names.len() == contexts.len());
                        let rows: Vec<RunningModel> = names.into_iter().zip(models).zip(contexts)
                            .map(|((name, model), context)| RunningModel { name, model, context })
                            .collect();
                        found(m::running_context(&rows, &model))
                    }
                    op => panic!("unknown case {op}"),
                }
            }

            /// Runs one sample (32 calls); returns (ns per call, checksum, allocations, peak extra heap bytes).
            pub fn sample(cell: &str) -> (f64, i64, usize, usize) {
                let texts: Vec<String> = match cell {
                    "parameters-M" => (0..512).map(|i| format!("{}num_ctx {}", "other 12\n".repeat(96 + i % 32), i)).collect(),
                    "tools-M" => (0..8192).map(|i| match i % 5 {
                        0 => "delegate".into(),
                        1 => "apply_delegation".into(),
                        2 => format!("browser_{i}"),
                        _ => format!("tool_{i}"),
                    }).collect(),
                    "running-M" => (0..256).map(|i| format!("model-{}:latest", i % 96)).collect(),
                    _ => Vec::new(),
                };
                let rows: Vec<RunningModel> = (0..64).map(|i| RunningModel {
                    name: Some(format!("model-{i}:latest")),
                    model: Some(format!("model-{i}")),
                    context: Some(4096 + i),
                }).collect();
                use std::sync::atomic::Ordering::Relaxed;
                let allocs = super::ALLOCS.load(Relaxed);
                let live = super::LIVE.load(Relaxed);
                super::PEAK.store(live, Relaxed);
                let start = super::Instant::now();
                let mut checksum = 0;
                for _ in 0..32 {
                    checksum = black_box(match cell {
                        "table-L" => m::table_cell(black_box(50000)),
                        "parameters-M" => m::parameters_cell(black_box(&texts)),
                        "tools-M" => m::tools_cell(black_box(&texts)),
                        "running-M" => m::running_cell(black_box(&rows), black_box(&texts)),
                        _ => panic!("unknown cell {cell}"),
                    });
                }
                let elapsed = start.elapsed().as_nanos() as f64 / 32.0;
                (elapsed, checksum, super::ALLOCS.load(Relaxed) - allocs, super::PEAK.load(Relaxed) - live)
            }
        }
    };
}

lane!(hand_lane, hand);
lane!(pruv_lane, sol);

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 4 {
        let (elapsed, checksum, allocs, peak) = match args[2].as_str() {
            "hand" => hand_lane::sample(&args[3]),
            "pruv" => pruv_lane::sample(&args[3]),
            lane => panic!("unknown lane {lane}"),
        };
        match args[1].as_str() {
            "bench" => println!("{elapsed} {checksum}"),
            "mem" => println!("{allocs} {peak}"),
            mode => panic!("unknown mode {mode}"),
        }
        return Ok(());
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        writeln!(out, "{}|{}", hand_lane::evaluate(&line), pruv_lane::evaluate(&line))?;
    }
    out.flush()
}
