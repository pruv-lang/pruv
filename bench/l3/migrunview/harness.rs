#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
use std::io::{self, BufRead, Write};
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
fn port_input(text: &str) -> PortVec<u8> {
    PortVec::from_str(text)
}
#[cfg(not(pruv_llvm))]
fn port_input(text: &str) -> String {
    text.to_owned()
}

#[cfg(pruv_llvm)]
fn port_origin(origin: &Option<String>) -> abi::PruvOption<PortVec<u8>> {
    match origin {
        Some(value) => abi::PruvOption::Some(port_input(value)),
        None => abi::PruvOption::None,
    }
}
#[cfg(not(pruv_llvm))]
fn port_origin(origin: &Option<String>) -> Option<String> {
    origin.clone()
}

#[cfg(pruv_llvm)]
fn port_output(text: PortVec<u8>) -> String {
    text.into_string().unwrap()
}
#[cfg(not(pruv_llvm))]
fn port_output(text: String) -> String {
    text
}

// Wire values are confined to the harness. Text is hex UTF-8 with an 's' prefix.
type Fields<'a> = std::str::SplitWhitespace<'a>;

fn next<'a>(fields: &mut Fields<'a>) -> &'a str {
    fields.next().unwrap()
}

fn number(fields: &mut Fields<'_>) -> u32 {
    next(fields).parse().unwrap()
}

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

fn hex(text: &str) -> String {
    let mut out = String::from("s");
    for byte in text.bytes() {
        use std::fmt::Write;
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn item_kind(token: &str) -> hand::ItemKind {
    use hand::ItemKind::*;
    match token {
        "project" => Project,
        "thread" => Thread,
        "mcp" => Mcp,
        "rule-file" => RuleFile,
        "common-rule" => CommonRule,
        "memory" => Memory,
        _ => panic!("unknown item kind {token}"),
    }
}

fn run_kind(token: &str) -> hand::RunKind {
    use hand::RunKind::*;
    match token {
        "work" => Work,
        "mcp" => Mcp,
        "rules" => Rules,
        "memory" => Memory,
        _ => panic!("unknown run kind {token}"),
    }
}

fn run_state(token: &str) -> hand::RunState {
    use hand::RunState::*;
    match token {
        "running" => Running,
        "done" => Done,
        "failed" => Failed,
        "cancelled" => Cancelled,
        "undone" => Undone,
        _ => panic!("unknown run state {token}"),
    }
}

fn item_state(token: &str) -> hand::ItemState {
    match token {
        "planned" => hand::ItemState::Planned,
        "done" => hand::ItemState::Done,
        _ => panic!("unknown item state {token}"),
    }
}

fn outcome(token: &str) -> Option<hand::Outcome> {
    use hand::Outcome::*;
    Some(match token {
        "-" => return None,
        "imported" => Imported,
        "already" => Already,
        "needs_action" => NeedsAction,
        "failed" => Failed,
        "skipped" => Skipped,
        _ => panic!("unknown outcome {token}"),
    })
}

fn undo(token: &str) -> Option<hand::UndoMark> {
    match token {
        "-" => None,
        "undone" => Some(hand::UndoMark::Undone),
        "skipped" => Some(hand::UndoMark::Skipped),
        _ => panic!("unknown undo mark {token}"),
    }
}

enum Case {
    Base(String),
    Target(hand::TargetFacts),
    Card(hand::ItemState, Option<hand::Outcome>),
    Undo(String),
    Refused(String),
    Need(hand::ItemKind, String, bool, bool),
    Fail(hand::ItemKind, String, bool, bool),
    Folders(Vec<hand::RunItem>),
    Plan(hand::RunFacts, Vec<hand::RunItem>),
}

fn items(fields: &mut Fields<'_>) -> Vec<hand::RunItem> {
    (0..number(fields)).map(|_| hand::RunItem {
        kind: item_kind(next(fields)),
        state: item_state(next(fields)),
        outcome: outcome(next(fields)),
        omitted_before: flag(fields),
        undo: undo(next(fields)),
        copy_left: flag(fields),
    }).collect()
}

fn parse(line: &str) -> Case {
    let mut fields = line.split_whitespace();
    let case = match next(&mut fields) {
        "base_name" => Case::Base(unhex(next(&mut fields))),
        "target_of" => Case::Target(hand::TargetFacts {
            kind: item_kind(next(&mut fields)),
            folder: unhex(next(&mut fields)),
            title: unhex(next(&mut fields)),
            display: unhex(next(&mut fields)),
            origin: match unhex(next(&mut fields)) {
                s if s.is_empty() => None,
                s => Some(s),
            },
        }),
        "card_of" => Case::Card(item_state(next(&mut fields)), outcome(next(&mut fields))),
        "undo_reason" => Case::Undo(unhex(next(&mut fields))),
        "refused_reason" => Case::Refused(unhex(next(&mut fields))),
        "need_reason" => Case::Need(item_kind(next(&mut fields)), unhex(next(&mut fields)), flag(&mut fields), flag(&mut fields)),
        "fail_reason" => Case::Fail(item_kind(next(&mut fields)), unhex(next(&mut fields)), flag(&mut fields), flag(&mut fields)),
        "done_folders" => Case::Folders(items(&mut fields)),
        "result_plan" => Case::Plan(hand::RunFacts {
            state: run_state(next(&mut fields)),
            kind: run_kind(next(&mut fields)),
            undone: number(&mut fields),
            undoable: number(&mut fields),
            folders: number(&mut fields),
        }, items(&mut fields)),
        name => panic!("unknown case {name}"),
    };
    assert!(fields.next().is_none());
    case
}

// LLVM's word ABI uses sol's value enums for standalone entries and pruv_elements
// enums for fields of owned records. Keep the conversion explicit for both.
macro_rules! convert {
    ($module:ident, $ty:ident, $value:expr, $($variant:ident),+ $(,)?) => {
        match $value {
            $(hand::$ty::$variant => $module::$ty::$variant,)+
        }
    };
}

fn port_card(state: hand::ItemState, value: Option<hand::Outcome>) -> Option<sol::Card> {
    let state = convert!(sol, ItemState, state, Planned, Done);
    let value = value.map(|v| convert!(sol, Outcome, v, Imported, Already, NeedsAction, Failed, Skipped));
    sol::card_of(state, value)
}

fn port_items(items: &[hand::RunItem]) -> PortVec<abi::RunItem> {
    port_vec(items.iter().map(|item| abi::RunItem {
        kind: convert!(abi, ItemKind, item.kind, Project, Thread, Mcp, RuleFile, CommonRule, Memory),
        state: convert!(abi, ItemState, item.state, Planned, Done),
        outcome: match item.outcome {
            Some(v) => convert!(abi, Outcome, v, Imported, Already, NeedsAction, Failed, Skipped),
            None => abi::Outcome::Unset,
        },
        omitted_before: item.omitted_before,
        undo: match item.undo {
            Some(v) => convert!(abi, UndoMark, v, Undone, Skipped),
            None => abi::UndoMark::Unset,
        },
        copy_left: item.copy_left,
    }))
}

fn port_run(run: hand::RunFacts) -> abi::RunFacts {
    abi::RunFacts {
        state: convert!(abi, RunState, run.state, Running, Done, Failed, Cancelled, Undone),
        kind: convert!(abi, RunKind, run.kind, Work, Mcp, Rules, Memory),
        undone: run.undone,
        undoable: run.undoable,
        folders: run.folders,
    }
}

fn port_plan(items: &PortVec<abi::RunItem>, run: hand::RunFacts) -> abi::ResultPlan {
    let run = port_run(run);
    #[cfg(pruv_llvm)]
    return sol::result_plan(items, &run);
    #[cfg(not(pruv_llvm))]
    return sol::result_plan(items, run);
}

fn hand_target_call(f: &hand::TargetFacts) -> hand::Target {
    hand::target_of(hand::TargetFacts {
        kind: f.kind, folder: f.folder.clone(), title: f.title.clone(), display: f.display.clone(), origin: f.origin.clone(),
    })
}

fn hand_target(f: &hand::TargetFacts) -> String {
    match hand_target_call(f) {
        hand::Target::Text(text) => hex(&text),
        hand::Target::CommonMarker => "common".into(),
        hand::Target::MemoryFallback => "memory".into(),
    }
}

fn port_target_call(f: &hand::TargetFacts) -> abi::Target {
    sol::target_of(abi::TargetFacts {
        kind: convert!(abi, ItemKind, f.kind, Project, Thread, Mcp, RuleFile, CommonRule, Memory),
        folder: port_input(&f.folder),
        title: port_input(&f.title),
        display: port_input(&f.display),
        origin: port_origin(&f.origin),
    })
}

fn port_target(f: &hand::TargetFacts) -> String {
    match port_target_call(f) {
        abi::Target::Text(text) => hex(&port_output(text)),
        abi::Target::CommonMarker => "common".into(),
        abi::Target::MemoryFallback => "memory".into(),
    }
}

macro_rules! card_key {
    ($m:ident, $value:expr) => {
        match $value {
            $m::Card::Imported => "imported",
            $m::Card::Already => "already",
            $m::Card::Need => "need",
            $m::Card::Fail => "fail",
            $m::Card::UndoList => "undo",
        }
    };
}

macro_rules! undo_key {
    ($m:ident, $value:expr) => {
        match $value {
            $m::UndoReason::Gone => "migrate.undo.code.gone",
            $m::UndoReason::Running => "migrate.undo.code.running",
            $m::UndoReason::ThreadRequests => "migrate.undo.code.threadRequests",
            $m::UndoReason::ThreadDraft => "migrate.undo.code.threadDraft",
            $m::UndoReason::ThreadAttachments => "migrate.undo.code.threadAttachments",
            $m::UndoReason::ThreadChanged => "migrate.undo.code.threadChanged",
            $m::UndoReason::ThreadLinked => "migrate.undo.code.threadLinked",
            $m::UndoReason::ProjectExisted => "migrate.undo.code.projectExisted",
            $m::UndoReason::ProjectChats => "migrate.undo.code.projectChats",
            $m::UndoReason::ProjectSources => "migrate.undo.code.projectSources",
            $m::UndoReason::ProjectFolders => "migrate.undo.code.projectFolders",
            $m::UndoReason::ProjectRules => "migrate.undo.code.projectRules",
            $m::UndoReason::ProjectChanged => "migrate.undo.code.projectChanged",
            $m::UndoReason::ProjectLinked => "migrate.undo.code.projectLinked",
            $m::UndoReason::McpApplied => "migrate.undo.code.mcpApplied",
            $m::UndoReason::McpCalled => "migrate.undo.code.mcpCalled",
            $m::UndoReason::McpChanged => "migrate.undo.code.mcpChanged",
            $m::UndoReason::RuleChanged => "migrate.undo.code.ruleChanged",
            $m::UndoReason::CommonChanged => "migrate.undo.code.commonChanged",
            $m::UndoReason::MemoryChanged => "migrate.undo.code.memoryChanged",
            $m::UndoReason::Unknown => "migrate.undo.code.unknown",
        }
    };
}

macro_rules! need_key {
    ($m:ident, $value:expr) => {
        match $value {
            $m::NeedReason::EngineMissing => "migrate.need.engineMissing",
            $m::NeedReason::FolderBroad => "migrate.need.folderBroad",
            $m::NeedReason::FolderOutside => "migrate.need.folderOutside",
            $m::NeedReason::ProjectLimit => "migrate.need.projectLimit",
            $m::NeedReason::NoWorkspace => "migrate.need.noWorkspace",
            $m::NeedReason::CodexUnsupported => "migrate.need.codexUnsupported",
            $m::NeedReason::McpSecretFailed => "migrate.mcpImport.result.secretFailed",
            $m::NeedReason::Unknown => "migrate.need.unknown",
            $m::NeedReason::RuleCode => "host.rule",
            $m::NeedReason::MemoryCode => "host.memory",
        }
    };
}

macro_rules! fail_key {
    ($m:ident, $value:expr) => {
        match $value {
            $m::FailReason::FolderMissing => "migrate.fail.folderMissing",
            $m::FailReason::FolderRefused => "migrate.fail.folderRefused",
            $m::FailReason::NotFound => "migrate.fail.notFound",
            $m::FailReason::ReadFailed => "migrate.fail.readFailed",
            $m::FailReason::Timeout => "migrate.fail.timeout",
            $m::FailReason::GrokExists => "migrate.fail.grokExists",
            $m::FailReason::GrokLoadFailed => "migrate.fail.grokLoadFailed",
            $m::FailReason::Busy => "migrate.fail.busy",
            $m::FailReason::OpenFailed => "migrate.fail.openFailed",
            $m::FailReason::Interrupted => "migrate.fail.interrupted",
            $m::FailReason::Cancelled => "migrate.fail.cancelled",
            $m::FailReason::McpNotFound => "migrate.mcpImport.result.notFound",
            $m::FailReason::McpLimit => "migrate.mcpImport.result.limit",
            $m::FailReason::McpOverlap => "migrate.mcpImport.result.overlap",
            $m::FailReason::McpInvalid => "migrate.mcpImport.result.invalid",
            $m::FailReason::McpRefused => "migrate.mcpImport.result.refused",
            $m::FailReason::McpSecretFailed => "migrate.mcpImport.result.secretFailed",
            $m::FailReason::Unknown => "migrate.fail.unknown",
            $m::FailReason::RuleCode => "host.rule",
            $m::FailReason::MemoryCode => "host.memory",
        }
    };
}

macro_rules! refused_key {
    ($m:ident, $value:expr) => {
        match $value {
            $m::Refused::Gone => "migrate.run.gone",
            $m::Refused::Running => "migrate.undo.refused.running",
            $m::Refused::Busy => "migrate.undo.refused.busy",
            $m::Refused::Nothing => "migrate.undo.refused.nothing",
            $m::Refused::Unknown => "migrate.undo.refused.nothing@unknown",
        }
    };
}

fn heading(key: &str, a: u32, b: u32) -> String {
    format!("migrate.run.head{key}:{a}:{b}")
}

fn hand_heading(out: &hand::ResultPlan) -> String {
    use hand::Heading::*;
    match out.heading {
        Undone => heading("Undone", 0, 0),
        UndonePartial { undone, undoable } => heading("UndonePartial", undone, undoable),
        Cancelled => heading("Cancelled", 0, 0),
        Failed => heading("Failed", 0, 0),
        Mcp => heading("Mcp", 0, 0),
        Rules => heading("Rules", 0, 0),
        Memory => heading("Memory", 0, 0),
        Partial { moved, folders } => heading("Partial", moved, folders),
        Done { folders } => heading("Done", folders, 0),
    }
}

fn port_heading(out: &abi::ResultPlan) -> String {
    use abi::HeadingKind::*;
    let key = match out.heading_kind {
        Undone => "Undone",
        UndonePartial => "UndonePartial",
        Cancelled => "Cancelled",
        Failed => "Failed",
        Mcp => "Mcp",
        Rules => "Rules",
        Memory => "Memory",
        Partial => "Partial",
        Done => "Done",
    };
    heading(key, out.heading_a, out.heading_b)
}

macro_rules! plan_packet {
    ($m:ident, $out:ident, $heading:expr) => {{
        let placed = |list: &[$m::Placed]| list.iter()
            .map(|p| format!("{}:{}", card_key!($m, p.card), p.index))
            .collect::<Vec<_>>().join(",");
        format!("{}|{}|{}|{}|{}|{}|{}|{}",
            placed($out.cards.as_slice()), placed($out.undo_list.as_slice()),
            $out.omitted, u8::from($out.has_undo), $out.undone, $out.skipped,
            $heading(&$out), u8::from($out.show_undo_button))
    }};
}

fn hand_case(case: &Case) -> String {
    match case {
        Case::Base(folder) => hex(&hand::base_name(folder)),
        Case::Target(facts) => hand_target(facts),
        Case::Card(state, outcome) => hand::card_of(*state, *outcome)
            .map_or("-", |card| card_key!(hand, card)).into(),
        Case::Undo(code) => undo_key!(hand, hand::undo_reason(code)).into(),
        Case::Refused(code) => refused_key!(hand, hand::refused_reason(code)).into(),
        Case::Need(kind, code, rule, memory) => need_key!(hand, hand::need_reason(*kind, code, *rule, *memory)).into(),
        Case::Fail(kind, code, rule, memory) => fail_key!(hand, hand::fail_reason(*kind, code, *rule, *memory)).into(),
        Case::Folders(items) => hand::done_folders(items).to_string(),
        Case::Plan(run, items) => {
            let out = hand::result_plan(items, *run);
            plan_packet!(hand, out, hand_heading)
        }
    }
}

fn port_case(case: &Case) -> String {
    match case {
        Case::Base(folder) => hex(&port_output(sol::base_name(folder))),
        Case::Target(facts) => port_target(facts),
        Case::Card(state, outcome) => port_card(*state, *outcome)
            .map_or("-", |card| card_key!(sol, card)).into(),
        Case::Undo(code) => undo_key!(sol, sol::undo_reason(code)).into(),
        Case::Refused(code) => refused_key!(sol, sol::refused_reason(code)).into(),
        Case::Need(kind, code, rule, memory) => {
            let kind = convert!(sol, ItemKind, *kind, Project, Thread, Mcp, RuleFile, CommonRule, Memory);
            need_key!(sol, sol::need_reason(kind, code, *rule, *memory)).into()
        }
        Case::Fail(kind, code, rule, memory) => {
            let kind = convert!(sol, ItemKind, *kind, Project, Thread, Mcp, RuleFile, CommonRule, Memory);
            fail_key!(sol, sol::fail_reason(kind, code, *rule, *memory)).into()
        }
        Case::Folders(items) => sol::done_folders(&port_items(items)).to_string(),
        Case::Plan(run, items) => {
            let out = port_plan(&port_items(items), *run);
            plan_packet!(abi, out, port_heading)
        }
    }
}

fn measure<T>(rows: &[T], rounds: usize, repeat: usize, mut work: impl FnMut(&T) -> usize) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0usize;
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..repeat {
            for row in rows {
                checksum = checksum.wrapping_add(black_box(work(black_box(row))));
            }
        }
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    println!("{} {}", samples[rounds / 2], checksum);
}

fn perf(cell: &str, lane: &str, rounds: usize, cases: &[Case]) {
    let port = lane == "pruv";
    match cell {
        "result_plan" if port => {
            let rows: Vec<_> = cases.iter().map(|case| {
                let Case::Plan(run, items) = case else { panic!("expected plan") };
                (*run, port_items(items))
            }).collect();
            measure(&rows, rounds, 25, |(run, items)| {
                let out = black_box(port_plan(items, *run));
                out.cards.len() + out.undo_list.len() + out.omitted as usize
            });
        }
        "result_plan" => measure(cases, rounds, 25, |case| {
            let Case::Plan(run, items) = case else { panic!("expected plan") };
            let out = black_box(hand::result_plan(items, *run));
            out.cards.len() + out.undo_list.len() + out.omitted as usize
        }),
        "target_of" => measure(cases, rounds, 100, |case| {
            let Case::Target(facts) = case else { panic!("expected target") };
            // Includes ownership adaptation but excludes hex encoding.
            if port {
                match black_box(port_target_call(facts)) {
                    abi::Target::Text(text) => text.len(),
                    abi::Target::CommonMarker => 1,
                    abi::Target::MemoryFallback => 2,
                }
            } else {
                match black_box(hand_target_call(facts)) {
                    hand::Target::Text(text) => text.len(),
                    hand::Target::CommonMarker => 1,
                    hand::Target::MemoryFallback => 2,
                }
            }
        }),
        _ => measure(cases, rounds, 10000, |case| {
            let value = match case {
                Case::Card(state, outcome) => {
                    if port { port_card(*state, *outcome).map_or("-", |c| card_key!(sol, c)) }
                    else { hand::card_of(*state, *outcome).map_or("-", |c| card_key!(hand, c)) }
                }
                Case::Need(kind, code, rule, memory) => {
                    if port {
                        let kind = convert!(sol, ItemKind, *kind, Project, Thread, Mcp, RuleFile, CommonRule, Memory);
                        need_key!(sol, sol::need_reason(kind, code, *rule, *memory))
                    } else {
                        need_key!(hand, hand::need_reason(*kind, code, *rule, *memory))
                    }
                }
                Case::Fail(kind, code, rule, memory) => {
                    if port {
                        let kind = convert!(sol, ItemKind, *kind, Project, Thread, Mcp, RuleFile, CommonRule, Memory);
                        fail_key!(sol, sol::fail_reason(kind, code, *rule, *memory))
                    } else {
                        fail_key!(hand, hand::fail_reason(*kind, code, *rule, *memory))
                    }
                }
                _ => panic!("unexpected tiny cell {cell}"),
            };
            black_box(value).len()
        }),
    }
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
        perf(&args[2], &args[3], args[4].parse().unwrap(), &cases);
    }
}
