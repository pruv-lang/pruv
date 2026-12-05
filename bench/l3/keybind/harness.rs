#![allow(dead_code, unused_mut, unused_variables, unused_parens, unused_imports, while_true)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::hint::black_box;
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
    Words(Vec<i64>),
    PruvWords(PruvWords),
    PruvText(PruvText),
}

impl Answer {
    fn print(&self) {
        let option = |value: &Option<String>| value.as_deref().map(hex).unwrap_or("~".into());
        match self {
            Self::Scalar(value) => println!("{value}"),
            Self::Text(value) => println!("{}", option(value)),
            Self::Event(key, concrete) => println!("{} {}", option(key), option(concrete)),
            Self::Words(values) => println!("{}", values.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")),
            Self::PruvWords(values) => println!("{}", words_slice(values).iter().map(i64::to_string).collect::<Vec<_>>().join(" ")),
            Self::PruvText(value) => println!("{}", hex(string_slice(value))),
        }
    }
}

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
    fixed: Vec<bool>,
    base: Vec<String>,
    base_ends: Vec<i64>,
    web_modes: Vec<i64>,
    web_keys: Vec<String>,
    web_ends: Vec<i64>,
    hand_base_ends: Vec<usize>,
    hand_web_ends: Vec<usize>,
}

fn indexes(words: &[i64]) -> Vec<usize> {
    words.iter().map(|n| usize::try_from(*n).unwrap()).collect()
}

impl Facts {
    fn parse(fields: &mut Fields) -> Self {
        let mac = flag(fields);
        let web = flag(fields);
        let quit = number(fields);
        let fixed = list(fields, flag);
        let base = list(fields, string);
        let base_ends = list(fields, number);
        let web_modes = list(fields, number);
        let web_keys = list(fields, string);
        let web_ends = list(fields, number);
        let hand_base_ends = indexes(&base_ends);
        let hand_web_ends = indexes(&web_ends);
        Self {mac, web, quit, fixed, base, base_ends, web_modes, web_keys, web_ends, hand_base_ends, hand_web_ends}
    }
    fn hand(&self) -> hand::BindFacts<'_> {
        hand::BindFacts {
            fixed: &self.fixed,
            base: &self.base,
            base_ends: &self.hand_base_ends,
            web_modes: &self.web_modes,
            web: &self.web_keys,
            web_ends: &self.hand_web_ends,
            quit: self.quit,
            mac: self.mac,
            on_web: self.web,
        }
    }
}

struct Overrides {
    record: bool,
    commands: Vec<i64>,
    statuses: Vec<i64>,
    keys: Vec<String>,
    ends: Vec<i64>,
    hand_ends: Vec<usize>,
}

impl Overrides {
    fn parse(fields: &mut Fields) -> Self {
        let record = flag(fields);
        let commands = list(fields, number);
        let statuses = list(fields, number);
        let keys = list(fields, string);
        let ends = list(fields, number);
        let hand_ends = indexes(&ends);
        Self { record, commands, statuses, keys, ends, hand_ends }
    }
    fn hand(&self) -> hand::OverrideInput<'_> {
        hand::OverrideInput {
            has_record: self.record,
            commands: &self.commands,
            statuses: &self.statuses,
            keys: &self.keys,
            ends: &self.hand_ends,
        }
    }
}

struct Leader {
    status: i64,
    commands: Vec<i64>,
    strings: Vec<bool>,
    tokens: Vec<String>,
}

impl Leader {
    fn parse(fields: &mut Fields) -> Self {
        Self {
            status: number(fields),
            commands: list(fields, number),
            strings: list(fields, flag),
            tokens: list(fields, string),
        }
    }
    fn hand(&self) -> hand::LeaderInput<'_> {
        hand::LeaderInput {status: self.status, commands: &self.commands, strings: &self.strings, tokens: &self.tokens}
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
        use Answer::{Scalar, Text, Words};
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
        macro_rules! defaults {
            ($name:ident, $f:expr, $($arg:expr),*) => {
                sol::$name(&$f.base, &$f.base_ends, &$f.web_modes, &$f.web_keys, &$f.web_ends, $($arg),*)
            };
        }
        match self {
            Normalize(s) => Text(same!(normalize_key(s))),
            Concrete(s, mac) => text!(concrete_key(s, *mac)),
            Menu(s) => Scalar(i64::from(same!(menu_takes_key(s)))),
            Nav(id, back, forward, s, mac) => Scalar(i64::from(same!(session_nav_typing_key(*id, *back, *forward, s, *mac)))),
            Modifier(s) => Scalar(i64::from(same!(is_modifier_only_key(s)))),
            EventName(key, code) => Scalar(same!(event_key_name(key, code))),
            Event(key, code, flags, mac, alias) => {
                let call = |concrete| {
                    if *alias { same!(numpad_alias_key(key, code, *flags, *mac, concrete)) }
                    else { same!(key_from_event(key, code, *flags, *mac, concrete)) }
                };
                Answer::Event(call(false), call(true))
            }
            Issue(s, mac, id, quit) => Scalar(same!(binding_issue(s, *mac, *id, *quit))),
            Web(s, mac) => Scalar(same!(web_key_class(s, *mac))),
            Default(f, id) => {
                if pruv { Answer::PruvWords(defaults!(default_keys, f, *id, f.mac, f.web)) }
                else { Words(hand::default_keys(&f.hand(), *id as usize)) }
            }
            Effective(f, o, id) => {
                if pruv { Answer::PruvWords(defaults!(effective_keys, f, &f.fixed, o.record, &o.commands, &o.ends, o.keys.len() as i64, *id, f.mac, f.web)) }
                else { Words(hand::effective_keys(&f.hand(), &o.hand(), *id as usize)) }
            }
            Conflict(f, o) => {
                if pruv { Answer::PruvWords(defaults!(find_conflict, f, &f.fixed, &o.commands, &o.statuses, &o.keys, &o.ends, f.quit, f.mac, f.web)) }
                else { Words(hand::find_conflict(&f.hand(), &o.hand())) }
            }
            Override(f, o, l, sanitize) => {
                if pruv {
                    macro_rules! execute {
                        ($name:ident) => {
                            defaults!($name, f, &f.fixed, o.record, &o.commands, &o.statuses, &o.keys, &o.ends, f.quit, f.mac, f.web, l.status, &l.commands, &l.strings, &l.tokens)
                        };
                    }
                    Answer::PruvWords(if *sanitize { execute!(sanitize_overrides) } else { execute!(validate_overrides) })
                } else {
                    Words(if *sanitize { hand::sanitize_overrides(&f.hand(), &o.hand(), &l.hand()) }
                    else { hand::validate_overrides(&f.hand(), &o.hand(), &l.hand()) })
                }
            }
            ParseLeader(s) => Scalar(same!(parse_leader_token(s))),
            LeaderEvent(code, flags) => Text(same!(leader_token_from_event(code, *flags))),
            LeaderLabel(s) => text!(leader_token_label(s)),
            LeaderCommand(id) => Scalar(i64::from(same!(is_leader_command(*id)))),
            LeaderIssue(s, valid) => Scalar(same!(leader_token_issue(s, *valid))),
            LeaderFor(keys, code, shift) => Scalar(same!(leader_command_for(keys, code, *shift))),
            LeaderKey(id, token) => text!(leader_key(*id, token)),
            LeaderCheck(l, sanitize) => {
                if pruv {
                    Answer::PruvWords(if *sanitize { sol::sanitize_leader(l.status, &l.commands, &l.strings, &l.tokens) }
                        else { sol::validate_leader(l.status, &l.commands, &l.strings, &l.tokens) })
                } else {
                    Words(if *sanitize { hand::sanitize_leader(l.status, &l.commands, &l.strings, &l.tokens) }
                        else { hand::validate_leader(l.status, &l.commands, &l.strings, &l.tokens) })
                }
            }
            LeaderText(token) => text!(leader_token_text(*token)),
            NormalText(code) => text!(normalized_code_text(*code)),
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let lane = args.next().expect("hand, pruv or perf");
    let stdin = io::stdin().lock();
    let cases = stdin.lines().map(|line| Case::parse(&line.unwrap()));
    if lane != "perf" {
        for case in cases {
            case.run(lane == "pruv").print();
        }
        return;
    }
    let rounds: usize = args.next().unwrap().parse().unwrap();
    let cells = ["normalize_key M", "key_from_event M", "validate_overrides L", "sanitize_overrides L", "find_conflict L"];
    let repetitions = [2000, 2000, 30, 10, 30];
    for ((name, repeats), case) in cells.into_iter().zip(repetitions).zip(cases) {
        black_box(case.run(false));
        black_box(case.run(true));
        let mut total = [0.0; 2];
        for round in 0..rounds {
            for offset in 0..2 {
                let side = (round + offset) % 2;
                let start = Instant::now();
                for _ in 0..repeats {
                    black_box(black_box(&case).run(side == 1));
                }
                total[side] += start.elapsed().as_secs_f64();
            }
        }
        let scale = 1e6 / (rounds * repeats) as f64;
        println!("{name}: hand {:.2} us, Pruv {:.2} us, {:.2}x", total[0] * scale, total[1] * scale, total[1] / total[0]);
    }
}
