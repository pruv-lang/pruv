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

const SEP: &str = "\u{1}";

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn take<'a>(fields: &mut impl Iterator<Item = &'a str>) -> &'a str {
    fields.next().expect("missing packet field")
}

fn option(field: &str) -> Option<String> {
    (field != "-").then(|| decode(field))
}

fn flag(field: &str) -> bool {
    match field { "1" => true, "0" => false, _ => panic!("bad flag {field}") }
}

#[derive(Clone)]
struct Facts {
    protocol: String, user: bool, pass: bool, search: bool, hash: bool,
    hostname: String, host: String, pathname: String,
}

fn facts<'a>(fields: &mut impl Iterator<Item = &'a str>) -> Option<Facts> {
    let protocol = option(take(fields))?;
    Some(Facts {
        protocol, user: flag(take(fields)), pass: flag(take(fields)), search: flag(take(fields)), hash: flag(take(fields)),
        hostname: decode(take(fields)), host: decode(take(fields)), pathname: decode(take(fields)),
    })
}

#[derive(Clone, Copy, PartialEq)]
enum NKind { ApiKey, Custom, Local }
#[derive(Clone, Copy, PartialEq)]
enum NAuth { Bearer, XApiKey }
#[derive(Clone, Copy, PartialEq)]
enum NApi { ChatCompletions, Responses, Messages }

fn kind_of(t: &str) -> NKind {
    match t { "api-key" => NKind::ApiKey, "custom" => NKind::Custom, "local" => NKind::Local, _ => panic!("kind {t}") }
}
fn auth_of(t: &str) -> (bool, Option<NAuth>) {
    match t { "-" => (false, None), "bearer" => (true, Some(NAuth::Bearer)), "x-api-key" => (true, Some(NAuth::XApiKey)), "other" => (true, None), _ => panic!("auth {t}") }
}
fn api_of(t: &str) -> (bool, Option<NApi>) {
    match t {
        "-" => (false, None), "chat_completions" => (true, Some(NApi::ChatCompletions)), "responses" => (true, Some(NApi::Responses)),
        "messages" => (true, Some(NApi::Messages)), "other" => (true, None), _ => panic!("api {t}"),
    }
}
fn auth_text(a: Option<NAuth>) -> &'static str {
    match a { None => "-", Some(NAuth::Bearer) => "bearer", Some(NAuth::XApiKey) => "x-api-key" }
}
fn api_text(a: Option<NApi>) -> &'static str {
    match a { None => "-", Some(NApi::ChatCompletions) => "chat_completions", Some(NApi::Responses) => "responses", Some(NApi::Messages) => "messages" }
}
fn kind_text(k: NKind) -> &'static str {
    match k { NKind::ApiKey => "api-key", NKind::Custom => "custom", NKind::Local => "local" }
}

/// What the host read from the JS input before calling the port (CfgIn minus the address verdict).
#[derive(Clone)]
struct CfgN {
    is_record: bool, kind: Option<NKind>, models_ok: bool, models_n: usize, needs_key_shape: bool, needs_key: bool,
    base_given: bool, address_bad: bool, base_url: Option<String>, auth_set: bool, auth: Option<NAuth>, api_set: bool,
    api: Option<NApi>,
}
#[derive(Clone)]
struct ConfN { kind: NKind, base_url: Option<String>, models: Vec<String>, auth: Option<NAuth>, api: Option<NApi> }
#[derive(Clone)]
struct LinkN {
    name: String, kind: NKind, base_url: Option<String>, models: Vec<String>, auth: Option<NAuth>, api: Option<NApi>,
    key: Option<String>, model: Option<String>, context_model: Option<String>, context: Option<u64>,
}

#[derive(Clone)]
enum Base { Absent, Bad, Text(String, Option<Facts>) }

#[derive(Clone)]
enum ListIn { Absent, Bad, Items(Vec<String>) }

#[derive(Clone)]
enum Case {
    Url(Option<String>, Option<Facts>),
    Parts(Facts),
    Local { raw: String, f1: Option<Facts>, f2: Option<Facts>, next: Option<String>, f3: Option<Facts> },
    Models(Option<Vec<String>>),
    Build { read: bool, engine: String, rec: bool, kind: Option<NKind>, list: ListIn, needs_key: String, base: Base,
            auth_set: bool, auth: Option<NAuth>, api_set: bool, api: Option<NApi> },
    Names(Vec<String>),
    Toml(String),
    Prepare(String, LinkN, Vec<String>),
    Murl(bool, ConfN),
    Host(ConfN, Option<String>),
    Ids(bool, ConfN, Vec<String>),
}

fn items<'a>(fields: &mut impl Iterator<Item = &'a str>, n: usize) -> Vec<String> {
    (0..n).map(|_| { let t = take(fields); if t == "~" { String::new() } else { decode(t) } }).collect()
}
fn hex_items<'a>(fields: &mut impl Iterator<Item = &'a str>, n: usize) -> Vec<String> {
    (0..n).map(|_| decode(take(fields))).collect()
}

impl Case {
    fn read_line(line: &str) -> Self { Self::read(line) }
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "url" => {
                let raw = option(take(f));
                Self::Url(raw, facts(f))
            }
            "parts" => Self::Parts(facts(f).expect("facts")),
            "local" => {
                let raw = decode(take(f));
                let f1 = facts(f);
                let f2 = facts(f);
                let next = option(take(f));
                Self::Local { raw, f1, f2, next, f3: facts(f) }
            }
            "models" => {
                let n = take(f);
                if n == "bad" { Self::Models(None) } else { let n: usize = n.parse().unwrap(); Self::Models(Some(items(f, n))) }
            }
            "build" | "read" => {
                let is_read = kind == "read";
                let engine = take(f).to_string();
                let rec = flag(take(f));
                let kt = take(f);
                let bk = (kt != "-" && kt != "bad").then(|| kind_of(kt));
                let lt = take(f);
                let list = match lt {
                    "-" => ListIn::Absent,
                    "bad" => ListIn::Bad,
                    n => ListIn::Items(items(f, n.parse().unwrap())),
                };
                let needs_key = take(f).to_string();
                let base = match take(f) {
                    "-" => Base::Absent,
                    "bad" => Base::Bad,
                    "s" => { let t = decode(take(f)); Base::Text(t, facts(f)) }
                    other => panic!("base {other}"),
                };
                let (auth_set, auth) = auth_of(take(f));
                let (api_set, api) = api_of(take(f));
                Self::Build { read: is_read, engine, rec, kind: bk, list, needs_key, base, auth_set, auth, api_set, api }
            }
            "names" => { let n: usize = take(f).parse().unwrap(); Self::Names(hex_items(f, n)) }
            "toml" => Self::Toml(decode(take(f))),
            "claude" | "codex" | "grok" => {
                let name = option(take(f)).unwrap_or_default();
                let lk = kind_of(take(f));
                let base_url = option(take(f));
                let n: usize = take(f).parse().unwrap();
                let models = hex_items(f, n);
                let (_, auth) = auth_of(take(f));
                let (_, api) = api_of(take(f));
                let key = option(take(f));
                let model = option(take(f));
                let context_model = option(take(f));
                let ct = take(f);
                let context = (ct != "-").then(|| ct.parse::<u64>().unwrap());
                let ids = if kind == "grok" { hex_items(f, n) } else { vec![] };
                Self::Prepare(kind.to_string(),
                    LinkN { name, kind: lk, base_url, models, auth, api, key, model, context_model, context }, ids)
            }
            "murl" => {
                let claude = flag(take(f));
                let kind = kind_of(take(f));
                Self::Murl(claude, ConfN { kind, base_url: option(take(f)), models: vec![], auth: None, api: None })
            }
            "host" => {
                let kind = kind_of(take(f));
                let base_url = option(take(f));
                let parsed = option(take(f));
                Self::Host(ConfN { kind, base_url, models: vec![], auth: None, api: None }, parsed)
            }
            "ids" => {
                let grok = flag(take(f));
                let kind = kind_of(take(f));
                let n: usize = take(f).parse().unwrap();
                let models = hex_items(f, n);
                let ids = hex_items(f, n);
                Self::Ids(grok, ConfN { kind, base_url: None, models, auth: None, api: None }, ids)
            }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

// ---------------------------------------------------------------- lane adapters
macro_rules! adapter_rs {
    ($ad:ident, $m:ident) => {
        mod $ad {
            use super::*;
            use super::$m as m;
            pub fn txt(s: &String) -> &str { s }
            pub fn parts(f: &Option<Facts>) -> m::UrlParts {
                match f {
                    Some(f) => m::UrlParts { parsed: true, protocol: f.protocol.clone(), has_user: f.user, has_password: f.pass,
                        has_search: f.search, has_hash: f.hash, hostname: f.hostname.clone(), host: f.host.clone(), pathname: f.pathname.clone() },
                    None => m::UrlParts { parsed: false, protocol: String::new(), has_user: false, has_password: false,
                        has_search: false, has_hash: false, hostname: String::new(), host: String::new(), pathname: String::new() },
                }
            }
            fn kind(k: NKind) -> m::Kind { match k { NKind::ApiKey => m::Kind::ApiKey, NKind::Custom => m::Kind::Custom, NKind::Local => m::Kind::Local } }
            fn auth(a: Option<NAuth>) -> Option<m::Auth> { a.map(|a| match a { NAuth::Bearer => m::Auth::Bearer, NAuth::XApiKey => m::Auth::XApiKey }) }
            fn api(a: Option<NApi>) -> Option<m::Api> {
                a.map(|a| match a { NApi::ChatCompletions => m::Api::ChatCompletions, NApi::Responses => m::Api::Responses, NApi::Messages => m::Api::Messages })
            }
            pub fn engine(t: &str) -> m::Engine {
                match t { "claude" => m::Engine::Claude, "codex" => m::Engine::Codex, "grok" => m::Engine::Grok, "agy" => m::Engine::Other, _ => panic!("engine {t}") }
            }
            pub fn cfg(c: &CfgN) -> m::CfgIn {
                m::CfgIn { is_record: c.is_record, kind: c.kind.map(kind), models_ok: c.models_ok, models_n: c.models_n,
                    needs_key_shape: c.needs_key_shape, needs_key: c.needs_key, base_given: c.base_given, address_bad: c.address_bad,
                    base_url: c.base_url.clone(), auth_set: c.auth_set, auth: auth(c.auth), api_set: c.api_set, api: api(c.api) }
            }
            pub fn conf(c: &ConfN) -> m::Config {
                m::Config { kind: kind(c.kind), base_url: c.base_url.clone(), models: c.models.clone(), needs_key: c.kind == NKind::ApiKey,
                    auth: auth(c.auth), api: api(c.api) }
            }
            pub fn link(l: &LinkN) -> m::Link {
                m::Link { name: l.name.clone(), kind: kind(l.kind), base_url: l.base_url.clone(), models: l.models.clone(), auth: auth(l.auth),
                    api: api(l.api), key: l.key.clone(), model: l.model.clone(), context_model: l.context_model.clone(), context: l.context }
            }
            pub fn head_line(h: &m::Head) -> String {
                let kind = match h.kind { m::Kind::ApiKey => "api-key", m::Kind::Custom => "custom", m::Kind::Local => "local" };
                let a = match h.auth { None => "-", Some(m::Auth::Bearer) => "bearer", Some(m::Auth::XApiKey) => "x-api-key" };
                let p = match h.api { None => "-", Some(m::Api::ChatCompletions) => "chat_completions", Some(m::Api::Responses) => "responses", Some(m::Api::Messages) => "messages" };
                format!("{kind}|{}|{}|{a}|{p}|", h.base_url.as_deref().unwrap_or("-"), h.needs_key)
            }
            pub fn env_line(env: &Vec<m::EnvVar>) -> String {
                env.iter().map(|e| format!("{}={}", e.name, e.value)).collect::<Vec<_>>().join(SEP)
            }
            pub fn codex_line(c: &m::Codex) -> String {
                format!("{}{SEP}{SEP}{}{SEP}{SEP}{}", c.args.join(SEP), env_line(&c.env), c.api_key.as_deref().unwrap_or("-"))
            }
            pub fn grok_line(g: &m::Grok) -> String { format!("{}{SEP}{SEP}{}{SEP}{SEP}{}", g.toml, g.session, env_line(&g.env)) }
        }
    };
}

adapter_rs!(ad_hand, hand);
#[cfg(not(llvm))]
adapter_rs!(ad_sol, sol);

#[cfg(llvm)]
mod ad_ll {
    use super::*;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::PruvOwned;
    pub fn txt(s: &PruvOwned<u8>) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }
    fn s(x: &str) -> PruvOwned<u8> { PruvOwned::from_str(x) }
    fn os(x: &Option<String>) -> O<PruvOwned<u8>> { match x { Some(x) => O::Some(s(x)), None => O::None } }
    fn strs(v: &[String]) -> PruvOwned<PruvOwned<u8>> {
        let mut out = PruvOwned::with_capacity(v.len());
        for x in v { out.push(s(x)); }
        out
    }
    pub fn parts(f: &Option<Facts>) -> e::UrlParts {
        match f {
            Some(f) => e::UrlParts { parsed: true, protocol: s(&f.protocol), has_user: f.user, has_password: f.pass, has_search: f.search,
                has_hash: f.hash, hostname: s(&f.hostname), host: s(&f.host), pathname: s(&f.pathname) },
            None => e::UrlParts { parsed: false, protocol: s(""), has_user: false, has_password: false, has_search: false, has_hash: false,
                hostname: s(""), host: s(""), pathname: s("") },
        }
    }
    fn kind(k: NKind) -> e::Kind { match k { NKind::ApiKey => e::Kind::ApiKey, NKind::Custom => e::Kind::Custom, NKind::Local => e::Kind::Local } }
    fn auth(a: Option<NAuth>) -> O<e::Auth> {
        match a { None => O::None, Some(NAuth::Bearer) => O::Some(e::Auth::Bearer), Some(NAuth::XApiKey) => O::Some(e::Auth::XApiKey) }
    }
    fn api(a: Option<NApi>) -> O<e::Api> {
        match a {
            None => O::None, Some(NApi::ChatCompletions) => O::Some(e::Api::ChatCompletions),
            Some(NApi::Responses) => O::Some(e::Api::Responses), Some(NApi::Messages) => O::Some(e::Api::Messages),
        }
    }
    pub fn engine(t: &str) -> sol::Engine {
        match t { "claude" => sol::Engine::Claude, "codex" => sol::Engine::Codex, "grok" => sol::Engine::Grok, "agy" => sol::Engine::Other, _ => panic!("engine {t}") }
    }
    pub fn cfg(c: &CfgN) -> e::CfgIn {
        e::CfgIn { is_record: c.is_record, kind: match c.kind { Some(k) => O::Some(kind(k)), None => O::None }, models_ok: c.models_ok,
            models_n: c.models_n, needs_key_shape: c.needs_key_shape, needs_key: c.needs_key, base_given: c.base_given,
            address_bad: c.address_bad, base_url: os(&c.base_url), auth_set: c.auth_set, auth: auth(c.auth), api_set: c.api_set, api: api(c.api) }
    }
    pub fn conf(c: &ConfN) -> e::Config {
        e::Config { kind: kind(c.kind), base_url: os(&c.base_url), models: strs(&c.models), needs_key: c.kind == NKind::ApiKey,
            auth: auth(c.auth), api: api(c.api) }
    }
    pub fn link(l: &LinkN) -> e::Link {
        e::Link { name: s(&l.name), kind: kind(l.kind), base_url: os(&l.base_url), models: strs(&l.models), auth: auth(l.auth), api: api(l.api),
            key: os(&l.key), model: os(&l.model), context_model: os(&l.context_model),
            context: match l.context { Some(c) => O::Some(c), None => O::None } }
    }
    pub fn head_line(h: &e::Head) -> String {
        let kind = match h.kind { e::Kind::ApiKey => "api-key", e::Kind::Custom => "custom", e::Kind::Local => "local" };
        let a = match &h.auth { O::None => "-", O::Some(e::Auth::Bearer) => "bearer", O::Some(e::Auth::XApiKey) => "x-api-key" };
        let p = match &h.api {
            O::None => "-", O::Some(e::Api::ChatCompletions) => "chat_completions", O::Some(e::Api::Responses) => "responses",
            O::Some(e::Api::Messages) => "messages",
        };
        let base = match &h.base_url { O::None => "-", O::Some(b) => txt(b) };
        format!("{kind}|{base}|{}|{a}|{p}|", h.needs_key)
    }
    pub fn rhead_line(h: &sol::Head) -> String {
        let kind = match h.kind { sol::Kind::ApiKey => "api-key", sol::Kind::Custom => "custom", sol::Kind::Local => "local" };
        let a = match h.auth { None => "-", Some(sol::Auth::Bearer) => "bearer", Some(sol::Auth::XApiKey) => "x-api-key" };
        let p = match h.api {
            None => "-", Some(sol::Api::ChatCompletions) => "chat_completions", Some(sol::Api::Responses) => "responses",
            Some(sol::Api::Messages) => "messages",
        };
        format!("{kind}|{}|{}|{a}|{p}|", h.base_url.as_deref().unwrap_or("-"), h.needs_key)
    }
    pub fn env_line(env: &PruvOwned<e::EnvVar>) -> String {
        env.as_slice().iter().map(|v| format!("{}={}", txt(&v.name), txt(&v.value))).collect::<Vec<_>>().join(SEP)
    }
    pub fn codex_line(c: &e::Codex) -> String {
        let args: Vec<&str> = c.args.as_slice().iter().map(txt).collect();
        let key = match &c.api_key { O::None => "-", O::Some(k) => txt(k) };
        format!("{}{SEP}{SEP}{}{SEP}{SEP}{key}", args.join(SEP), env_line(&c.env))
    }
    pub fn grok_line(g: &e::Grok) -> String { format!("{}{SEP}{SEP}{}{SEP}{SEP}{}", txt(&g.toml), txt(&g.session), env_line(&g.env)) }
}

// ---------------------------------------------------------------- glue (Lair's TS composition), one copy per lane
fn done<T>(render: bool, v: T, f: impl FnOnce(&T) -> String) -> String {
    if render { f(&v) } else { black_box(&v); String::new() }
}

macro_rules! lane {
    ($lane:ident, $m:ident, $e:ident, $ad:ident, $rhead:path) => {
        mod $lane {
            use super::*;
            use super::$m as m;
            use super::$e as e;
            use super::$ad as ad;

            fn url_flow(raw: &str, f: &Option<Facts>) -> Result<String, &'static str> {
                match m::url_pre(raw) {
                    m::UrlPre::Chars => Err("addressChars"),
                    m::UrlPre::Rejected => Err("addressRejected"),
                    m::UrlPre::Parse => {
                        let parts = ad::parts(f);
                        match m::url_out(&parts) {
                            e::UrlOut::Fine(s) => Ok(ad::txt(&s).to_string()),
                            e::UrlOut::Shape => Err("addressShape"),
                            e::UrlOut::Scheme => Err("addressScheme"),
                            e::UrlOut::Rejected => Err("addressRejected"),
                            e::UrlOut::NoHost => Err("addressNoHost"),
                        }
                    }
                }
            }

            fn url_text(r: &Result<String, &'static str>) -> String {
                match r { Ok(u) => format!("U:{u}"), Err(k) => format!("E:{k}") }
            }

            /// normalizeProviderModels verdict as the error key (None = fine).
            fn models_key(list: &ListIn) -> Option<String> {
                match list {
                    ListIn::Absent => None,
                    ListIn::Bad => Some("modelsMax".to_string()),
                    ListIn::Items(v) => match m::models_verdict(v) {
                        e::ModelsOut::Fine => None,
                        e::ModelsOut::Max => Some("modelsMax".to_string()),
                        e::ModelsOut::Shape => Some("modelNameShape".to_string()),
                        e::ModelsOut::Duplicate(n) => Some(format!("modelDuplicate:{}", ad::txt(&n))),
                    },
                }
            }

            pub fn exec(case: &Case, render: bool) -> String {
                match case {
                    Case::Url(None, _) => "E:addressRequired".to_string(),
                    Case::Url(Some(raw), f) => { let r = url_flow(raw, f); done(render, r, url_text) }
                    Case::Parts(p) => {
                        let parts = ad::parts(&Some(p.clone()));
                        let r = match m::url_out(&parts) {
                            e::UrlOut::Fine(s) => Ok(ad::txt(&s).to_string()),
                            e::UrlOut::Shape => Err("addressShape"),
                            e::UrlOut::Scheme => Err("addressScheme"),
                            e::UrlOut::Rejected => Err("addressRejected"),
                            e::UrlOut::NoHost => Err("addressNoHost"),
                        };
                        done(render, r, url_text)
                    }
                    Case::Local { raw, f1, f2, next, f3 } => {
                        let first = url_flow(raw, f1);
                        if first.is_err() { return done(render, first, url_text); }
                        // A port answer the host's facts cannot back is reported, not asserted: a mutant must not crash the runner.
                        let Some(f2) = f2.as_ref() else { return "<no host facts for the first answer>".to_string(); };
                        let path = m::local_path(&f2.pathname);
                        let built = format!("{}//{}{}", f2.protocol, f2.host, ad::txt(&path));
                        if Some(&built) != next.as_ref() { return "<next address differs from the host's>".to_string(); }
                        let r = url_flow(&built, f3);
                        done(render, r, url_text)
                    }
                    Case::Models(None) => "E:modelsMax".to_string(),
                    Case::Models(Some(list)) => {
                        let verdict = m::models_verdict(list);
                        done(render, verdict, |v| match v {
                            e::ModelsOut::Fine => format!("M:{}", list.join(SEP)),
                            e::ModelsOut::Max => "E:modelsMax".to_string(),
                            e::ModelsOut::Shape => "E:modelNameShape".to_string(),
                            e::ModelsOut::Duplicate(n) => format!("E:modelDuplicate:{}", ad::txt(n)),
                        })
                    }
                    Case::Build { read, engine, rec, kind, list, needs_key, base, auth_set, auth, api_set, api } => {
                        let (base_given, address) = match base {
                            Base::Absent => (false, Err("addressRequired")),
                            Base::Bad => (true, Err("addressRequired")),
                            Base::Text(t, f) => (true, url_flow(t, f)),
                        };
                        let key = models_key(list);
                        let n = match list { ListIn::Items(v) => v.len(), _ => 0 };
                        let input = CfgN {
                            is_record: *rec, kind: *kind, models_ok: key.is_none(), models_n: n, needs_key_shape: needs_key == "bad",
                            needs_key: needs_key == "t", base_given, address_bad: address.is_err(),
                            base_url: address.as_ref().ok().cloned(), auth_set: *auth_set, auth: *auth, api_set: *api_set, api: *api,
                        };
                        let engine = ad::engine(engine);
                        let cfg = ad::cfg(&input);
                        let models: &[String] = match list { ListIn::Items(v) => v, _ => &[] };
                        let joined = |h: String, kind_api: bool| if kind_api { h } else { format!("{h}{}", models.join(SEP)) };
                        if *read {
                            let stored = match needs_key.as_str() { "t" => Some(true), "f" => Some(false), _ => None };
                            let r = m::read_head(engine, &cfg, stored);
                            return done(render, r, |r| match r {
                                None => "R:invalid".to_string(),
                                Some(h) => format!("R:P:{}", joined($rhead(h), *kind == Some(NKind::ApiKey))),
                            });
                        }
                        let refusal = m::build_refusal(engine, &cfg);
                        if let Some(r) = refusal {
                            return done(render, r, |r| match r {
                                m::Refusal::Shape => "E:configShape".to_string(),
                                m::Refusal::KindRequired => "E:kindRequired".to_string(),
                                m::Refusal::Models => format!("E:{}", key.clone().unwrap()),
                                m::Refusal::NeedsKeyShape => "E:needsKeyShape".to_string(),
                                m::Refusal::ApiKeyNoAddress => "E:apiKeyNoAddress".to_string(),
                                m::Refusal::Address => format!("E:{}", address.clone().unwrap_err()),
                                m::Refusal::AuthOnlyClaude => "E:authOnlyClaude".to_string(),
                                m::Refusal::ApiOnlyGrok => "E:apiOnlyGrok".to_string(),
                            });
                        }
                        let head = m::build_head(engine, &cfg);
                        done(render, head, |h| format!("P:{}", joined(ad::head_line(h), *kind == Some(NKind::ApiKey))))
                    }
                    Case::Names(list) => { let v = m::pick_names(list); done(render, v, |v| v.join(SEP)) }
                    Case::Toml(s) => { let v = m::toml_string(s); done(render, v, |v| ad::txt(v).to_string()) }
                    Case::Prepare(which, link, ids) => {
                        let l = ad::link(link);
                        match which.as_str() {
                            "claude" => { let v = m::claude_env(&l); done(render, v, |v| ad::env_line(v)) }
                            "codex" => { let v = m::codex_prepare(&l); done(render, v, |v| ad::codex_line(v)) }
                            _ => { let v = m::grok_prepare(&l, ids); done(render, v, |v| ad::grok_line(v)) }
                        }
                    }
                    Case::Murl(claude, c) => {
                        let conf = ad::conf(c);
                        let v = m::models_url(*claude, &conf);
                        done(render, v, |v| v.clone().unwrap_or_else(|| "-".to_string()))
                    }
                    Case::Host(c, parsed) => {
                        let conf = ad::conf(c);
                        let host = m::provider_host(&conf, parsed);
                        let kind = m::kind_text(&conf, ad::txt(&host));
                        done(render, (host, kind), |(h, k)| format!("{}{SEP}{}", ad::txt(h), ad::txt(k)))
                    }
                    Case::Ids(grok, c, ids) => {
                        let conf = ad::conf(c);
                        let v = m::model_ids(*grok, &conf, ids);
                        done(render, v, |v| v.join(SEP))
                    }
                }
            }
        }
    };
}

lane!(hand_lane, hand, hand, ad_hand, ad_hand::head_line);
#[cfg(not(llvm))]
lane!(sol_lane, sol, sol, ad_sol, ad_sol::head_line);
#[cfg(llvm)]
lane!(sol_lane, sol, sol_elements, ad_ll, ad_ll::rhead_line);
#[cfg(llvm)]
use sol::pruv_elements as sol_elements;

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * value.len());
    out.push('x');
    for b in value.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
    out
}

// ---------------------------------------------------------------- perf cells (smoke)
fn link(name: &str, kind: NKind, models: Vec<String>, context: Option<u64>) -> LinkN {
    LinkN { name: name.to_string(), kind, base_url: Some("https://x.example/api".to_string()), models, auth: Some(NAuth::Bearer),
        api: Some(NApi::Responses), key: Some("sk-test-key".to_string()), model: Some("llama3".to_string()), context_model: None, context }
}

fn facts_of(proto: &str, host: &str, path: &str) -> Facts {
    Facts { protocol: proto.to_string(), user: false, pass: false, search: false, hash: false,
        hostname: host.split(':').next().unwrap().to_string(), host: host.to_string(), pathname: path.to_string() }
}

fn names(n: usize, len: usize, prefix: &str) -> Vec<String> {
    (0..n).map(|i| { let mut s = format!("{prefix}{i:02}-"); while s.len() < len { s.push('a'); } s }).collect()
}

fn cell(name: &str) -> Vec<Case> {
    let case = match name {
        "toml_M" => Case::Toml("a\"b\\c\n\t\u{1}x한글\u{2028}".repeat(2048 / 14)),
        "grok_M" => { let m = names(32, 12, "model"); Case::Prepare("grok".into(), link("My provider", NKind::Custom, m.clone(), Some(32768)),
            m.iter().map(|x| format!("lair-{}", x.len())).collect()) }
        "verdict_M" => Case::Models(Some(names(32, 12, "m"))),
        "verdict_L" => Case::Models(Some(names(32, 128, "m"))),
        "url_M" => { let path = format!("/{}", "a".repeat(2000)); let raw = format!("https://api.example.com{path}");
            Case::Url(Some(raw), Some(facts_of("https:", "api.example.com", &path))) }
        "names_M" => Case::Names((0..100).map(|i| format!("k{}", i % 50)).collect()),
        "claude_M" => Case::Prepare("claude".into(), link("n", NKind::Local, vec!["llama3".into()], Some(65536)), vec![]),
        "codex_M" => Case::Prepare("codex".into(), link("My provider", NKind::Local, vec!["llama3".into()], Some(65536)), vec![]),
        "url_tiny" => Case::Url(Some("https://a.com/v1".into()), Some(facts_of("https:", "a.com", "/v1"))),
        "build_tiny" => Case::read_line(&format!("build claude 1 custom 1 {} t s {} {} 0 0 0 0 {} {} {} x-api-key -", encode("m"),
            encode("https://x.example/api"), encode("https:"), encode("x.example"), encode("x.example"), encode("/api"))),
        "host_tiny" => Case::Host(ConfN { kind: NKind::Custom, base_url: Some("https://a.com".into()), models: vec![], auth: None, api: None },
            Some("a.com".into())),
        "murl_tiny" => Case::Murl(false, ConfN { kind: NKind::Custom, base_url: Some("https://a.com".into()), models: vec![], auth: None, api: None }),
        other => panic!("unknown cell {other}"),
    };
    vec![case]
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut(&Case)) {
    let pool = cell(cell_name);
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for i in 0..calls {
            run(black_box(&pool[i % pool.len()]));
        }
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
                println!("{}|{}", encode(&hand_lane::exec(&case, true)), encode(&sol_lane::exec(&case, true)));
            }
        }
        Some("perf") => {
            let cell = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") {
                bench("hand", cell, rounds, calls, |case| { black_box(hand_lane::exec(case, false)); });
            }
            if selected.is_none() || selected == Some("pruv") {
                bench("pruv", cell, rounds, calls, |case| { black_box(sol_lane::exec(case, false)); });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
