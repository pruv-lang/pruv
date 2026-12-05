#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::time::Instant;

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
    fn texts(&mut self) -> Vec<String> {
        let word = self.word();
        if word == "_" { Vec::new() } else { word.split(',').map(decode).collect() }
    }
    fn ints(&mut self) -> Vec<i64> {
        let word = self.word();
        if word == "_" { Vec::new() } else { word.split(',').map(|x| x.parse().unwrap()).collect() }
    }
}

fn csv(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

#[cfg(not(llvm))]
fn running_sol(names: &Vec<String>, models: &Vec<String>, contexts: &Vec<i64>, model: &str) -> i64 {
    sol::running_context(names, models, contexts, model)
}

#[cfg(llvm)]
fn running_sol(names: &[String], models: &[String], contexts: &[i64], model: &str) -> i64 {
    let contexts = sol::pruv_owned::PruvOwned::from_slice(contexts);
    sol::running_context(names, models, &contexts, model)
}

macro_rules! evaluate {
    ($lane:ident, $running:path, $line:expr) => {{
        use $lane::*;
        let mut input = Input($line.split_whitespace());
        match input.word() {
            "constants" => csv(&[output_cap(), engine_base(), min_room(), reserve_cap(), compact_buffer(),
                full_base(), light_base(), warn_threshold(), max_safe()]),
            "recommended" => csv(&[-1, 0, 1, 2].map(recommended_context)),
            "context" => {
                let c = input.num();
                let mut values = vec![
                    local_compact(c).to_string(), local_output(c).to_string(), local_compact_percent().to_string(),
                    i64::from(light_context(c)).to_string(), tool_burst(c).to_string(), light_compact_at(c).to_string(),
                    base_load_tokens(c).to_string(),
                    if c == 0 { "skip".into() } else { compact_percent_of(c).to_string() },
                ];
                values.extend([
                    i64::from(has_declared_context(c)), claude_declared_context(c),
                    light_bash_output_chars(c), i64::from(context_too_tight(c)), claude_tool_output_tokens(c),
                    local_compact_tokens(12345, true, c), local_compact_tokens(-10000, true, c),
                    local_compact_tokens(12345, false, c), i64::from(local_light_run(true, c)),
                    i64::from(local_light_run(false, c)),
                ].map(|v| v.to_string()));
                for engine in [-1, 0, 1, 2] {
                    values.extend([
                        engine_compact_at(engine, c), context_room(engine, c), i64::from(context_fits(engine, c)),
                        context_warn(true, c, engine), context_warn(false, c, engine),
                    ].map(|v| v.to_string()));
                }
                values.join(",")
            }
            "parameters" => num_ctx_of(&input.text()).to_string(),
            "key" => i64::from(context_length_key(&input.text())).to_string(),
            "tool" => {
                let name = input.text();
                let keep = input.num() != 0;
                csv(&[i64::from(light_tool_kept(&name, keep)), i64::from(light_claude_tool_disallowed(&name))])
            }
            "positive" => positive(input.num()).to_string(),
            "running" => {
                let model = input.text();
                let names = input.texts();
                let models = input.texts();
                let contexts = input.ints();
                $running(&names, &models, &contexts, &model).to_string()
            }
            op => panic!("unknown case {op}"),
        }
    }};
}

fn bench(lane: &str, cell: &str) {
    let texts: Vec<String> = match cell {
        "parameters-M" => (0..512).map(|i| format!("{}num_ctx {}", "other 12\n".repeat(96 + i % 32), i)).collect(),
        "tools-M" => (0..8192).map(|i| match i % 5 {
            0 => "delegate".into(),
            1 => "apply_delegation".into(),
            2 => format!("browser_{i}"),
            _ => format!("tool_{i}"),
        }).collect(),
        _ => Vec::new(),
    };
    macro_rules! measure {
        ($module:ident) => {{
            let start = Instant::now();
            let mut checksum = 0;
            for _ in 0..32 {
                checksum = black_box(match cell {
                    "table-L" => $module::table_cell(black_box(50000)),
                    "parameters-M" => $module::parameters_cell(black_box(&texts)),
                    "tools-M" => $module::tools_cell(black_box(&texts)),
                    _ => panic!("unknown cell {cell}"),
                });
            }
            println!("{} {checksum}", start.elapsed().as_nanos() as f64 / 32.0);
        }};
    }
    match lane {
        "hand" => measure!(hand),
        "pruv" => measure!(sol),
        _ => panic!("unknown lane {lane}"),
    }
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "bench") {
        bench(&args[2], &args[3]);
        return Ok(());
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        writeln!(out, "{}|{}", evaluate!(hand, hand::running_context, line), evaluate!(sol, running_sol, line))?;
    }
    out.flush()
}
