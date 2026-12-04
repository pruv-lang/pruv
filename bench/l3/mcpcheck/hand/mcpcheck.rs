// LMAP-BE hand Rust (written first): Lair 7afd7290 src/shared/mcp-field-rules.ts (ENV_NAME, HEADER_NAME,
// FORBIDDEN_HEADERS as fns, LMAPAL-G2) and src/backend/mcp-registry.ts (mcpSecretKey, mcpOAuthSecretKey,
// mcpSecretKeysOf, slugProblem, fieldNameProblem, the deterministic part of labelSlug, the pure verdict of
// judgeMcpTool, codexTableNames). Text is UTF-8 (`&str`); JS `slice` counts UTF-16 units and is counted by hand.
// `toLowerCase()` / `\s` are ASCII here (README KD-1 / KD-2); a surrogate pair a `slice` would cut is left out (KD-3).
// Codes: secret kind env 0 / header 1; OAuth part token 0 / client 1 / client-secret 2; slug problem ok 0 / format 1 /
// double underscore 2 / edge underscore 3 / reserved 4; field problem ok 0 / bad header name 1 / forbidden header 2 /
// bad env name 3; policy allow 0 / ask 1 / deny 2; verdict allow 0 / ask 1 / deny 2 / hidden 3 / ask with
// writeConfirm 4. Server records come as per-field params (LMAPAM-P1). README.md has the rows.
#![allow(dead_code)]

// ---------------------------------------------------------------- mcp-field-rules.ts
// ENV_NAME.test(name): /^[A-Za-z_][A-Za-z0-9_]{0,63}$/
pub fn env_name(name: &str) -> bool {
    let b = name.as_bytes();
    if b.is_empty() || b.len() > 64 {
        return false;
    }
    let mut k = 0;
    while k < b.len() {
        let c = b[k] as i64;
        let word = (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95;
        if !(word || (k > 0 && c >= 48 && c <= 57)) {
            return false;
        }
        k += 1;
    }
    true
}

// [!#$%&'*+.^_`|~0-9A-Za-z-]
pub fn is_tchar(c: i64) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 33 || (c >= 35 && c <= 39)
        || c == 42 || c == 43 || c == 45 || c == 46 || c == 94 || c == 95 || c == 96 || c == 124 || c == 126
}

// HEADER_NAME.test(name): /^[!#$%&'*+.^_`|~0-9A-Za-z-]{1,128}$/
pub fn header_name(name: &str) -> bool {
    let b = name.as_bytes();
    if b.is_empty() || b.len() > 128 {
        return false;
    }
    let mut k = 0;
    while k < b.len() {
        if !is_tchar(b[k] as i64) {
            return false;
        }
        k += 1;
    }
    true
}

// ASCII A..Z -> a..z
fn lower(c: i64) -> i64 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

// a.toLowerCase() === lit for a lowercase ASCII literal
fn eq_fold(a: &str, lit: &str) -> bool {
    let (x, y) = (a.as_bytes(), lit.as_bytes());
    if x.len() != y.len() {
        return false;
    }
    let mut k = 0;
    while k < x.len() {
        if lower(x[k] as i64) != y[k] as i64 {
            return false;
        }
        k += 1;
    }
    true
}

// FORBIDDEN_HEADERS.has(name.toLowerCase()). No non-ASCII letter lowers into one of these six names (README), so the
// ASCII fold is exact for every input.
pub fn forbidden_header(name: &str) -> bool {
    eq_fold(name, "host") || eq_fold(name, "content-length") || eq_fold(name, "content-type") || eq_fold(name, "accept")
        || eq_fold(name, "mcp-session-id") || eq_fold(name, "mcp-protocol-version")
}

// ---------------------------------------------------------------- secret keys
// `${serverId}/${kind}/${name}`, kind env 0 / header 1
pub fn mcp_secret_key(server_id: &str, kind: i64, name: &str) -> String {
    let mut out = String::with_capacity(server_id.len() + name.len() + 8);
    out.push_str(server_id);
    if kind == 0 {
        out.push_str("/env/");
    } else {
        out.push_str("/header/");
    }
    out.push_str(name);
    out
}

// `${serverId}/oauth/${part}`, part token 0 / client 1 / client-secret 2
pub fn mcp_oauth_secret_key(server_id: &str, part: i64) -> String {
    let mut out = String::with_capacity(server_id.len() + 20);
    out.push_str(server_id);
    out.push_str("/oauth/");
    if part == 0 {
        out.push_str("token");
    } else if part == 1 {
        out.push_str("client");
    } else {
        out.push_str("client-secret");
    }
    out
}

// the secret env keys in order, then the secret header keys (McpField lists as per-field columns, LMAPAM-P1)
pub fn mcp_secret_keys_of(server_id: &str, env_names: &[String], env_secret: &[bool], header_names: &[String],
                          header_secret: &[bool]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k < env_names.len() {
        if env_secret[k] && env_names[k].len() <= 1073741824 {
            out.push(mcp_secret_key(server_id, 0, &env_names[k]));
        }
        k += 1;
    }
    let mut j = 0;
    while j < header_names.len() {
        if header_secret[j] && header_names[j].len() <= 1073741824 {
            out.push(mcp_secret_key(server_id, 1, &header_names[j]));
        }
        j += 1;
    }
    out
}

// ---------------------------------------------------------------- slugProblem
// [a-z0-9_]
pub fn is_slug_byte(c: i64) -> bool {
    (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95
}

// SLUG = /^[a-z0-9_]{1,24}$/, then `__`, an edge `_`, the reserved `app`
pub fn slug_problem(slug: &str) -> i64 {
    let b = slug.as_bytes();
    if b.is_empty() || b.len() > 24 {
        return 1;
    }
    let mut k = 0;
    while k < b.len() {
        if !is_slug_byte(b[k] as i64) {
            return 1;
        }
        k += 1;
    }
    let mut j = 1;
    while j < b.len() {
        if b[j] == 95 && b[j - 1] == 95 {
            return 2;
        }
        j += 1;
    }
    if b[0] == 95 || b[b.len() - 1] == 95 {
        return 3;
    }
    if slug == "app" {
        return 4;
    }
    0
}

// ---------------------------------------------------------------- fieldNameProblem
// s.slice(0, limit) in UTF-16 units; a pair that does not fit whole is left out (KD-3)
fn cut_units(s: &str, limit: i64) -> String {
    let b = s.as_bytes();
    let mut units = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k] as i64;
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
    s.to_string()
}

// the problem code: ok 0, header name bad 1, forbidden header 2, env name bad 3
pub fn field_name_problem(name: &str, header: bool) -> i64 {
    if header {
        if !header_name(name) {
            return 1;
        }
        if forbidden_header(name) {
            return 2;
        }
        return 0;
    }
    if env_name(name) {
        return 0;
    }
    3
}

// the name the problem shows: `name.slice(0, 40)` for a bad name, the whole name for a forbidden header, '' when ok
pub fn field_name_shown(name: &str, header: bool) -> String {
    let code = field_name_problem(name, header);
    if code == 1 || code == 3 {
        return cut_units(name, 40);
    }
    if code == 2 {
        return name.to_string();
    }
    String::new()
}

// ---------------------------------------------------------------- labelSlug (the deterministic part)
// [a-z0-9]
fn is_alnum(c: i64) -> bool {
    (c >= 97 && c <= 122) || (c >= 48 && c <= 57)
}

// label.toLowerCase() (ASCII, KD-2), runs of [^a-z0-9_] and `_` -> one `_`, edges trimmed, slice(0, 24), trailing `_`
// trimmed, in one pass: a separator is written only between two kept runs and only when a byte can follow it within
// 24. '' when the base is empty or fails slugProblem (the host then draws `s<hex>`).
pub fn label_slug_base(label: &str) -> String {
    let b = label.as_bytes();
    let mut out = String::with_capacity(24);
    let mut sep = false;
    let mut k = 0;
    while k < b.len() && out.len() < 24 {
        let c = lower(b[k] as i64);
        if is_alnum(c) {
            if sep && !out.is_empty() {
                if out.len() >= 23 {
                    break;
                }
                out.push('_');
            }
            out.push(c as u8 as char);
            sep = false;
        } else {
            sep = true;
        }
        k += 1;
    }
    if out.is_empty() || slug_problem(&out) != 0 {
        return String::new();
    }
    out
}

// ---------------------------------------------------------------- judgeMcpTool (the pure verdict)
// name: `typeof toolRaw.name === 'string' ? toolRaw.name : ''`; the rule: has_rule (own property), its policy code and
// fingerprint ('' for none: `fp` is toolFingerprint's 16 hex digits, never ''); annotations: has_annotations
// (`record(toolRaw.annotations)`) and read_only_hint (`readOnlyHint === true`)
pub fn tool_verdict(name: &str, has_rule: bool, rule_policy: i64, rule_fp: &str, fp: &str, default_policy: i64,
                    confirm_writes: bool, has_annotations: bool, read_only_hint: bool) -> i64 {
    if name.is_empty() {
        return 3;
    }
    let allow = has_rule && rule_policy == 0;
    if !allow && default_policy == 2 {
        return 3;
    }
    if has_rule && rule_policy == 2 {
        return 2;
    }
    if allow && rule_fp == fp {
        return 0;
    }
    if confirm_writes && !(has_annotations && read_only_hint) {
        return 4;
    }
    if allow {
        return 1;
    }
    if has_rule {
        return 1;
    }
    default_policy
}

// the `changed: true` entry: an allow rule whose fingerprint no longer matches (both `ask` returns that carry it)
pub fn tool_changed(name: &str, has_rule: bool, rule_policy: i64, rule_fp: &str, fp: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    has_rule && rule_policy == 0 && rule_fp != fp
}

// ---------------------------------------------------------------- codexTableNames
// the ASCII part of the JS `\s` set (KD-1)
fn is_space(c: i64) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// [A-Za-z0-9_-]
fn is_name_byte(c: i64) -> bool {
    (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95 || c == 45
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
    true
}

pub struct Span {
    pub s: i64,
    pub e: i64,
}

// /^\s*\[mcp_servers\.(?:"([^"]+)"|'([^']+)'|([A-Za-z0-9_-]+))(?:\.[^\]]*)?\]\s*(?:#.*)?$/ on t[lo..hi]: the name
// group's span, or s = -1. Each part is deterministic (README port notes), so one forward pass. `.` stops at the
// line terminators CR, U+2028, U+2029 (no LF inside a line).
fn name_span(t: &str, lo: usize, hi: usize) -> Span {
    let b = t.as_bytes();
    let none = Span { s: -1, e: -1 };
    let mut k = lo;
    while k < hi && is_space(b[k] as i64) {
        k += 1;
    }
    if !starts_at(t, k, hi, "[mcp_servers.") {
        return none;
    }
    k += 13;
    if k >= hi {
        return none;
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
            return none;
        }
        e = j;
        k = j + 1;
    } else {
        while k < hi && is_name_byte(b[k] as i64) {
            k += 1;
        }
        if k == s {
            return none;
        }
        e = k;
    }
    if k < hi && b[k] == 46 {
        while k < hi && b[k] != 93 {
            k += 1;
        }
    }
    if k >= hi || b[k] != 93 {
        return none;
    }
    k += 1;
    while k < hi && is_space(b[k] as i64) {
        k += 1;
    }
    if k < hi {
        if b[k] != 35 {
            return none;
        }
        k += 1;
        while k < hi {
            if b[k] == 13 || (b[k] == 0xE2 && k + 2 < hi && b[k + 1] == 0x80 && (b[k + 2] == 0xA8 || b[k + 2] == 0xA9)) {
                return none;
            }
            k += 1;
        }
    }
    Span { s: s as i64, e: e as i64 }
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
    false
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
        let sp = name_span(text, start, hi);
        if sp.s >= 0 {
            let name = &text[sp.s as usize..sp.e as usize];
            if !includes(&names, name) {
                names.push(name.to_string());
            }
        }
        start = end + 1;
    }
    names
}
