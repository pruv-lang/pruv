// LMAP-XE: Lair dc75b4738 src/remote/phone-chat-more.ts, the pure result mappings of listCommandAllows (55-65),
// multiSendTargets (189-196) and listSessionMcp (224-231), with src/logic/session-mcp-servers.ts and isRetiredEngine.
// Hand Rust (written first), root.pruv has the same types, fns and loops. See README.md for what is copied from where.
#![allow(dead_code)]
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy)]
pub enum Tool { Bash, Powershell, Exec }
#[derive(Clone, Copy)]
pub enum Origin { Local, Device }
pub struct Allow { pub id: String, pub engine: Engine, pub tool: Tool, pub command: String, pub cwd: String, pub at: String, pub from: Option<Origin> }
// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)`.
pub enum ArgVal { Str(String), Num(String), Other }
pub struct WireArg { pub name: String, pub value: ArgVal }
// `args` would be `Option<Vec<WireArg>>`; a flag + Vec as root.pruv (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }
// `ok: true` rows read only `session_id` (`paths` is never written).
pub struct SendRes { pub session_id: String, pub ok: bool, pub code: Option<String>, pub message: String, pub i18n: Option<WireText> }
#[derive(Clone, Copy)]
pub enum Auth { Absent, SignedIn, SigningIn, Other }
// `engine_on` is `server.engines[engine]` read on the host; `scope_project` is '' when `scope_all`.
pub struct Server { pub id: String, pub label: String, pub enabled: bool, pub engine_on: bool, pub scope_all: bool, pub scope_project: String, pub auth: Auth }
// The server list and the session values `listSessionMcp` reads.
pub struct McpIn {
    pub servers: Vec<Server>, pub off: Vec<String>, pub has_session: bool, pub temporary: bool, pub engine_is_string: bool, pub engine: String,
    pub has_project: bool, pub project: String, pub has_last: bool, pub last_status: String, pub has_mode: bool, pub mode: String,
}

// ---------------------------------------------------------------- scrub (copied from phonesteer)

/// Byte length of a JS white space / line terminator char starting at k, 0 if none.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

/// PATH_START lookbehind: start of text or one of white space, " ' ( : = [ , right before p.
fn behind_ok(t: &[u8], p: usize) -> bool {
    p == 0 || matches!(t[p - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') || space_before(t, 0, p) > 0
}

/// [A-Za-z][A-Za-z0-9+.-]*:// starting at p.
fn scheme_at(t: &[u8], p: usize) -> bool {
    if !t[p].is_ascii_alphabetic() { return false; }
    let mut j = p + 1;
    while j < t.len() && (t[j].is_ascii_alphanumeric() || matches!(t[j], b'+' | b'.' | b'-')) { j += 1; }
    j + 2 < t.len() && &t[j..j + 3] == b"://"
}

/// One of: scheme://, X:/ or X:\, two backslashes, ~/, or / followed by a non-space.
fn path_at(t: &[u8], p: usize) -> bool {
    let c = t[p];
    if c.is_ascii_alphabetic() {
        return scheme_at(t, p) || (p + 2 < t.len() && t[p + 1] == b':' && matches!(t[p + 2], b'/' | b'\\'));
    }
    match c {
        b'\\' => p + 1 < t.len() && t[p + 1] == b'\\',
        b'~' => p + 1 < t.len() && t[p + 1] == b'/',
        b'/' => p + 1 < t.len() && space_at(t, p + 1) == 0,
        _ => false,
    }
}

fn find_start(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    (0..b.len()).find(|&p| behind_ok(b, p) && path_at(b, p))
}

/// Index of the closing char for a path that starts at p inside ( ) with nesting, or inside matching quotes.
fn close_end(t: &str, p: usize, q: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &c) in t.as_bytes().iter().enumerate().skip(p) {
        if q == b')' {
            if c == b'(' { depth += 1; }
            else if c == b')' {
                if depth == 0 { return Some(i); }
                depth -= 1;
            }
        } else if c == q { return Some(i); }
    }
    None
}

/// head = text before p with trailing white space and " ' ( : = [ , removed.
fn head_end(t: &[u8], p: usize) -> usize {
    let mut e = p;
    while e > 0 {
        let sb = space_before(t, 0, e);
        if sb > 0 { e -= sb; }
        else if matches!(t[e - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') { e -= 1; }
        else { return e; }
    }
    e
}

/// scrub: cut paths and addresses out of free text (at most 20 passes).
fn scrub(text: &str) -> String {
    let mut out = text.to_string();
    for _ in 0..20 {
        let Some(p) = find_start(&out) else { return out };
        let q = match p.checked_sub(1).map(|i| out.as_bytes()[i]) {
            Some(b'(') => Some(b')'),
            Some(b @ (b'"' | b'\'')) => Some(b),
            _ => None,
        };
        if let Some(end) = q.and_then(|q| close_end(&out, p, q)) {
            out = format!("{}경로는 그 컴퓨터에서 확인{}", &out[..p], &out[end..]);
            continue;
        }
        let h = head_end(out.as_bytes(), p);
        let sep = if h > 0 { " " } else { "" };
        return format!("{}{sep}(경로·주소는 그 컴퓨터에서 확인해 줘)", &out[..h]);
    }
    out
}

// ---------------------------------------------------------------- JSON writer (copied from phonesteer / phonemore)

fn hex_digit(v: u8) -> char { char::from(b"0123456789abcdef"[usize::from(v)]) }

/// Appends the body of `JSON.stringify(text)`: runs copied whole, `"` `\` and controls escaped.
fn push_escaped(out: &mut String, text: &str) {
    let mut run = 0;
    for (k, &c) in text.as_bytes().iter().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' { continue; }
        out.push_str(&text[run..k]);
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0c => out.push_str("\\f"),
            0x0d => out.push_str("\\r"),
            _ => { out.push_str("\\u00"); out.push(hex_digit(c >> 4)); out.push(hex_digit(c & 15)); }
        }
        run = k + 1;
    }
    out.push_str(&text[run..]);
}

// Output bound: a push that would pass 2^39 bytes is dropped (out of the judged range; root.pruv proves its pushes this way).
const CAP: usize = 1 << 39;

fn lit(out: &mut String, s: &str) {
    if out.len() + s.len() <= CAP { out.push_str(s); }
}

// A JSON string value: quotes and the JSON.stringify body.
fn text_val(out: &mut String, v: &str) {
    if out.len() + 6 * v.len() + 8 <= CAP {
        out.push('"');
        push_escaped(out, v);
        out.push('"');
    }
}

// Decimal digits of a count through a 20-byte stack buffer.
fn uint_val(out: &mut String, n: usize) {
    if out.len() + 20 > CAP { return; }
    let mut buf = [0u8; 20];
    let mut k = buf.len();
    let mut v = n;
    loop {
        k -= 1;
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    out.push_str(std::str::from_utf8(&buf[k..]).unwrap());
}

// put: the key only when the value is there (undefined / null are None).
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
}

// A JSON boolean value.
fn bool_val(out: &mut String, b: bool) {
    lit(out, if b { "true" } else { "false" });
}

// A scrubbed JSON string value; a text past the domain of `scrub` (1e6 bytes) writes "" (out of the judged range).
const SCRUB_CAP: usize = 1_000_000;

fn scrubbed_val(out: &mut String, t: &str) {
    if t.len() <= SCRUB_CAP { text_val(out, &scrub(t)); } else { lit(out, "\"\""); }
}

// Number.isFinite on the host's `String(n)` text.
fn finite(t: &str) -> bool {
    t != "NaN" && t != "Infinity" && t != "-Infinity"
}

// ---------------------------------------------------------------- listCommandAllows (55-65)

fn push_engine(out: &mut String, e: Engine) {
    lit(out, match e {
        Engine::Codex => "codex", Engine::Claude => "claude", Engine::Agy => "agy", Engine::Grok => "grok",
        Engine::Opencode => "opencode", Engine::Kiro => "kiro", Engine::Qwen => "qwen", Engine::Gemini => "gemini",
        Engine::Copilot => "copilot", Engine::Cursor => "cursor",
    });
}

fn push_tool(out: &mut String, t: Tool) {
    lit(out, match t { Tool::Bash => "bash", Tool::Powershell => "powershell", Tool::Exec => "exec" });
}

fn put_origin(out: &mut String, v: Option<Origin>) {
    if let Some(f) = v {
        match f {
            Origin::Local => lit(out, ",\"from\":\"local\""),
            Origin::Device => lit(out, ",\"from\":\"device\""),
        }
    }
}

fn push_allow(out: &mut String, a: &Allow) {
    lit(out, "{\"id\":");
    text_val(out, &a.id);
    lit(out, ",\"engine\":\"");
    push_engine(out, a.engine);
    lit(out, "\",\"tool\":\"");
    push_tool(out, a.tool);
    lit(out, "\",\"command\":");
    text_val(out, &a.command);
    lit(out, ",\"cwd\":");
    text_val(out, &a.cwd);
    lit(out, ",\"at\":");
    text_val(out, &a.at);
    put_origin(out, a.from);
    lit(out, "}");
}

pub fn command_allows_of(items: &Vec<Allow>, total: usize, next_offset: Option<usize>) -> String {
    let mut o = String::with_capacity(1024);
    lit(&mut o, "{\"items\":[");
    for (i, a) in items.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_allow(&mut o, a);
    }
    lit(&mut o, "],\"total\":");
    uint_val(&mut o, total);
    if let Some(n) = next_offset {
        lit(&mut o, ",\"nextOffset\":");
        uint_val(&mut o, n);
    }
    lit(&mut o, "}");
    o
}

// ---------------------------------------------------------------- multiSendTargets (189-196)

// One arg of the failed row; a string goes through `scrub`, a number stays. `JSON.stringify` writes a non-finite
// number as null; `Other` (outside the Lair type) writes null too.
fn push_send_arg(out: &mut String, a: &WireArg) {
    text_val(out, &a.name);
    lit(out, ":");
    match &a.value {
        ArgVal::Str(t) => scrubbed_val(out, t),
        ArgVal::Num(t) => if finite(t) { lit(out, t) } else { lit(out, "null") },
        ArgVal::Other => lit(out, "null"),
    }
}

// `{ key, args? }`: no isWireText filter here (unlike putI18n); `args` is written whenever the object is there.
fn push_send_i18n(out: &mut String, w: &WireText) {
    lit(out, ",\"i18n\":{\"key\":");
    text_val(out, &w.key);
    if w.has_args {
        lit(out, ",\"args\":{");
        for (i, a) in w.args.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_send_arg(out, a);
        }
        lit(out, "}");
    }
    lit(out, "}");
}

fn push_send_res(out: &mut String, r: &SendRes) {
    lit(out, "{\"sessionId\":");
    text_val(out, &r.session_id);
    if r.ok {
        lit(out, ",\"ok\":true}");
        return;
    }
    lit(out, ",\"ok\":false,\"message\":");
    scrubbed_val(out, &r.message);
    put(out, ",\"code\":", &r.code);
    match &r.i18n {
        Some(w) => push_send_i18n(out, w),
        None => {}
    }
    lit(out, "}");
}

pub fn multi_send_of(results: &Vec<SendRes>) -> String {
    let mut o = String::with_capacity(1024);
    lit(&mut o, "{\"results\":[");
    for (i, r) in results.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        push_send_res(&mut o, r);
    }
    lit(&mut o, "]}");
    o
}

// ---------------------------------------------------------------- engines.ts / session-mcp-servers.ts (from mcpusable)

// the RETIRED_ENGINE_IDS position of value, None when not retired (the list is empty today; the walk stays)
#[allow(clippy::while_immutable_condition)]
pub fn retired_index(is_string: bool, value: &str) -> Option<usize> {
    let names: [&str; 1] = ["none"];
    if !is_string {
        return None;
    }
    let mut k: usize = 0;
    while k < 0 {
        if value == names[k] {
            return Some(k);
        }
        k += 1;
    }
    None
}

// engineIdOf: a record without a known engine string is Codex.
pub fn engine_id_of(is_string: bool, value: &str) -> Engine {
    if !is_string { return Engine::Codex; }
    match value {
        "claude" => Engine::Claude, "agy" => Engine::Agy, "grok" => Engine::Grok, "opencode" => Engine::Opencode,
        "kiro" => Engine::Kiro, "qwen" => Engine::Qwen, "gemini" => Engine::Gemini, "copilot" => Engine::Copilot,
        "cursor" => Engine::Cursor, _ => Engine::Codex,
    }
}

fn is_agy(e: Engine) -> bool {
    matches!(e, Engine::Agy)
}

// usableMcpServers: the usable indices in order. `Boolean(projectId)` is has_project and non-empty.
pub fn usable_mcp_servers(servers: &Vec<Server>, engine: Engine, has_project: bool, project: &str) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    if is_agy(engine) {
        return out;
    }
    let with_project = has_project && !project.is_empty();
    for (i, s) in servers.iter().enumerate() {
        if s.enabled && s.engine_on && (s.scope_all || (with_project && s.scope_project == project)) {
            out.push(i);
        }
    }
    out
}

// sessionMcpServersOf
pub fn session_mcp_servers_of(s: &McpIn) -> Vec<usize> {
    if !s.has_session || s.temporary {
        return Vec::new();
    }
    usable_mcp_servers(&s.servers, engine_id_of(s.engine_is_string, &s.engine), s.has_project, &s.project)
}

// sessionMcpLocked
pub fn session_mcp_locked(has_last: bool, status: &str, has_mode: bool, mode: &str) -> bool {
    let replying = has_last && (status == "running" || status == "waiting-approval" || status == "stopping");
    (has_mode && (mode == "research" || mode == "plan")) || replying
}

// ---------------------------------------------------------------- listSessionMcp (224-231)

// `server.auth && state !== 'signed-in' && state !== 'signing-in'`
fn login_required(a: Auth) -> bool {
    matches!(a, Auth::Other)
}

fn push_server(out: &mut String, s: &Server, off: bool) {
    lit(out, "{\"id\":");
    text_val(out, &s.id);
    lit(out, ",\"label\":");
    text_val(out, &s.label);
    lit(out, ",\"off\":");
    bool_val(out, off);
    if login_required(s.auth) { lit(out, ",\"loginRequired\":true"); }
    lit(out, "}");
}

pub fn session_mcp_of(s: &McpIn) -> String {
    let mut off: HashSet<&str> = HashSet::new();
    for id in &s.off {
        off.insert(id);
    }
    let picked = session_mcp_servers_of(s);
    let mut o = String::with_capacity(1024);
    lit(&mut o, "{\"servers\":[");
    for (k, &i) in picked.iter().enumerate() {
        if k > 0 { lit(&mut o, ","); }
        if i < s.servers.len() {
            let is_off = off.contains(s.servers[i].id.as_str());
            push_server(&mut o, &s.servers[i], is_off);
        }
    }
    lit(&mut o, "]");
    if session_mcp_locked(s.has_last, &s.last_status, s.has_mode, &s.mode) { lit(&mut o, ",\"locked\":true"); }
    lit(&mut o, "}");
    o
}
