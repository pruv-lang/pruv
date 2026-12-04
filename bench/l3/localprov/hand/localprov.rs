// LMAP-EK hand Rust: Lair 590e20c4 src/backend/local-providers.ts (`positive`, `normalizeLocalProviderSettings`, the
// decision half of `checkLocalProviders`, `opencodeProviderConfig`, `localModelInfo`), written as a Rust programmer
// would (README "Entries"): the host reads the JSON values, parses URLs (LMAPBE-G1), makes the requests and builds the
// result objects; these fns decide. Same pub fns in the same order as root.pruv.

// `positive(v)`: a safe integer > 0, 0 for undefined (the host passes `Number.isSafeInteger(v)`)
pub fn positive(safe_int: bool, v: i64) -> i64 {
    if safe_int && v > 0 { v } else { 0 }
}

// `LOCAL_PROVIDER_KINDS` (shared/engine-model.ts:29): 0 ollama, 1 lmstudio, 2 llamacpp, -1 not a kind
pub fn kind_code(raw: &str) -> i64 {
    if raw == "ollama" { return 0; }
    if raw == "lmstudio" { return 1; }
    if raw == "llamacpp" { return 2; }
    -1
}

// the list checks of `normalizeLocalProviderSettings`: 0 go on, 1 null, 2 settingsList, 3 max8
pub fn provider_list_code(is_null: bool, is_array: bool, n: i64) -> i64 {
    if is_null { return 1; }
    if !is_array { return 2; }
    if n > 8 { return 3; }
    0
}

fn id_byte(b: u8) -> bool { b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' }

// `/^[a-z0-9-]{1,24}$/.test(id)`
pub fn id_ok(id: &str) -> bool {
    let b = id.as_bytes();
    if b.is_empty() || b.len() > 24 { return false; }
    let mut i = 0;
    while i < b.len() {
        if !id_byte(b[i]) { return false; }
        i += 1;
    }
    true
}

// `url.protocol`: 1 `http:`, 2 `https:`, 0 other
pub fn protocol_code(p: &str) -> i64 {
    if p == "http:" { return 1; }
    if p == "https:" { return 2; }
    0
}

// `['', '/'].includes(url.pathname)`
pub fn path_ok(p: &str) -> bool { p.is_empty() || p == "/" }

// `/^https?:\/\/[^/]*@/i.test(raw)`: the scheme ASCII case-insensitive, then no `/` before an `@`
fn userinfo_at(raw: &str) -> bool {
    let b = raw.as_bytes();
    if b.len() < 7 || (b[0] | 32) != b'h' || (b[1] | 32) != b't' || (b[2] | 32) != b't' || (b[3] | 32) != b'p' {
        return false;
    }
    let mut i = 4;
    if (b[4] | 32) == b's' { i = 5; }
    if i + 3 > b.len() || b[i] != b':' || b[i + 1] != b'/' || b[i + 2] != b'/' { return false; }
    i += 3;
    while i < b.len() {
        if b[i] == b'@' { return true; }
        if b[i] == b'/' { return false; }
        i += 1;
    }
    false
}

// the address rule (addressParts) after the host parse accepted `raw`
pub fn base_url_ok(raw: &str, protocol: i64, parts_empty: bool, path_good: bool) -> bool {
    if protocol != 1 && protocol != 2 { return false; }
    if !parts_empty || !path_good { return false; }
    let b = raw.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'?' || b[i] == b'#' { return false; }
        i += 1;
    }
    !userinfo_at(raw)
}

// the entries of `normalizeLocalProviderSettings` in order: the first refusal as `index * 8 + code` (1 idRule,
// 2 kindEnabled, 3 addressHttp, 4 addressParts), 0 when every entry is kept. Per entry: the id text ("" for a
// non-string), the kind code (-1 for a non-string), 1 when `enabled` is a boolean, 1 when the host parse accepted the
// string `baseUrl`, three URL parts (protocol code, 1 when username / password / search / hash are all empty,
// 1 when the pathname is ok) and the raw `baseUrl` text.
pub fn provider_entries_code(ids: &[String], kinds: &[i64], enabled_bool: &[i64], has_url: &[i64], url_parts: &[i64],
                             raws: &[String]) -> i64 {
    let n = ids.len();
    let mut i = 0;
    while i < n {
        let id = ids[i].as_str();
        if !id_ok(id) || ids[..i].iter().any(|s| s == id) { return i as i64 * 8 + 1; }
        if kinds[i] < 0 || enabled_bool[i] != 1 { return i as i64 * 8 + 2; }
        if has_url[i] != 1 { return i as i64 * 8 + 3; }
        if !base_url_ok(raws[i].as_str(), url_parts[3 * i], url_parts[3 * i + 1] == 1, url_parts[3 * i + 2] == 1) {
            return i as i64 * 8 + 4;
        }
        i += 1;
    }
    0
}

// `lair-${setting.id}/${name}`
pub fn engine_model(id: &str, name: &str) -> String {
    let mut out = String::with_capacity(id.len() + name.len() + 6);
    out.push_str("lair-");
    out.push_str(id);
    out.push('/');
    out.push_str(name);
    out
}

// the model name: ollama `typeof tag.name === 'string' ? tag.name : tag.model`, lmstudio `item.key ?? item.id`,
// llamacpp `item.id` (first only); then a non-string or empty name is skipped. 0 first, 1 second, -1 skip.
pub fn model_name_pick(kind: i64, first_present: bool, first_is_str: bool, first: &str, second_is_str: bool,
                       second: &str) -> i64 {
    let use_first = if kind == 1 { first_present } else { kind == 2 || first_is_str };
    if use_first {
        if first_is_str && !first.is_empty() { return 0; }
        return -1;
    }
    if second_is_str && !second.is_empty() { return 1; }
    -1
}

// `ps.find(item => item.name === name || item.model === name)`: the index, -1 none
pub fn running_index(ps_names: &[String], ps_models: &[String], name: &str) -> i64 {
    let mut i = 0;
    while i < ps_names.len() {
        if ps_names[i] == name || ps_models[i] == name { return i as i64; }
        i += 1;
    }
    -1
}

// `Array.isArray(show.capabilities) ? { tools: show.capabilities.includes('tools') } : {}`: -1 absent, 0, 1
pub fn tools_code(is_array: bool, caps: &[String]) -> i64 {
    if !is_array { return -1; }
    let mut i = 0;
    while i < caps.len() {
        if caps[i] == "tools" { return 1; }
        i += 1;
    }
    0
}

// the v1 -> v0 fallback: an HTTP failure with status 404, 405 or 501 (status <= 0: not an HTTP failure)
pub fn lmstudio_fallback(status: i64) -> bool { status == 404 || status == 405 || status == 501 }

// `item.type === 'embedding' || item.type === 'embeddings'`
pub fn lmstudio_skip(item_type: &str) -> bool { item_type == "embedding" || item_type == "embeddings" }

// `v1 && contexts.length && contexts.every(n => n !== undefined && n === contexts[0]) ? contexts[0] : undefined`
// (the contexts are `positive` results, 0 = undefined); 0 = none
pub fn lmstudio_context(v1: bool, contexts: &[i64]) -> i64 {
    if !v1 || contexts.is_empty() { return 0; }
    let first = contexts[0];
    let mut i = 0;
    while i < contexts.len() {
        if contexts[i] <= 0 || contexts[i] != first { return 0; }
        i += 1;
    }
    first
}

// `context ? 'model' | 'loaded' | 'server' : 'unknown'` by kind: 0 unknown, 1 model, 2 loaded, 3 server
pub fn context_source(kind: i64, context: i64) -> i64 {
    if context <= 0 { return 0; }
    if kind == 0 { return 1; }
    if kind == 1 { return 2; }
    3
}

// the view state: a disabled entry is ok with no requests; a failed one is unreachable (the host's Unreachable)
// or error. 0 ok, 1 unreachable, 2 error
pub fn view_state(enabled: bool, failed: bool, unreachable: bool) -> i64 {
    if !enabled || !failed { return 0; }
    if unreachable { 1 } else { 2 }
}

// `views.filter(v => v.enabled && v.state === 'ok')`: the kept view indices in order
pub fn opencode_views(enabled: &[i64], states: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(enabled.len());
    let mut i = 0;
    while i < enabled.len() {
        if enabled[i] == 1 && states[i] == 0 { out.push(i as i64); }
        i += 1;
    }
    out
}

// `lair-${v.id}`
pub fn provider_key(id: &str) -> String {
    let mut out = String::with_capacity(id.len() + 5);
    out.push_str("lair-");
    out.push_str(id);
    out
}

// `${names[v.kind]} (Lair)`
pub fn provider_name(kind: i64) -> String {
    if kind == 0 { return String::from("Ollama (Lair)"); }
    if kind == 1 { return String::from("LM Studio (Lair)"); }
    String::from("llama.cpp (Lair)")
}

// `${v.baseUrl}/v1`
pub fn opencode_base_url(base: &str) -> String {
    let mut out = String::with_capacity(base.len() + 3);
    out.push_str(base);
    out.push_str("/v1");
    out
}

// `Math.min(16384, Math.floor(m.context / 4))` for a set (positive) context
pub fn opencode_output(context: i64) -> i64 {
    let q = context / 4;
    if q < 16384 { q } else { 16384 }
}

// `localModelInfo`: the first model (views in order, models in order) whose engineModel is the asked one; -1 none
pub fn model_info_index(engine_models: &[String], asked: &str) -> i64 {
    let mut i = 0;
    while i < engine_models.len() {
        if engine_models[i] == asked { return i as i64; }
        i += 1;
    }
    -1
}
