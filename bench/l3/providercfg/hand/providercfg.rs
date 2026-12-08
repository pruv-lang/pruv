// LMAP-UN hand Rust: Lair b5bfc4fc3 src/backend/provider-accounts.ts (constants 13-28, normalizeProviderUrl,
// normalizeLocalUrl, normalizeProviderModels, buildProviderConfig, readProviderConfig, providerHost, providerKindText,
// providerModelIds, redactedKeyNamer, tomlString, claudeProviderEnv, codexProviderPrepare, grokProviderPrepare,
// providerModelsUrl). Written first; root.pruv has the same functions, loops and branches in the same order.
// Bytes are walked as u8 with usize positions (LMAPHE-S1). `new URL` stays host (LMAPBE-G1): the host passes the parse
// facts. JS `trim()` is the exact white-space set (copied from bench/l3/browseraddr, `pub` dropped).
// Copied unchanged except `pub` dropped / enum codes kept as in the source folders: bench/l3/browseraddr (space_at,
// space_before, trim_start, trim_end, units_over), bench/l3/codecomp (model_byte, model_name_ok), bench/l3/localctx
// (the local-context formulas used by claude_env / codex_prepare / grok_prepare).
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlPre { Chars, Rejected, Parse }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UrlOut { Fine(String), Shape, Scheme, Rejected, NoHost }
pub struct UrlParts {
    pub parsed: bool, pub protocol: String, pub has_user: bool, pub has_password: bool, pub has_search: bool,
    pub has_hash: bool, pub hostname: String, pub host: String, pub pathname: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelsOut { Fine, Max, Shape, Duplicate(String) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Claude, Codex, Grok, Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { ApiKey, Custom, Local }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth { Bearer, XApiKey }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Api { ChatCompletions, Responses, Messages }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal { Shape, KindRequired, Models, NeedsKeyShape, ApiKeyNoAddress, Address, AuthOnlyClaude, ApiOnlyGrok }
/// What the host read from the `unknown` input (record, kind, listed models verdict, address verdict).
pub struct CfgIn {
    pub is_record: bool, pub kind: Option<Kind>, pub models_ok: bool, pub models_n: usize, pub needs_key_shape: bool,
    pub needs_key: bool, pub base_given: bool, pub address_bad: bool, pub base_url: Option<String>, pub auth_set: bool,
    pub auth: Option<Auth>, pub api_set: bool, pub api: Option<Api>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Head { pub kind: Kind, pub base_url: Option<String>, pub needs_key: bool, pub auth: Option<Auth>, pub api: Option<Api> }
pub struct Config {
    pub kind: Kind, pub base_url: Option<String>, pub models: Vec<String>, pub needs_key: bool,
    pub auth: Option<Auth>, pub api: Option<Api>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct EnvVar { pub name: String, pub value: String }
pub struct Link {
    pub name: String, pub kind: Kind, pub base_url: Option<String>, pub models: Vec<String>, pub auth: Option<Auth>,
    pub api: Option<Api>, pub key: Option<String>, pub model: Option<String>, pub context_model: Option<String>,
    pub context: Option<u64>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Codex { pub args: Vec<String>, pub env: Vec<EnvVar>, pub api_key: Option<String> }
#[derive(Debug, PartialEq, Eq)]
pub struct Grok { pub toml: String, pub session: String, pub env: Vec<EnvVar> }

// ---------------------------------------------------------------- copied from bench/l3/browseraddr (JS trim, units)
fn space_at(t: &[u8], k: usize, hi: usize) -> usize {
    let c = t[k];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if c == 0xC2 && k + 1 < hi && t[k + 1] == 0xA0 { return 2; }
    if k + 2 < hi {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        { return 3; }
    }
    0
}

fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (c >= 9 && c <= 13) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 0xC2 && c == 0xA0 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 0xE1 && d == 0x9A && c == 0x80)
            || (a == 0xE2 && d == 0x80 && ((c >= 0x80 && c <= 0x8A) || c == 0xA8 || c == 0xA9 || c == 0xAF))
            || (a == 0xE2 && d == 0x81 && c == 0x9F)
            || (a == 0xE3 && d == 0x80 && c == 0x80)
            || (a == 0xEF && d == 0xBB && c == 0xBF)
        { return 3; }
    }
    0
}

fn trim_start(t: &[u8]) -> usize {
    let n = t.len();
    let mut lo = 0;
    while lo < n {
        let s = space_at(t, lo, n);
        if s == 0 { break; }
        lo += s;
    }
    lo
}

fn trim_end(t: &[u8], lo: usize) -> usize {
    let mut hi = t.len();
    while hi > lo {
        let s = space_before(t, lo, hi);
        if s == 0 { break; }
        hi -= s;
    }
    hi
}

/// UTF-16 units of t[lo..hi) counted from the bytes once; true when they pass `limit`.
fn units_over(t: &[u8], lo: usize, hi: usize, limit: usize) -> bool {
    let mut units = 0;
    let mut k = lo;
    while k < hi {
        let b = t[k];
        if b < 128 || b >= 192 { units += 1; }
        if b >= 240 { units += 1; }
        if units > limit { return true; }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- copied from bench/l3/codecomp (PROVIDER_MODEL_NAME)
fn model_byte(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122)
        || c == 46 || c == 95 || c == 58 || c == 47 || c == 91 || c == 93 || c == 45
}

fn model_name_ok(model: &str) -> bool {
    let b = model.as_bytes();
    let n = b.len();
    if n < 1 || n > 128 { return false; }
    let c = b[0];
    if !((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122)) { return false; }
    let mut k = 1;
    while k < n {
        if !model_byte(b[k]) { return false; }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- copied from bench/l3/localctx (formulas only)
fn min(a: i64, b: i64) -> i64 { if a < b { return a; } return b; }
fn max(a: i64, b: i64) -> i64 { if a > b { return a; } return b; }
fn local_compact(context: i64) -> i64 { return context * 13 / 20; }
fn local_output(context: i64) -> i64 { return min(32000, max(256, context / 8)); }
fn light_context(context: i64) -> bool { return local_compact(context) - 21000 < 8000; }
fn tool_burst(context: i64) -> i64 { return max(2000, min(25000, context / 8)); }
fn light_compact_at(context: i64) -> i64 { return context - local_output(context) - tool_burst(context); }
fn engine_compact_at(engine: i64, context: i64) -> i64 {
    if light_context(context) { return light_compact_at(context); }
    if engine == 0 { return context - min(local_output(context), 20000) - 13000; }
    return local_compact(context);
}
fn base_load_tokens(context: i64) -> i64 {
    if light_context(context) { return 15000; }
    return 16000;
}
fn context_room(engine: i64, context: i64) -> i64 { return engine_compact_at(engine, context) - base_load_tokens(context); }
fn floor_div(n: i64, d: i64) -> i64 {
    if n < 0 { return -1 - (-1 - n) / d; }
    return n / d;
}
fn compact_percent_of(context: i64) -> i64 {
    if light_context(context) { return floor_div(200 * light_compact_at(context) + context, 2 * context); }
    return 65;
}
fn claude_declared_context(context: i64) -> i64 {
    if light_context(context) { return light_compact_at(context) + min(local_output(context), 20000) + 13000; }
    return -1;
}
fn light_bash_output_chars(context: i64) -> i64 { return tool_burst(context) * 3; }
fn claude_tool_output_tokens(context: i64) -> i64 {
    if light_context(context) { return tool_burst(context); }
    return max(2000, min(25000, floor_div(context_room(0, context), 2)));
}

// ---------------------------------------------------------------- constants as fns

// ---------------------------------------------------------------- addresses
/// normalizeProviderUrl before the host's URL parse: trim, length / character / `?` `#` checks.
pub fn url_pre(raw: &str) -> UrlPre {
    let t = raw.as_bytes();
    let lo = trim_start(t);
    let hi = trim_end(t, lo);
    if lo == hi || units_over(t, lo, hi, 2048) { return UrlPre::Chars; }
    let mut k = lo;
    while k < hi {
        let b = t[k];
        if b <= 32 || b == 127 || (b == 0xC2 && k + 1 < hi && t[k + 1] >= 0x80 && t[k + 1] <= 0x9F) {
            return UrlPre::Chars;
        }
        k += 1;
    }
    k = lo;
    while k < hi {
        if t[k] == 63 || t[k] == 35 { return UrlPre::Rejected; }
        k += 1;
    }
    UrlPre::Parse
}

/// `/\/+$/` cut: the end of `t` without its trailing `/` run.
fn slash_end(s: &str) -> usize {
    let t = s.as_bytes();
    let mut hi = t.len();
    while hi > 0 && t[hi - 1] == 47 { hi -= 1; }
    hi
}

/// normalizeProviderUrl after the host's URL parse.
pub fn url_out(p: &UrlParts) -> UrlOut {
    if !p.parsed { return UrlOut::Shape; }
    if p.protocol != "http:" && p.protocol != "https:" { return UrlOut::Scheme; }
    if p.has_user || p.has_password || p.has_search || p.has_hash { return UrlOut::Rejected; }
    if p.hostname.is_empty() { return UrlOut::NoHost; }
    let hi = slash_end(&p.pathname);
    let mut out = String::with_capacity(p.protocol.len() + p.host.len() + hi + 2);
    out.push_str(&p.protocol);
    out.push_str("//");
    out.push_str(&p.host);
    out.push_str(&p.pathname[..hi]);
    UrlOut::Fine(out)
}

/// normalizeLocalUrl between the two normalizations: the path with trailing `/` cut and one `/v1` cut.
pub fn local_path(pathname: &str) -> String {
    let path = pathname.as_bytes();
    let mut hi = slash_end(pathname);
    if hi >= 3 && path[hi - 3] == 47 && path[hi - 2] == 118 && path[hi - 1] == 49 { hi -= 3; }
    pathname[..hi].to_string()
}

// ---------------------------------------------------------------- models and config
/// normalizeProviderModels on a listed array (the host maps non-string items to "").
pub fn models_verdict(models: &Vec<String>) -> ModelsOut {
    if models.len() > 32 { return ModelsOut::Max; }
    let mut i = 0;
    while i < models.len() {
        if !model_name_ok(&models[i]) { return ModelsOut::Shape; }
        let mut j = 0;
        while j < i {
            if models[j] == models[i] { return ModelsOut::Duplicate(models[i].clone()); }
            j += 1;
        }
        i += 1;
    }
    ModelsOut::Fine
}

/// buildProviderConfig refusals, in the TS check order (address verdict passed by the host).
pub fn build_refusal(engine: Engine, input: &CfgIn) -> Option<Refusal> {
    if !input.is_record { return Some(Refusal::Shape); }
    let kind = match input.kind { None => return Some(Refusal::KindRequired), Some(k) => k };
    if !input.models_ok { return Some(Refusal::Models); }
    if input.needs_key_shape { return Some(Refusal::NeedsKeyShape); }
    if kind == Kind::ApiKey {
        if input.base_given || input.auth_set || input.api_set || input.models_n > 0 { return Some(Refusal::ApiKeyNoAddress); }
        return None;
    }
    if (kind == Kind::Custom || input.base_given) && input.address_bad { return Some(Refusal::Address); }
    if input.auth_set && !(engine == Engine::Claude && kind == Kind::Custom && input.auth.is_some()) {
        return Some(Refusal::AuthOnlyClaude);
    }
    if input.api_set && !(engine == Engine::Grok && kind == Kind::Custom && input.api.is_some()) {
        return Some(Refusal::ApiOnlyGrok);
    }
    None
}

/// buildProviderConfig result (call only when `build_refusal` is None). Models stay the host's checked list.
pub fn build_head(engine: Engine, input: &CfgIn) -> Head {
    let kind = input.kind.unwrap_or(Kind::ApiKey);
    if kind == Kind::ApiKey {
        return Head { kind, base_url: None, needs_key: true, auth: None, api: None };
    }
    let base = match &input.base_url { Some(b) => b.clone(), None => "http://localhost:11434".to_string() };
    let mut auth = None;
    let mut api = None;
    if engine == Engine::Claude && kind == Kind::Custom {
        auth = Some(if input.auth == Some(Auth::XApiKey) { Auth::XApiKey } else { Auth::Bearer });
    }
    if engine == Engine::Grok && kind == Kind::Custom { api = Some(input.api.unwrap_or(Api::ChatCompletions)); }
    Head { kind, base_url: Some(base), needs_key: kind == Kind::Custom && input.needs_key, auth, api }
}

/// readProviderConfig for a stored provider (the host handles `undefined`); `stored` is the stored needsKey boolean.
pub fn read_head(engine: Engine, input: &CfgIn, stored: Option<bool>) -> Option<Head> {
    if build_refusal(engine, input).is_some() { return None; }
    let s = stored?;
    let mut head = build_head(engine, input);
    if (head.kind == Kind::ApiKey && !s) || (head.kind == Kind::Local && s) { return None; }
    head.needs_key = s;
    Some(head)
}

// ---------------------------------------------------------------- host and kind text, model ids
/// providerHost: the parsed host, else the stored address (or "").
pub fn provider_host(c: &Config, parsed: &Option<String>) -> String {
    match parsed {
        Some(h) => h.clone(),
        None => match &c.base_url { Some(b) => b.clone(), None => String::new() },
    }
}

/// providerKindText.
pub fn kind_text(c: &Config, host: &str) -> String {
    if c.kind == Kind::ApiKey { return "API 키".to_string(); }
    let mut out = String::with_capacity(host.len() + 40);
    out.push_str(if c.kind == Kind::Custom { "사용자 지정 주소" } else { "이 컴퓨터 모델" });
    out.push_str(" · ");
    out.push_str(host);
    out
}

/// providerModelIds: `ids` are the host's grokModelId of each model name.
pub fn model_ids(grok: bool, c: &Config, ids: &Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if c.kind == Kind::ApiKey { return out; }
    let src: &[String] = if grok { ids } else { &c.models };
    out.reserve(src.len());
    let mut i = 0;
    while i < src.len() {
        out.push(src[i].clone());
        i += 1;
    }
    out
}

/// redactedKeyNamer over the names of one object, in order.
pub fn pick_names(names: &Vec<String>) -> Vec<String> {
    let mut used: HashSet<String> = HashSet::new();
    let mut next_number: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<String> = Vec::with_capacity(names.len());
    let mut i = 0;
    while i < names.len() {
        let key = &names[i];
        let mut name = key.clone();
        if used.contains(&name) {
            let mut n = match next_number.get(key) { Some(v) => *v, None => 2 };
            name = format!("{key} #{n}");
            while used.contains(&name) {
                n += 1;
                name = format!("{key} #{n}");
            }
            next_number.insert(key.clone(), n + 1);
        }
        used.insert(name.clone());
        out.push(name);
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- TOML and engine preparation
fn push_hex4(out: &mut String, code: u32) {
    let mut shift = 12;
    loop {
        let d = (code >> shift) & 15;
        out.push(char::from_digit(d, 16).unwrap());
        if shift == 0 { break; }
        shift -= 4;
    }
}

/// tomlString.
pub fn toml_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        let code = c as u32;
        if c == '"' { out.push_str("\\\""); }
        else if c == '\\' { out.push_str("\\\\"); }
        else if code < 0x20 || code == 0x7f || code == 0x2028 || code == 0x2029 {
            out.push_str("\\u");
            push_hex4(&mut out, code);
        } else { out.push(c); }
    }
    out.push('"');
    out
}

fn env_push(env: &mut Vec<EnvVar>, name: &str, value: &str) {
    env.push(EnvVar { name: name.to_string(), value: value.to_string() });
}

fn text_of(n: i64) -> String { n.to_string() }

/// A key that is set and not empty (`if (key)`).
fn key_text(key: &Option<String>) -> Option<&str> {
    match key { Some(k) if !k.is_empty() => Some(k.as_str()), _ => None }
}

/// The local context that counts (`if (context)`): set and above 0.
fn link_context(link: &Link) -> Option<i64> {
    if link.kind != Kind::Local { return None; }
    match link.context { Some(c) if c > 0 && c <= 281474976710656 => Some(c as i64), _ => None }
}

/// claudeProviderEnv, in the TS object key order.
pub fn claude_env(link: &Link) -> Vec<EnvVar> {
    let mut env: Vec<EnvVar> = Vec::new();
    if link.kind == Kind::ApiKey {
        if let Some(k) = key_text(&link.key) { env_push(&mut env, "ANTHROPIC_API_KEY", k); }
        return env;
    }
    env_push(&mut env, "ANTHROPIC_BASE_URL", match &link.base_url { Some(b) => b, None => "http://localhost:11434" });
    if link.kind == Kind::Local {
        env_push(&mut env, "ANTHROPIC_AUTH_TOKEN", "ollama");
        env_push(&mut env, "ANTHROPIC_API_KEY", "");
    } else if let Some(k) = key_text(&link.key) {
        env_push(&mut env, if link.auth == Some(Auth::XApiKey) { "ANTHROPIC_API_KEY" } else { "ANTHROPIC_AUTH_TOKEN" }, k);
    }
    if let Some(m) = key_text(&link.model) {
        env_push(&mut env, "ANTHROPIC_DEFAULT_HAIKU_MODEL", m);
        env_push(&mut env, "ANTHROPIC_DEFAULT_SONNET_MODEL", m);
        env_push(&mut env, "ANTHROPIC_DEFAULT_OPUS_MODEL", m);
    }
    if let Some(context) = link_context(link) {
        let declared = claude_declared_context(context);
        env_push(&mut env, "CLAUDE_CODE_MAX_CONTEXT_TOKENS", &text_of(if declared >= 0 { declared } else { context }));
        env_push(&mut env, "CLAUDE_CODE_MAX_OUTPUT_TOKENS", &text_of(local_output(context)));
        let tool = text_of(claude_tool_output_tokens(context));
        env_push(&mut env, "MAX_MCP_OUTPUT_TOKENS", &tool);
        env_push(&mut env, "CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS", &tool);
        if declared >= 0 { env_push(&mut env, "BASH_MAX_OUTPUT_LENGTH", &text_of(light_bash_output_chars(context))); }
    }
    env
}

fn arg_push(args: &mut Vec<String>, a: &str) { args.push(a.to_string()); }

/// codexProviderPrepare.
pub fn codex_prepare(link: &Link) -> Codex {
    let mut args: Vec<String> = Vec::new();
    let mut env: Vec<EnvVar> = Vec::new();
    if link.kind == Kind::ApiKey {
        for a in ["-c", "cli_auth_credentials_store=\"ephemeral\"", "-c", "forced_login_method=\"api\"", "-c", "model_provider=\"openai\""] {
            arg_push(&mut args, a);
        }
        return Codex { args, env, api_key: key_text(&link.key).map(|k| k.to_string()) };
    }
    let base: &str = match &link.base_url { Some(b) => b, None => "http://localhost:11434" };
    arg_push(&mut args, "-c");
    arg_push(&mut args, "model_provider=\"lair\"");
    arg_push(&mut args, "-c");
    arg_push(&mut args, &format!("model_providers.lair.name={}", toml_string(&link.name)));
    arg_push(&mut args, "-c");
    let url = if link.kind == Kind::Local { format!("{base}/v1") } else { base.to_string() };
    arg_push(&mut args, &format!("model_providers.lair.base_url={}", toml_string(&url)));
    arg_push(&mut args, "-c");
    arg_push(&mut args, "model_providers.lair.wire_api=\"responses\"");
    if let Some(context) = link_context(link) {
        arg_push(&mut args, "-c");
        arg_push(&mut args, &format!("model_context_window={context}"));
        arg_push(&mut args, "-c");
        arg_push(&mut args, &format!("model_auto_compact_token_limit={}", engine_compact_at(1, context)));
    }
    if link.kind == Kind::Custom {
        if let Some(k) = key_text(&link.key) {
            arg_push(&mut args, "-c");
            arg_push(&mut args, &format!("model_providers.lair.env_key={}", toml_string("LAIR_PROVIDER_KEY")));
            env_push(&mut env, "LAIR_PROVIDER_KEY", k);
        }
    }
    Codex { args, env, api_key: None }
}

fn api_text(api: Api) -> &'static str {
    match api { Api::ChatCompletions => "chat_completions", Api::Responses => "responses", Api::Messages => "messages" }
}

/// grokProviderPrepare: `ids` are the host's grokModelId of each model name.
pub fn grok_prepare(link: &Link, ids: &Vec<String>) -> Grok {
    let mut env: Vec<EnvVar> = Vec::new();
    if link.kind == Kind::ApiKey {
        if let Some(k) = key_text(&link.key) { env_push(&mut env, "XAI_API_KEY", k); }
        return Grok { toml: String::new(), session: String::new(), env };
    }
    let base: &str = match &link.base_url { Some(b) => b, None => "http://localhost:11434" };
    let url = if link.kind == Kind::Local { format!("{base}/v1") } else { base.to_string() };
    let api = if link.kind == Kind::Local { Api::ChatCompletions } else { link.api.unwrap_or(Api::ChatCompletions) };
    let known = link_context(link);
    let context_model: Option<&str> = match &link.context_model {
        Some(m) => Some(m.as_str()),
        None => if link.models.is_empty() { None } else { Some(link.models[0].as_str()) },
    };
    let mut toml = String::new();
    let mut i = 0;
    while i < link.models.len() {
        let name = &link.models[i];
        let context = if Some(name.as_str()) == context_model { known } else { None };
        toml.push_str("\n[model.");
        toml.push_str(&toml_string(&ids[i]));
        toml.push_str("]\nmodel = ");
        toml.push_str(&toml_string(name));
        toml.push_str("\nname = ");
        toml.push_str(&toml_string(name));
        toml.push_str("\nbase_url = ");
        toml.push_str(&toml_string(&url));
        toml.push_str("\napi_backend = ");
        toml.push_str(&toml_string(api_text(api)));
        toml.push_str("\nenv_key = ");
        toml.push_str(&toml_string("LAIR_PROVIDER_KEY"));
        toml.push('\n');
        if let Some(c) = context {
            toml.push_str(&format!("context_window = {c}\nmax_completion_tokens = {}\n", local_output(c)));
        }
        i += 1;
    }
    if !link.models.is_empty() {
        toml.push_str("\n[models]\ndefault = ");
        toml.push_str(&toml_string(&ids[0]));
        toml.push('\n');
    }
    let session = match known {
        Some(c) => format!("auto_compact_threshold_percent = {}\n", compact_percent_of(c)),
        None => String::new(),
    };
    env_push(&mut env, "LAIR_PROVIDER_KEY", match &link.key { Some(k) => k.as_str(), None => "ollama" });
    Grok { toml, session, env }
}

/// providerModelsUrl.
pub fn models_url(claude: bool, c: &Config) -> Option<String> {
    if c.kind == Kind::ApiKey { return None; }
    let base = c.base_url.as_ref()?;
    if base.is_empty() { return None; }
    let root = c.kind == Kind::Local || claude;
    let mut out = String::with_capacity(base.len() + 10);
    out.push_str(base);
    out.push_str(if root { "/v1/models" } else { "/models" });
    Some(out)
}
