#![allow(dead_code, unused_mut, unused_variables, unused_parens, unused_imports, while_true)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::io::{self, BufRead};
use std::time::Instant;

@ABI@

fn hex(text: &str) -> String {
    if text.is_empty() {
        return "-".into();
    }
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        use std::fmt::Write;
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

fn unhex(word: &str) -> String {
    if word == "-" {
        return String::new();
    }
    String::from_utf8(
        (0..word.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap())
            .collect(),
    )
    .unwrap()
}

enum Answer {
    Scalar(i64),
    Text(Option<String>),
    Event(Option<String>, Option<String>),
    Keys(Vec<String>),
    PruvText(PruvText),
    Conflict(Option<hand::Conflict>),
    PruvConflict(Option<sol::Conflict>),
    Checked(hand::Checked),
    PruvChecked(sol::Checked),
    Leader(Vec<hand::LeaderChange>),
    PruvLeader(Vec<sol::LeaderChange>),
}

impl Answer {
    // results keep their own types while timed; the judge's number wire is written only here
    fn print(&self, case: &Case) {
        let option = |value: &Option<String>| value.as_deref().map(hex).unwrap_or("~".into());
        let words = |values: Vec<i64>| println!("{}", values.iter().map(i64::to_string).collect::<Vec<_>>().join(" "));
        match self {
            Self::Scalar(value) => println!("{value}"),
            Self::Text(value) => println!("{}", option(value)),
            Self::Event(key, concrete) => println!("{} {}", option(key), option(concrete)),
            Self::Keys(values) => println!("{}", values.iter().map(|v| hex(v)).collect::<Vec<_>>().join(" ")),
            Self::PruvText(value) => println!("{}", hex(string_slice(value))),
            Self::Conflict(value) => words(hand_wire::conflict(value)),
            Self::PruvConflict(value) => words(sol_wire::conflict(value)),
            // an override check answers with its entries, a leader check with the seven slots only
            Self::Checked(value) => words(hand_wire::checked(value, case)),
            Self::PruvChecked(value) => words(sol_wire::checked(value, case)),
            Self::Leader(value) => words(hand_wire::slots(value)),
            Self::PruvLeader(value) => words(sol_wire::slots(value)),
        }
    }
}

// conversions between the judge's number wire and one side's own types
macro_rules! wire {
    ($module:ident, $side:ident) => {
        mod $module {
            use super::$side as k;
            use super::{Case, Overrides};

            pub fn entries(commands: &[i64], statuses: &[i64], keys: &[String], ends: &[i64]) -> Vec<k::OverrideEntry> {
                commands.iter().enumerate().map(|(i, &command)| {
                    let (start, end) = (ends[i], ends[i + 1]);
                    let valid = 0 <= start && start <= end && end as usize <= keys.len();
                    k::OverrideEntry {
                        command: usize::try_from(command).ok(),
                        is_list: statuses[i] == 0 && valid,
                        keys: if valid { keys[start as usize..end as usize].to_vec() } else { Vec::new() },
                    }
                }).collect()
            }
            pub fn status(word: i64) -> k::LeaderStatus {
                match word {
                    1 => k::LeaderStatus::NotARecord,
                    2 => k::LeaderStatus::Record,
                    _ => k::LeaderStatus::Absent,
                }
            }
            pub fn leader(commands: &[i64], strings: &[bool], tokens: &[String]) -> Vec<k::LeaderEntry> {
                (0..commands.len()).map(|i| k::LeaderEntry {
                    command: usize::try_from(commands[i]).ok(),
                    is_string: strings[i],
                    token: tokens[i].clone(),
                }).collect()
            }
            pub fn event_mods(flags: i64) -> k::EventMods {
                k::EventMods {
                    ctrl: flags & 1 != 0,
                    meta: flags & 2 != 0,
                    alt: flags & 4 != 0,
                    shift: flags & 8 != 0,
                    alt_graph: flags & 16 != 0,
                }
            }
            pub fn issue(value: Option<k::Issue>) -> i64 {
                match value { None => 0, Some(k::Issue::InvalidKey) => 3, Some(k::Issue::Protected) => 4 }
            }
            pub fn web(value: Option<k::WebClass>) -> i64 {
                match value { None => 0, Some(k::WebClass::Uncatchable) => 1, Some(k::WebClass::Browser) => 2 }
            }
            pub fn leader_issue(value: Option<k::LeaderIssue>) -> i64 {
                match value { None => 0, Some(k::LeaderIssue::Invalid) => 8, Some(k::LeaderIssue::Reserved) => 9 }
            }
            fn token_word(shift: bool, code: usize) -> i64 {
                code as i64 + 86 * i64::from(shift)
            }
            pub fn token(value: Option<k::LeaderToken>) -> i64 {
                value.map_or(-1, |t| token_word(t.shift, t.code))
            }
            pub fn token_in(word: i64) -> k::LeaderToken {
                k::LeaderToken { shift: word >= 86, code: (word % 86) as usize }
            }
            pub fn key_in(word: i64) -> k::Key {
                let bits = word / 86;
                k::Key {
                    mods: k::Mods { cmd_or_ctrl: bits & 8 != 0, ctrl: bits & 1 != 0, alt: bits & 2 != 0, shift: bits & 4 != 0 },
                    code: (word % 86) as usize,
                }
            }
            // a parsed key is its modifier bits and code, a kept default -2 - index
            fn key_word(source: k::KeySource, mods: k::Mods, code: usize) -> i64 {
                if source == k::KeySource::Default { return -2 - code as i64; }
                let bits = i64::from(mods.ctrl) + 2 * i64::from(mods.alt) + 4 * i64::from(mods.shift) + 8 * i64::from(mods.cmd_or_ctrl);
                bits * 86 + code as i64
            }
            pub fn conflict(value: &Option<k::Conflict>) -> Vec<i64> {
                match value {
                    None => Vec::new(),
                    Some(c) => vec![c.command as i64, c.owner as i64, key_word(c.source, c.mods, c.code)],
                }
            }
            pub fn slots(changes: &[k::LeaderChange]) -> Vec<i64> {
                (0..7).map(|id| changes.iter().find(|c| c.slot == id).map_or(-1, |c| token_word(c.token.shift, c.token.code))).collect()
            }
            // [code, command, key, owner, leader]
            fn reject(r: &k::Reject, overrides: Option<&Overrides>) -> Vec<i64> {
                use k::RejectKind as R;
                let (command, owner, raw) = (r.command as i64, r.owner as i64, r.raw as i64);
                // the key's place in the flat input list
                let flat = || {
                    let o = overrides.unwrap();
                    let entry = o.commands.iter().position(|&c| c == command).unwrap();
                    o.ends[entry] + raw
                };
                let row = match r.kind {
                    R::NotARecord => [3, -1, -1, -1, 0],
                    R::UnknownCommand => [1, -1, -1, -1, 0],
                    R::Fixed => [2, command, -1, -1, 0],
                    R::InvalidEntry => [3, command, -1, -1, 0],
                    R::InvalidKey => [3, command, flat(), -1, 0],
                    R::Protected => [4, command, flat(), -1, 0],
                    R::TooMany => [6, command, -1, -1, 0],
                    R::Conflict => [5, command, key_word(r.source, r.mods, r.code), owner, 0],
                    R::LeaderNotARecord => [8, -1, -1, -1, 1],
                    R::LeaderUnknownCommand => [1, -1, -1, -1, 1],
                    R::LeaderNotText => [8, command, -1, -1, 1],
                    R::LeaderInvalidKey => [8, command, raw, -1, 1],
                    R::LeaderReserved => [9, command, raw, -1, 1],
                    R::LeaderDuplicate => [10, command, token_word(r.mods.shift, r.code), owner, 1],
                };
                row.to_vec()
            }
            pub fn checked(value: &k::Checked, case: &Case) -> Vec<i64> {
                let overrides = match case { Case::Override(_, o, _, _) => Some(o), _ => None };
                if let Some(r) = &value.rejected { return reject(r, overrides); }
                if overrides.is_none() { return slots(&value.leader); }
                let mut out = vec![0, value.entries.len() as i64];
                for entry in &value.entries {
                    out.push(entry.command as i64);
                    out.push(entry.keys.len() as i64);
                    out.extend(entry.keys.iter().map(|key| key_word(key.source, key.mods, key.code)));
                }
                out.extend(slots(&value.leader));
                out
            }
        }
    };
}
wire!(hand_wire, hand);
wire!(sol_wire, sol);

type Fields<'a> = std::str::SplitWhitespace<'a>;

fn number(fields: &mut Fields) -> i64 {
    fields.next().unwrap().parse().unwrap()
}
fn flag(fields: &mut Fields) -> bool {
    number(fields) != 0
}
fn string(fields: &mut Fields) -> String {
    unhex(fields.next().unwrap())
}
fn list<T>(fields: &mut Fields, parse: impl Fn(&mut Fields) -> T) -> Vec<T> {
    (0..number(fields)).map(|_| parse(fields)).collect()
}

struct Facts {
    mac: bool,
    web: bool,
    quit: i64,
    binds: Vec<hand::Bind>,
    sol_binds: Vec<sol::Bind>,
}

impl Facts {
    fn parse(fields: &mut Fields) -> Self {
        let mac = flag(fields);
        let web = flag(fields);
        let quit = number(fields);
        let rows = list(fields, |f| {
            (flag(f), list(f, string), list(f, string), number(f), list(f, string), list(f, string), flag(f))
        });
        let binds = rows.iter().map(|r| hand::Bind {
            split_default: r.0,
            default_mac: r.1.clone(),
            default_other: r.2.clone(),
            web: [hand::WebMode::Filter, hand::WebMode::Off, hand::WebMode::Same, hand::WebMode::Split][r.3 as usize],
            web_mac: r.4.clone(),
            web_other: r.5.clone(),
            fixed: r.6,
        }).collect();
        let sol_binds = rows.into_iter().map(|r| sol::Bind {
            split_default: r.0,
            default_mac: r.1,
            default_other: r.2,
            web: [sol::WebMode::Filter, sol::WebMode::Off, sol::WebMode::Same, sol::WebMode::Split][r.3 as usize],
            web_mac: r.4,
            web_other: r.5,
            fixed: r.6,
        }).collect();
        Self { mac, web, quit, binds, sol_binds }
    }
    fn hand(&self) -> hand::BindFacts<'_> {
        hand::BindFacts { binds: &self.binds, quit: self.quit as usize, mac: self.mac, on_web: self.web }
    }
    // the text a KeyRef points at: one list of the command's row, or the command's override entry
    fn text(&self, id: usize, list: usize, index: usize, input: &[String]) -> String {
        let row = &self.binds[id];
        [&row.default_mac[..], &row.default_other[..], &row.web_mac[..], &row.web_other[..], input][list][index].clone()
    }
}

struct Overrides {
    record: bool,
    commands: Vec<i64>,
    ends: Vec<i64>,
    entries: Vec<hand::OverrideEntry>,
    sol_entries: Vec<sol::OverrideEntry>,
}

impl Overrides {
    fn parse(fields: &mut Fields) -> Self {
        let record = flag(fields);
        let commands = list(fields, number);
        let statuses = list(fields, number);
        let keys = list(fields, string);
        let ends = list(fields, number);
        let entries = hand_wire::entries(&commands, &statuses, &keys, &ends);
        let sol_entries = sol_wire::entries(&commands, &statuses, &keys, &ends);
        Self { record, commands, ends, entries, sol_entries }
    }
    fn hand(&self) -> hand::OverrideInput<'_> {
        hand::OverrideInput { has_record: self.record, entries: &self.entries }
    }
    // the strings of a command's entry
    fn keys(&self, id: usize) -> &[String] {
        self.entries.iter().find(|e| e.command == Some(id)).map_or(&[], |e| &e.keys[..])
    }
}

struct Leader {
    status: i64,
    entries: Vec<hand::LeaderEntry>,
    sol_entries: Vec<sol::LeaderEntry>,
}

impl Leader {
    fn parse(fields: &mut Fields) -> Self {
        let status = number(fields);
        let commands = list(fields, number);
        let strings = list(fields, flag);
        let tokens = list(fields, string);
        let entries = hand_wire::leader(&commands, &strings, &tokens);
        let sol_entries = sol_wire::leader(&commands, &strings, &tokens);
        Self { status, entries, sol_entries }
    }
    fn hand(&self) -> hand::LeaderInput<'_> {
        hand::LeaderInput { status: hand_wire::status(self.status), entries: &self.entries }
    }
}

enum Case {
    Normalize(String),
    Concrete(String, bool),
    Menu(String),
    Nav(i64, i64, i64, String, bool),
    Modifier(String),
    EventName(String, String),
    Event(String, String, i64, bool, bool),
    Issue(String, bool, i64, i64),
    Web(String, bool),
    Default(Facts, i64),
    Effective(Facts, Overrides, i64),
    Conflict(Facts, Overrides),
    Override(Facts, Overrides, Leader, bool),
    ParseLeader(String),
    LeaderEvent(String, i64),
    LeaderLabel(String),
    LeaderCommand(i64),
    LeaderIssue(String, bool),
    LeaderFor(Vec<String>, String, bool),
    LeaderKey(i64, String),
    LeaderCheck(Leader, bool),
    LeaderText(i64),
    NormalText(i64),
}

impl Case {
    fn parse(line: &str) -> Self {
        let mut fields = line.split_whitespace();
        let f = &mut fields;
        match f.next().unwrap() {
            "normalize" => Self::Normalize(string(f)),
            "concrete" => Self::Concrete(string(f), flag(f)),
            "menu" => Self::Menu(string(f)),
            "nav" => Self::Nav(number(f), number(f), number(f), string(f), flag(f)),
            "modifier" => Self::Modifier(string(f)),
            "eventName" => Self::EventName(string(f), string(f)),
            "event" => Self::Event(string(f), string(f), number(f), flag(f), false),
            "numpad" => Self::Event(string(f), string(f), number(f), flag(f), true),
            "issue" => Self::Issue(string(f), flag(f), number(f), number(f)),
            "web" => Self::Web(string(f), flag(f)),
            "default" => Self::Default(Facts::parse(f), number(f)),
            "effective" => Self::Effective(Facts::parse(f), Overrides::parse(f), number(f)),
            "conflict" => Self::Conflict(Facts::parse(f), Overrides::parse(f)),
            op @ ("validate" | "sanitize") => Self::Override(Facts::parse(f), Overrides::parse(f), Leader::parse(f), op == "sanitize"),
            "parseLeader" => Self::ParseLeader(string(f)),
            "leaderEvent" => Self::LeaderEvent(string(f), number(f)),
            "leaderLabel" => Self::LeaderLabel(string(f)),
            "leaderCommand" => Self::LeaderCommand(number(f)),
            "leaderIssue" => Self::LeaderIssue(string(f), flag(f)),
            "leaderFor" => Self::LeaderFor(list(f, string), string(f), flag(f)),
            "leaderKey" => Self::LeaderKey(number(f), string(f)),
            op @ ("leaderValidate" | "leaderSanitize") => Self::LeaderCheck(Leader::parse(f), op == "leaderSanitize"),
            "leaderText" => Self::LeaderText(number(f)),
            "normalText" => Self::NormalText(number(f)),
            op => panic!("unknown case {op}"),
        }
    }

    fn run(&self, pruv: bool) -> Answer {
        use Answer::{Scalar, Text};
        use Case::*;

        macro_rules! same {
            ($name:ident($($arg:expr),*)) => {
                if pruv { sol::$name($($arg),*) } else { hand::$name($($arg),*) }
            };
        }
        macro_rules! text {
            ($name:ident($($arg:expr),*)) => {
                if pruv { Answer::PruvText(sol::$name($($arg),*)) } else { Text(Some(hand::$name($($arg),*))) }
            };
        }
        // a call whose argument or result type differs per side
        macro_rules! side {
            ($wire:ident, $k:ident, $body:expr) => {
                if pruv { use sol as $k; use sol_wire as $wire; $body } else { use hand as $k; use hand_wire as $wire; $body }
            };
        }
        match self {
            Normalize(s) => Text(same!(normalize_key(s))),
            Concrete(s, mac) => text!(concrete_key(s, *mac)),
            Menu(s) => Scalar(i64::from(same!(menu_takes_key(s)))),
            Nav(id, back, forward, s, mac) => Scalar(i64::from(same!(session_nav_typing_key(*id as usize, *back as usize, *forward as usize, s, *mac)))),
            Modifier(s) => Scalar(i64::from(same!(is_modifier_only_key(s)))),
            EventName(key, code) => Scalar(same!(event_key_name(key, code)).map_or(-1, |v| v as i64)),
            Event(key, code, flags, mac, alias) => {
                let call = |concrete| side!(w, k, {
                    if *alias { k::numpad_alias_key(key, code, w::event_mods(*flags), *mac, concrete) }
                    else { k::key_from_event(key, code, w::event_mods(*flags), *mac, concrete) }
                });
                Answer::Event(call(false), call(true))
            }
            Issue(s, mac, id, quit) => Scalar(side!(w, k, w::issue(k::binding_issue(s, *mac, *id as usize, *quit as usize)))),
            Web(s, mac) => Scalar(side!(w, k, w::web(k::web_key_class(s, *mac)))),
            Default(f, id) => {
                let id = *id as usize;
                Answer::Keys(if pruv {
                    sol::default_keys(&f.sol_binds, id, f.mac, f.web).iter().map(|k| f.text(id, k.list as usize, k.index, &[])).collect()
                } else {
                    hand::default_keys(&f.binds, id, f.mac, f.web).iter().map(|k| f.text(id, k.list as usize, k.index, &[])).collect()
                })
            }
            Effective(f, o, id) => {
                let id = *id as usize;
                Answer::Keys(if pruv {
                    sol::effective_keys(&f.sol_binds, o.record, &o.sol_entries, id, f.mac, f.web)
                        .iter().map(|k| f.text(id, k.list as usize, k.index, o.keys(id))).collect()
                } else {
                    hand::effective_keys(&f.binds, &o.hand(), id, f.mac, f.web)
                        .iter().map(|k| f.text(id, k.list as usize, k.index, o.keys(id))).collect()
                })
            }
            Conflict(f, o) => {
                if pruv { Answer::PruvConflict(sol::find_conflict(&f.sol_binds, &o.sol_entries, f.quit as usize, f.mac, f.web)) }
                else { Answer::Conflict(hand::find_conflict(&f.hand(), &o.hand())) }
            }
            Override(f, o, l, sanitize) => {
                if pruv {
                    macro_rules! execute {
                        ($name:ident) => {
                            sol::$name(&f.sol_binds, o.record, &o.sol_entries, f.quit as usize, f.mac, f.web, sol_wire::status(l.status), &l.sol_entries)
                        };
                    }
                    Answer::PruvChecked(if *sanitize { execute!(sanitize_overrides) } else { execute!(validate_overrides) })
                } else {
                    Answer::Checked(if *sanitize { hand::sanitize_overrides(&f.hand(), &o.hand(), &l.hand()) }
                    else { hand::validate_overrides(&f.hand(), &o.hand(), &l.hand()) })
                }
            }
            ParseLeader(s) => Scalar(side!(w, k, w::token(k::parse_leader_token(s)))),
            LeaderEvent(code, flags) => Text(side!(w, k, k::leader_token_from_event(code, w::event_mods(*flags)))),
            LeaderLabel(s) => text!(leader_token_label(s)),
            LeaderCommand(id) => Scalar(i64::from(same!(is_leader_command(*id as usize)))),
            LeaderIssue(s, valid) => Scalar(side!(w, k, w::leader_issue(k::leader_token_issue(s, *valid)))),
            LeaderFor(keys, code, shift) => Scalar(same!(leader_command_for(keys, code, *shift)).map_or(-1, |v| v as i64)),
            LeaderKey(id, token) => text!(leader_key(*id as usize, token)),
            LeaderCheck(l, sanitize) => {
                if pruv {
                    let status = sol_wire::status(l.status);
                    if *sanitize { Answer::PruvLeader(sol::sanitize_leader(status, &l.sol_entries)) }
                    else { Answer::PruvChecked(sol::validate_leader(status, &l.sol_entries)) }
                } else {
                    let status = hand_wire::status(l.status);
                    if *sanitize { Answer::Leader(hand::sanitize_leader(status, &l.entries)) }
                    else { Answer::Checked(hand::validate_leader(status, &l.entries)) }
                }
            }
            LeaderText(token) => {
                if pruv { Answer::PruvText(sol::leader_token_text(sol_wire::token_in(*token))) }
                else { Text(Some(hand::leader_token_text(hand_wire::token_in(*token)))) }
            }
            NormalText(code) => {
                if pruv { Answer::PruvText(sol::normalized_key_text(sol_wire::key_in(*code))) }
                else { Text(Some(hand::normalized_key_text(hand_wire::key_in(*code)))) }
            }
        }
    }
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(live, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

// `hand` / `pruv` answer every case on stdin; `perf <cell> <hand|pruv>` times one cell (stdin line `cell` of the perf
// file) in its own process: median ns per call of 21 passes, allocations and peak heap above the input of one call
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdin = io::stdin().lock();
    let mut lines = stdin.lines().map(Result::unwrap);
    if args[0] != "perf" {
        for line in lines {
            let case = Case::parse(&line);
            case.run(args[0] == "pruv").print(&case);
        }
        return;
    }
    let cell: usize = args[1].parse().unwrap();
    let pruv = args[2] == "pruv";
    let repeats = [2000, 2000, 30, 10, 30][cell];
    let case = Case::parse(&lines.nth(cell).unwrap());
    black_box(case.run(pruv));
    let (a0, live) = (ALLOCS.load(Relaxed), LIVE.load(Relaxed));
    PEAK.store(live, Relaxed);
    black_box(case.run(pruv));
    let (allocs, peak) = (ALLOCS.load(Relaxed) - a0, PEAK.load(Relaxed) - live);
    let mut times = [0.0; 21];
    for time in times.iter_mut() {
        let start = Instant::now();
        for _ in 0..repeats {
            black_box(black_box(&case).run(pruv));
        }
        *time = start.elapsed().as_nanos() as f64 / repeats as f64;
    }
    times.sort_by(f64::total_cmp);
    println!("{{\"ns\":{},\"allocs\":{allocs},\"peak_heap\":{peak}}}", times[10]);
}
