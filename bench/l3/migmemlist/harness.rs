#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

#[cfg(pruv_llvm)]
use sol::pruv_owned::PruvElement as SolElement;
#[cfg(not(pruv_llvm))]
trait SolElement {}
#[cfg(not(pruv_llvm))]
impl<T> SolElement for T {}
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::time::Instant;

#[cfg(pruv_llvm)]
use sol::{pruv_elements as abi, pruv_owned::PruvOwned as PortVec};
#[cfg(not(pruv_llvm))]
use sol as abi;
#[cfg(not(pruv_llvm))]
type PortVec<T> = Vec<T>;

#[cfg(pruv_llvm)]
type PortText = sol::pruv_owned::PruvText;
#[cfg(not(pruv_llvm))]
type PortText = String;
#[cfg(pruv_llvm)]
type PortOpt<T> = abi::PruvOption<T>;
#[cfg(not(pruv_llvm))]
type PortOpt<T> = Option<T>;

fn port_vec<T: SolElement>(values: impl ExactSizeIterator<Item = T>) -> PortVec<T> {
    let mut out = PortVec::with_capacity(values.len());
    for value in values { out.push(value); }
    out
}

fn port_text(text: &str) -> PortText {
    #[cfg(pruv_llvm)]
    return PortText::from(text);
    #[cfg(not(pruv_llvm))]
    return text.to_owned();
}

fn port_opt(text: &Option<String>) -> PortOpt<PortText> {
    match text {
        Some(value) => PortOpt::Some(port_text(value)),
        None => PortOpt::None,
    }
}

trait Text { fn bytes(&self) -> &[u8]; }
impl Text for str { fn bytes(&self) -> &[u8] { self.as_bytes() } }
impl Text for &str { fn bytes(&self) -> &[u8] { self.as_bytes() } }
impl Text for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
#[cfg(pruv_llvm)]
impl Text for PortText { fn bytes(&self) -> &[u8] { self.as_slice() } }

fn hex(text: &(impl Text + ?Sized)) -> String {
    use std::fmt::Write;
    let mut out = String::from("s");
    for byte in text.bytes() { write!(out, "{byte:02x}").unwrap(); }
    out
}

fn unhex(token: &str) -> String {
    let digits = token.strip_prefix('s').unwrap();
    assert_eq!(digits.len() % 2, 0);
    String::from_utf8((0..digits.len()).step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap()).collect()).unwrap()
}

type Fields<'a> = std::str::SplitWhitespace<'a>;
fn next<'a>(fields: &mut Fields<'a>) -> &'a str { fields.next().unwrap() }
fn num<T: std::str::FromStr>(fields: &mut Fields<'_>) -> T where T::Err: std::fmt::Debug {
    next(fields).parse().unwrap()
}
fn flag(fields: &mut Fields<'_>) -> bool {
    match next(fields) { "0" => false, "1" => true, token => panic!("unknown flag {token}") }
}
fn text(fields: &mut Fields<'_>) -> String { unhex(next(fields)) }
fn optional(fields: &mut Fields<'_>) -> Option<String> {
    match next(fields) { "-" => None, value => Some(unhex(value)) }
}
fn scope(fields: &mut Fields<'_>) -> hand::Scope {
    match next(fields) {
        "global" => hand::Scope::Global,
        "project" => hand::Scope::Project,
        value => panic!("unknown scope {value}"),
    }
}
fn row(fields: &mut Fields<'_>) -> hand::RowFacts {
    hand::RowFacts {
        key: text(fields), scope_key: text(fields), text: text(fields), draft: text(fields),
        chars: num(fields), ready: flag(fields), editing: flag(fields),
        original_sensitive: flag(fields), draft_sensitive: flag(fields),
    }
}

enum Case {
    Tool(String),
    App(String),
    Origin(hand::Origin),
    Code(String),
    Snippet(String, usize),
    Scopes(Vec<hand::ScopeIn>),
    Effective(hand::RowFacts, u32),
    Sensitive(hand::RowFacts),
    Bar(Batch, u32, u32, u32, bool),
    Apply(Batch),
}

struct Batch { rows: Vec<hand::RowFacts>, picked: Vec<String>, options: Vec<hand::ScopeOpt> }
struct PortBatch { rows: PortVec<abi::RowFacts>, options: PortVec<abi::ScopeOpt> }

fn batch(fields: &mut Fields<'_>) -> Batch {
    let rows = (0..num::<usize>(fields)).map(|_| row(fields)).collect();
    let picked = (0..num::<usize>(fields)).map(|_| text(fields)).collect();
    let options = (0..num::<usize>(fields)).map(|_| hand::ScopeOpt {
        scope: scope(fields), key: text(fields), project_id: text(fields), used: num(fields),
    }).collect();
    Batch { rows, picked, options }
}

fn parse(line: &str) -> Case {
    let fields = &mut line.split_whitespace();
    let case = match next(fields) {
        "memory_tool_name" => Case::Tool(text(fields)),
        "memory_app_name" => Case::App(text(fields)),
        "origin_text" => Case::Origin(hand::Origin {
            tool: optional(fields), app: optional(fields), display: optional(fields), section: optional(fields),
        }),
        "memory_code" => Case::Code(text(fields)),
        "snippet" => Case::Snippet(text(fields), num(fields)),
        "scope_options" => Case::Scopes((0..num::<usize>(fields)).map(|_| hand::ScopeIn {
            scope: scope(fields), project_id: text(fields), used: num(fields),
        }).collect()),
        "effective" => Case::Effective(row(fields), num(fields)),
        "sensitive_now" => Case::Sensitive(row(fields)),
        "bar" => Case::Bar(batch(fields), num(fields), num(fields), num(fields), flag(fields)),
        "apply_items" => Case::Apply(batch(fields)),
        name => panic!("unknown case {name}"),
    };
    assert!(fields.next().is_none());
    case
}

fn port_scope(scope: hand::Scope) -> abi::Scope {
    match scope {
        hand::Scope::Global => abi::Scope::Global,
        hand::Scope::Project => abi::Scope::Project,
    }
}

fn port_origin(origin: &hand::Origin) -> abi::Origin {
    abi::Origin {
        tool: port_opt(&origin.tool), app: port_opt(&origin.app),
        display: port_opt(&origin.display), section: port_opt(&origin.section),
    }
}

fn hand_origin(origin: &hand::Origin) -> hand::Origin {
    hand::Origin {
        tool: origin.tool.clone(), app: origin.app.clone(),
        display: origin.display.clone(), section: origin.section.clone(),
    }
}

fn port_row(row: &hand::RowFacts) -> abi::RowFacts {
    abi::RowFacts {
        key: port_text(&row.key), scope_key: port_text(&row.scope_key),
        text: port_text(&row.text), draft: port_text(&row.draft),
        chars: row.chars, ready: row.ready, editing: row.editing,
        original_sensitive: row.original_sensitive, draft_sensitive: row.draft_sensitive,
    }
}

fn port_batch(batch: &Batch) -> PortBatch {
    PortBatch {
        rows: port_vec(batch.rows.iter().map(port_row)),
        options: port_vec(batch.options.iter().map(|option| abi::ScopeOpt {
            scope: port_scope(option.scope), key: port_text(&option.key),
            project_id: port_text(&option.project_id), used: option.used,
        })),
    }
}

fn port_effective(row: &hand::RowFacts, max: u32) -> abi::Effective {
    sol::effective(row.editing, row.ready, row.chars, &row.draft, &row.text, max)
}

fn port_sensitive(row: &hand::RowFacts) -> bool {
    sol::sensitive_now(row.editing, &row.draft, &row.text, row.original_sensitive, row.draft_sensitive)
}

macro_rules! code_name {
    ($m:ident, $code:expr) => {
        match $code {
            Some($m::MemoryCode::MemoryStale) => "memory-stale",
            Some($m::MemoryCode::Sensitive) => "sensitive",
            Some($m::MemoryCode::Limit) => "limit",
            Some($m::MemoryCode::TooLong) => "too-long",
            Some($m::MemoryCode::Empty) => "empty",
            Some($m::MemoryCode::ProjectUnregistered) => "project-unregistered",
            Some($m::MemoryCode::WriteFailed) => "write-failed",
            None => "-",
        }
    };
}
macro_rules! scope_name {
    ($m:ident, $value:expr) => {
        match $value { $m::Scope::Global => "global", $m::Scope::Project => "project" }
    };
}
macro_rules! bar_why {
    ($m:ident, $value:expr) => {
        match $value { $m::BarWhy::Unset => "-", $m::BarWhy::Over => "over", $m::BarWhy::TooMany => "tooMany" }
    };
}

fn hand_why(why: Option<hand::Why>) -> &'static str {
    match why { None => "-", Some(hand::Why::Empty) => "empty", Some(hand::Why::Over) => "over" }
}
fn port_why(why: &abi::Why) -> &'static str {
    match why { abi::Why::Unset => "-", abi::Why::Empty => "empty", abi::Why::Over => "over" }
}

fn list(rows: impl Iterator<Item = String>) -> String {
    let out = rows.collect::<Vec<_>>().join(";");
    if out.is_empty() { "-".into() } else { out }
}
fn bit(value: bool) -> u8 { u8::from(value) }

macro_rules! usage {
    ($lines:expr) => {
        list($lines.iter().map(|line| format!("{},{},{},{}", hex(&line.key), line.used, line.add, bit(line.exceeded))))
    };
}
macro_rules! scopes {
    ($m:ident, $options:expr) => {
        list($options.iter().map(|opt| format!("{},{},{},{}", scope_name!($m, &opt.scope), hex(&opt.key), hex(&opt.project_id), opt.used)))
    };
}
fn opt_hex<T: Text>(option: Option<&T>) -> String {
    option.map_or_else(|| "-".into(), hex)
}
fn port_opt_hex(option: &PortOpt<PortText>) -> String {
    match option {
        PortOpt::Some(value) => hex(value),
        PortOpt::None => "-".into(),
    }
}
macro_rules! apply {
    ($m:ident, $items:expr, $opt:expr) => {
        list($items.iter().map(|item| format!("{},{},{},{},{},{},{}", hex(&item.key),
            scope_name!($m, &item.scope), hex(&item.scope_key), ($opt)(&item.project_id), ($opt)(&item.text),
            bit(item.confirm_sensitive), hex(&item.title))))
    };
}

fn effective_packet(chars: u32, edited: bool, ok: bool, why: &str) -> String {
    format!("{chars},{},{},{why}", bit(edited), bit(ok))
}

fn hand_case(case: &Case) -> String {
    match case {
        Case::Tool(tool) => hex(hand::memory_tool_name(tool)),
        Case::App(app) => hex(hand::memory_app_name(app)),
        Case::Origin(origin) => hex(&hand::origin_text(hand_origin(origin))),
        Case::Code(code) => code_name!(hand, hand::memory_code(code)).into(),
        Case::Snippet(text, max) => hex(&hand::snippet(text, *max)),
        Case::Scopes(input) => scopes!(hand, hand::scope_options(input)),
        Case::Effective(row, max) => {
            let out = hand::effective(row, *max);
            effective_packet(out.chars, out.edited, out.ok, hand_why(out.why))
        }
        Case::Sensitive(row) => bit(hand::sensitive_now(row)).to_string(),
        Case::Bar(data, item, limit, max, busy) => {
            let lines = hand::bar_lines(&data.rows, &data.picked, &data.options, *item, *limit);
            let over = hand::bar_over(&lines);
            let out = hand::bar_verdict(data.picked.len() as u32, !over.is_empty(), *max, *busy);
            format!("{}|{}|{}|{}", usage!(lines), list(over.iter().map(hex)), bar_why!(hand, out.why), bit(out.run_disabled))
        }
        Case::Apply(data) => apply!(hand, hand::apply_items(&data.rows, &data.picked, &data.options),
            |opt: &Option<String>| opt_hex(opt.as_ref())),
    }
}

fn port_case(case: &Case) -> String {
    match case {
        Case::Tool(tool) => hex(&sol::memory_tool_name(tool)),
        Case::App(app) => hex(&sol::memory_app_name(app)),
        Case::Origin(origin) => hex(&sol::origin_text(port_origin(origin))),
        Case::Code(code) => code_name!(sol, sol::memory_code(code)).into(),
        Case::Snippet(text, max) => hex(&sol::snippet(text, *max)),
        Case::Scopes(input) => {
            let input = port_vec(input.iter().map(|scope| abi::ScopeIn {
                scope: port_scope(scope.scope), project_id: port_text(&scope.project_id), used: scope.used,
            }));
            scopes!(abi, sol::scope_options(&input).as_slice())
        }
        Case::Effective(row, max) => {
            let out = port_effective(row, *max);
            effective_packet(out.chars, out.edited, out.ok, port_why(&out.why))
        }
        Case::Sensitive(row) => bit(port_sensitive(row)).to_string(),
        Case::Bar(data, item, limit, max, busy) => {
            let port = port_batch(data);
            let lines = sol::bar_lines(&port.rows, &data.picked, &port.options, *item, *limit);
            let over = sol::bar_over(&lines);
            let out = sol::bar_verdict(data.picked.len() as u32, over.len() != 0, *max, *busy);
            format!("{}|{}|{}|{}", usage!(lines.as_slice()), list(over.as_slice().iter().map(hex)), bar_why!(abi, out.why), bit(out.run_disabled))
        }
        Case::Apply(data) => {
            let port = port_batch(data);
            apply!(abi, sol::apply_items(&port.rows, &data.picked, &port.options).as_slice(), port_opt_hex)
        }
    }
}

enum Prepared { Batch(PortBatch), Scalar }

fn prepare(case: &Case) -> Prepared {
    match case {
        Case::Bar(data, ..) | Case::Apply(data) => Prepared::Batch(port_batch(data)),
        _ => Prepared::Scalar,
    }
}

fn weight(case: &Case, prepared: Option<&Prepared>) -> usize {
    match (case, prepared) {
        (Case::Bar(data, item, limit, max, busy), Some(Prepared::Batch(port))) => {
            let lines = black_box(sol::bar_lines(&port.rows, &data.picked, &port.options, *item, *limit));
            let over = black_box(sol::bar_over(&lines));
            let out = black_box(sol::bar_verdict(data.picked.len() as u32, over.len() != 0, *max, *busy));
            lines.len() + over.len() + usize::from(out.run_disabled)
        }
        (Case::Bar(data, item, limit, max, busy), None) => {
            let lines = black_box(hand::bar_lines(&data.rows, &data.picked, &data.options, *item, *limit));
            let over = black_box(hand::bar_over(&lines));
            let out = black_box(hand::bar_verdict(data.picked.len() as u32, !over.is_empty(), *max, *busy));
            lines.len() + over.len() + usize::from(out.run_disabled)
        }
        (Case::Apply(data), Some(Prepared::Batch(port))) => {
            black_box(sol::apply_items(&port.rows, &data.picked, &port.options)).len()
        }
        (Case::Apply(data), None) => black_box(hand::apply_items(&data.rows, &data.picked, &data.options)).len(),
        (Case::Effective(row, max), Some(Prepared::Scalar)) => {
            let out = black_box(port_effective(row, *max));
            out.chars as usize + usize::from(out.edited) + usize::from(out.ok)
        }
        (Case::Effective(row, max), None) => {
            let out = black_box(hand::effective(row, *max));
            out.chars as usize + usize::from(out.edited) + usize::from(out.ok)
        }
        (Case::Snippet(text, max), Some(_)) => black_box(sol::snippet(text, *max)).len(),
        (Case::Snippet(text, max), None) => black_box(hand::snippet(text, *max)).len(),
        (Case::Origin(origin), Some(_)) => black_box(sol::origin_text(port_origin(origin))).len(),
        (Case::Origin(origin), None) => black_box(hand::origin_text(hand_origin(origin))).len(),
        (Case::Code(code), Some(_)) => usize::from(black_box(sol::memory_code(code)).is_some()),
        (Case::Code(code), None) => usize::from(black_box(hand::memory_code(code)).is_some()),
        _ => panic!("unexpected performance case"),
    }
}

fn perf(cases: &[Case], cell: &str, lane: &str, rounds: usize) {
    let inputs = (lane == "pruv").then(|| cases.iter().map(prepare).collect::<Vec<_>>());
    let repeats = match cell { "bar" | "apply_items" => 4, "origin_text" | "memory_code" => 5000, _ => 100 };
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0u64;
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..repeats {
            for (i, case) in cases.iter().enumerate() {
                let input = inputs.as_ref().map(|batch| &batch[i]);
                checksum = checksum.wrapping_add(weight(black_box(case), black_box(input)) as u64);
            }
        }
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    println!("{} {checksum}", samples[rounds / 2]);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let lines = io::stdin().lock().lines();
    if args[1] == "cases" {
        let mut output = io::BufWriter::new(io::stdout().lock());
        for line in lines {
            let case = parse(&line.unwrap());
            writeln!(output, "{}\t{}", hand_case(&case), port_case(&case)).unwrap();
        }
    } else {
        assert_eq!(args[1], "perf");
        let cases: Vec<_> = lines.map(|line| parse(&line.unwrap())).collect();
        perf(&cases, &args[2], &args[3], args[4].parse().unwrap());
    }
}
