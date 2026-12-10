// LMAP-BH hand Rust: Lair dc75b4738 src/backend/engine-source.ts path helpers (`norm`, `inside`, `contains`, `same`,
// `unsetOr`), the npm / Homebrew install roots (`npmRoot`, `brewCask`), `quoteForCommand` and `parseGrokCli`.
// Text is UTF-8; the JS rules that count UTF-16 units give the same answers here because every cut is at an ASCII
// byte. `toLowerCase()` / `trim()` / `\s` are ASCII here (README KD-1 / KD-2); `npmRoot` / `brewCask` slice the
// original at the offset found in the folded text, which is the same offset (README KD-3: the TS shifts after `İ`).
// root.pruv has the same fns in the same order.
#![allow(dead_code)]

// ---------------------------------------------------------------- types
// the engines in NPM_PACKAGES order
#[derive(Clone, Copy, PartialEq)]
pub enum EngineId {
    Claude,
    Codex,
    Grok,
    Opencode,
    Agy,
    Qwen,
    Kiro,
    Gemini,
    Copilot,
    Cursor,
}

pub struct NpmRoot {
    pub root: String,
    pub modules: String,
}

pub struct BrewCask {
    pub prefix: String,
    pub cask: String,
}

// the value of a key line, as a range of the text
struct Span {
    lo: usize,
    hi: usize,
}

pub struct GrokCli {
    pub installer: Option<String>,
    pub channel: Option<String>,
    pub ambiguous: bool,
}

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

// `lower.indexOf(needle, from)` over t where `lower` is t seen through `key`
fn find(t: &[u8], needle: &[u8], from: usize, slash: bool, fold: bool) -> Option<usize> {
    let n = t.len();
    let m = needle.len();
    if m > n {
        return None;
    }
    let mut at = from;
    while at + m <= n {
        let mut q = 0;
        while q < m && key(t[at + q], slash, fold) == needle[q] {
            q += 1;
        }
        if q == m {
            return Some(at);
        }
        at += 1;
    }
    None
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
    match find(hay.as_bytes(), needle.as_bytes(), 0, false, true) {
        Some(_) => true,
        None => false,
    }
}

// same (98)
pub fn same(a: &str, b: &str, win: bool) -> bool {
    norm(a, win) == norm(b, win)
}

// unsetOr (103): `None` is `undefined`
pub fn unset_or(value: &Option<String>, fallback: &str, win: bool) -> bool {
    match value {
        Some(text) => {
            let v = text.as_bytes();
            let lo = trim_start(v, 0, v.len());
            let hi = trim_end(v, lo, v.len());
            hi == lo || same(&text[lo..hi], fallback, win)
        }
        None => true,
    }
}

// ---------------------------------------------------------------- npm (NPM_PACKAGES 65, npmRoot 118)
// NPM_PACKAGES[engine].scope ("" for opencode and the engines with no package)
fn npm_scope(engine: EngineId) -> &'static str {
    match engine {
        EngineId::Claude => "@anthropic-ai",
        EngineId::Codex => "@openai",
        EngineId::Grok => "@xai-official",
        EngineId::Qwen => "@qwen-code",
        EngineId::Gemini => "@google",
        EngineId::Copilot => "@github",
        _ => "",
    }
}

// NPM_PACKAGES[engine].name ("" for an engine with no package)
fn npm_name(engine: EngineId) -> &'static str {
    match engine {
        EngineId::Claude => "claude-code",
        EngineId::Codex => "codex",
        EngineId::Grok => "grok",
        EngineId::Opencode => "opencode-ai",
        EngineId::Qwen => "qwen-code",
        EngineId::Gemini => "gemini-cli",
        EngineId::Copilot => "copilot",
        _ => "",
    }
}

// the outermost `/node_modules/<scope>/<name>` that ends the text or a part; root and modules sliced from `real`
pub fn npm_root(real: &str, engine: EngineId, win: bool) -> Option<NpmRoot> {
    let name = npm_name(engine);
    if name.is_empty() {
        return None;
    }
    let scope = npm_scope(engine);
    let mut needle = String::with_capacity(30 + name.len());
    needle.push_str("/node_modules/");
    if !scope.is_empty() {
        needle.push_str(scope);
        needle.push('/');
    }
    needle.push_str(name);
    let t = real.as_bytes();
    let mut from = 0;
    while from <= t.len() {
        match find(t, needle.as_bytes(), from, win, win) {
            Some(at) => {
                let end = at + needle.len();
                if end == t.len() || key(t[end], win, win) == 47 {
                    return Some(NpmRoot { root: String::from(&real[..end]), modules: String::from(&real[..at + 13]) });
                }
                from = at + 1;
            }
            None => return None,
        }
    }
    None
}

// ---------------------------------------------------------------- brewCask (136)
// the casks tried per engine: claude `claude-code`, `claude-code@latest`; codex `codex`; agy `antigravity-cli`
fn cask_count(engine: EngineId) -> usize {
    match engine {
        EngineId::Claude => 2,
        EngineId::Codex | EngineId::Agy => 1,
        _ => 0,
    }
}

fn cask_name(engine: EngineId, k: usize) -> &'static str {
    match engine {
        EngineId::Claude => {
            if k == 0 {
                return "claude-code";
            }
            "claude-code@latest"
        }
        EngineId::Codex => "codex",
        _ => "antigravity-cli",
    }
}

pub fn brew_cask(real: &str, engine: EngineId, win: bool) -> Option<BrewCask> {
    let text = norm(real, win);
    let count = cask_count(engine);
    let mut k = 0;
    while k < count {
        let cask = cask_name(engine, k);
        let mut marker = String::with_capacity(cask.len() + 11);
        marker.push_str("/caskroom/");
        marker.push_str(cask);
        marker.push('/');
        match find(text.as_bytes(), marker.as_bytes(), 0, false, true) {
            Some(at) => {
                if at > 0 {
                    return Some(BrewCask { prefix: String::from(&real[..at]), cask: String::from(cask) });
                }
            }
            None => {}
        }
        k += 1;
    }
    None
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

// the word at t[lo..hi] start bare or in `"` / `'` quotes: the end past it
fn word_at(t: &[u8], lo: usize, hi: usize, w: &[u8]) -> Option<usize> {
    let m = w.len();
    let mut s = lo;
    let mut q: u8 = 0;
    if lo < hi && (t[lo] == 34 || t[lo] == 39) {
        q = t[lo];
        s = lo + 1;
    }
    if s + m > hi {
        return None;
    }
    let mut k = 0;
    while k < m && t[s + k] == w[k] {
        k += 1;
    }
    if k < m {
        return None;
    }
    if q == 0 {
        return Some(s + m);
    }
    if s + m < hi && t[s + m] == q {
        return Some(s + m + 1);
    }
    None
}

// the first byte b in t[a..hi]
fn index_of(t: &[u8], b: u8, a: usize, hi: usize) -> Option<usize> {
    let mut k = a;
    while k < hi && t[k] != b {
        k += 1;
    }
    if k < hi {
        return Some(k);
    }
    None
}

// /^\[([^\]]+)\]\s*(?:#.*)?$/ on t[lo..hi]: the index of the closing `]`
fn header_end(t: &[u8], lo: usize, hi: usize) -> Option<usize> {
    if hi - lo < 3 || t[lo] != 91 {
        return None;
    }
    match index_of(t, 93, lo + 1, hi) {
        Some(j) => {
            if j == lo + 1 {
                return None;
            }
            let k = trim_start(t, j + 1, hi);
            if k < hi && (t[k] != 35 || !no_term(t, k, hi)) {
                return None;
            }
            Some(j)
        }
        None => None,
    }
}

// the value of a key line: /^(?:"([^"]*)"|'([^']*)'|([^#\s][^#]*?))\s*(?:#.*)?$/ on t[v..hi] (no line end in it)
fn quoted_value(t: &[u8], v: usize, hi: usize) -> Option<Span> {
    match index_of(t, t[v], v + 1, hi) {
        Some(q) => {
            let k = trim_start(t, q + 1, hi);
            if k == hi || t[k] == 35 {
                return Some(Span { lo: v + 1, hi: q });
            }
            None
        }
        None => None,
    }
}

fn value_of(t: &[u8], v: usize, hi: usize) -> Option<Span> {
    if v < hi && (t[v] == 34 || t[v] == 39) {
        match quoted_value(t, v, hi) {
            Some(quoted) => return Some(quoted),
            None => {}
        }
    }
    if v < hi && t[v] != 35 && !is_space(t[v]) {
        let mut stop = hi;
        match index_of(t, 35, v, hi) {
            Some(h) => stop = h,
            None => {}
        }
        let end = trim_end(t, v, stop);
        return Some(Span { lo: v, hi: end });
    }
    None
}

// one trimmed line t[lo..hi] outside `[cli]`: `cli.channel` (not followed by `\w` / `-`) or `cli = {` is ambiguous
fn outside_ambiguous(t: &[u8], lo: usize, hi: usize) -> bool {
    match word_at(t, lo, hi, b"cli") {
        Some(c) => {
            let k = trim_start(t, c, hi);
            if k < hi && t[k] == 46 {
                let w = trim_start(t, k + 1, hi);
                match word_at(t, w, hi, b"channel") {
                    Some(e) => return e == hi || !is_word(t[e]),
                    None => return false,
                }
            }
            if k < hi && t[k] == 61 {
                let w = trim_start(t, k + 1, hi);
                return w < hi && t[w] == 123;
            }
            false
        }
        None => false,
    }
}

fn is_set(o: &Option<String>) -> bool {
    match o {
        Some(_) => true,
        None => false,
    }
}

// one trimmed line t[lo..hi] inside `[cli]`: an `installer` / `channel` key sets the field once; a channel line whose
// value does not read is ambiguous
fn cli_line(t: &str, lo: usize, hi: usize, mut rec: GrokCli) -> GrokCli {
    let s = t.as_bytes();
    let mut e = 0;
    let mut channel = false;
    match word_at(s, lo, hi, b"installer") {
        Some(end) => e = end,
        None => match word_at(s, lo, hi, b"channel") {
            Some(end) => {
                e = end;
                channel = true;
            }
            None => return rec,
        },
    }
    let k = trim_start(s, e, hi);
    if k == hi || s[k] != 61 {
        return rec;
    }
    let v = trim_start(s, k + 1, hi);
    if !no_term(s, v, hi) {
        return rec;
    }
    match value_of(s, v, hi) {
        Some(value) => {
            if channel {
                if !is_set(&rec.channel) {
                    rec.channel = Some(String::from(&t[value.lo..value.hi]));
                }
            } else if !is_set(&rec.installer) {
                rec.installer = Some(String::from(&t[value.lo..value.hi]));
            }
        }
        None => {
            if channel {
                rec.ambiguous = true;
            }
        }
    }
    rec
}

pub fn parse_grok_cli(text: &str) -> GrokCli {
    let t = text.as_bytes();
    let n = t.len();
    let mut rec = GrokCli { installer: None, channel: None, ambiguous: false };
    let mut in_cli = false;
    let mut start = 0;
    while start <= n {
        let mut end = n;
        match index_of(t, 10, start, n) {
            Some(at) => end = at,
            None => {}
        }
        let lo = trim_start(t, start, end);
        let hi = trim_end(t, lo, end);
        match header_end(t, lo, hi) {
            Some(j) => {
                let nlo = trim_start(t, lo + 1, j);
                let nhi = trim_end(t, nlo, j);
                match word_at(t, nlo, nhi, b"cli") {
                    Some(c) => {
                        in_cli = c == nhi;
                        let k = trim_start(t, c, nhi);
                        if k < nhi && t[k] == 46 {
                            rec.ambiguous = true;
                        }
                    }
                    None => in_cli = false,
                }
            }
            None => {
                if !in_cli {
                    if outside_ambiguous(t, lo, hi) {
                        rec.ambiguous = true;
                    }
                } else {
                    rec = cli_line(text, lo, hi, rec);
                }
            }
        }
        start = end + 1;
    }
    rec
}
