#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// One name per record/enum in both lanes: rs/rust uses the generated crate-level types, rs/llvm the pruv_elements ones.
#[cfg(lane_llvm)]
mod ty {
    pub use super::sol::pruv_elements::{
        Engine as EngineEl, Folder, InfoState, Matcher, PruvOption, Ready, ReadyIn, RootKey, Slot, TEntry, TKey,
        TVal, TVerdict, TargetParse,
    };
    pub use super::sol::pruv_owned::PruvOwned;
}
#[cfg(not(lane_llvm))]
mod ty {
    pub use super::sol::{
        Engine as EngineEl, Folder, InfoState, Matcher, Ready, ReadyIn, RootKey, Slot, TEntry, TKey, TVal, TVerdict,
        TargetParse,
    };
}
use sol::{Engine, Mode, Role};
use ty::*;

#[cfg(lane_llvm)]
type Rows<T> = PruvOwned<T>;
#[cfg(not(lane_llvm))]
type Rows<T> = Vec<T>;

#[cfg(lane_llvm)]
fn text_arg(s: String) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
#[cfg(not(lane_llvm))]
fn text_arg(s: String) -> String { s }

#[cfg(lane_llvm)]
fn option_arg(o: Option<String>) -> PruvOption<PruvOwned<u8>> {
    match o {
        Some(x) => PruvOption::Some(text_arg(x)),
        None => PruvOption::None,
    }
}
#[cfg(not(lane_llvm))]
fn option_arg(o: Option<String>) -> Option<String> { o }

trait TextBytes {
    fn text_bytes(&self) -> &[u8];
}
impl TextBytes for String {
    fn text_bytes(&self) -> &[u8] { self.as_bytes() }
}
#[cfg(lane_llvm)]
impl TextBytes for PruvOwned<u8> {
    fn text_bytes(&self) -> &[u8] { self.as_slice() }
}

trait OptText {
    fn opt_hex(&self) -> String;
}
impl OptText for Option<String> {
    fn opt_hex(&self) -> String { match self { Some(s) => hex(s), None => "~".to_owned() } }
}
#[cfg(lane_llvm)]
impl OptText for PruvOption<PruvOwned<u8>> {
    fn opt_hex(&self) -> String { match self { PruvOption::Some(s) => hex(s), PruvOption::None => "~".to_owned() } }
}

fn hex(text: &impl TextBytes) -> String {
    let bytes = text.text_bytes();
    if bytes.is_empty() { return "-".to_owned(); }
    let mut out = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

const ENGINES: [Engine; 10] = [
    Engine::Codex, Engine::Claude, Engine::Agy, Engine::Grok, Engine::Opencode,
    Engine::Kiro, Engine::Qwen, Engine::Gemini, Engine::Copilot, Engine::Cursor,
];
fn engine_top(i: usize) -> Engine { ENGINES[i] }
fn engine_el(i: usize) -> EngineEl {
    match i {
        0 => EngineEl::Codex, 1 => EngineEl::Claude, 2 => EngineEl::Agy, 3 => EngineEl::Grok,
        4 => EngineEl::Opencode, 5 => EngineEl::Kiro, 6 => EngineEl::Qwen, 7 => EngineEl::Gemini,
        8 => EngineEl::Copilot, 9 => EngineEl::Cursor,
        _ => panic!("engine {i}"),
    }
}
fn engine_number(e: &EngineEl) -> usize {
    match e {
        EngineEl::Codex => 0, EngineEl::Claude => 1, EngineEl::Agy => 2, EngineEl::Grok => 3,
        EngineEl::Opencode => 4, EngineEl::Kiro => 5, EngineEl::Qwen => 6, EngineEl::Gemini => 7,
        EngineEl::Copilot => 8, EngineEl::Cursor => 9,
    }
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            other => panic!("invalid flag {other}"),
        }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn opt(&mut self) -> Option<String> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.text()) }
    }
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn state(&mut self) -> InfoState {
        match self.number() {
            0 => InfoState::Ready, 1 => InfoState::LoginRequired, 2 => InfoState::Missing,
            3 => InfoState::UnsupportedVersion, 4 => InfoState::Other,
            other => panic!("state {other}"),
        }
    }
    fn slot(&mut self) -> Slot {
        Slot {
            usable: self.flag(), skip: self.flag(), engine: engine_el(self.number()), model: text_arg(self.text()),
            effort: option_arg(self.opt()), speed: option_arg(self.opt()), account: text_arg(self.text()),
            running: self.integer(),
        }
    }
    fn matcher(&mut self) -> Matcher {
        Matcher {
            engine: engine_el(self.number()), model: option_arg(self.opt()), effort: option_arg(self.opt()),
            account: option_arg(self.opt()),
        }
    }
    fn slots(&mut self) -> Rows<Slot> {
        let n = self.number();
        let mut rows = Rows::with_capacity(n);
        for _ in 0..n { rows.push(self.slot()); }
        rows
    }
    fn strings(&mut self) -> Vec<String> {
        let n = self.number();
        (0..n).map(|_| self.text()).collect()
    }
}

fn ready_name(r: &Ready) -> &'static str {
    match r {
        Ready::NoWorker => "noWorker", Ready::AccountMissing => "accountMissing",
        Ready::AccountBlocked => "accountBlocked", Ready::LoginBlocked => "loginBlocked",
        Ready::Installing => "installing", Ready::UsageLimit => "usageDefault",
        Ready::UsageAccount => "usageAccount", Ready::LoginRequired => "loginDefault",
        Ready::LoginAccount => "loginAccount", Ready::Missing => "missing",
        Ready::Unsupported => "unsupportedVersion", Ready::ModelMissingAccount => "modelMissingAccount",
        Ready::ModelMissingDefault => "modelMissingDefault", Ready::SpeedMissing => "speedMissing",
        Ready::Good => "good",
    }
}
fn verdict_name(v: &TVerdict) -> &'static str {
    match v {
        TVerdict::Accepted => "accepted", TVerdict::UnknownKey => "unknownKey", TVerdict::ValueText => "valueText",
        TVerdict::UnknownEngine => "unknownEngine", TVerdict::EngineOff => "engineOff", TVerdict::Empty => "empty",
    }
}

fn parse_enabled(flags: Vec<bool>) -> Rows<bool> {
    #[cfg(lane_llvm)]
    { let mut rows = PruvOwned::with_capacity(flags.len()); for f in flags { rows.push(f); } rows }
    #[cfg(not(lane_llvm))]
    { flags }
}

fn entries_of(t: &mut Tokens) -> Rows<TEntry> {
    let n = t.number();
    let mut rows = Rows::with_capacity(n);
    for _ in 0..n {
        let key = match t.token() {
            "engine" => TKey::Engine, "model" => TKey::Model, "effort" => TKey::Effort,
            "account" => TKey::Account, "speed" => TKey::Speed, "unknown" => TKey::Unknown,
            other => panic!("key {other}"),
        };
        let val = match t.token() {
            "u" => TVal::Undefined, "n" => TVal::NotText, "t" => TVal::Text, other => panic!("val {other}"),
        };
        rows.push(TEntry { key, val, text: text_arg(t.text()) });
    }
    rows
}

fn roots_of(t: &mut Tokens) -> Rows<RootKey> {
    let n = t.number();
    let mut rows = Rows::with_capacity(n);
    for _ in 0..n { rows.push(RootKey { ok: t.flag(), key: text_arg(t.text()) }); }
    rows
}

fn matchers_of(t: &mut Tokens) -> Rows<Matcher> {
    let n = t.number();
    let mut rows = Rows::with_capacity(n);
    for _ in 0..n { rows.push(t.matcher()); }
    rows
}

fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let mut out = String::new();
    match t.token() {
        "W" => {
            let path_ok = t.flag();
            let path = t.text();
            let roots = roots_of(&mut t);
            let win = t.flag();
            let r = sol::containing_project(path_ok, &path, &roots, win);
            write!(out, "{} {}", u8::from(r.found), r.at).unwrap();
        }
        "A" => {
            let account = t.opt();
            let representative = t.opt();
            let same = t.flag();
            let main = t.opt();
            let r = sol::target_account_id(&account, &representative, same, &main);
            out.push_str(&r.opt_hex());
        }
        "R" => {
            let input = ReadyIn {
                has_worker: t.flag(), has_account_id: t.flag(), account_found: t.flag(),
                account_engine_same: t.flag(), account_blocked: t.flag(), login_blocked: t.flag(),
                installing: t.flag(), limited: t.flag(), state: InfoState::Ready, models_known: t.flag(),
                model_listed: t.flag(), has_speed: t.flag(), speed_listed: t.flag(),
            };
            let input = ReadyIn { state: t.state(), ..input };
            let effort_listed = t.flag();
            let has_effort = t.flag();
            #[cfg(lane_llvm)]
            let r = sol::target_readiness(&input, effort_listed, has_effort);
            #[cfg(not(lane_llvm))]
            let r = sol::target_readiness(input, effort_listed, has_effort);
            write!(out, "{} {}", ready_name(&r.verdict), u8::from(r.keep_effort)).unwrap();
        }
        "L" => {
            let slots = t.slots();
            let assigned = t.strings();
            let r = sol::select_role_target(&slots, &assigned);
            if r.found {
                write!(out, "1 {} {} {}", r.best, u8::from(r.fallback), r.lead).unwrap();
            } else {
                out.push_str("0 0 0 0");
            }
        }
        "S" => {
            let slots = t.slots();
            let first = t.number();
            let count = t.number();
            let r = sol::spread_role_targets(&slots, first, count);
            #[cfg(lane_llvm)]
            let r = r.as_slice();
            write!(out, "{}", r.len()).unwrap();
            for row in r { write!(out, " {}", row.at).unwrap(); }
        }
        "P" => {
            let mode = match t.token() {
                "research" => Mode::Research, "generate" => Mode::Generate, "write" => Mode::Write,
                "check" => Mode::Check, other => panic!("mode {other}"),
            };
            out.push_str(match sol::mode_default_role(mode) {
                Role::Research => "research", Role::Implement => "implement", Role::Verify => "verify",
                Role::Chores => "chores",
            });
        }
        "T" => {
            let entries = entries_of(&mut t);
            let enabled = parse_enabled((0..t.number()).map(|_| t.flag()).collect());
            let r = sol::parse_delegate_target(&entries, &enabled);
            match r.verdict {
                TVerdict::Accepted => {
                    write!(out, "accepted {}", if r.has_engine { engine_number(&r.engine).to_string() } else { "-".to_owned() }).unwrap();
                    write!(out, " {} {} {} {}", r.model.opt_hex(), r.effort.opt_hex(), r.account.opt_hex(),
                        r.speed.opt_hex()).unwrap();
                }
                TVerdict::Empty => out.push_str("empty"),
                ref v => write!(out, "{} {}", verdict_name(v), r.at).unwrap(),
            }
        }
        "F" => {
            let folder = t.opt();
            let folder_bad = t.flag();
            let directory = t.opt();
            let directory_bad = t.flag();
            match sol::parse_delegate_folder(&folder, folder_bad, &directory, directory_bad) {
                Folder::Absent => out.push_str("absent"),
                Folder::Unreadable => out.push_str("unreadable"),
                Folder::Mismatch => out.push_str("mismatch"),
                Folder::Good(f) => write!(out, "good {}", hex(&f)).unwrap(),
            }
        }
        "Q" => {
            let all = t.flag();
            let matchers = matchers_of(&mut t);
            let engine = engine_top(t.number());
            let model = t.text();
            let effort = t.opt();
            let account = t.opt();
            write!(out, "{}", u8::from(sol::target_allowed(all, &matchers, engine, &model, &effort, &account))).unwrap();
        }
        "M" => {
            let matcher = t.matcher();
            let engine = engine_top(t.number());
            let model = t.text();
            let effort = t.opt();
            let account = t.opt();
            write!(out, "{}", u8::from(sol::target_matches(&matcher, engine, &model, &effort, &account))).unwrap();
        }
        op => panic!("unknown operation {op}"),
    }
    assert!(t.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            add_bytes(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() {
                add_bytes(size - old.size());
            } else {
                LIVE.fetch_sub(old.size() - size, Relaxed);
            }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

fn smoke_slots(n: usize, ready_at: usize) -> Rows<Slot> {
    let mut rows = Rows::with_capacity(n);
    for i in 0..n {
        rows.push(Slot {
            usable: i >= ready_at, skip: false, engine: engine_el(i % 10),
            model: text_arg(format!("model-{}", i % 7)), effort: option_arg(if i % 3 == 0 { Some("high".to_owned()) } else { None }),
            speed: option_arg(None), account: text_arg(format!("acct-{}", i % 16)), running: (i % 5) as i64,
        });
    }
    rows
}

fn smoke(rounds: usize) {
    // Each timed sample includes building and consuming its owned inputs.
    cell("select_role_target M", rounds, || {
        let slots = smoke_slots(64, 63);
        let assigned: Vec<String> = (0..8).map(|i| format!("acct-{i}")).collect();
        let r = black_box(sol::select_role_target(black_box(&slots), black_box(&assigned)));
        r.best + usize::from(r.found) + usize::from(r.fallback) + r.lead
    });

    cell("spread_role_targets M", rounds, || {
        let mut rows = Rows::with_capacity(64);
        for i in 0..64 {
            rows.push(Slot {
                usable: true, skip: false, engine: engine_el(0), model: text_arg("gpt-5".to_owned()),
                effort: option_arg(None), speed: option_arg(None), account: text_arg(format!("acct-{}", i % 16)),
                running: (i % 5) as i64,
            });
        }
        let r = black_box(sol::spread_role_targets(black_box(&rows), 0, 64));
        #[cfg(lane_llvm)]
        let r = r.as_slice();
        r.iter().map(|x| x.at).sum::<usize>() + r.len()
    });

    cell("target_allowed M", rounds, || {
        let mut rows = Rows::with_capacity(100);
        for i in 0..100 {
            rows.push(Matcher {
                engine: engine_el(i % 10), model: option_arg(Some(format!("model-{i}"))),
                effort: option_arg(if i % 2 == 0 { Some("high".to_owned()) } else { None }),
                account: option_arg(if i % 3 == 0 { Some(format!("acct-{i}")) } else { None }),
            });
        }
        let effort = Some("high".to_owned());
        let account = None;
        let mut hits = 0;
        for i in 0..40 {
            hits += usize::from(black_box(sol::target_allowed(false, black_box(&rows), engine_top(i % 10),
                &format!("model-{}", i * 3 % 120), &effort, &account)));
        }
        hits
    });

    cell("containing_project M", rounds, || {
        let mut rows = Rows::with_capacity(200);
        for i in 0..200 {
            rows.push(RootKey { ok: i % 17 != 3, key: text_arg(format!("/work/p{}/sub{}", i % 40, i / 40)) });
        }
        let mut sum = 0;
        for i in 0..20 {
            let r = black_box(sol::containing_project(true, &format!("/work/p{}/sub2/file/{i}", i % 40),
                black_box(&rows), false));
            sum += r.at + usize::from(r.found);
        }
        sum
    });

    cell("parse_delegate_folder S", rounds, || {
        let mut sum = 0;
        for i in 0..16 {
            let a = Some(format!("  /tmp/project{i}  "));
            let b = if i % 2 == 0 { Some(format!("\u{3000}/tmp/project{i}\t")) } else { None };
            sum += match black_box(sol::parse_delegate_folder(&a, false, &b, false)) {
                Folder::Good(f) => f.text_bytes().len(),
                _ => 1,
            };
        }
        sum
    });

    cell("target_account_id tiny", rounds, || {
        let account = Some("work".to_owned());
        let rep = Some("rep".to_owned());
        let main = Some("main".to_owned());
        let r = black_box(sol::target_account_id(black_box(&account), &rep, true, &main));
        r.map_or(0, |s| s.len())
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() {
                println!("{}", case(&line.unwrap()));
            }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
