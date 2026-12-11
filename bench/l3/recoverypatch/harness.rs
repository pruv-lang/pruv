#[path = "hand/recoverypatch.rs"]
mod hand;
#[cfg(not(hand_only))]
mod generated {
    include!("solution.rs");
}

use hand::{Current, Engine, LineProblem, Note, OnLimit, Patch, Settings, Step, Target};
use std::io::{self, BufRead};

const ENGINES: [Engine; 10] = [Engine::Codex, Engine::Claude, Engine::Grok, Engine::Agy,
    Engine::Opencode, Engine::Kiro, Engine::Qwen, Engine::Gemini, Engine::Copilot, Engine::Cursor];
const LIMITS: [OnLimit; 3] = [OnLimit::Stop, OnLimit::Wait, OnLimit::Fallback];
const NOTES: [Note; 2] = [Note::NoTarget, Note::SingleEngine];

type Tokens<'a> = std::str::SplitWhitespace<'a>;

fn number(token: &str) -> usize { token.parse().unwrap() }

fn text(token: &str) -> String {
    let hex = token.strip_prefix('s').unwrap();
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn opt<T>(token: &str, read: impl FnOnce(&str) -> T) -> Option<T> {
    (token != "-").then(|| read(token))
}

fn rows<T>(length: &str, tokens: &mut Tokens, read: impl Fn(&mut Tokens) -> T) -> Vec<T> {
    (0..number(length)).map(|_| read(tokens)).collect()
}

fn target(tokens: &mut Tokens) -> Target {
    Target { engine: ENGINES[number(tokens.next().unwrap())], model: text(tokens.next().unwrap()) }
}

fn step(tokens: &mut Tokens) -> Step {
    let Target { engine, model } = target(tokens);
    Step { engine, model, account: opt(tokens.next().unwrap(), text) }
}

fn read_bool(token: &str) -> bool {
    match token { "0" => false, "1" => true, _ => panic!("bad bool") }
}

fn read_current(tokens: &mut Tokens) -> Current {
    let auto_resume = read_bool(tokens.next().unwrap());
    let on_limit = LIMITS[number(tokens.next().unwrap())];
    let overload_fallback = read_bool(tokens.next().unwrap());
    let start_fallback = opt(tokens.next().unwrap(), read_bool);
    let chat_account_switch = opt(tokens.next().unwrap(), read_bool);
    let start_fallback_note = opt(tokens.next().unwrap(), |t| NOTES[number(t)]);
    let order = rows(tokens.next().unwrap(), tokens, step);
    Current { settings: Settings { auto_resume, on_limit, overload_fallback, start_fallback,
                                  chat_account_switch, order }, start_fallback_note }
}

fn read_patch(tokens: &mut Tokens) -> Patch {
    Patch {
        auto_resume: opt(tokens.next().unwrap(), read_bool),
        on_limit: opt(tokens.next().unwrap(), |t| LIMITS[number(t)]),
        overload_fallback: opt(tokens.next().unwrap(), read_bool),
        start_fallback: opt(tokens.next().unwrap(), read_bool),
        chat_account_switch: opt(tokens.next().unwrap(), read_bool),
        order: opt(tokens.next().unwrap(), |n| rows(n, tokens, step)),
        order_add: opt(tokens.next().unwrap(), |n| rows(n, tokens, step)),
        order_remove: opt(tokens.next().unwrap(), |n| rows(n, tokens, target)),
    }
}

fn encode_text(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("s");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn encode_opt<T>(v: Option<T>, absent: &str, encode: impl FnOnce(T) -> String) -> String {
    v.map_or_else(|| absent.to_owned(), encode)
}
fn encode_bool(b: bool) -> String { u8::from(b).to_string() }
fn index<T: PartialEq>(items: &[T], value: T) -> String {
    items.iter().position(|item| *item == value).unwrap().to_string()
}
fn encode_target(engine: Engine, model: &str) -> String {
    format!("{} {}", index(&ENGINES, engine), encode_text(model))
}
fn encode_rows<T>(rows: &[T], encode: impl Fn(&T) -> String) -> String {
    let mut fields = vec![rows.len().to_string()];
    fields.extend(rows.iter().map(encode));
    fields.join(" ")
}
fn encode_order(rows: &[Step]) -> String {
    encode_rows(rows, |r| format!("{} {}", encode_target(r.engine, &r.model),
        encode_opt(r.account.as_deref(), "-", encode_text)))
}
fn encode_settings(s: &Settings, note: Option<Note>, flag_absent: &str) -> String {
    [
        encode_bool(s.auto_resume), index(&LIMITS, s.on_limit), encode_bool(s.overload_fallback),
        encode_opt(s.start_fallback, flag_absent, encode_bool),
        encode_opt(s.chat_account_switch, flag_absent, encode_bool),
        encode_opt(note, "-", |n| index(&NOTES, n)), encode_order(&s.order),
    ].join(" ")
}
fn encode_patch(p: &Patch) -> String {
    [
        encode_opt(p.auto_resume, "-", encode_bool),
        encode_opt(p.on_limit, "-", |v| index(&LIMITS, v)),
        encode_opt(p.overload_fallback, "-", encode_bool),
        encode_opt(p.start_fallback, "-", encode_bool),
        encode_opt(p.chat_account_switch, "-", encode_bool),
        encode_opt(p.order.as_deref(), "-", encode_order),
        encode_opt(p.order_add.as_deref(), "-", encode_order),
        encode_opt(p.order_remove.as_deref(), "-", |rs| {
            encode_rows(rs, |r| encode_target(r.engine, &r.model))
        }),
    ].join(" ")
}

#[cfg(not(hand_only))]
fn compiled_engine(engine: Engine) -> generated::Engine {
    use generated::Engine as Gen;
    match engine {
        Engine::Codex => Gen::Codex, Engine::Claude => Gen::Claude, Engine::Grok => Gen::Grok,
        Engine::Agy => Gen::Agy, Engine::Opencode => Gen::Opencode, Engine::Kiro => Gen::Kiro,
        Engine::Qwen => Gen::Qwen, Engine::Gemini => Gen::Gemini, Engine::Copilot => Gen::Copilot,
        Engine::Cursor => Gen::Cursor,
    }
}

#[cfg(not(hand_only))]
fn removal_index(order: &[Step], target: &Target) -> Option<usize> {
    let rows = order.iter().map(|r| generated::Step {
        engine: compiled_engine(r.engine), model: r.model.clone(), account: r.account.clone(),
    }).collect();
    let target = generated::Target { engine: compiled_engine(target.engine), model: target.model.clone() };
    generated::removal_index(&rows, &target)
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut tokens = line.split_whitespace();
        let current = read_current(&mut tokens);
        let patch = read_patch(&mut tokens);
        assert!(tokens.next().is_none());

        #[cfg(not(hand_only))]
        {
            let target = patch.order_remove.as_ref().and_then(|rows| rows.first()).unwrap();
            let index = removal_index(&current.settings.order, target);
            println!("{}", encode_opt(index, "-", |i| i.to_string()));
        }
        #[cfg(hand_only)]
        {
            let result = match hand::apply_recovery_patch(&current, &patch) {
                Ok(s) => format!("ok {}", encode_settings(&s, None, "?")),
                Err(LineProblem::InvalidLine) => format!("err {} {} - -",
                    encode_text("넘길 순서의 줄을 확인해 줘."), encode_text("wireWork.recovery.orderLineCheck")),
            };
            let index = patch.order_remove.as_ref().and_then(|rows| rows.first())
                .and_then(|target| hand::removal_index(&current.settings.order, target));
            println!("{result}\t{}\t{}\t{}", encode_settings(&current.settings, current.start_fallback_note, "-"),
                encode_patch(&patch), encode_opt(index, "-", |i| i.to_string()));
        }
    }
}
