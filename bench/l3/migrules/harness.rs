#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, Read};
use std::time::Instant;

#[cfg(pruv_llvm)]
use sol::pruv_elements as abi;
#[cfg(not(pruv_llvm))]
use sol as abi;

#[cfg(pruv_llvm)]
type PortVec<T> = sol::pruv_owned::PruvOwned<T>;
#[cfg(not(pruv_llvm))]
type PortVec<T> = Vec<T>;

#[cfg(pruv_llvm)]
use sol::pruv_owned::PruvElement as SolElement;
#[cfg(not(pruv_llvm))]
trait SolElement {}
#[cfg(not(pruv_llvm))]
impl<T> SolElement for T {}

fn port_vec<T: SolElement>(values: impl ExactSizeIterator<Item = T>) -> PortVec<T> {
    let mut out = PortVec::with_capacity(values.len());
    for value in values {
        out.push(value);
    }
    out
}

#[cfg(pruv_llvm)]
fn port_input(text: &str) -> sol::pruv_owned::PruvText {
    PortVec::from_str(text)
}
#[cfg(not(pruv_llvm))]
fn port_input(text: &str) -> String {
    text.to_owned()
}


type Fields<'a> = std::str::SplitWhitespace<'a>;

fn next<'a>(fields: &mut Fields<'a>) -> &'a str { fields.next().unwrap() }
fn number(fields: &mut Fields<'_>) -> usize { next(fields).parse().unwrap() }
fn flag(fields: &mut Fields<'_>) -> bool {
    match next(fields) {
        "0" => false,
        "1" => true,
        token => panic!("invalid flag {token}"),
    }
}
fn unhex(token: &str) -> String {
    let digits = token.strip_prefix('s').unwrap();
    assert_eq!(digits.len() % 2, 0);
    String::from_utf8((0..digits.len()).step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap()).collect()).unwrap()
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::from("s");
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}
fn text(fields: &mut Fields<'_>) -> String { unhex(next(fields)) }

trait TextBytes { fn bytes(&self) -> &[u8]; }
impl TextBytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
#[cfg(pruv_llvm)]
impl TextBytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }

fn list(values: &[impl TextBytes]) -> String {
    values.iter().map(|value| hex(value.bytes())).collect::<Vec<_>>().join(",")
}

macro_rules! convert {
    ($m:ident, $ty:ident, $value:expr, $($variant:ident),+) => {
        match $value { $(hand::$ty::$variant => $m::$ty::$variant,)+ }
    };
}

fn parse_candkind(token: &str) -> hand::CandKind {
    match token {
        "tool" => hand::CandKind::Tool,
        "link" => hand::CandKind::Link,
        "copy" => hand::CandKind::Copy,
        "move" => hand::CandKind::Move,
        "user-move" => hand::CandKind::UserMove,
        "user-copy" => hand::CandKind::UserCopy,
        _ => panic!("invalid CandKind {token}"),
    }
}

fn parse_engine(token: &str) -> hand::Engine {
    match token {
        "claude" => hand::Engine::Claude,
        "codex" => hand::Engine::Codex,
        "-" => hand::Engine::Unset,
        _ => panic!("invalid Engine {token}"),
    }
}

fn parse_ruletool(token: &str) -> hand::RuleTool {
    match token {
        "cursor" => hand::RuleTool::Cursor,
        "windsurf" => hand::RuleTool::Windsurf,
        "devin" => hand::RuleTool::Devin,
        "gemini" => hand::RuleTool::Gemini,
        "copilot" => hand::RuleTool::Copilot,
        "aider" => hand::RuleTool::Aider,
        "cline" => hand::RuleTool::Cline,
        "roo" => hand::RuleTool::Roo,
        "-" => hand::RuleTool::Unset,
        _ => panic!("invalid RuleTool {token}"),
    }
}

fn parse_action(token: &str) -> hand::Action {
    match token {
        "create" => hand::Action::Create,
        "append" => hand::Action::Append,
        "link-create" => hand::Action::LinkCreate,
        "link-append" => hand::Action::LinkAppend,
        "replace-link" => hand::Action::ReplaceLink,
        "strip" => hand::Action::Strip,
        "-" => hand::Action::Unset,
        _ => panic!("invalid Action {token}"),
    }
}

fn parse_applied(token: &str) -> hand::Applied {
    match token {
        "created" => hand::Applied::Created,
        "inserted" => hand::Applied::Inserted,
        "updated" => hand::Applied::Updated,
        "removed" => hand::Applied::Removed,
        "same" => hand::Applied::Same,
        "drift" => hand::Applied::Drift,
        "skipped" => hand::Applied::Skipped,
        "-" => hand::Applied::Unset,
        _ => panic!("invalid Applied {token}"),
    }
}

macro_rules! section_wire {
    ($m:ident, $value:expr) => {
        match $value {
            $m::Section::Bridge => "bridge",
            $m::Section::Cond => "cond",
            $m::Section::Tool => "tool",
            $m::Section::User => "user",
        }
    };
}

macro_rules! rule_code_wire {
    ($m:ident, $value:expr) => {
        match $value {
            $m::RuleCode::TooLarge => "too-large",
            $m::RuleCode::NotUtf8 => "not-utf8",
            $m::RuleCode::Unreadable => "unreadable",
            $m::RuleCode::Sensitive => "sensitive",
            $m::RuleCode::TargetBroken => "target-broken",
            $m::RuleCode::TargetOutside => "target-outside",
            $m::RuleCode::TargetOtherTool => "target-other-tool",
            $m::RuleCode::TargetUnwritable => "target-unwritable",
            $m::RuleCode::TargetTooLarge => "target-too-large",
            $m::RuleCode::Marker => "marker",
            $m::RuleCode::CommonTooLarge => "common-too-large",
            $m::RuleCode::Off => "off",
            $m::RuleCode::RuleStale => "rule-stale",
            $m::RuleCode::CommonNotApplied => "common-not-applied",
            $m::RuleCode::WriteFailed => "write-failed",
            $m::RuleCode::Conflict => "conflict",
        }
    };
}

macro_rules! applied_wire {
    ($m:ident, $value:expr) => {
        match $value {
            $m::Applied::Created => "created",
            $m::Applied::Inserted => "inserted",
            $m::Applied::Updated => "updated",
            $m::Applied::Removed => "removed",
            $m::Applied::Same => "same",
            $m::Applied::Drift => "drift",
            $m::Applied::Skipped => "skipped",
            $m::Applied::Unset => "none",
        }
    };
}

macro_rules! run_text_wire {
    ($m:ident, $value:expr) => {
        match $value {
            $m::RunText::Running => "running",
            $m::RunText::Count => "count",
            $m::RunText::Ready => "ready",
        }
    };
}

macro_rules! action_text_wire {
    ($m:ident, $value:expr) => {
        match $value {
            $m::ActionText::Create => "create",
            $m::ActionText::Append => "append",
            $m::ActionText::AppendPlain => "appendPlain",
            $m::ActionText::LinkCreate => "linkCreate",
            $m::ActionText::LinkAppend => "linkAppend",
            $m::ActionText::ReplaceLink => "replaceLink",
            $m::ActionText::Strip => "strip",
            $m::ActionText::Unset => "-",
        }
    };
}

macro_rules! choice_wire {
    ($m:ident, $out:ident) => {{
        format!("{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            run_text_wire!($m, $out.run), $out.count, u8::from($out.run_disabled),
            u8::from($out.candidates_disabled),
            u8::from($out.claude_checked), u8::from($out.claude_disabled), u8::from($out.claude_forced),
            u8::from($out.codex_checked), u8::from($out.codex_disabled), u8::from($out.codex_forced),
            list($out.first_write.as_slice()))
    }};
}

fn cands(f: &mut Fields<'_>) -> Vec<hand::Cand> {
    (0..number(f)).map(|_| hand::Cand {
        key: text(f), kind: parse_candkind(next(f)), group: text(f),
        source_engine: parse_engine(next(f)), tool: parse_ruletool(next(f)), display: text(f),
    }).collect()
}

fn targets(f: &mut Fields<'_>) -> Vec<hand::Target> {
    (0..number(f)).map(|_| hand::Target {
        engine: parse_engine(next(f)), path: text(f), consented: flag(f),
    }).collect()
}

fn port_cands(rows: &[hand::Cand]) -> PortVec<abi::Cand> {
    port_vec(rows.iter().map(|row| abi::Cand {
        key: port_input(&row.key), group: port_input(&row.group),
        kind: convert!(abi, CandKind, row.kind, Tool, Link, Copy, Move, UserMove, UserCopy),
        source_engine: convert!(abi, Engine, row.source_engine, Claude, Codex, Unset),
        tool: convert!(abi, RuleTool, row.tool, Cursor, Windsurf, Devin, Gemini, Copilot, Aider, Cline, Roo, Unset),
        display: port_input(&row.display),
    }))
}

fn port_targets(rows: &[hand::Target]) -> PortVec<abi::Target> {
    port_vec(rows.iter().map(|row| abi::Target {
        engine: convert!(abi, Engine, row.engine, Claude, Codex, Unset),
        path: port_input(&row.path), consented: row.consented,
    }))
}

enum Mode { Cases, Perf { port: bool, repeats: usize } }

fn timed<T>(repeats: usize, mut call: impl FnMut() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..repeats { black_box(call()); }
    start.elapsed().as_nanos()
}

fn row(line: &str, mode: &Mode) -> (String, u128) {
    let mut f = line.split_whitespace();
    let name = next(&mut f);
    macro_rules! lanes {
        ($hand:expr, $port:expr, |$h:ident, $p:ident| $format:expr) => {{
            assert!(f.next().is_none());
            match *mode {
                Mode::Cases => {
                    let $h = $hand;
                    let $p = $port;
                    ($format, 0)
                }
                Mode::Perf { port, repeats } => {
                    let ns = if port { timed(repeats, || $port) } else { timed(repeats, || $hand) };
                    (String::new(), ns)
                }
            }
        }};
    }
    match name {
        "section_of" => {
            let kind = parse_candkind(next(&mut f));
            let always = flag(&mut f);
            let port_kind = convert!(sol, CandKind, kind, Tool, Link, Copy, Move, UserMove, UserCopy);
            lanes!(hand::section_of(black_box(kind), black_box(always)),
                   sol::section_of(black_box(port_kind), black_box(always)),
                   |h, p| pair(section_wire!(hand, h), section_wire!(sol, p)))
        }
        "is_user" => {
            let kind = parse_candkind(next(&mut f));
            let port_kind = convert!(sol, CandKind, kind, Tool, Link, Copy, Move, UserMove, UserCopy);
            lanes!(hand::is_user(kind), sol::is_user(port_kind),
                   |h, p| pair(u8::from(h), u8::from(p)))
        }
        "action_text" => {
            let action = parse_action(next(&mut f));
            let has_lines = flag(&mut f);
            let port_action = convert!(sol, Action, action, Create, Append, LinkCreate, LinkAppend, ReplaceLink, Strip, Unset);
            lanes!(hand::action_text(action, has_lines), sol::action_text(port_action, has_lines),
                   |h, p| pair(action_text_wire!(hand, h), action_text_wire!(sol, p)))
        }
        "applied_line" => {
            let action = parse_applied(next(&mut f));
            let port_action = convert!(sol, Applied, action, Created, Inserted, Updated, Removed, Same, Drift, Skipped, Unset);
            lanes!(hand::applied_line(action), sol::applied_line(port_action),
                   |h, p| pair(format!("{}|{}", applied_wire!(hand, h.action), u8::from(h.with_reason)),
                                format!("{}|{}", applied_wire!(abi, p.action), u8::from(p.with_reason))))
        }
        "rule_code" => {
            let code = text(&mut f);
            lanes!(hand::rule_code(black_box(&code)), sol::rule_code(black_box(&code)),
                   |h, p| pair(h.map(|v| rule_code_wire!(hand, v)).unwrap_or("-"),
                                p.map(|v| rule_code_wire!(sol, v)).unwrap_or("-")))
        }
        "title_of" => {
            let tool = parse_ruletool(next(&mut f));
            let display = text(&mut f);
            let port_tool = convert!(sol, RuleTool, tool, Cursor, Windsurf, Devin, Gemini, Copilot, Aider, Cline, Roo, Unset);
            lanes!(hand::title_of(tool, &display), sol::title_of(port_tool, &display),
                   |h, p| pair(hex(h.bytes()), hex(p.bytes())))
        }
        "name_of" => {
            let key = text(&mut f);
            let rows = cands(&mut f);
            let port_rows = port_cands(&rows);
            lanes!(hand::name_of(black_box(&rows), black_box(&key)),
                   sol::name_of(black_box(&port_rows), black_box(&key)),
                   |h, p| pair(hex(h.bytes()), hex(p.bytes())))
        }
        "toggle" | "choice" => {
            let rows = cands(&mut f);
            let picked: Vec<String> = (0..number(&mut f)).map(|_| text(&mut f)).collect();
            let port_rows = port_cands(&rows);
            let busy = flag(&mut f);
            if name == "toggle" {
                let key = text(&mut f);
                let on = flag(&mut f);
                lanes!(hand::toggle(black_box(&rows), black_box(&picked), black_box(&key), on, busy),
                       sol::toggle(black_box(&port_rows), black_box(&picked), black_box(&key), on, busy),
                       |h, p| pair(format!("v{}", list(h.as_slice())), format!("v{}", list(p.as_slice()))))
            } else {
                let claude = flag(&mut f);
                let codex = flag(&mut f);
                let files = targets(&mut f);
                let port_files = port_targets(&files);
                lanes!(hand::choice(black_box(&rows), black_box(&picked), claude, codex, black_box(&files), busy),
                       sol::choice(black_box(&port_rows), black_box(&picked), claude, codex, black_box(&port_files), busy),
                       |h, p| pair(choice_wire!(hand, h), choice_wire!(abi, p)))
            }
        }
        _ => panic!("unknown operation {name}"),
    }
}

fn pair(hand: impl std::fmt::Display, port: impl std::fmt::Display) -> String {
    format!("{hand}\t{port}")
}

fn main() {
    let mut data = String::new();
    io::stdin().read_to_string(&mut data).unwrap();
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in data.lines() { println!("{}", row(line, &Mode::Cases).0); }
        }
        "perf" => {
            let rounds: usize = args[4].parse().unwrap();
            let mode = Mode::Perf { port: args[3] == "pruv", repeats: 64 };
            let mut times: Vec<u128> = (0..rounds).map(|_| {
                data.lines().map(|line| {
                    assert_eq!(line.split_whitespace().next(), Some(args[2].as_str()));
                    row(line, &mode).1
                }).sum()
            }).collect();
            times.sort_unstable();
            // Median for one full fixture sweep. Parsing and ABI setup are outside the timer.
            println!("{}", times[rounds / 2] / 64);
        }
        _ => panic!("expected cases or perf"),
    }
}
