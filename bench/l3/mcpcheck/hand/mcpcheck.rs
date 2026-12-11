// LMAP-AEB hand Rust: Lair fc7754176, the field checks in mcp-field-rules.ts and
// the secret keys, slug, verdict and table names in mcp-registry.ts.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FieldKind { Env, Header }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OAuthPart { Token, Client, ClientSecret }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SlugProblem { Format, DoubleUnderscore, EdgeUnderscore, Reserved }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FieldProblem { BadHeaderName, ForbiddenHeader, BadEnvName }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Policy { Allow, Ask, Deny }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Verdict { Allow, Ask, AskWrite, Deny, Hidden }
pub struct ToolRule { pub policy: Policy, pub fingerprint: Option<String> }
pub struct McpField { pub name: String, pub secret: bool }
pub struct Span { pub s: usize, pub e: usize }

// ---------------------------------------------------------------- mcp-field-rules.ts
pub fn env_name(name: &str) -> bool {
    let b = name.as_bytes();
    if b.is_empty() || b.len() > 64 {
        return false;
    }
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        let word = (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95;
        if !(word || (k > 0 && c >= 48 && c <= 57)) {
            return false;
        }
        k += 1;
    }
    return true;
}

// [!#$%&'*+.^_`|~0-9A-Za-z-]
pub fn is_tchar(c: u8) -> bool {
    return (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 33 || (c >= 35 && c <= 39)
        || c == 42 || c == 43 || c == 45 || c == 46 || c == 94 || c == 95 || c == 96 || c == 124 || c == 126;
}

pub fn header_name(name: &str) -> bool {
    let b = name.as_bytes();
    if b.is_empty() || b.len() > 128 {
        return false;
    }
    let mut k = 0;
    while k < b.len() {
        if !is_tchar(b[k]) {
            return false;
        }
        k += 1;
    }
    return true;
}

// ASCII A..Z -> a..z
fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    return c;
}

// a.toLowerCase() === lit for a lowercase ASCII literal
fn eq_fold(a: &str, lit: &str) -> bool {
    let (x, y) = (a.as_bytes(), lit.as_bytes());
    if x.len() != y.len() {
        return false;
    }
    let mut k = 0;
    while k < x.len() {
        if lower(x[k]) != y[k] {
            return false;
        }
        k += 1;
    }
    return true;
}

// FORBIDDEN_HEADERS.has(name.toLowerCase()). No non-ASCII letter lowers into one of these six names (README), so the
// ASCII fold is exact for every input.
pub fn forbidden_header(name: &str) -> bool {
    return eq_fold(name, "host") || eq_fold(name, "content-length") || eq_fold(name, "content-type") || eq_fold(name, "accept")
        || eq_fold(name, "mcp-session-id") || eq_fold(name, "mcp-protocol-version");
}

// ---------------------------------------------------------------- secret keys
// Format the name of an env or header secret.
pub fn mcp_secret_key(server_id: &str, kind: FieldKind, name: &str) -> String {
    let mut out = String::with_capacity(server_id.len() + name.len() + 8);
    out.push_str(server_id);
    if kind == FieldKind::Env {
        out.push_str("/env/");
    } else {
        out.push_str("/header/");
    }
    out.push_str(name);
    return out;
}

// Format the name of an OAuth secret.
pub fn mcp_oauth_secret_key(server_id: &str, part: OAuthPart) -> String {
    let mut out = String::with_capacity(server_id.len() + 20);
    out.push_str(server_id);
    out.push_str("/oauth/");
    if part == OAuthPart::Token {
        out.push_str("token");
    } else if part == OAuthPart::Client {
        out.push_str("client");
    } else {
        out.push_str("client-secret");
    }
    return out;
}

// The secret env keys in order, then the secret header keys.
pub fn mcp_secret_keys_of(server_id: &str, env: &[McpField], headers: &[McpField]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < env.len() {
        let field = &env[k];
        if field.secret && field.name.len() <= 1073741824 {
            out.push(mcp_secret_key(server_id, FieldKind::Env, &field.name));
        }
        k += 1;
    }
    let mut j = 0;
    while j < headers.len() {
        let field = &headers[j];
        if field.secret && field.name.len() <= 1073741824 {
            out.push(mcp_secret_key(server_id, FieldKind::Header, &field.name));
        }
        j += 1;
    }
    return out;
}

// ---------------------------------------------------------------- slugProblem
// [a-z0-9_]
pub fn is_slug_byte(c: u8) -> bool {
    return (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95;
}

pub fn slug_problem(slug: &str) -> Option<SlugProblem> {
    let b = slug.as_bytes();
    if b.is_empty() || b.len() > 24 {
        return Some(SlugProblem::Format);
    }
    let mut k = 0;
    while k < b.len() {
        if !is_slug_byte(b[k]) {
            return Some(SlugProblem::Format);
        }
        k += 1;
    }
    let mut j = 1;
    while j < b.len() {
        if b[j] == 95 && b[j - 1] == 95 {
            return Some(SlugProblem::DoubleUnderscore);
        }
        j += 1;
    }
    if b[0] == 95 || b[b.len() - 1] == 95 {
        return Some(SlugProblem::EdgeUnderscore);
    }
    if slug == "app" {
        return Some(SlugProblem::Reserved);
    }
    return None;
}

// ---------------------------------------------------------------- fieldNameProblem
// s.slice(0, limit) in UTF-16 units; a pair that does not fit whole is left out (KD-3)
fn cut_units(s: &str, limit: usize) -> String {
    let b = s.as_bytes();
    let mut units = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c < 128 || c >= 192 {
            let mut u = 1;
            if c >= 240 {
                u = 2;
            }
            if units + u > limit {
                return s[..k].to_string();
            }
            units += u;
        }
        k += 1;
    }
    return s.to_string();
}

pub fn field_name_problem(name: &str, kind: FieldKind) -> Option<FieldProblem> {
    if kind == FieldKind::Header {
        if !header_name(name) {
            return Some(FieldProblem::BadHeaderName);
        }
        if forbidden_header(name) {
            return Some(FieldProblem::ForbiddenHeader);
        }
        return None;
    }
    if env_name(name) {
        return None;
    }
    return Some(FieldProblem::BadEnvName);
}

pub fn field_name_shown(name: &str, kind: FieldKind) -> Option<String> {
    match field_name_problem(name, kind) {
        Some(problem) => {
            if problem == FieldProblem::ForbiddenHeader {
                return Some(name.to_string());
            }
            return Some(cut_units(name, 40));
        }
        None => return None,
    }
}

// ---------------------------------------------------------------- labelSlug (the deterministic part)
// [a-z0-9]
fn is_alnum(c: u8) -> bool {
    return (c >= 97 && c <= 122) || (c >= 48 && c <= 57);
}

// label.toLowerCase() (ASCII, KD-2), runs of [^a-z0-9_] and `_` -> one `_`, edges trimmed, slice(0, 24), trailing `_`
// trimmed, in one pass: a separator is written only between two kept runs and only when a byte can follow it within
// 24. None lets the host draw a random fallback.
pub fn label_slug_base(label: &str) -> Option<String> {
    let b = label.as_bytes();
    let mut out = String::with_capacity(24);
    let mut sep = false;
    let mut k = 0;
    while k < b.len() && out.len() < 24 {
        let c = lower(b[k]);
        if is_alnum(c) {
            if sep && !out.is_empty() {
                if out.len() >= 23 {
                    break;
                }
                out.push('_');
            }
            out.push(c as char);
            sep = false;
        } else {
            sep = true;
        }
        k += 1;
    }
    if out.is_empty() {
        return None;
    }
    match slug_problem(&out) {
        Some(_) => return None,
        None => return Some(out),
    }
}

// ---------------------------------------------------------------- judgeMcpTool (the pure verdict)
pub fn tool_verdict(name: &str, rule: &Option<ToolRule>, fp: &str, default_policy: Policy,
                    confirm_writes: bool, read_only: bool) -> Verdict {
    if name.is_empty() {
        return Verdict::Hidden;
    }
    let mut policy = default_policy;
    match rule {
        Some(r) => {
            if r.policy == Policy::Deny {
                return Verdict::Deny;
            }
            if r.policy == Policy::Allow {
                match &r.fingerprint {
                    Some(f) => {
                        if f == fp {
                            return Verdict::Allow;
                        }
                    }
                    None => {}
                }
            }
            policy = Policy::Ask;
        }
        None => {
            if default_policy == Policy::Deny {
                return Verdict::Hidden;
            }
        }
    }
    if confirm_writes && !read_only {
        return Verdict::AskWrite;
    }
    if policy == Policy::Allow {
        return Verdict::Allow;
    }
    return Verdict::Ask;
}

pub fn tool_changed(name: &str, rule: &Option<ToolRule>, fp: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    match rule {
        Some(r) => {
            if r.policy != Policy::Allow {
                return false;
            }
            match &r.fingerprint {
                Some(f) => return f != fp,
                None => return true,
            }
        }
        None => return false,
    }
}

// ---------------------------------------------------------------- codexTableNames
// the ASCII part of the JS `\s` set (KD-1)
fn is_space(c: u8) -> bool {
    return c == 32 || (c >= 9 && c <= 13);
}

// [A-Za-z0-9_-]
fn is_name_byte(c: u8) -> bool {
    return (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95 || c == 45;
}

// t[at..] starts with lit (inside hi)
fn starts_at(t: &str, at: usize, hi: usize, lit: &str) -> bool {
    let (x, y) = (t.as_bytes(), lit.as_bytes());
    if hi - at < y.len() {
        return false;
    }
    let mut k = 0;
    while k < y.len() {
        if x[at + k] != y[k] {
            return false;
        }
        k += 1;
    }
    return true;
}

// Read the table name span from a single line, including quoted names.
fn name_span(t: &str, lo: usize, hi: usize) -> Option<Span> {
    let b = t.as_bytes();
    let mut k = lo;
    while k < hi && is_space(b[k]) {
        k += 1;
    }
    if !starts_at(t, k, hi, "[mcp_servers.") {
        return None;
    }
    k += 13;
    if k >= hi {
        return None;
    }
    let q = b[k];
    let mut s = k;
    let mut e = k;
    if q == 34 || q == 39 {
        s = k + 1;
        let mut j = s;
        while j < hi && b[j] != q {
            j += 1;
        }
        if j == hi || j == s {
            return None;
        }
        e = j;
        k = j + 1;
    } else {
        while k < hi && is_name_byte(b[k]) {
            k += 1;
        }
        if k == s {
            return None;
        }
        e = k;
    }
    if k < hi && b[k] == 46 {
        while k < hi && b[k] != 93 {
            k += 1;
        }
    }
    if k >= hi || b[k] != 93 {
        return None;
    }
    k += 1;
    while k < hi && is_space(b[k]) {
        k += 1;
    }
    if k < hi {
        if b[k] != 35 {
            return None;
        }
        k += 1;
        while k < hi {
            if b[k] == 13 || (b[k] == 0xE2 && k + 2 < hi && b[k + 1] == 0x80 && (b[k + 2] == 0xA8 || b[k + 2] == 0xA9)) {
                return None;
            }
            k += 1;
        }
    }
    return Some(Span { s, e });
}

// list.includes(s) (the Set as Vec + linear find, LMAPBB-G1)
fn includes(list: &[String], s: &str) -> bool {
    let mut k = 0;
    while k < list.len() {
        if list[k] == s {
            return true;
        }
        k += 1;
    }
    return false;
}

// text.split(/\r?\n/) (a CR right before an LF ends the line too), the table head of each line, first-seen names
pub fn codex_table_names(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let n = b.len();
    let mut names: Vec<String> = Vec::new();
    let mut start = 0;
    while start <= n {
        let mut end = start;
        while end < n && b[end] != 10 {
            end += 1;
        }
        let mut hi = end;
        if end < n && hi > start && b[hi - 1] == 13 {
            hi -= 1;
        }
        match name_span(text, start, hi) {
            Some(sp) => {
                let name = &text[sp.s..sp.e];
                if !includes(&names, name) {
                    names.push(name.to_string());
                }
            }
            None => {}
        }
        start = end + 1;
    }
    return names;
}
