// LMAP-BH hand Rust: Lair 7afd7290 src/backend/engine-source.ts path helpers (`norm`, `inside`, `contains`, `same`,
// `unsetOr`), the npm / Homebrew install roots (`npmRoot`, `brewCask`), `quoteForCommand` and `parseGrokCli`.
// Text is UTF-8; the JS rules that count UTF-16 units give the same answers here because every cut is at an ASCII
// byte. `toLowerCase()` / `trim()` / `\s` are ASCII here (README KD-1 / KD-2); `npmRoot` / `brewCask` slice the
// original at the offset found in the folded text, which is the same offset (README KD-3: the TS shifts after `İ`).
// root.pruv has the same fns in the same order.
#![allow(dead_code)]

// ---------------------------------------------------------------- byte helpers
// the ASCII part of the JS `trim()` / `\s` set (KD-1)
fn is_space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

// ASCII `toLowerCase()` (KD-2)
fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { b + 32 } else { b }
}

// the byte as `lower` sees it: `\` read as `/` (slash) and A-Z folded (fold)
fn key(b: u8, slash: bool, fold: bool) -> u8 {
    if slash && b == 92 {
        return 47;
    }
    if fold { lower(b) } else { b }
}

// `\w` (ASCII in JS without the `u` flag) or `-`
fn is_word(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95 || b == 45
}

fn trim_start(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = lo;
    while k < hi && is_space(t[k]) {
        k += 1;
    }
    k
}

fn trim_end(t: &[u8], lo: usize, hi: usize) -> usize {
    let mut k = hi;
    while k > lo && is_space(t[k - 1]) {
        k -= 1;
    }
    k
}

// `lower.indexOf(needle, from)` over t where `lower` is t seen through `key`; -1 when absent
fn find(t: &[u8], needle: &[u8], from: usize, slash: bool, fold: bool) -> i64 {
    let n = t.len();
    let m = needle.len();
    let mut at = from;
    while at + m <= n {
        let mut q = 0;
        while q < m && key(t[at + q], slash, fold) == needle[q] {
            q += 1;
        }
        if q == m {
            return at as i64;
        }
        at += 1;
    }
    -1
}

// t[a..b] onto out with A-Z folded and, when `slash`, `\` -> `/` (the win half of `norm`; the needle of `contains`)
fn push_slash_lower(mut out: String, t: &str, a: usize, b: usize, slash: bool) -> String {
    let s = t.as_bytes();
    let mut i = a;
    while i < b {
        let mut j = i;
        while j < b && !(slash && s[j] == 92) && !(s[j] >= 65 && s[j] <= 90) {
            j += 1;
        }
        out.push_str(&t[i..j]);
        if j < b {
            out.push(key(s[j], slash, true) as char);
            j += 1;
        }
        i = j;
    }
    out
}

// ---------------------------------------------------------------- path compare
// norm (85): win -> `\` to `/` and lower-cased; a text longer than one char loses its trailing `/` run
pub fn norm(path: &str, win: bool) -> String {
    let mut text = if win {
        push_slash_lower(String::with_capacity(path.len()), path, 0, path.len(), true)
    } else {
        String::from(path)
    };
    if text.len() > 1 {
        let s = text.as_bytes();
        let mut e = s.len();
        while e > 0 && s[e - 1] == 47 {
            e -= 1;
        }
        text.truncate(e);
    }
    text
}

// inside (90): norm(path).startsWith(norm(folder) + '/')
pub fn inside(path: &str, folder: &str, win: bool) -> bool {
    let p = norm(path, win);
    let f = norm(folder, win);
    let (ps, fs) = (p.as_bytes(), f.as_bytes());
    if ps.len() <= fs.len() || ps[fs.len()] != 47 {
        return false;
    }
    let mut q = 0;
    while q < fs.len() && ps[q] == fs[q] {
        q += 1;
    }
    q == fs.len()
}

// contains (94): (norm(path) + '/').toLowerCase() includes piece.toLowerCase() with a `/` on both ends
pub fn contains(path: &str, piece: &str, win: bool) -> bool {
    let mut hay = norm(path, win);
    hay.push('/');
    let p = piece.as_bytes();
    let mut needle = String::with_capacity(p.len() + 2);
    if p.is_empty() || p[0] != 47 {
        needle.push('/');
    }
    needle = push_slash_lower(needle, piece, 0, p.len(), false);
    if needle.as_bytes()[needle.len() - 1] != 47 {
        needle.push('/');
    }
    find(hay.as_bytes(), needle.as_bytes(), 0, false, true) >= 0
}

// same (98)
pub fn same(a: &str, b: &str, win: bool) -> bool {
    norm(a, win) == norm(b, win)
}

// unsetOr (103): value `undefined` and '' are the same after `?.trim()` and `!text`, so a plain str
pub fn unset_or(value: &str, fallback: &str, win: bool) -> bool {
    let v = value.as_bytes();
    let lo = trim_start(v, 0, v.len());
    let hi = trim_end(v, lo, v.len());
    hi == lo || same(&value[lo..hi], fallback, win)
}

// ---------------------------------------------------------------- npm (NPM_PACKAGES 65, npmRoot 118)
// engine codes in NPM_PACKAGES order: 0 claude, 1 codex, 2 grok, 3 opencode, 4 agy, 5 qwen, 6 kiro, 7 gemini,
// 8 copilot, 9 cursor (any other code has no package)
// the codes with a package (NPM_PACKAGES `name` not empty) and those whose package has a scope
fn npm_package(engine: i64) -> bool {
    engine == 0 || engine == 1 || engine == 2 || engine == 3 || engine == 5 || engine == 7 || engine == 8
}

fn npm_scoped(engine: i64) -> bool {
    engine == 0 || engine == 1 || engine == 2 || engine == 5 || engine == 7 || engine == 8
}

// NPM_PACKAGES[engine].scope for a scoped code
fn npm_scope(engine: i64) -> &'static str {
    if engine == 0 {
        return "@anthropic-ai";
    } else if engine == 1 {
        return "@openai";
    } else if engine == 2 {
        return "@xai-official";
    } else if engine == 5 {
        return "@qwen-code";
    } else if engine == 7 {
        return "@google";
    }
    "@github"
}

// NPM_PACKAGES[engine].name for a code with a package
fn npm_name(engine: i64) -> &'static str {
    if engine == 0 {
        return "claude-code";
    } else if engine == 1 {
        return "codex";
    } else if engine == 2 {
        return "grok";
    } else if engine == 3 {
        return "opencode-ai";
    } else if engine == 5 {
        return "qwen-code";
    } else if engine == 7 {
        return "gemini-cli";
    }
    "copilot"
}

pub struct NpmRoot {
    has: bool,
    root: String,
    modules: String,
}

// the outermost `/node_modules/<scope>/<name>` that ends the text or a part; root and modules sliced from `real`
fn npm_root(real: &str, engine: i64, win: bool) -> NpmRoot {
    if !npm_package(engine) {
        return NpmRoot { has: false, root: String::new(), modules: String::new() };
    }
    let name = npm_name(engine);
    let mut needle = String::with_capacity(30 + name.len());
    needle.push_str("/node_modules/");
    if npm_scoped(engine) {
        let scope = npm_scope(engine);
        needle.push_str(scope);
        needle.push('/');
    }
    needle.push_str(name);
    let t = real.as_bytes();
    let mut from = 0;
    loop {
        let at = find(t, needle.as_bytes(), from, win, win);
        if at < 0 {
            return NpmRoot { has: false, root: String::new(), modules: String::new() };
        }
        let at = at as usize;
        let end = at + needle.len();
        if end == t.len() || key(t[end], win, win) == 47 {
            return NpmRoot { has: true, root: String::from(&real[..end]), modules: String::from(&real[..at + 13]) };
        }
        from = at + 1;
    }
}

// npmRoot as one entry per field (LMAPAH-G1)
pub fn npm_root_has(real: &str, engine: i64, win: bool) -> bool {
    npm_root(real, engine, win).has
}

pub fn npm_root_root(real: &str, engine: i64, win: bool) -> String {
    npm_root(real, engine, win).root
}

pub fn npm_root_modules(real: &str, engine: i64, win: bool) -> String {
    npm_root(real, engine, win).modules
}

// ---------------------------------------------------------------- brewCask (136)
// the casks tried per engine: claude `claude-code`, `claude-code@latest`; codex `codex`; agy `antigravity-cli`
fn cask_count(engine: i64) -> i64 {
    match engine {
        0 => 2,
        1 | 4 => 1,
        _ => 0,
    }
}

fn cask_name(engine: i64, k: i64) -> &'static str {
    if engine == 0 {
        if k == 0 {
            return "claude-code";
        }
        return "claude-code@latest";
    }
    if engine == 1 {
        return "codex";
    }
    "antigravity-cli"
}

pub struct BrewCask {
    has: bool,
    prefix: String,
    cask: String,
}

fn brew_cask(real: &str, engine: i64, win: bool) -> BrewCask {
    let text = norm(real, win);
    let mut k = 0;
    while k < cask_count(engine) {
        let cask = cask_name(engine, k);
        let mut marker = String::with_capacity(cask.len() + 11);
        marker.push_str("/caskroom/");
        marker.push_str(cask);
        marker.push('/');
        let at = find(text.as_bytes(), marker.as_bytes(), 0, false, true);
        if at > 0 {
            return BrewCask { has: true, prefix: String::from(&real[..at as usize]), cask: String::from(cask) };
        }
        k += 1;
    }
    BrewCask { has: false, prefix: String::new(), cask: String::new() }
}

pub fn brew_cask_has(real: &str, engine: i64, win: bool) -> bool {
    brew_cask(real, engine, win).has
}

pub fn brew_cask_prefix(real: &str, engine: i64, win: bool) -> String {
    brew_cask(real, engine, win).prefix
}

pub fn brew_cask_cask(real: &str, engine: i64, win: bool) -> String {
    brew_cask(real, engine, win).cask
}

// ---------------------------------------------------------------- quoteForCommand (148)
// [A-Za-z0-9_@%+=:,./-], and `\` on win
fn plain_byte(b: u8, win: bool) -> bool {
    (b >= 48 && b <= 58) || (b >= 64 && b <= 90) || (b >= 97 && b <= 122) || b == 95 || b == 37 || b == 43
        || b == 61 || b == 44 || b == 46 || b == 47 || b == 45 || (win && b == 92)
}

pub fn quote_for_command(text: &str, win: bool) -> String {
    let t = text.as_bytes();
    let mut k = 0;
    while k < t.len() && plain_byte(t[k], win) {
        k += 1;
    }
    if k == t.len() && k > 0 {
        return String::from(text);
    }
    let q: u8 = if win { 34 } else { 39 };
    let mut out = String::with_capacity(t.len() + 2);
    out.push(q as char);
    let mut i = 0;
    while i < t.len() {
        let mut j = i;
        while j < t.len() && t[j] != q {
            j += 1;
        }
        out.push_str(&text[i..j]);
        if j < t.len() {
            if win {
                out.push(92 as char);
                out.push(34 as char);
            } else {
                out.push(39 as char);
                out.push(92 as char);
                out.push(39 as char);
                out.push(39 as char);
            }
            j += 1;
        }
        i = j;
    }
    out.push(q as char);
    out
}

// ---------------------------------------------------------------- parseGrokCli (184)
// `.` stops at \r, U+2028 and U+2029 (and \n, which a line has none of): true when t[a..b] has none
fn no_term(t: &[u8], a: usize, b: usize) -> bool {
    let mut k = a;
    while k < b {
        if t[k] == 13 || (t[k] == 226 && k + 2 < b && t[k + 1] == 128 && (t[k + 2] == 168 || t[k + 2] == 169)) {
            return false;
        }
        k += 1;
    }
    true
}

// the word at t[lo..hi] start bare or in `"` / `'` quotes: the end past it, or -1
fn word_at(t: &[u8], lo: usize, hi: usize, w: &[u8]) -> i64 {
    let m = w.len();
    let mut s = lo;
    let mut q: u8 = 0;
    if lo < hi && (t[lo] == 34 || t[lo] == 39) {
        q = t[lo];
        s = lo + 1;
    }
    if s + m > hi {
        return -1;
    }
    let mut k = 0;
    while k < m && t[s + k] == w[k] {
        k += 1;
    }
    if k < m {
        return -1;
    }
    if q == 0 {
        return (s + m) as i64;
    }
    if s + m < hi && t[s + m] == q {
        return (s + m + 1) as i64;
    }
    -1
}

// the first byte b in t[a..hi], or hi
fn index_of(t: &[u8], b: u8, a: usize, hi: usize) -> usize {
    let mut k = a;
    while k < hi && t[k] != b {
        k += 1;
    }
    k
}

// /^\[([^\]]+)\]\s*(?:#.*)?$/ on t[lo..hi]: the index of the closing `]`, or -1
fn header_end(t: &[u8], lo: usize, hi: usize) -> i64 {
    if hi - lo < 3 || t[lo] != 91 {
        return -1;
    }
    let j = index_of(t, 93, lo + 1, hi);
    if j == lo + 1 || j == hi {
        return -1;
    }
    let k = trim_start(t, j + 1, hi);
    if k < hi && (t[k] != 35 || !no_term(t, k, hi)) {
        return -1;
    }
    j as i64
}

// the value of a key line: /^(?:"([^"]*)"|'([^']*)'|([^#\s][^#]*?))\s*(?:#.*)?$/ on t[v..hi] (no line end in it)
struct Value {
    ok: bool,
    lo: usize,
    hi: usize,
}

fn quoted_value(t: &[u8], v: usize, hi: usize) -> Value {
    let q = index_of(t, t[v], v + 1, hi);
    if q < hi {
        let k = trim_start(t, q + 1, hi);
        if k == hi || t[k] == 35 {
            return Value { ok: true, lo: v + 1, hi: q };
        }
    }
    Value { ok: false, lo: v, hi: v }
}

fn value_of(t: &[u8], v: usize, hi: usize) -> Value {
    if v < hi && (t[v] == 34 || t[v] == 39) {
        let quoted = quoted_value(t, v, hi);
        if quoted.ok {
            return quoted;
        }
    }
    if v < hi && t[v] != 35 && !is_space(t[v]) {
        let end = trim_end(t, v, index_of(t, 35, v, hi));
        return Value { ok: true, lo: v, hi: end };
    }
    Value { ok: false, lo: v, hi: v }
}

pub struct GrokCli {
    has_installer: bool,
    installer: String,
    has_channel: bool,
    channel: String,
    ambiguous: bool,
}

// one trimmed line t[lo..hi] outside `[cli]`: `cli.channel` (not followed by `\w` / `-`) or `cli = {` is ambiguous
fn outside_ambiguous(t: &[u8], lo: usize, hi: usize) -> bool {
    let c = word_at(t, lo, hi, b"cli");
    if c < 0 {
        return false;
    }
    let k = trim_start(t, c as usize, hi);
    if k < hi && t[k] == 46 {
        let w = trim_start(t, k + 1, hi);
        let e = word_at(t, w, hi, b"channel");
        return e >= 0 && (e as usize == hi || !is_word(t[e as usize]));
    }
    if k < hi && t[k] == 61 {
        let w = trim_start(t, k + 1, hi);
        return w < hi && t[w] == 123;
    }
    false
}

// one trimmed line t[lo..hi] inside `[cli]`: an `installer` / `channel` key sets the field once; a channel line whose
// value does not read is ambiguous
fn cli_line(t: &[u8], lo: usize, hi: usize, mut rec: GrokCli) -> GrokCli {
    let mut e = word_at(t, lo, hi, b"installer");
    let channel = e < 0;
    if channel {
        e = word_at(t, lo, hi, b"channel");
        if e < 0 {
            return rec;
        }
    }
    let k = trim_start(t, e as usize, hi);
    if k == hi || t[k] != 61 {
        return rec;
    }
    let v = trim_start(t, k + 1, hi);
    if !no_term(t, v, hi) {
        return rec;
    }
    let value = value_of(t, v, hi);
    if !value.ok {
        if channel {
            rec.ambiguous = true;
        }
        return rec;
    }
    let text = unsafe { std::str::from_utf8_unchecked(&t[value.lo..value.hi]) };
    if channel {
        if !rec.has_channel {
            rec.has_channel = true;
            rec.channel = String::from(text);
        }
    } else if !rec.has_installer {
        rec.has_installer = true;
        rec.installer = String::from(text);
    }
    rec
}

fn parse_grok_cli(text: &str) -> GrokCli {
    let t = text.as_bytes();
    let n = t.len();
    let mut rec = GrokCli { has_installer: false, installer: String::new(), has_channel: false, channel: String::new(),
        ambiguous: false };
    let mut in_cli = false;
    let mut start = 0;
    while start <= n {
        let end = index_of(t, 10, start, n);
        let lo = trim_start(t, start, end);
        let hi = trim_end(t, lo, end);
        let j = header_end(t, lo, hi);
        if j >= 0 {
            let nlo = trim_start(t, lo + 1, j as usize);
            let nhi = trim_end(t, nlo, j as usize);
            let c = word_at(t, nlo, nhi, b"cli");
            in_cli = c == nhi as i64;
            if c >= 0 {
                let k = trim_start(t, c as usize, nhi);
                if k < nhi && t[k] == 46 {
                    rec.ambiguous = true;
                }
            }
        } else if !in_cli {
            if outside_ambiguous(t, lo, hi) {
                rec.ambiguous = true;
            }
        } else {
            rec = cli_line(t, lo, hi, rec);
        }
        start = end + 1;
    }
    rec
}

// parseGrokCli as one entry per field (LMAPAH-G1): `installer` / `channel` present (`has_*`) and their text,
// `ambiguous` (absent = false)
pub fn parse_grok_cli_has_installer(text: &str) -> bool {
    parse_grok_cli(text).has_installer
}

pub fn parse_grok_cli_installer(text: &str) -> String {
    parse_grok_cli(text).installer
}

pub fn parse_grok_cli_has_channel(text: &str) -> bool {
    parse_grok_cli(text).has_channel
}

pub fn parse_grok_cli_channel(text: &str) -> String {
    parse_grok_cli(text).channel
}

pub fn parse_grok_cli_ambiguous(text: &str) -> bool {
    parse_grok_cli(text).ambiguous
}
