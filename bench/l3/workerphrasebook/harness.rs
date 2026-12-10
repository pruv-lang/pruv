#![allow(dead_code, unused_imports)]
// Cases print the hand and Pruv outputs as hex. Perf emits JSON rows.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: u64) { let live = LIVE.fetch_add(n, Ordering::Relaxed) + n; PEAK.fetch_max(live, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size() as u64); System.alloc(l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        grow(size as u64);
        System.realloc(p, l, size)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    if h == "-" { return String::new(); }
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { if s.is_empty() { "-".into() } else { s.iter().map(|b| format!("{b:02x}")).collect() } }

macro_rules! lang { ($lane:ident, $w:expr) => { match $w { "ko" => $lane::Lang::Ko, "en" => $lane::Lang::En, other => panic!("Lang {other}") } } }
macro_rules! contract_item { ($lane:ident, $w:expr) => { match $w { "goalHead" => $lane::ContractItem::GoalHead, "scopeHead" => $lane::ContractItem::ScopeHead, "doneHead" => $lane::ContractItem::DoneHead, "doneNone" => $lane::ContractItem::DoneNone, "returnsHead" => $lane::ContractItem::ReturnsHead, "returnsDefault" => $lane::ContractItem::ReturnsDefault, "finishHead" => $lane::ContractItem::FinishHead, "finishAll" => $lane::ContractItem::FinishAll, "finishNoShell" => $lane::ContractItem::FinishNoShell, "finishParallel" => $lane::ContractItem::FinishParallel, "finishPartial" => $lane::ContractItem::FinishPartial, "finishScope" => $lane::ContractItem::FinishScope, "reportHow" => $lane::ContractItem::ReportHow, "reportFields" => $lane::ContractItem::ReportFields, "writeConditions" => $lane::ContractItem::WriteConditions, other => panic!("ContractItem {other}") } } }
macro_rules! report_item { ($lane:ident, $w:expr) => { match $w { "done" => $lane::ReportItem::Done, "partial" => $lane::ReportItem::Partial, "blocked" => $lane::ReportItem::Blocked, "formatIssue" => $lane::ReportItem::FormatIssue, "unstructured" => $lane::ReportItem::Unstructured, "empty" => $lane::ReportItem::Empty, other => panic!("ReportItem {other}") } } }
macro_rules! receive_item { ($lane:ident, $w:expr) => { match $w { "allDone" => $lane::ReceiveItem::AllDone, "notDone" => $lane::ReceiveItem::NotDone, "deliveryOnly" => $lane::ReceiveItem::DeliveryOnly, other => panic!("ReceiveItem {other}") } } }
macro_rules! rules_item { ($lane:ident, $w:expr) => { match $w { "none" => $lane::RulesItem::None, "head" => $lane::RulesItem::Head, "delegateRoles" => $lane::RulesItem::DelegateRoles, "mainRoles" => $lane::RulesItem::MainRoles, "offRoles" => $lane::RulesItem::OffRoles, "reviewRounds" => $lane::RulesItem::ReviewRounds, "writeDelegation" => $lane::RulesItem::WriteDelegation, "allow" => $lane::RulesItem::Allow, "deny" => $lane::RulesItem::Deny, "lairDevRules" => $lane::RulesItem::LairDevRules, "devRules" => $lane::RulesItem::DevRules, "userRules" => $lane::RulesItem::UserRules, "targetsLimited" => $lane::RulesItem::TargetsLimited, "contractHow" => $lane::RulesItem::ContractHow, "workers" => $lane::RulesItem::Workers, "engineModes" => $lane::RulesItem::EngineModes, other => panic!("RulesItem {other}") } } }
macro_rules! role { ($lane:ident, $w:expr) => { match $w { "research" => $lane::Role::Research, "design" => $lane::Role::Design, "implement" => $lane::Role::Implement, "verify" => $lane::Role::Verify, "review" => $lane::Role::Review, "chores" => $lane::Role::Chores, "debate" => $lane::Role::Debate, "docs" => $lane::Role::Docs, "translate" => $lane::Role::Translate, other => panic!("Role {other}") } } }
macro_rules! frequency { ($lane:ident, $w:expr) => { match $w { "low" => $lane::Frequency::Low, "normal" => $lane::Frequency::Normal, "high" => $lane::Frequency::High, other => panic!("Frequency {other}") } } }
macro_rules! ability_item { ($lane:ident, $w:expr) => { match $w { "filesScope" => $lane::AbilityItem::FilesScope, "filesCopy" => $lane::AbilityItem::FilesCopy, "shellReadOnly" => $lane::AbilityItem::ShellReadOnly, "shellApproval" => $lane::AbilityItem::ShellApproval, "shellCopy" => $lane::AbilityItem::ShellCopy, "writeCopy" => $lane::AbilityItem::WriteCopy, "web" => $lane::AbilityItem::Web, "noShell" => $lane::AbilityItem::NoShell, "noWrite" => $lane::AbilityItem::NoWrite, "noWeb" => $lane::AbilityItem::NoWeb, "appTools" => $lane::AbilityItem::AppTools, "priorResults" => $lane::AbilityItem::PriorResults, "followup" => $lane::AbilityItem::Followup, "none" => $lane::AbilityItem::None, other => panic!("AbilityItem {other}") } } }
macro_rules! mode { ($lane:ident, $w:expr) => { match $w { "research" => $lane::Mode::Research, "generate" => $lane::Mode::Generate, "check" => $lane::Mode::Check, "write" => $lane::Mode::Write, other => panic!("Mode {other}") } } }
macro_rules! refuse_item { ($lane:ident, $w:expr) => { match $w { "badInput" => $lane::RefuseItem::BadInput, "targetRemoved" => $lane::RefuseItem::TargetRemoved, "followupFixed" => $lane::RefuseItem::FollowupFixed, "followupMode" => $lane::RefuseItem::FollowupMode, "followupBusy" => $lane::RefuseItem::FollowupBusy, "writePending" => $lane::RefuseItem::WritePending, "followupNotFound" => $lane::RefuseItem::FollowupNotFound, other => panic!("RefuseItem {other}") } } }
macro_rules! tool_item { ($lane:ident, $w:expr) => { match $w { "done" => $lane::ToolItem::Done, "returns" => $lane::ToolItem::Returns, "continue" => $lane::ToolItem::Continue, "targetSpeed" => $lane::ToolItem::TargetSpeed, "codes" => $lane::ToolItem::Codes, "acceptTail" => $lane::ToolItem::AcceptTail, "acceptTailNoSteer" => $lane::ToolItem::AcceptTailNoSteer, other => panic!("ToolItem {other}") } } }
macro_rules! followup_item { ($lane:ident, $w:expr) => { match $w { "carryHead" => $lane::FollowupItem::CarryHead, "outcomeDone" => $lane::FollowupItem::OutcomeDone, "outcomePartial" => $lane::FollowupItem::OutcomePartial, "outcomeBlocked" => $lane::FollowupItem::OutcomeBlocked, "summaryLabel" => $lane::FollowupItem::SummaryLabel, "missingLabel" => $lane::FollowupItem::MissingLabel, "evidenceLabel" => $lane::FollowupItem::EvidenceLabel, "bodyLabel" => $lane::FollowupItem::BodyLabel, "notFull" => $lane::FollowupItem::NotFull, "noFormat" => $lane::FollowupItem::NoFormat, "priority" => $lane::FollowupItem::Priority, other => panic!("FollowupItem {other}") } } }
fn text(w: &str) -> String { unhex(&w[1..]) }
fn num(w: &str) -> i64 { w.parse().unwrap() }
fn opt(w: &str) -> Option<i64> { if w == "none" { None } else { Some(num(w)) } }
// `str` results are &'static str on both back ends; `String` results are PruvText on rs/llvm (K14G2-S1).
fn lit(s: &str) -> String { hx(s.as_bytes()) }

macro_rules! dispatch {
    ($lane:ident, $name:expr, $args:expr) => {{
        let mut words = $args;
        match $name {
            "report_marker" => lit($lane::report_marker()),
            "report_version" => lit($lane::report_version()),
            "report_end" => lit($lane::report_end()),
            "group_digits" => hx($lane::group_digits(num(words.next().unwrap())).as_str().as_bytes()),
            "contract_text" => lit($lane::contract_text(contract_item!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "report_text" => lit($lane::report_text(report_item!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "receive_text" => lit($lane::receive_text(receive_item!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "rules_text" => lit($lane::rules_text(rules_item!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "rules_name" => lit($lane::rules_name(role!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "rules_frequency" => lit($lane::rules_frequency(frequency!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "ability_text" => lit($lane::ability_text(ability_item!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "ability_mode_name" => lit($lane::ability_mode_name(mode!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "refuse_text" => lit($lane::refuse_text(refuse_item!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "tool_text" => lit($lane::tool_text(tool_item!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "followup_text" => lit($lane::followup_text(followup_item!($lane, words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "contract_scope_line" => hx($lane::contract_scope_line(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "contract_shell_line" => lit($lane::contract_shell_line(&text(words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "contract_finish_shell" => hx($lane::contract_finish_shell(opt(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "contract_report_example" => hx($lane::contract_report_example(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "report_line" => hx($lane::report_line(&text(words.next().unwrap()), &text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "report_missing" => hx($lane::report_missing(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "receive_still_running" => hx($lane::receive_still_running(&text(words.next().unwrap()), &text(words.next().unwrap()), num(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "rules_review_rounds_meaning" => lit($lane::rules_review_rounds_meaning(num(words.next().unwrap()), lang!($lane, words.next().unwrap()))),
            "rules_main_applies" => hx($lane::rules_main_applies(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "rules_receive_how" => hx($lane::rules_receive_how(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "rules_followup_how" => hx($lane::rules_followup_how(num(words.next().unwrap()), &text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "rules_auto" => hx($lane::rules_auto(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "rules_role_target" => hx($lane::rules_role_target(&text(words.next().unwrap()), &text(words.next().unwrap()), &text(words.next().unwrap())).as_str().as_bytes()),
            "rules_more" => hx($lane::rules_more(num(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "ability_line" => hx($lane::ability_line(&text(words.next().unwrap()), &text(words.next().unwrap()), &text(words.next().unwrap()), &text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "refuse_bad_done" => hx($lane::refuse_bad_done(num(words.next().unwrap()), num(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "refuse_bad_returns" => hx($lane::refuse_bad_returns(num(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "refuse_role_off" => hx($lane::refuse_role_off(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "refuse_role_main" => hx($lane::refuse_role_main(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "refuse_no_target" => hx($lane::refuse_no_target(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "refuse_followup_superseded" => hx($lane::refuse_followup_superseded(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "refuse_chain_limit" => hx($lane::refuse_chain_limit(num(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "followup_outcome" => hx($lane::followup_outcome(&text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "followup_baseline" => hx($lane::followup_baseline(num(words.next().unwrap()), words.next().unwrap() == "b1", lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "followup_chain_line" => hx($lane::followup_chain_line(num(words.next().unwrap()), num(words.next().unwrap()), &text(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            "followup_remaining" => hx($lane::followup_remaining(num(words.next().unwrap()), lang!($lane, words.next().unwrap())).as_str().as_bytes()),
            _ => panic!("unknown entry {}", $name),
        }
    }};
}

fn cases(file: &str) {
    for line in std::fs::read_to_string(file).unwrap().lines() {
        let mut words = line.split(' ');
        let name = words.next().unwrap();
        println!("{}\t{}", dispatch!(hand, name, words.clone()), dispatch!(sol, name, words));
    }
}

macro_rules! time_cell {
    ($lane:ident, $cell:expr, $rounds:expr, $count:expr, $call:expr) => {{
        let mut samples = Vec::with_capacity($rounds);
        let mut allocations = 0;
        let mut check = 0;
        PEAK.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
        let live0 = LIVE.load(Ordering::Relaxed);
        for _ in 0..$rounds {
            let before = ALLOCS.load(Ordering::Relaxed);
            let start = Instant::now();
            let mut bytes = 0;
            for _ in 0..$count {
                bytes += $call;
            }
            let elapsed = start.elapsed().as_nanos();
            allocations += ALLOCS.load(Ordering::Relaxed) - before;
            samples.push(elapsed);
            check = bytes;
        }
        samples.sort_unstable();
        println!(
            "{{\"lane\":\"{}_{}\",\"median_ns\":{},\"allocs_per_round\":{},\"peak_heap_bytes\":{},\"check\":{}}}",
            $cell, stringify!($lane), samples[$rounds / 2], allocations / $rounds as u64, PEAK.load(Ordering::Relaxed) - live0, check
        );
    }};
}

macro_rules! perf_lane {
    ($lane:ident, $cell:expr, $rounds:expr) => {{
        let arg = "worker-job".repeat(10);
        let text = arg.as_str();
        match $cell {
            "finish" => time_cell!($lane, $cell, $rounds, 10_000,
                black_box($lane::contract_finish_shell(black_box(Some(30_000)), black_box($lane::Lang::En)).as_str()).len()),
            "ability" => time_cell!($lane, $cell, $rounds, 10_000,
                black_box($lane::ability_line(black_box(text), black_box(text), black_box(text), black_box(text), black_box($lane::Lang::En)).as_str()).len()),
            "group" => time_cell!($lane, $cell, $rounds, 10_000,
                black_box($lane::group_digits(black_box(-1_234_567)).as_str()).len()),
            "lookup" => time_cell!($lane, $cell, $rounds, 10_000,
                black_box($lane::contract_text(black_box($lane::ContractItem::ReturnsHead), black_box($lane::Lang::En))).len()),
            _ => panic!("unknown perf cell {}", $cell),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => {
            let rounds: usize = args[2].parse().unwrap();
            assert!(rounds > 0);
            let cell = args[3].as_str();
            // One lane per process, so the caller can read each lane's max RSS.
            match args[4].as_str() {
                "hand" => perf_lane!(hand, cell, rounds),
                "pruv" => perf_lane!(sol, cell, rounds),
                lane => panic!("unknown lane {lane}"),
            }
        }
        command => panic!("unknown command {command}"),
    }
}
