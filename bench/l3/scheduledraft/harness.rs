#![allow(dead_code)]
#[cfg(pruv)]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn decode(word: &str) -> String {
    let hex = &word[1..];
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn number(value: Option<i64>) -> String {
    value.map_or("null".to_string(), |n| n.to_string())
}

/// One adapter per lane: builds the drafts, calls the entries, prints the TypeScript spelling.
macro_rules! adapter {
    ($name:ident, $lib:ident) => {
        mod $name {
            use super::*;
            use super::$lib as lib;

            fn timed(n: usize) -> Option<lib::TimedKind> {
                use lib::TimedKind::*;
                [Some(Once), Some(Hourly), Some(Daily), Some(Weekdays), Some(Weekly), None][n]
            }

            fn load(n: usize) -> lib::Load {
                [lib::Load::Ready, lib::Load::Loading, lib::Load::Failed][n]
            }

            fn error(e: lib::DraftError) -> String {
                use lib::DraftError as E;
                let key = match e {
                    E::NameRequired => "common.prompt.nameRequired", E::Folder => "err.folder",
                    E::DateTime => "err.dateTime", E::Minute => "err.minute", E::Time => "err.time",
                    E::Interval => "local.err.interval", E::Timeout => "local.err.timeout",
                    E::LocalLoading => "local.loading", E::ScriptLoading => "script.loading",
                    E::CommandFailed => "commandFailed", E::Command => "local.err.command",
                    E::OneLine => "local.err.oneLine", E::TooLong => "local.err.tooLong",
                    E::Prompt => "err.prompt", E::GhNoGit => "ghNoGit", E::Labels => "err.labels",
                    E::PickProblem => "pickProblem", E::Account => "err.account",
                    E::PrecheckLoading => "precheck.loading", E::PrecheckFailed => "precheckFailed",
                    E::PrecheckOneLine => "precheck.err.oneLine", E::PrecheckTooLong => "precheck.err.tooLong",
                    E::StopMaxRuns => "stop.errMaxRuns", E::StopUntil => "stop.errUntil",
                    E::StopWhen => "stop.errWhen", E::EngineAnySameChat => "engineAnySameChat",
                };
                format!("\"{key}\"")
            }

            fn spans(list: &[lib::Span]) -> String {
                let fields: Vec<_> = list.iter().map(|s| format!("{},{}", s.start, s.end)).collect();
                format!("[{}]", fields.join(","))
            }

            fn chat_name(pick: lib::ChatPick) -> &'static str {
                match pick {
                    lib::ChatPick::New => "\"new\"", lib::ChatPick::Nothing => "\"none\"",
                    lib::ChatPick::Missing => "\"missing\"", lib::ChatPick::Prefixed => "\"prefixed\"",
                    lib::ChatPick::Same => "\"same\"",
                }
            }

            fn task(draft: &lib::TaskDraft) -> String {
                match lib::task_check(draft) {
                    Ok(ok) => format!("{{\"every\":{},\"timeout\":{}}}", number(ok.every), number(ok.timeout)),
                    Err(e) => error(e),
                }
            }

            fn ai(draft: &lib::AiDraft, chat: lib::ChatPick) -> String {
                let ok = match lib::ai_check(draft, chat) {
                    Ok(ok) => ok,
                    Err(e) => return error(e),
                };
                let precheck = match ok.precheck {
                    lib::PrecheckOut::Omit => "omit", lib::PrecheckOut::Send => "send", lib::PrecheckOut::Clear => "clear",
                };
                let until = match ok.until {
                    lib::Until::Omit => "omit", lib::Until::Saved => "saved", lib::Until::Built => "built",
                };
                let engine_any = match ok.engine_any {
                    lib::EngineAny::Omit => "omit",
                    lib::EngineAny::Clear => "clear",
                    lib::EngineAny::Set(tier) => match tier {
                        lib::Tier::Cheap => "cheap", lib::Tier::Mid => "mid", lib::Tier::Strong => "strong",
                    },
                };
                let account = match ok.account {
                    lib::AccountOut::Auto => "auto",
                    lib::AccountOut::Saved => "acct-saved",
                    lib::AccountOut::Login => "",
                    lib::AccountOut::Draft => match draft.account {
                        lib::Account::Auto => "auto", lib::Account::Extra => "acct-draft", _ => "",
                    },
                };
                let fallback = match ok.fallback {
                    lib::FallbackOut::Omit => "\"omit\"",
                    lib::FallbackOut::Clear => "\"clear\"",
                    lib::FallbackOut::Set(true) => "true",
                    lib::FallbackOut::Set(false) => "false",
                };
                format!("{{\"maxRuns\":{},\"branch\":{},\"drafts\":{},\"precheck\":\"{precheck}\",\"attach\":{},\"until\":\"{until}\",\"when\":{},\"engineAny\":\"{engine_any}\",\"account\":\"{account}\",\"startFallback\":{fallback}}}",
                        number(ok.max_runs), ok.branch, ok.drafts, ok.attach, ok.when)
            }

            pub fn case(line: &str) -> String {
                let mut words = line.split_whitespace();
                let op = words.next().unwrap();
                let w: Vec<_> = words.collect();
                let n = |i: usize| w[i].parse::<usize>().unwrap();
                let b = |i: usize| n(i) != 0;
                let s = |i: usize| decode(w[i]);
                let minute = |i: usize| if w[i] == "-" { None } else { Some(w[i].parse::<i64>().unwrap()) };
                match op {
                    "S" => spans(&lib::split_list(&s(0))),
                    "U" => spans(&lib::author_list(&s(0))),
                    "T" => match lib::timed_check(timed(n(0)).unwrap(), &s(1), &s(2), minute(3)) {
                        Some(e) => error(e),
                        None => "null".to_string(),
                    },
                    "C" => chat_name(lib::chat_choice(&s(0), &s(1))).to_string(),
                    "K" => task(&lib::TaskDraft {
                        name: s(0), project: s(1), woken: b(2), kind: timed(n(3)), date: s(4), time: s(5),
                        minute: minute(6), every: s(7), local: b(8), timeout: s(9), command_state: load(n(10)),
                        saved_script: b(11), command: s(12),
                    }),
                    "A" => {
                        let chat = lib::chat_choice(&s(27), &s(28));
                        ai(&lib::AiDraft {
                            name: s(0), prompt: s(1), project: s(2), kind: timed(n(3)), is_git: b(4),
                            event: [lib::Event::PrOpened, lib::Event::ChecksFailed, lib::Event::IssueLabeled][n(5)],
                            labels: s(6), date: s(7), time: s(8), minute: minute(9), pick_problem: b(10),
                            tier: [None, Some(lib::Tier::Cheap), Some(lib::Tier::Mid), Some(lib::Tier::Strong)][n(11)],
                            account: [lib::Account::Unset, lib::Account::Auto, lib::Account::Login, lib::Account::Extra][n(12)],
                            check_locked: b(13), precheck_state: load(n(14)), precheck: s(15), attach: b(16),
                            editing: b(17), branch: s(18), drafts: b(19), stop_max: s(20), stop_date: s(21),
                            stop_time: s(22), saved_until: b(23), saved_date: s(24), saved_time: s(25),
                            stop_when: s(26), chat: s(27),
                            fallback: [lib::Fallback::Inherit, lib::Fallback::On, lib::Fallback::Off][n(29)],
                            saved_fixed_account: n(30) == 1, saved_engine_any: b(31), saved_fallback: b(32),
                        }, chat)
                    }
                    _ => panic!("Unknown case {line}"),
                }
            }

            /// Prints `perf <cell> <median ns per call batch> <allocations> <peak heap bytes>`.
            pub fn perf(rounds: usize) {
                let command = "echo 한🦀 ".repeat(180);
                let when = "한🦀 ".repeat(150);
                let labels = (0..2048).map(|i| format!(" item-{}🦀 ", i % 1024)).collect::<Vec<_>>().join(",");
                let text = |v: &str| v.to_string();
                let ai_draft = lib::AiDraft {
                    name: text("n"), prompt: text("p"), project: text("/git"), kind: Some(lib::TimedKind::Daily),
                    is_git: true, event: lib::Event::PrOpened, labels: text(""), date: text(""), time: text("T"),
                    minute: Some(0), pick_problem: false, tier: None, account: lib::Account::Auto,
                    check_locked: false, precheck_state: lib::Load::Ready, precheck: text("echo ok"), attach: true,
                    editing: true, branch: text("main"), drafts: true, stop_max: text("999"),
                    stop_date: text("date"), stop_time: text("time"), saved_until: true, saved_date: text("date"),
                    saved_time: text("time"), stop_when: when, chat: text("new"), fallback: lib::Fallback::On,
                    saved_fixed_account: false, saved_engine_any: false, saved_fallback: false,
                };
                let task_draft = lib::TaskDraft {
                    name: text("n"), project: text("/git"), woken: false, kind: None, date: text(""),
                    time: text(""), minute: Some(0), every: text("86400"), local: true, timeout: text(""),
                    command_state: lib::Load::Ready, saved_script: false, command,
                };
                let cell = |name: &str, iterations: usize, f: &dyn Fn() -> i64| {
                    let mut times = Vec::new();
                    let (mut allocs, mut peak) = (0, 0);
                    for _ in 0..rounds {
                        let before = ALLOCS.load(Ordering::Relaxed);
                        let live = LIVE.load(Ordering::Relaxed);
                        PEAK.store(live, Ordering::Relaxed);
                        let start = Instant::now();
                        let mut sum = 0;
                        for _ in 0..iterations {
                            sum += black_box(f());
                        }
                        times.push(start.elapsed().as_nanos());
                        black_box(sum);
                        allocs = ALLOCS.load(Ordering::Relaxed) - before;
                        peak = PEAK.load(Ordering::Relaxed) - live;
                    }
                    times.sort_unstable();
                    println!("perf {name} {} {allocs} {peak}", times[rounds / 2]);
                };
                cell("ai_check_M", 20000, &|| {
                    match lib::ai_check(black_box(&ai_draft), black_box(lib::ChatPick::New)) {
                        Ok(ok) => ok.max_runs.unwrap_or(0) + ok.when as i64,
                        Err(_) => -1,
                    }
                });
                cell("task_check_M", 20000, &|| match lib::task_check(black_box(&task_draft)) {
                    Ok(ok) => ok.every.unwrap_or(0) + ok.timeout.unwrap_or(0),
                    Err(_) => -1,
                });
                cell("split_list_L", 100, &|| {
                    lib::split_list(black_box(labels.as_str())).iter().map(|s| (s.start + s.end) as i64).sum()
                });
            }
        }
    };
}

adapter!(on_hand, hand);
#[cfg(pruv)]
adapter!(on_pruv, sol);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(pruv)]
    if args[1] == "perf" {
        let rounds = args[3].parse().unwrap();
        if args[2] == "hand" { on_hand::perf(rounds) } else { on_pruv::perf(rounds) }
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = on_hand::case(line);
        #[cfg(pruv)]
        println!("{hand}|{}", on_pruv::case(line));
        #[cfg(not(pruv))]
        println!("{hand}");
    }
}
