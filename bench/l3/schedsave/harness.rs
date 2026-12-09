#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn option(field: &str) -> Option<String> { (field != "-").then(|| decode(field)) }
fn flag(field: &str) -> bool { match field { "1" => true, "0" => false, _ => panic!("bad flag {field}") } }
fn count(f: &mut It) -> usize { take(f).parse().unwrap() }
fn code(word: &str, words: &[&str]) -> u8 { words.iter().position(|w| *w == word).unwrap_or_else(|| panic!("bad word {word}")) as u8 }
fn ocode(word: &str, words: &[&str]) -> Option<u8> { (word != "-").then(|| code(word, words)) }

const HAS: [&str; 4] = ["Missing", "Null", "Value", "Other"];
const NOTIFY: [&str; 3] = ["Unset", "Bool", "Other"];
const CLEAR: [&str; 3] = ["Missing", "True", "Other"];
const KIND: [&str; 3] = ["Ai", "Script", "Local"];
const TIER: [&str; 3] = ["Cheap", "Mid", "Strong"];
const ISO: [&str; 2] = ["Worktree", "Copy"];
const CHAT: [&str; 3] = ["New", "Off", "Same"];

// host-neutral records: enums as codes into the word tables above
#[derive(Clone)]
pub struct HRaw {
    object: bool, name: Option<String>, any: u8, any_tier: Option<String>, fallback: u8, script: u8, url: Option<String>, url_given: bool, url_ok: bool,
    profile: Option<String>, profile_given: bool, trigger_bad: bool, local: u8, every: bool, script_local_bad: bool, local_bad: bool, chat: u8,
    chat_kind: Option<String>, chat_id: Option<String>, chat_id_other: bool, notify: u8, notify_true: bool, prompt: Option<String>, engine: Option<String>,
    model: Option<String>, model_given: bool, path: Option<String>, account: Option<String>, account_given: bool, repeat_bad: bool, precheck_bad: bool,
    precheck_set: bool, precheck_null: bool, clear: u8, stop_bad: bool, iso: Option<String>,
}
#[derive(Clone)]
pub struct HSaved { any: bool, account: Option<String>, chat_same: bool }
#[derive(Clone)]
pub struct HInput {
    kind: u8, name: String, path: String, github: bool, has_stop: bool, url: Option<String>, profile: Option<String>, connector: Option<String>,
    command: String, timeout: Option<u64>, engine: String, model: String, effort: Option<String>, tier: Option<u8>, account: Option<String>,
    iso: Option<u8>, precheck: Option<String>, precheck_clear: bool, prompt: String, chat: Option<u8>, chat_id: Option<String>, notify: Option<bool>,
}
#[derive(Clone)]
pub struct HCard { id: Option<String>, command: Option<String>, title: Option<String>, caller: Option<String>, caller_usable: bool }
#[derive(Clone)]
pub struct HTask { name: String, action: Option<String>, local: Option<String>, precheck: Option<String>, connector: Option<String> }

fn read_raw(f: &mut It) -> HRaw {
    HRaw {
        object: flag(take(f)), name: option(take(f)), any: code(take(f), &HAS), any_tier: option(take(f)), fallback: code(take(f), &HAS),
        script: code(take(f), &HAS), url: option(take(f)), url_given: flag(take(f)), url_ok: flag(take(f)), profile: option(take(f)),
        profile_given: flag(take(f)), trigger_bad: flag(take(f)), local: code(take(f), &HAS), every: flag(take(f)), script_local_bad: flag(take(f)),
        local_bad: flag(take(f)), chat: code(take(f), &HAS), chat_kind: option(take(f)), chat_id: option(take(f)), chat_id_other: flag(take(f)),
        notify: code(take(f), &NOTIFY), notify_true: flag(take(f)), prompt: option(take(f)), engine: option(take(f)), model: option(take(f)),
        model_given: flag(take(f)), path: option(take(f)), account: option(take(f)), account_given: flag(take(f)), repeat_bad: flag(take(f)),
        precheck_bad: flag(take(f)), precheck_set: flag(take(f)), precheck_null: flag(take(f)), clear: code(take(f), &CLEAR), stop_bad: flag(take(f)),
        iso: option(take(f)),
    }
}

enum Case {
    Check { raw: HRaw, editing: bool },
    Save { raw: HRaw, editing: bool, saved: HSaved },
    Card { input: HInput, card: HCard },
    Link { id: Option<String>, chat: Option<u8>, chat_id: Option<String>, title: Option<String> },
    Import { tasks: Option<Vec<HTask>> },
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "check" => { let raw = read_raw(f); Self::Check { raw, editing: flag(take(f)) } }
            "save" => {
                let raw = read_raw(f); let editing = flag(take(f));
                let any = flag(take(f)); let account = option(take(f));
                Self::Save { raw, editing, saved: HSaved { any, account, chat_same: flag(take(f)) } }
            }
            "card" => {
                let input = HInput {
                    kind: code(take(f), &KIND), name: decode(take(f)), path: decode(take(f)), github: flag(take(f)), has_stop: flag(take(f)),
                    url: option(take(f)), profile: option(take(f)), connector: option(take(f)), command: decode(take(f)),
                    timeout: match take(f) { "-" => None, n => Some(n.parse().unwrap()) }, engine: decode(take(f)), model: decode(take(f)),
                    effort: option(take(f)), tier: ocode(take(f), &TIER), account: option(take(f)), iso: ocode(take(f), &ISO), precheck: option(take(f)),
                    precheck_clear: flag(take(f)), prompt: decode(take(f)), chat: ocode(take(f), &CHAT), chat_id: option(take(f)),
                    notify: match take(f) { "-" => None, b => Some(flag(b)) },
                };
                let card = HCard { id: option(take(f)), command: option(take(f)), title: option(take(f)), caller: option(take(f)), caller_usable: flag(take(f)) };
                Self::Card { input, card }
            }
            "link" => {
                let id = option(take(f)); let chat = ocode(take(f), &CHAT); let chat_id = option(take(f));
                Self::Link { id, chat, chat_id, title: option(take(f)) }
            }
            "import" => {
                let tasks = match take(f) {
                    "-" => None,
                    n => {
                        let n: usize = n.parse().unwrap();
                        Some((0..n).map(|_| HTask { name: decode(take(f)), action: option(take(f)), local: option(take(f)), precheck: option(take(f)),
                                                    connector: option(take(f)) }).collect())
                    }
                };
                Self::Import { tasks }
            }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * value.len());
    out.push('x');
    for b in value.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// ---------------------------------------------------------------- lane adapters
// `$r` holds the record types a lane takes, `$m` its functions (the same module except on rs/llvm, whose records are the
// pruv_elements ABI types). t / ot / oe build a lane's text, optional text and optional value.
macro_rules! records {
    ($r:path, $e:path) => {
        use $r as r;
        use $e as e;
        fn has(c: u8) -> e::Has { match c { 0 => e::Has::Missing, 1 => e::Has::Null, 2 => e::Has::Value, _ => e::Has::Other } }
        fn notify(c: u8) -> e::NotifyIn { match c { 0 => e::NotifyIn::Unset, 1 => e::NotifyIn::Bool, _ => e::NotifyIn::Other } }
        fn clear(c: u8) -> e::ClearIn { match c { 0 => e::ClearIn::Missing, 1 => e::ClearIn::True, _ => e::ClearIn::Other } }
        fn kind(c: u8) -> e::Kind { match c { 0 => e::Kind::Ai, 1 => e::Kind::Script, _ => e::Kind::Local } }
        fn tier(c: u8) -> e::Tier { match c { 0 => e::Tier::Cheap, 1 => e::Tier::Mid, _ => e::Tier::Strong } }
        fn iso(c: u8) -> e::Iso { match c { 0 => e::Iso::Worktree, _ => e::Iso::Copy } }
        fn chat(c: u8) -> e::ChatKind { match c { 0 => e::ChatKind::New, 1 => e::ChatKind::Off, _ => e::ChatKind::Same } }
        pub fn raw(x: &HRaw) -> r::Raw {
            r::Raw {
                object: x.object, name: ot(&x.name), any: has(x.any), any_tier: ot(&x.any_tier), fallback: has(x.fallback), script: has(x.script),
                url: ot(&x.url), url_given: x.url_given, url_ok: x.url_ok, profile: ot(&x.profile), profile_given: x.profile_given,
                trigger_bad: x.trigger_bad, local: has(x.local), every: x.every, script_local_bad: x.script_local_bad, local_bad: x.local_bad,
                chat: has(x.chat), chat_kind: ot(&x.chat_kind), chat_id: ot(&x.chat_id), chat_id_other: x.chat_id_other, notify: notify(x.notify),
                notify_true: x.notify_true, prompt: ot(&x.prompt), engine: ot(&x.engine), model: ot(&x.model), model_given: x.model_given,
                path: ot(&x.path), account: ot(&x.account), account_given: x.account_given, repeat_bad: x.repeat_bad, precheck_bad: x.precheck_bad,
                precheck_set: x.precheck_set, precheck_null: x.precheck_null, clear: clear(x.clear), stop_bad: x.stop_bad, iso: ot(&x.iso),
            }
        }
        pub fn saved(x: &HSaved) -> r::Saved { r::Saved { any: x.any, account: ot(&x.account), chat_same: x.chat_same } }
        pub fn input(x: &HInput) -> r::Input {
            r::Input {
                kind: kind(x.kind), name: t(&x.name), path: t(&x.path), github: x.github, has_stop: x.has_stop, url: ot(&x.url), profile: ot(&x.profile),
                connector: ot(&x.connector), command: t(&x.command), timeout: oe(x.timeout), engine: t(&x.engine), model: t(&x.model),
                effort: ot(&x.effort), tier: oe(x.tier.map(tier)), account: ot(&x.account), iso: oe(x.iso.map(iso)), precheck: ot(&x.precheck),
                precheck_clear: x.precheck_clear, prompt: t(&x.prompt), chat: oe(x.chat.map(chat)), chat_id: ot(&x.chat_id), notify: oe(x.notify),
            }
        }
        pub fn card(x: &HCard) -> r::Card {
            r::Card { id: ot(&x.id), command: ot(&x.command), title: ot(&x.title), caller: ot(&x.caller), caller_usable: x.caller_usable }
        }
        pub fn task(x: &HTask) -> r::Task {
            r::Task { name: t(&x.name), action: ot(&x.action), local: ot(&x.local), precheck: ot(&x.precheck), connector: ot(&x.connector) }
        }
    };
}

// the Lair host flow of each cut, written once over the lane adapter
macro_rules! flows {
    ($m:path) => {
        use $m as m;
        pub fn lchat(c: u8) -> m::ChatKind { match c { 0 => m::ChatKind::New, 1 => m::ChatKind::Off, _ => m::ChatKind::Same } }
        fn render<'a>(lines: impl Iterator<Item = (String, &'a str, &'a str)>) -> String {
            let mut out = Vec::new();
            for (k, a, b) in lines { out.push(format!("{k} {} {}", encode(a), encode(b))); }
            let mut s = out.len().to_string();
            for l in out { s.push(' '); s.push_str(&l); }
            s
        }
        pub fn exec(case: &Case) -> String {
            match case {
                Case::Check { raw: h, editing } => {
                    let x = raw(h);
                    match m::check_input(&x, *editing) {
                        Some(b) => format!("bad {b:?}"),
                        None => {
                            let k = m::input_kind(&x);
                            let name = m::clean_name(h.name.as_deref().unwrap());
                            let ai = format!("{k:?}") == "Ai";
                            let iso = if ai { m::isolation(&x).map_or("-".to_string(), |i| format!("{i:?}")) } else { "-".into() };
                            let clear = ai && m::clear_precheck(&x);
                            format!("ok {k:?} {} {iso} {}", encode(name.as_str()), if clear { 1 } else { 0 })
                        }
                    }
                }
                Case::Save { raw: h, editing, saved: s } => match m::check_save(&raw(h), *editing, &saved(s)) {
                    Some(b) => format!("bad {b:?}"),
                    None => "ok".into(),
                },
                Case::Card { input: i, card: c } => {
                    let lines = m::save_details(&input(i), &card(c));
                    render(view(&lines).iter().map(|l| (format!("{:?}", l.key), l.a.as_str(), l.b.as_str())))
                }
                Case::Link { id, chat, chat_id, title } => {
                    let lines = m::link_details(id, chat.map(lchat), chat_id, title);
                    render(view(&lines).iter().map(|l| (format!("{:?}", l.key), l.a.as_str(), l.b.as_str())))
                }
                Case::Import { tasks } => match tasks {
                    None => "0".into(),
                    Some(ts) => {
                        let lane: Vec<_> = ts.iter().map(task).collect();
                        let out = run_tasks(&lane);
                        let mut s = out.len().to_string();
                        for l in &out { s.push(' '); s.push_str(&encode(l)); }
                        s
                    }
                },
            }
        }
    };
}

macro_rules! perf_entries {
    () => {
        pub fn m_check_input(x: &r::Raw) -> bool { m::check_input(x, false).is_some() }
        pub fn m_save_details(i: &r::Input, c: &r::Card) -> usize { view(&m::save_details(i, c)).len() }
        pub fn m_describe_chat(c: Option<m::ChatKind>, id: &Option<String>, creating: bool, title: &Option<String>) -> bool {
            m::describe_chat(c, id, creating, title).is_some()
        }
        pub fn m_describe_script_chat(c: Option<m::ChatKind>, id: &Option<String>, creating: bool, title: &Option<String>, caller: &Option<String>,
                                      usable: bool) -> bool {
            m::describe_script_chat(c, id, creating, title, caller, usable).is_some()
        }
    };
}
mod ad_hand {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn ot(x: &Option<String>) -> Option<String> { x.clone() }
    fn oe<T>(x: Option<T>) -> Option<T> { x }
    fn view<T>(v: &Vec<T>) -> &[T] { v }
    records!(super::hand, super::hand);
    pub fn run_tasks(ts: &[r::Task]) -> Vec<String> {
        let mut out: Vec<String> = Vec::with_capacity(ts.len() * 2);
        for x in ts { hand::task_lines(&mut out, x); }
        out
    }
    flows!(super::hand);
    perf_entries!();
}

#[cfg(not(llvm))]
mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn ot(x: &Option<String>) -> Option<String> { x.clone() }
    fn oe<T>(x: Option<T>) -> Option<T> { x }
    fn view<T>(v: &Vec<T>) -> &[T] { v }
    records!(super::sol, super::sol);
    pub fn run_tasks(ts: &[r::Task]) -> Vec<String> {
        let mut out: Vec<String> = Vec::with_capacity(ts.len() * 2);
        for x in ts { out = sol::task_lines(out, x); }
        out
    }
    flows!(super::sol);
    perf_entries!();
}

#[cfg(llvm)]
mod ad_sol {
    use super::*;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    fn t(x: &str) -> PruvText { PruvOwned::from_str(x) }
    fn ot(x: &Option<String>) -> O<PruvText> { match x { Some(v) => O::Some(t(v)), None => O::None } }
    fn oe<T>(x: Option<T>) -> O<T> { match x { Some(v) => O::Some(v), None => O::None } }
    fn view<T>(v: &PruvOwned<T>) -> &[T] { v.as_slice() }
    records!(super::sol::pruv_elements, super::sol::pruv_elements);
    pub fn run_tasks(ts: &[r::Task]) -> Vec<String> {
        let mut out: Vec<String> = Vec::with_capacity(ts.len() * 2);
        for x in ts { out = sol::task_lines(out, x); }
        out
    }
    flows!(super::sol);
    perf_entries!();
}

// ---------------------------------------------------------------- perf cells (smoke)
fn rng(state: &mut u64) -> u64 { *state ^= *state << 13; *state ^= *state >> 7; *state ^= *state << 17; *state }
fn word(state: &mut u64, n: usize) -> String {
    const CH: [&str; 8] = ["a", "b", " ", "가", "é", "😀", "z", "\t"];
    let mut s = String::with_capacity(n * 2);
    while s.chars().count() < n { s.push_str(CH[(rng(state) % 8) as usize]); }
    s
}
fn cell_raws(n: usize) -> Vec<HRaw> {
    let mut st = 0x9e3779b97f4a7c15u64;
    (0..n).map(|i| {
        let r = rng(&mut st);
        let kind = i % 10;
        HRaw {
            object: true, name: Some(format!("nightly report {i}")), any: if r % 7 == 0 { 2 } else { 0 }, any_tier: (r % 7 == 0).then(|| "mid".to_string()),
            fallback: 0, script: if kind == 8 { 2 } else { 0 }, url: (kind == 8).then(|| "https://example.com/run".to_string()), url_given: kind == 8,
            url_ok: true, profile: None, profile_given: false, trigger_bad: false, local: if kind == 9 { 2 } else { 0 }, every: false, script_local_bad: false,
            local_bad: false, chat: if r % 3 == 0 { 2 } else { 0 }, chat_kind: (r % 3 == 0).then(|| ["new", "same", "none"][(r % 9 / 3) as usize].to_string()),
            chat_id: (r % 5 == 0).then(|| "session-0123456789".to_string()), chat_id_other: false, notify: 0, notify_true: false,
            prompt: Some(word(&mut st, 40)), engine: Some(["codex", "claude", "gemini", "cursor"][(r % 4) as usize].to_string()),
            model: (r % 2 == 0).then(|| "gpt-5".to_string()), model_given: r % 2 == 0, path: Some("/Users/me/Projects/app".to_string()),
            account: (r % 7 == 0 || r % 4 == 1).then(|| if r % 7 == 0 { "auto".to_string() } else { "me@example".to_string() }), account_given: r % 7 == 0 || r % 4 == 1,
            repeat_bad: false, precheck_bad: false, precheck_set: r % 6 == 0, precheck_null: false, clear: 0, stop_bad: i % 10 == 3 && r % 2 == 0,
            iso: (r % 4 == 2).then(|| "worktree".to_string()),
        }
    }).collect()
}
fn cell_inputs(n: usize, value: usize, prompt: usize) -> Vec<(HInput, HCard)> {
    let mut st = 0x2545f4914f6cdd1du64;
    (0..n).map(|i| {
        let r = rng(&mut st);
        let kind = [0u8, 0, 0, 0, 1, 2][(r % 6) as usize];
        let v = word(&mut st, value);
        let input = HInput {
            kind, name: v.clone(), path: v.clone(), github: r % 5 == 0, has_stop: r % 3 == 0, url: (kind == 1).then(|| v.clone()),
            profile: (kind == 1 && r % 2 == 0).then(|| v.clone()), connector: (kind == 1 && r % 3 == 0).then(|| v.clone()), command: v.clone(),
            timeout: (r % 2 == 0).then_some(120), engine: "codex".into(), model: v.clone(), effort: (r % 2 == 0).then(|| v.clone()),
            tier: (r % 7 == 0).then_some(1), account: (r % 3 == 1).then(|| v.clone()), iso: (r % 4 == 1).then_some(0),
            precheck: (r % 5 == 1).then(|| v.clone()), precheck_clear: r % 5 == 2, prompt: word(&mut st, prompt), chat: (r % 3 != 0).then_some((r % 3) as u8 + 0),
            chat_id: (r % 3 == 2).then(|| v.clone()), notify: (r % 3 == 2).then_some(true),
        };
        let card = HCard { id: (i % 2 == 0).then(|| v.clone()), command: (kind == 1).then(|| v.clone()), title: (r % 2 == 0).then(|| v.clone()),
                           caller: Some("session-x".into()), caller_usable: true };
        (input, card)
    }).collect()
}
fn cell_tasks(n: usize) -> Vec<HTask> {
    let mut st = 0x6a09e667f3bcc909u64;
    (0..n).map(|_| HTask { name: word(&mut st, 30), action: Some(word(&mut st, 60)), local: Some(word(&mut st, 60)), precheck: Some(word(&mut st, 60)),
                          connector: Some(word(&mut st, 60)) }).collect()
}

macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| match name {
            "check_input_M" => {
                let raws: Vec<_> = cell_raws(1000).iter().map($a::raw).collect();
                bench(lane, name, rounds, calls, || { for r in &raws { black_box($a::m_check_input(black_box(r))); } });
            }
            "save_details_M" | "save_details_L" => {
                let (n, value, prompt) = if name == "save_details_M" { (1000, 300, 300) } else { (2000, 40, 65536) };
                let lanes: Vec<_> = cell_inputs(n, value, prompt).iter().map(|(i, c)| ($a::input(i), $a::card(c))).collect();
                bench(lane, name, rounds, calls, || { for (i, c) in &lanes { black_box($a::m_save_details(black_box(i), c)); } });
            }
            "import_lines_M" => {
                let tasks: Vec<_> = cell_tasks(20000).iter().map($a::task).collect();
                bench(lane, name, rounds, calls, || { black_box($a::run_tasks(black_box(&tasks))); });
            }
            "describe_chat_tiny" => {
                let (id, title) = (Some("session-0123456789".to_string()), None);
                let c = Some($a::lchat(2));
                bench(lane, name, rounds, calls, || { black_box($a::m_describe_chat(black_box(c), &id, false, &title)); });
            }
            "describe_script_chat_tiny" => {
                let (id, title, caller) = (Some("session-0123456789".to_string()), Some("Daily".to_string()), Some("session-x".to_string()));
                let c = Some($a::lchat(2));
                bench(lane, name, rounds, calls, || { black_box($a::m_describe_script_chat(black_box(c), &id, true, &title, &caller, true)); });
            }
            other => panic!("unknown cell {other}"),
        }
    }};
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut()) {
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","cell":"{cell_name}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", encode(&ad_hand::exec(&case)), encode(&ad_sol::exec(&case)));
            }
        }
        Some("perf") => {
            let cell_name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") { (perf_cells!(ad_hand))(cell_name, "hand", rounds, calls); }
            if selected.is_none() || selected == Some("pruv") { (perf_cells!(ad_sol))(cell_name, "pruv", rounds, calls); }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
