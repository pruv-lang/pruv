// LMAP-EC hand Rust: Lair 38275d93 src/backend/browser-tools.ts, the display half (l153-264): `SECRET_NAME`,
// `SECRET_PAIR`, `URL_DEPTH`, the verdict half of `urlForDisplay`, `chars`, `browserResultForDisplay`, `OMITTED_TEXT`,
// `browserDetailI18n`, `browserToolShortName`, the decisions of `browserInputForDisplay`. Written first; root.pruv has the
// same fns in the same order. The regexes are byte scanners with ASCII case folding (`c | 32`); `\s` is the exact JS
// white space set in UTF-8 (`space_len`, copied from LMAP-AZ diagredact / LMAP-CM echoredact). The WHATWG URL parse,
// the JSON walk and the text building stay in the host, which passes codes and borrowed texts.
#![allow(dead_code)]

// ---------------------------------------------------------------- JS white space (`\s`)
// The JS `\s` char starting at `k`: its UTF-8 length, 0 if none. (LMAP-AZ diagredact `space_len`, unchanged.)
fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let (c1, c2) = (b[k + 1], b[k + 2]);
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    0
}

// `\s*` from `k`: the end of the run of JS white space (LMAP-CM echoredact `skip_space`, unchanged)
fn skip_space(b: &[u8], k: usize) -> usize {
    let mut p = k;
    while p < b.len() {
        let s = space_len(b, p);
        if s == 0 {
            break;
        }
        p += s;
    }
    p
}

// ---------------------------------------------------------------- SECRET_NAME / SECRET_PAIR (l153, l155)
// `lit` (lower case ASCII) at `i`, ASCII case folded (`/i` without `u` folds only ASCII)
fn lit_at(b: &[u8], i: usize, lit: &[u8]) -> bool {
    let m = lit.len();
    if i + m > b.len() {
        return false;
    }
    let mut j = 0;
    while j < m {
        if (b[i + j] | 32) != lit[j] {
            return false;
        }
        j += 1;
    }
    true
}

// `token|secret|key|session|auth|password|code|sig` at `i` (each keyword is whole `\w`, so which one does not matter)
fn keyword_at(b: &[u8], i: usize) -> bool {
    let c = b[i] | 32;
    if c == b't' {
        return lit_at(b, i, b"token");
    }
    if c == b's' {
        return lit_at(b, i, b"secret") || lit_at(b, i, b"session") || lit_at(b, i, b"sig");
    }
    if c == b'k' {
        return lit_at(b, i, b"key");
    }
    if c == b'a' {
        return lit_at(b, i, b"auth");
    }
    if c == b'p' {
        return lit_at(b, i, b"password");
    }
    if c == b'c' {
        return lit_at(b, i, b"code");
    }
    false
}

// SECRET_NAME.test(name)
pub fn secret_name(name: &str) -> bool {
    let b = name.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if keyword_at(b, i) {
            return true;
        }
        i += 1;
    }
    false
}

// `[\w.-]`
fn word_dot_dash(c: u8) -> bool {
    (c | 32) >= b'a' && (c | 32) <= b'z' || (c >= b'0' && c <= b'9') || c == b'_' || c == b'.' || c == b'-'
}

// SECRET_PAIR.test(text): a keyword, `[\w.-]*`, `\s*`, then `=` or `:`. The three classes are disjoint, so each step is
// greedy; a keyword that fails skips to the end of its `[\w.-]` run (a later keyword in the run ends there too).
pub fn secret_pair(text: &str) -> bool {
    let b = text.as_bytes();
    let n = b.len();
    let mut i = 0;
    while i < n {
        if keyword_at(b, i) {
            let mut j = i + 1;
            while j < n && word_dot_dash(b[j]) {
                j += 1;
            }
            let k = skip_space(b, j);
            if k < n && (b[k] == b'=' || b[k] == b':') {
                return true;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    false
}

// ---------------------------------------------------------------- urlForDisplay verdicts (l156-179)
// URL_DEPTH
pub fn url_depth() -> i64 {
    return 3;
}

// The frame of urlForDisplay(value, depth): 1 = `***` (depth over URL_DEPTH), 2 = the length text (`new URL` threw:
// parse < 0), else 4 (rebuild) + 8 (hide the user and password) + 16 (hide the fragment).
pub fn url_hide_code(parse: i64, has_user: i64, has_hash: i64, depth: i64) -> i64 {
    if depth > url_depth() {
        return 1;
    }
    if parse < 0 {
        return 2;
    }
    let mut code = 4;
    if has_user != 0 {
        code += 8;
    }
    if has_hash != 0 {
        code += 16;
    }
    code
}

// A query value: 1 = `//` nested address (/^\/\//), 2 = a scheme nested address (/^[a-z][\w+.-]*:\/\//i), 0 = neither
pub fn nested_url_kind(raw: &str) -> i64 {
    let b = raw.as_bytes();
    let n = b.len();
    if n >= 2 && b[0] == b'/' && b[1] == b'/' {
        return 1;
    }
    if n == 0 || (b[0] | 32) < b'a' || (b[0] | 32) > b'z' {
        return 0;
    }
    let mut j = 1;
    while j < n && (word_dot_dash(b[j]) || b[j] == b'+') {
        j += 1;
    }
    if j + 3 <= n && b[j] == b':' && b[j + 1] == b'/' && b[j + 2] == b'/' {
        return 2;
    }
    0
}

// /[^\s/]+:[^\s/]*@/.test(raw): inside one run of `[^\s/]` chars, a `:` after the run's first char and an `@` after it
fn userinfo_like(raw: &str) -> bool {
    let b = raw.as_bytes();
    let n = b.len();
    let mut p = 0;
    let mut run_start = true;
    let mut colon = false;
    while p < n {
        let s = space_len(b, p);
        if s > 0 || b[p] == b'/' {
            run_start = true;
            colon = false;
            p += if s > 0 { s } else { 1 };
        } else {
            if b[p] == b'@' && colon {
                return true;
            }
            if b[p] == b':' && !run_start {
                colon = true;
            }
            run_start = false;
            p += 1;
        }
    }
    false
}

// One query pair (decoded name, raw value) of urlForDisplay: 1 = `***`, 2 = nested `//` address (the host shows
// urlForDisplay(`https:` + raw, depth + 1) without `https:`), 3 = nested scheme address (urlForDisplay(raw, depth + 1)),
// 0 = keep
pub fn query_value_code(name: &str, raw: &str) -> i64 {
    if secret_name(name) {
        return 1;
    }
    let kind = nested_url_kind(raw);
    if kind == 1 {
        return 2;
    }
    if kind == 2 {
        return 3;
    }
    if secret_pair(raw) || userinfo_like(raw) {
        return 1;
    }
    0
}

// ---------------------------------------------------------------- chars (l183), counts
// `1 char` / `N chars`, `1 item` / `N items`: true when the count takes the plural
pub fn plural(count: i64) -> bool {
    count != 1
}

// ---------------------------------------------------------------- browserResultForDisplay (l186-195)
// /(?:^|__|\.)browser_evaluate$/.test(tool)
pub fn is_evaluate(name: &str) -> bool {
    let b = name.as_bytes();
    let n = b.len();
    let lit = b"browser_evaluate";
    if n < 16 || &b[n - 16..] != lit {
        return false;
    }
    let s = n - 16;
    s == 0 || (s >= 2 && b[s - 2] == b'_' && b[s - 1] == b'_') || b[s - 1] == b'.'
}

// `[^\s<>"'`]` at `p`: false on JS white space and the five ASCII stops
fn url_char(b: &[u8], p: usize) -> bool {
    let c = b[p];
    if c == b'<' || c == b'>' || c == b'"' || c == b'\'' || c == b'`' {
        return false;
    }
    space_len(b, p) == 0
}

// `[.,;:!?)\]}]`
fn tail_char(c: u8) -> bool {
    c == b'.' || c == b',' || c == b';' || c == b':' || c == b'!' || c == b'?' || c == b')' || c == b']' || c == b'}'
}

// /https?:\/\/[^\s<>"'`]+/gi over the text: per match the start and the end before its tail /[.,;:!?)\]}]+$/ (the host
// shows urlForDisplay of the span and keeps the tail). Left to right, non-overlapping, the next search from the match end.
pub fn url_spans(text: &str) -> Vec<i64> {
    let b = text.as_bytes();
    let n = b.len();
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i + 7 < n {
        if (b[i] | 32) == b'h' && lit_at(b, i, b"http") {
            let mut q = i + 4;
            if (b[q] | 32) == b's' {
                q += 1;
            }
            if q + 3 < n && b[q] == b':' && b[q + 1] == b'/' && b[q + 2] == b'/' && url_char(b, q + 3) {
                let mut e = q + 4;
                while e < n && url_char(b, e) {
                    e += 1;
                }
                let mut t = e;
                while t > q + 3 && tail_char(b[t - 1]) {
                    t -= 1;
                }
                out.push(i as i64);
                out.push(t as i64);
                i = e;
                continue;
            }
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- OMITTED_TEXT (l197), browserDetailI18n (l200)
// OMITTED_TEXT[lang]: 0 = ko, else en
pub fn omitted_text(lang: i64) -> &'static str {
    if lang == 0 {
        return "값 생략";
    }
    "value omitted"
}

// browserDetailI18n(ko, en) !== undefined (an absent text is ''): both set and different
pub fn detail_i18n(ko: &str, en: &str) -> bool {
    ko.len() > 0 && en.len() > 0 && ko.as_bytes() != en.as_bytes()
}

// ---------------------------------------------------------------- browserToolShortName (l205)
// the byte start of the name after /^(mcp__lair_app__|lair_app__|lair_app\.)/
pub fn short_name(name: &str) -> i64 {
    let b = name.as_bytes();
    if b.starts_with(b"mcp__lair_app__") {
        return 15;
    }
    if b.starts_with(b"lair_app__") {
        return 10;
    }
    if b.starts_with(b"lair_app.") {
        return 9;
    }
    0
}

// ---------------------------------------------------------------- browserInputForDisplay (l213-264)
// `s.length` in UTF-16 units, from the UTF-8 bytes (LMAP-CM echoredact `utf16_units`, unchanged)
pub fn utf16_units(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut u = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c < 128 || c >= 192 {
            u += 1;
        }
        if c >= 240 {
            u += 1;
        }
        i += 1;
    }
    u
}

// `plain`: value.length > 300 ? value.slice(0, 300) + '…' : value -> the byte end of the 300-unit cut, -1 if whole. A cut
// inside a surrogate pair ends before the pair (TS keeps a lone high surrogate: KD-1).
pub fn plain_cut(text: &str) -> i64 {
    let b = text.as_bytes();
    let n = b.len();
    let mut u = 0;
    let mut i = 0;
    while i < n {
        let c = b[i];
        let w = if c >= 240 { 2 } else if c < 128 || c >= 192 { 1 } else { 0 };
        if w > 0 && u + w > 300 {
            return i as i64;
        }
        u += w;
        i += 1;
    }
    -1
}

// item.ref kept when a string of at most 200 units, item.selector at most 300 (drag ends and fill fields)
pub fn ref_kept(text: &str) -> bool {
    utf16_units(text) <= 200
}

pub fn selector_kept(text: &str) -> bool {
    utf16_units(text) <= 300
}

// Field rules (op x key): ops 1 evaluate, 2 drag, 3 type, 4 dialog, 5 fill, 6 open, 7 navigate, 8 run, 0 any other;
// keys 1 expression, 2 from, 3 to, 4 text, 5 value, 6 values, 7 fields, 8 url, 9 steps, 0 any other in the schema, -1 not
// in the schema. Rules: 0 plain, 1 script length, 2 drag entry, 3 text length, 4 values count, 5 fields, 6 url, 7 steps,
// 8 dropped.
pub fn field_rule(op: i64, key: i64) -> i64 {
    if key < 0 {
        return 8;
    }
    if op == 1 && key == 1 {
        return 1;
    }
    if op == 2 && (key == 2 || key == 3) {
        return 2;
    }
    if (op == 3 || op == 4) && key == 4 {
        return 3;
    }
    if op == 5 && key == 5 {
        return 3;
    }
    if op == 5 && key == 6 {
        return 4;
    }
    if op == 5 && key == 7 {
        return 5;
    }
    if key == 8 && (op == 6 || op == 7) {
        return 6;
    }
    if op == 8 && key == 9 {
        return 7;
    }
    0
}

// The shown form of a value under a rule. Value types: 0 string, 1 number, 2 boolean, 3 array, 4 object, 5 other (null).
// Forms: 0 omitted, 1 script length, 2 drag entry, 3 text length, 4 count, 5 fields, 6 url, 7 steps, 8 plain text,
// 9 kept scalar, 10 dropped.
pub fn value_form(rule: i64, vtype: i64) -> i64 {
    if rule == 8 {
        return 10;
    }
    if rule == 2 {
        return 2;
    }
    if rule == 1 || rule == 3 || rule == 6 {
        if vtype != 0 {
            return 0;
        }
        if rule == 1 {
            return 1;
        }
        if rule == 3 {
            return 3;
        }
        return 6;
    }
    if rule == 4 || rule == 5 || rule == 7 {
        if vtype != 3 {
            return 0;
        }
        if rule == 4 {
            return 4;
        }
        if rule == 5 {
            return 5;
        }
        return 7;
    }
    if vtype == 0 {
        return 8;
    }
    if vtype == 1 || vtype == 2 {
        return 9;
    }
    0
}

// The decisions of one browserInputForDisplay call: op -1 (not a browser tool) -> empty (undefined); else the form of
// each field in order, then the dropped count.
pub fn input_forms(op: i64, keys: &[i64], vtypes: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    if op < 0 {
        return out;
    }
    let mut dropped = 0;
    let mut k = 0;
    while k < keys.len() {
        let f = value_form(field_rule(op, keys[k]), vtypes[k]);
        if f == 10 {
            dropped += 1;
        }
        out.push(f);
        k += 1;
    }
    out.push(dropped);
    out
}

// run steps shown: at most 20
pub fn run_step_cap(count: i64) -> i64 {
    if count > 20 {
        return 20;
    }
    count
}

// One run step: 0 = tool omitted (not a string or over 100 units), no args; 1 = tool kept, args shown by recursion (the
// host looks the tool up; an unknown tool shows none); 2 = tool kept, no args (args not an object, or the tool is
// exactly `browser_run`).
pub fn step_tool_code(is_string: bool, tool: &str, args_vtype: i64) -> i64 {
    if !is_string || utf16_units(tool) > 100 {
        return 0;
    }
    if args_vtype != 4 || tool.as_bytes() == b"browser_run" {
        return 2;
    }
    1
}
