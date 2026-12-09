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

fn hex(s: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * s.len());
    out.push('x');
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// The packet is read into the hand record types (the neutral host model); the Pruv lanes convert them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn wire(f: &mut It) -> Option<h::WireText> {
    match take(f) {
        "-" => None,
        "W" => {
            let key = text(f);
            let has_args = flag(f);
            let args = (0..num(f)).map(|_| {
                let name = text(f);
                let value = match take(f) { "S" => h::ArgVal::Str(text(f)), "N" => h::ArgVal::Num(text(f)), "O" => h::ArgVal::Other, x => panic!("bad arg {x}") };
                h::WireArg { name, value }
            }).collect();
            Some(h::WireText { key, has_args, args })
        }
        x => panic!("bad wire {x}"),
    }
}
fn list<T>(f: &mut It, mut one: impl FnMut(&mut It) -> T) -> Vec<T> { let n = num(f); (0..n).map(|_| one(f)).collect() }

fn estate(x: &str) -> h::EState {
    match x {
        "checking" => h::EState::Checking, "ready" => h::EState::Ready, "missing" => h::EState::Missing, "unsupported-version" => h::EState::UnsupportedVersion,
        "login-required" => h::EState::LoginRequired, "usage-limit" => h::EState::UsageLimit, "unknown" => h::EState::Unknown, _ => panic!("bad state {x}"),
    }
}
fn ostr_enum<T>(x: &str, one: impl Fn(&str) -> T) -> Option<T> { if x == "-" { None } else { Some(one(x)) } }
fn pkind(x: &str) -> h::PKind { match x { "api-key" => h::PKind::ApiKey, "custom" => h::PKind::Custom, "local" => h::PKind::Local, _ => panic!("bad provider kind {x}") } }
fn pauth(x: &str) -> h::PAuth { match x { "bearer" => h::PAuth::Bearer, "x-api-key" => h::PAuth::XApiKey, _ => panic!("bad auth {x}") } }
fn papi(x: &str) -> h::PApi {
    match x { "chat_completions" => h::PApi::ChatCompletions, "responses" => h::PApi::Responses, "messages" => h::PApi::Messages, _ => panic!("bad api {x}") }
}
fn channel(x: &str) -> h::Channel { match x { "stable" => h::Channel::Stable, "alpha" => h::Channel::Alpha, _ => panic!("bad channel {x}") } }
fn sb_state(x: &str) -> h::SbState { match x { "blocked" => h::SbState::Blocked, "unchecked" => h::SbState::Unchecked, _ => panic!("bad sandbox state {x}") } }
fn sb_cause(x: &str) -> h::SbCause {
    match x {
        "apparmor-userns" => h::SbCause::AppArmorUserns, "apparmor-userns-maybe" => h::SbCause::AppArmorUsernsMaybe, "bwrap-missing" => h::SbCause::BwrapMissing,
        "bwrap-path" => h::SbCause::BwrapPath, "existing-policy" => h::SbCause::ExistingPolicy, "other" => h::SbCause::OtherCause, _ => panic!("bad cause {x}"),
    }
}
fn src_kind(x: &str) -> h::SrcKind {
    match x {
        "official" => h::SrcKind::Official, "npm" => h::SrcKind::Npm, "brew" => h::SrcKind::Brew, "winget" => h::SrcKind::Winget, "desktop-app" => h::SrcKind::DesktopApp,
        "explicit" => h::SrcKind::Explicit, "unknown" => h::SrcKind::UnknownKind, _ => panic!("bad source kind {x}"),
    }
}
fn by(x: &str) -> h::By { match x { "app" => h::By::App, "guide" => h::By::Guide, _ => panic!("bad by {x}") } }
fn bin_from(x: &str) -> h::BinFrom { match x { "auto" => h::BinFrom::Auto, "setting" => h::BinFrom::Setting, "env" => h::BinFrom::Env, _ => panic!("bad from {x}") } }
fn iphase(x: &str) -> h::IPhase {
    match x { "receiving" => h::IPhase::Receiving, "installing" => h::IPhase::Installing, "checking" => h::IPhase::CheckingPhase, "waiting" => h::IPhase::Waiting, _ => panic!("bad phase {x}") }
}
fn obool(f: &mut It) -> Option<bool> { match take(f) { "-" => None, "1" => Some(true), "0" => Some(false), x => panic!("bad flag {x}") } }
fn provider(f: &mut It) -> Option<h::Provider> {
    match take(f) {
        "-" => None,
        "V" => {
            let kind = pkind(take(f));
            let base_url = otext(f);
            let auth = ostr_enum(take(f), pauth);
            let api = ostr_enum(take(f), papi);
            let models = list(f, text);
            Some(h::Provider { kind, base_url, auth, api, models, needs_key: flag(f) })
        }
        x => panic!("bad provider {x}"),
    }
}
fn account(f: &mut It) -> h::Account {
    let (id, engine, name, created_at, available, state, detail) = (text(f), text(f), text(f), text(f), flag(f), estate(take(f)), text(f));
    let (detail_i18n, used_by, logout_note, logout_note_i18n) = (wire(f), num(f), otext(f), wire(f));
    let (email, plan, models_json, limits_json, limit_resets_at, checked_at, login_json) = (otext(f), otext(f), otext(f), otext(f), otext(f), otext(f), otext(f));
    let provider = provider(f);
    h::Account { id, engine, name, created_at, available, state, detail, detail_i18n, used_by, logout_note, logout_note_i18n, email, plan, models_json, limits_json,
        limit_resets_at, checked_at, login_json, provider, has_key: obool(f), credit_use: flag(f) }
}
fn engine(f: &mut It) -> h::Engine {
    let (available, state, detail, detail_i18n, minimum_version) = (flag(f), estate(take(f)), text(f), wire(f), text(f));
    let (logout_note, logout_note_i18n, version, account_json, models_json, default_model) = (otext(f), wire(f), otext(f), otext(f), otext(f), otext(f));
    let (capabilities_json, limit_resets_at, checked_at, limits_json, app_login, login_json) = (otext(f), otext(f), otext(f), otext(f), obool(f), otext(f));
    let accounts = match take(f) { "-" => None, "A" => Some(h::Accounts { items: list(f, account) }), x => panic!("bad accounts {x}") };
    let version_full = otext(f);
    let channel = ostr_enum(take(f), channel);
    let latest = match take(f) {
        "-" => None,
        "L" => Some(h::Latest { version: otext(f), newer: flag(f), checked_at: text(f), problem: otext(f), problem_i18n: wire(f) }),
        x => panic!("bad latest {x}"),
    };
    let update = match take(f) {
        "-" => None,
        "U" => Some(h::UpdNote { ok: flag(f), text: text(f), text_i18n: wire(f), from: otext(f), to: otext(f) }),
        x => panic!("bad update {x}"),
    };
    let sandbox = match take(f) {
        "-" => None,
        "S" => Some(h::Sandbox { state: sb_state(take(f)), cause: sb_cause(take(f)), text: text(f), text_i18n: wire(f) }),
        x => panic!("bad sandbox {x}"),
    };
    let source = match take(f) {
        "-" => None,
        "R" => Some(h::Source { kind: src_kind(take(f)), label: text(f), label_i18n: wire(f), by: by(take(f)) }),
        x => panic!("bad source {x}"),
    };
    let binary_path = match take(f) { "-" => None, "P" => Some(h::BinPath { path: text(f), from: bin_from(take(f)) }), x => panic!("bad binary path {x}") };
    let install = match take(f) {
        "-" => None,
        "I" => Some(h::Install { phase: iphase(take(f)), job_id: text(f), update: flag(f) }),
        x => panic!("bad install {x}"),
    };
    h::Engine { available, state, detail, detail_i18n, minimum_version, logout_note, logout_note_i18n, version, account_json, models_json, default_model, capabilities_json,
        limit_resets_at, checked_at, limits_json, app_login, login_json, accounts, version_full, channel, latest, update, sandbox, source, binary_path, install }
}

enum Case {
    Engine(h::Engine),
    Engines(Vec<h::EngineEntry>),
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "e" => Case::Engine(engine(&mut f)),
            "E" => Case::Engines(list(&mut f, |f| h::EngineEntry { id: text(f), info: engine(f) })),
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// Record conversion from the host model; `t`, `opt` and `list` are the lane's text, option and list builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn wire(x: &h::WireText) -> e::WireText {
            e::WireText { key: t(&x.key), has_args: x.has_args, args: list(&x.args, |a| e::WireArg { name: t(&a.name), value: match &a.value {
                h::ArgVal::Str(s) => e::ArgVal::Str(t(s)), h::ArgVal::Num(s) => e::ArgVal::Num(t(s)), h::ArgVal::Other => e::ArgVal::Other } }) }
        }
        fn state(v: &h::EState) -> e::EState {
            match v {
                h::EState::Checking => e::EState::Checking, h::EState::Ready => e::EState::Ready, h::EState::Missing => e::EState::Missing,
                h::EState::UnsupportedVersion => e::EState::UnsupportedVersion, h::EState::LoginRequired => e::EState::LoginRequired,
                h::EState::UsageLimit => e::EState::UsageLimit, h::EState::Unknown => e::EState::Unknown,
            }
        }
        // GAPFIX11-D1: Pruv wraps each model name in a record; hand keeps `Vec<String>`.
        fn provider(p: &h::Provider) -> e::Provider {
            e::Provider {
                kind: match p.kind { h::PKind::ApiKey => e::PKind::ApiKey, h::PKind::Custom => e::PKind::Custom, h::PKind::Local => e::PKind::Local },
                base_url: opt(&p.base_url, |s| t(s)),
                auth: p.auth.as_ref().map(|a| match a { h::PAuth::Bearer => e::PAuth::Bearer, h::PAuth::XApiKey => e::PAuth::XApiKey }),
                api: p.api.as_ref().map(|a| match a { h::PApi::ChatCompletions => e::PApi::ChatCompletions, h::PApi::Responses => e::PApi::Responses, h::PApi::Messages => e::PApi::Messages }),
                models: list(&p.models, |m| e::ModelName { name: t(m) }), needs_key: p.needs_key,
            }
        }
        fn account(a: &h::Account) -> e::Account {
            e::Account { id: t(&a.id), engine: t(&a.engine), name: t(&a.name), created_at: t(&a.created_at), available: a.available, state: state(&a.state), detail: t(&a.detail),
                detail_i18n: opt(&a.detail_i18n, wire), used_by: a.used_by, logout_note: opt(&a.logout_note, |s| t(s)), logout_note_i18n: opt(&a.logout_note_i18n, wire),
                email: opt(&a.email, |s| t(s)), plan: opt(&a.plan, |s| t(s)), models_json: opt(&a.models_json, |s| t(s)), limits_json: opt(&a.limits_json, |s| t(s)),
                limit_resets_at: opt(&a.limit_resets_at, |s| t(s)), checked_at: opt(&a.checked_at, |s| t(s)), login_json: opt(&a.login_json, |s| t(s)),
                provider: opt(&a.provider, provider), has_key: a.has_key, credit_use: a.credit_use }
        }
        fn engine(x: &h::Engine) -> e::Engine {
            e::Engine {
                available: x.available, state: state(&x.state), detail: t(&x.detail), detail_i18n: opt(&x.detail_i18n, wire), minimum_version: t(&x.minimum_version),
                logout_note: opt(&x.logout_note, |s| t(s)), logout_note_i18n: opt(&x.logout_note_i18n, wire), version: opt(&x.version, |s| t(s)),
                account_json: opt(&x.account_json, |s| t(s)), models_json: opt(&x.models_json, |s| t(s)), default_model: opt(&x.default_model, |s| t(s)),
                capabilities_json: opt(&x.capabilities_json, |s| t(s)), limit_resets_at: opt(&x.limit_resets_at, |s| t(s)), checked_at: opt(&x.checked_at, |s| t(s)),
                limits_json: opt(&x.limits_json, |s| t(s)), app_login: x.app_login, login_json: opt(&x.login_json, |s| t(s)),
                accounts: opt(&x.accounts, |a| e::Accounts { items: list(&a.items, account) }), version_full: opt(&x.version_full, |s| t(s)),
                channel: x.channel.as_ref().map(|c| match c { h::Channel::Stable => e::Channel::Stable, h::Channel::Alpha => e::Channel::Alpha }),
                latest: opt(&x.latest, |l| e::Latest { version: opt(&l.version, |s| t(s)), newer: l.newer, checked_at: t(&l.checked_at), problem: opt(&l.problem, |s| t(s)),
                    problem_i18n: opt(&l.problem_i18n, wire) }),
                update: opt(&x.update, |u| e::UpdNote { ok: u.ok, text: t(&u.text), text_i18n: opt(&u.text_i18n, wire), from: opt(&u.from, |s| t(s)), to: opt(&u.to, |s| t(s)) }),
                sandbox: opt(&x.sandbox, |s| e::Sandbox {
                    state: match s.state { h::SbState::Blocked => e::SbState::Blocked, h::SbState::Unchecked => e::SbState::Unchecked },
                    cause: match s.cause {
                        h::SbCause::AppArmorUserns => e::SbCause::AppArmorUserns, h::SbCause::AppArmorUsernsMaybe => e::SbCause::AppArmorUsernsMaybe,
                        h::SbCause::BwrapMissing => e::SbCause::BwrapMissing, h::SbCause::BwrapPath => e::SbCause::BwrapPath,
                        h::SbCause::ExistingPolicy => e::SbCause::ExistingPolicy, h::SbCause::OtherCause => e::SbCause::OtherCause },
                    text: t(&s.text), text_i18n: opt(&s.text_i18n, wire) }),
                source: opt(&x.source, |s| e::Source {
                    kind: match s.kind {
                        h::SrcKind::Official => e::SrcKind::Official, h::SrcKind::Npm => e::SrcKind::Npm, h::SrcKind::Brew => e::SrcKind::Brew,
                        h::SrcKind::Winget => e::SrcKind::Winget, h::SrcKind::DesktopApp => e::SrcKind::DesktopApp, h::SrcKind::Explicit => e::SrcKind::Explicit,
                        h::SrcKind::UnknownKind => e::SrcKind::UnknownKind },
                    label: t(&s.label), label_i18n: opt(&s.label_i18n, wire), by: match s.by { h::By::App => e::By::App, h::By::Guide => e::By::Guide } }),
                binary_path: opt(&x.binary_path, |b| e::BinPath { path: t(&b.path),
                    from: match b.from { h::BinFrom::Auto => e::BinFrom::Auto, h::BinFrom::Setting => e::BinFrom::Setting, h::BinFrom::Env => e::BinFrom::Env } }),
                install: opt(&x.install, |i| e::Install { phase: match i.phase {
                    h::IPhase::Receiving => e::IPhase::Receiving, h::IPhase::Installing => e::IPhase::Installing, h::IPhase::CheckingPhase => e::IPhase::CheckingPhase,
                    h::IPhase::Waiting => e::IPhase::Waiting }, job_id: t(&i.job_id), update: i.update }),
            }
        }
        pub enum Rec { Engine(e::Engine), Engines(Vec<e::EngineEntry>) }
        pub fn rec(c: &Case) -> Rec {
            match c {
                Case::Engine(x) => Rec::Engine(engine(x)),
                Case::Engines(es) => Rec::Engines(list(es, |en| e::EngineEntry { id: t(&en.id), info: engine(&en.info) })),
            }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Engine(x) => sol::engine_of(x).as_str().to_string(),
                Rec::Engines(es) => sol::engines_of(es).as_str().to_string(),
            }
        }
        // timed: the shaped text is dropped as returned (no copy).
        pub fn shape(r: &Rec) {
            match r {
                Rec::Engine(x) => { black_box(sol::engine_of(black_box(x))); }
                Rec::Engines(es) => { black_box(sol::engines_of(black_box(es))); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    pub struct Rec<'a>(&'a Case);
    pub fn rec(c: &Case) -> Rec<'_> { Rec(c) }
    pub fn exec(r: &Rec) -> String {
        match r.0 { Case::Engine(x) => h::engine_of(x), Case::Engines(es) => h::engines_of(es) }
    }
    pub fn shape(r: &Rec) {
        match r.0 {
            Case::Engine(x) => { black_box(h::engine_of(black_box(x))); }
            Case::Engines(es) => { black_box(h::engines_of(black_box(es))); }
        }
    }
}

mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// engine_of_S: ready engine, no accounts / latest / sandbox, short detail, 1e6 calls. engine_of_M: login-required engine with a 2 KiB detail holding paths,
// i18n args to scrub, 8 accounts each with a provider of 32 models and a 512 B logoutNote, latest with a problem, update, sandbox, source, binaryPath,
// install, 1e4 calls. engines_of_L: 6 engines as M with 64 accounts each and 4 KiB clone JSON texts, 100 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn big(unit: &str, n: usize) -> String { clip(&unit.repeat(n / unit.len() + 1), n) }
fn wire_args(key: &str) -> Option<h::WireText> {
    Some(h::WireText { key: key.into(), has_args: true, args: vec![
        h::WireArg { name: "path".into(), value: h::ArgVal::Str("/Users/me/Applications/Lair.app".into()) },
        h::WireArg { name: "count".into(), value: h::ArgVal::Num("3".into()) },
        h::WireArg { name: "why".into(), value: h::ArgVal::Str("open (/a/b) 실패".into()) }] })
}
fn engine_case(kind: char, accounts: usize, json_bytes: usize) -> h::Engine {
    let json = |unit: &str| some(&format!("{{\"{unit}\":\"{}\"}}", "x".repeat(if json_bytes == 0 { 40 } else { json_bytes })));
    let mut e = h::Engine { available: true, state: h::EState::Ready, detail: "ready".into(), detail_i18n: None, minimum_version: "1.0.0".into(), logout_note: None,
        logout_note_i18n: None, version: some("1.2.3"), account_json: None, models_json: None, default_model: None, capabilities_json: None, limit_resets_at: None,
        checked_at: some("2026-12-10T03:04:05.000Z"), limits_json: None, app_login: None, login_json: None, accounts: None, version_full: None, channel: None,
        latest: None, update: None, sandbox: None, source: None, binary_path: None, install: None };
    if kind == 'S' { return e; }
    let path_text = "claude 를 /Users/me/.local/bin/claude 에서 찾았지만 못 읽음 (\"~/x\") ";
    e.available = false;
    e.state = h::EState::LoginRequired;
    e.detail = big(path_text, 2048);
    e.detail_i18n = wire_args("engines.detail.login");
    e.logout_note = some("로그아웃 했어 /Users/me/.claude 를 지웠어");
    e.logout_note_i18n = wire_args("engines.logout.note");
    e.account_json = json("acc");
    e.models_json = json("model");
    e.default_model = some("claude-sonnet");
    e.capabilities_json = json("cap");
    e.limits_json = json("lim");
    e.app_login = Some(true);
    e.login_json = json("login");
    e.accounts = Some(h::Accounts { items: (0..accounts).map(|i| h::Account { id: format!("acc_{i:04}"), engine: "claude".into(), name: format!("계정 {i}"),
        created_at: "2026-12-10T00:00:00.000Z".into(), available: i % 2 == 0, state: h::EState::Ready, detail: big("계정 상태 /Users/me/a ", 128), detail_i18n: wire_args("acc.detail"),
        used_by: i, logout_note: some(&big("로그아웃 결과 /Users/me/x ", 512)), logout_note_i18n: wire_args("acc.logout"), email: some("me@example.com"), plan: some("max"),
        models_json: json("m"), limits_json: json("l"), limit_resets_at: some("2026-12-11T00:00:00.000Z"), checked_at: some("2026-12-10T03:04:05.000Z"), login_json: json("g"),
        provider: Some(h::Provider { kind: h::PKind::Custom, base_url: some("https://api.example.com/v1"), auth: Some(h::PAuth::Bearer), api: Some(h::PApi::ChatCompletions),
            models: (0..32).map(|m| format!("model-{m:02}-preview")).collect(), needs_key: true }), has_key: Some(i % 3 == 0), credit_use: i % 5 == 0 }).collect() });
    e.version_full = some("claude 1.2.3 (build 42)");
    e.channel = Some(h::Channel::Stable);
    e.latest = Some(h::Latest { version: some("1.3.0"), newer: true, checked_at: "2026-12-10T03:04:05.000Z".into(), problem: some("확인 실패 /Users/me/x"), problem_i18n: wire_args("latest.problem") });
    e.update = Some(h::UpdNote { ok: false, text: "업데이트 실패 /usr/local/bin/claude".into(), text_i18n: wire_args("update.text"), from: some("1.2.3"), to: some("1.3.0") });
    e.sandbox = Some(h::Sandbox { state: h::SbState::Blocked, cause: h::SbCause::AppArmorUserns, text: "격리 막힘 (/usr/bin/bwrap)".into(), text_i18n: wire_args("sandbox.text") });
    e.source = Some(h::Source { kind: h::SrcKind::Npm, label: "npm 전역".into(), label_i18n: wire_args("source.label"), by: h::By::App });
    e.binary_path = Some(h::BinPath { path: "/usr/local/bin/claude".into(), from: h::BinFrom::Auto });
    e.install = Some(h::Install { phase: h::IPhase::Installing, job_id: "job-0042".into(), update: true });
    e
}
fn cell_case(name: &str) -> Case {
    match name {
        "engine_of_S" => Case::Engine(engine_case('S', 0, 0)),
        "engine_of_M" => Case::Engine(engine_case('M', 8, 0)),
        "engines_of_L" => Case::Engines(["claude", "codex", "grok", "gemini", "qwen", "kiro"].iter().map(|id| h::EngineEntry { id: id.to_string(), info: engine_case('L', 64, 4096) }).collect()),
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let case = cell_case(name);
            let r = $a::rec(&case);
            bench(lane, name, rounds, calls, || $a::shape(&r));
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
                println!("{}|{}", hex(&ad_hand::exec(&ad_hand::rec(&case))), hex(&ad_sol::exec(&ad_sol::rec(&case))));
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
