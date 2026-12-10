// LMAP-AJ / LMAP-ACY hand Rust: Lair dc75b4738 src/backend/shell-delegation-check.ts (the whole file) in plain Rust.
// Text is UTF-8 read as bytes; every cut is at an ASCII byte, and a copied character is copied whole, so the result
// matches the TS on UTF-16 (every byte the TS tests is ASCII). Regexes are byte loops that follow the JS engine's
// backtracking order (the heredoc tag is tried longest first). `\s` / `trim()` are ASCII 9..13 and 32 (KD-1);
// `toLowerCase()` is ASCII (KD-2). The module Map is an explicit key list (`configure_shell_scripts`).
// A hit is (kind, name): kind 0 none, 1 script, 2 engine.

pub const NONE: i64 = 0;
pub const SCRIPT: i64 = 1;
pub const ENGINE: i64 = 2;

pub struct Hit {
    pub kind: i64,
    pub name: String,
}

// the scan state: words of every simple command, ends[k] closing command k, nested texts as start/end pairs
pub struct Lexed {
    pub words: Vec<String>,
    pub ends: Vec<i64>,
    pub nest: Vec<i64>,
}

fn no_hit() -> Hit {
    Hit { kind: NONE, name: String::new() }
}

// ---------------------------------------------------------------- bytes
fn is_ws(b: u8) -> bool {
    b == 32 || (9..=13).contains(&b)
}

fn is_alpha(b: u8) -> bool {
    b.is_ascii_alphabetic()
}

fn is_digit(b: u8) -> bool {
    b.is_ascii_digit()
}

fn is_word(b: u8) -> bool {
    is_alpha(b) || is_digit(b) || b == b'_'
}

fn lower(b: u8) -> u8 {
    if b.is_ascii_uppercase() { b + 32 } else { b }
}

// end of the UTF-8 character that starts at i
fn char_end(t: &[u8], i: usize) -> usize {
    let b = t[i];
    let w = if b < 0x80 { 1 } else if b >= 0xF0 { 4 } else if b >= 0xE0 { 3 } else if b >= 0xC0 { 2 } else { 1 };
    (i + w).min(t.len())
}

// JS multiline line terminator at i: \n \r U+2028 U+2029
fn is_term(t: &[u8], i: usize) -> bool {
    i < t.len() && (t[i] == b'\n' || t[i] == b'\r' || (i + 2 < t.len() && t[i] == 0xE2 && t[i + 1] == 0x80 && (t[i + 2] == 0xA8 || t[i + 2] == 0xA9)))
}

// multiline `^` at i
fn line_start(t: &[u8], i: usize) -> bool {
    i == 0 || t[i - 1] == b'\n' || t[i - 1] == b'\r' || (i >= 3 && t[i - 3] == 0xE2 && t[i - 2] == 0x80 && (t[i - 1] == 0xA8 || t[i - 1] == 0xA9))
}

// text.indexOf(c, from) below `to`, or -1
fn index_of(t: &[u8], c: u8, from: usize, to: usize) -> i64 {
    let mut i = from;
    while i < to {
        if t[i] == c {
            return i as i64;
        }
        i += 1;
    }
    -1
}

fn skip_ws(t: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < t.len() && is_ws(t[i]) {
        i += 1;
    }
    i
}

fn skip_blank(t: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < t.len() && (t[i] == b' ' || t[i] == b'\t') {
        i += 1;
    }
    i
}

// w[at..at + len(lit)] equals a lower-case literal, ASCII case-insensitive
fn fold_at(w: &str, at: usize, lit: &str) -> bool {
    let (a, b) = (w.as_bytes(), lit.as_bytes());
    if at + b.len() > a.len() {
        return false;
    }
    let mut i = 0;
    while i < b.len() {
        if lower(a[at + i]) != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

// ASCII case-insensitive equality with a lower-case literal
fn eq_fold(w: &str, lit: &str) -> bool {
    w.len() == lit.len() && fold_at(w, 0, lit)
}

fn starts(w: &str, lit: &str) -> bool {
    w.as_bytes().starts_with(lit.as_bytes())
}

fn listed(table: &[&str], w: &str) -> bool {
    let mut i = 0;
    while i < table.len() {
        if w == table[i] {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- script names
// length of a trailing .sh .cmd .bat .ps1 .exe (ASCII case-insensitive), 0 if none
fn script_ext_len(w: &str) -> usize {
    let n = w.len();
    if n >= 3 && fold_at(w, n - 3, ".sh") {
        return 3;
    }
    if n >= 4 && (fold_at(w, n - 4, ".cmd") || fold_at(w, n - 4, ".bat") || fold_at(w, n - 4, ".ps1") || fold_at(w, n - 4, ".exe")) {
        return 4;
    }
    0
}

// t[a..b] lower-cased (ASCII, KD-2) onto out
fn push_lower(mut out: String, t: &str, a: usize, b: usize) -> String {
    let s = t.as_bytes();
    let mut i = a;
    while i < b {
        let mut j = i;
        while j < b && !s[j].is_ascii_uppercase() {
            j += 1;
        }
        out.push_str(&t[i..j]);
        if j < b {
            out.push(lower(s[j]) as char);
            j += 1;
        }
        i = j;
    }
    out
}

pub fn shell_script_key(name: &str) -> String {
    let end = name.len() - script_ext_len(name);
    push_lower(String::with_capacity(end), name, 0, end)
}

fn trim_start(t: &[u8]) -> usize {
    skip_ws(t, 0)
}

fn trim_end(t: &[u8], lo: usize) -> usize {
    let mut i = t.len();
    while i > lo && is_ws(t[i - 1]) {
        i -= 1;
    }
    i
}

fn has_key(keys: &[String], key: &str) -> bool {
    let mut i = 0;
    while i < keys.len() {
        if keys[i] == key {
            return true;
        }
        i += 1;
    }
    false
}

// raw.trim() as a String (KD-1)
fn trimmed(raw: &str) -> String {
    let lo = trim_start(raw.as_bytes());
    let hi = trim_end(raw.as_bytes(), lo);
    raw[lo..hi].to_string()
}

// configureShellScripts: the keys (want_names false) or the kept names (true), first name of a key wins
fn kept_scripts(names: &[String], want_names: bool) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    let mut i = 0;
    while i < names.len() {
        let raw = trimmed(&names[i]);
        let key = shell_script_key(&raw);
        if !key.is_empty() && !has_key(&keys, &key) {
            keys.push(key);
            if want_names {
                kept.push(raw);
            }
        }
        i += 1;
    }
    if want_names { kept } else { keys }
}

pub fn configure_shell_scripts(names: &[String]) -> Vec<String> {
    kept_scripts(names, false)
}

pub fn shell_scripts(names: &[String]) -> Vec<String> {
    kept_scripts(names, true)
}

fn is_shell_script(keys: &[String], name: &str) -> bool {
    let key = shell_script_key(name);
    has_key(keys, &key)
}

// ---------------------------------------------------------------- tables
const W_NONE: i64 = 0;
const W_ENV: i64 = 1;
const W_EXEC: i64 = 2;
const W_SUDO: i64 = 3;
const W_NICE: i64 = 4;
const W_XARGS: i64 = 5;
const W_TIMEOUT: i64 = 6;
const W_COMMAND: i64 = 7;
const W_PLAIN: i64 = 8;

fn wrapper_code(name: &str) -> i64 {
    let plain: [&str; 14] = ["builtin", "nohup", "time", "stdbuf", "setsid", "!", "{", "then", "do", "else", "elif", "if", "while", "until"];
    if name == "env" {
        W_ENV
    } else if name == "exec" {
        W_EXEC
    } else if name == "sudo" {
        W_SUDO
    } else if name == "nice" {
        W_NICE
    } else if name == "xargs" {
        W_XARGS
    } else if name == "timeout" {
        W_TIMEOUT
    } else if name == "command" {
        W_COMMAND
    } else if listed(&plain, name) {
        W_PLAIN
    } else {
        W_NONE
    }
}

// SHELL_WRAPPERS[name].includes(item)
fn wrapper_value(code: i64, item: &str) -> bool {
    let env: [&str; 3] = ["-u", "-C", "-S"];
    let sudo: [&str; 6] = ["-u", "-g", "-h", "-p", "-C", "-U"];
    let xargs: [&str; 7] = ["-I", "-n", "-P", "-L", "-d", "-E", "-s"];
    let timeout: [&str; 2] = ["-s", "-k"];
    if code == W_ENV {
        listed(&env, item)
    } else if code == W_EXEC {
        item == "-a"
    } else if code == W_SUDO {
        listed(&sudo, item)
    } else if code == W_NICE {
        item == "-n"
    } else if code == W_XARGS {
        listed(&xargs, item)
    } else if code == W_TIMEOUT {
        listed(&timeout, item)
    } else {
        false
    }
}

fn is_interpreter(name: &str) -> bool {
    let table: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];
    listed(&table, name)
}

fn is_help(w: &str) -> bool {
    w == "--help" || w == "-h" || w == "--version" || w == "-V"
}

const E_NONE: i64 = 0;
const E_CLAUDE: i64 = 1;
const E_CODEX: i64 = 2;
const E_GROK: i64 = 3;
const E_AGY: i64 = 4;
const E_OPENCODE: i64 = 5;
const E_GEMINI: i64 = 6;
const E_QWEN: i64 = 7;

fn engine_of(key: &str) -> i64 {
    if key == "claude" {
        E_CLAUDE
    } else if key == "codex" {
        E_CODEX
    } else if key == "grok" {
        E_GROK
    } else if key == "agy" {
        E_AGY
    } else if key == "opencode" {
        E_OPENCODE
    } else if key == "gemini" {
        E_GEMINI
    } else if key == "qwen" {
        E_QWEN
    } else {
        E_NONE
    }
}

fn manage_word(code: i64, w: &str) -> bool {
    let claude: [&str; 12] = ["mcp", "auth", "doctor", "update", "upgrade", "install", "plugin", "plugins", "config", "setup-token", "agents", "migrate-installer"];
    let grok: [&str; 10] = ["agent", "login", "logout", "whoami", "models", "mcp", "update", "config", "auth", "doctor"];
    let agy: [&str; 6] = ["models", "auth", "login", "logout", "mcp", "update"];
    let gemini: [&str; 4] = ["mcp", "extensions", "auth", "update"];
    if code == E_CLAUDE {
        listed(&claude, w)
    } else if code == E_GROK {
        listed(&grok, w)
    } else if code == E_AGY {
        listed(&agy, w)
    } else if code == E_GEMINI || code == E_QWEN {
        listed(&gemini, w)
    } else {
        false
    }
}

fn value_option(code: i64, w: &str) -> bool {
    let codex: [&str; 19] = ["-c", "--config", "-m", "--model", "-p", "--profile", "-s", "--sandbox", "-C", "--cd", "-a", "--ask-for-approval", "-i", "--image", "--add-dir", "--enable", "--disable", "--local-provider", "--color"];
    let opencode: [&str; 7] = ["--log-level", "--port", "--hostname", "--cors", "-m", "--model", "--mdns-domain"];
    let claude: [&str; 24] = ["--output-format", "--input-format", "--permission-mode", "--permission-prompt-tool", "--settings", "--tools", "--append-system-prompt", "--model", "--effort", "--resume", "--mcp-config", "--add-dir", "--system-prompt", "--allowedTools", "--allowed-tools", "--disallowedTools", "--disallowed-tools", "--session-id", "--fallback-model", "--agents", "--plugin-dir", "--max-turns", "--setting-sources", "-r"];
    let agy: [&str; 5] = ["--output-format", "--model", "--effort", "--conversation", "--mode"];
    let grok: [&str; 4] = ["--agent-profile", "--leader-socket", "-m", "--model"];
    let gemini: [&str; 10] = ["-m", "--model", "--approval-mode", "-o", "--output-format", "--include-directories", "--allowed-tools", "--extensions", "-e", "--allowed-mcp-server-names"];
    if code == E_CODEX {
        listed(&codex, w)
    } else if code == E_OPENCODE {
        listed(&opencode, w)
    } else if code == E_CLAUDE {
        listed(&claude, w)
    } else if code == E_AGY {
        listed(&agy, w)
    } else if code == E_GROK {
        listed(&grok, w)
    } else if code == E_GEMINI || code == E_QWEN {
        listed(&gemini, w)
    } else {
        false
    }
}

fn prompt_option(code: i64, w: &str) -> bool {
    if code == E_CLAUDE {
        w == "-p" || w == "--print" || starts(w, "--print=")
    } else if code == E_GROK || code == E_AGY {
        w == "-p" || starts(w, "-p=")
    } else if code == E_GEMINI || code == E_QWEN {
        w == "-p" || w == "--prompt" || starts(w, "--prompt=")
    } else {
        false
    }
}

fn is_unsure(w: &str) -> bool {
    w == "\0"
}

// end of optionWords: the first "--" in a..b, else b
fn option_end(words: &[String], a: usize, b: usize) -> usize {
    let mut i = a;
    while i < b {
        if words[i] == "--" {
            return i;
        }
        i += 1;
    }
    b
}

fn any_help(words: &[String], a: usize, b: usize) -> bool {
    let mut i = a;
    while i < b {
        if !is_unsure(&words[i]) && is_help(&words[i]) {
            return true;
        }
        i += 1;
    }
    false
}

// hasPromptOption over optionWords(words[a..b])
fn has_prompt_option(code: i64, words: &[String], a: usize, b: usize) -> bool {
    let end = option_end(words, a, b);
    if any_help(words, a, end) {
        return false;
    }
    let mut skip = false;
    let mut i = a;
    while i < end {
        let item = words[i].as_str();
        if !is_unsure(item) {
            if skip {
                skip = false;
            } else {
                if manage_word(code, item) {
                    return false;
                }
                if prompt_option(code, item) {
                    return true;
                }
                if value_option(code, item) {
                    skip = true;
                }
            }
        }
        i += 1;
    }
    false
}

// firstSubcommand over optionWords(words[a..b]): its index, or -1
fn first_subcommand(code: i64, words: &[String], a: usize, b: usize) -> i64 {
    let end = option_end(words, a, b);
    let mut skip = false;
    let mut i = a;
    while i < end {
        let item = words[i].as_str();
        if !is_unsure(item) {
            if skip {
                skip = false;
            } else {
                if !starts(item, "-") {
                    return i as i64;
                }
                if value_option(code, item) {
                    skip = true;
                }
            }
        }
        i += 1;
    }
    -1
}

// ENGINE_MODEL_RUN[key](words[a..b])
fn engine_run(code: i64, words: &[String], a: usize, b: usize) -> bool {
    if code == E_CODEX || code == E_OPENCODE {
        let end = option_end(words, a, b);
        if any_help(words, a, end) {
            return false;
        }
        let sub = first_subcommand(code, words, a, b);
        if sub < 0 {
            return false;
        }
        let w = words[sub as usize].as_str();
        if code == E_CODEX { w == "exec" || w == "e" } else { w == "run" }
    } else {
        has_prompt_option(code, words, a, b)
    }
}

// ---------------------------------------------------------------- word shapes
// /^[A-Za-z_][A-Za-z0-9_]*=/
fn is_assign(w: &str) -> bool {
    let t = w.as_bytes();
    if t.is_empty() || !(is_alpha(t[0]) || t[0] == b'_') {
        return false;
    }
    let mut i = 1;
    while i < t.len() && is_word(t[i]) {
        i += 1;
    }
    i < t.len() && t[i] == b'='
}

// /^\d*[<>]/
fn is_redirect(w: &str) -> bool {
    let t = w.as_bytes();
    let mut i = 0;
    while i < t.len() && is_digit(t[i]) {
        i += 1;
    }
    i < t.len() && (t[i] == b'<' || t[i] == b'>')
}

// /^\d+(?:\.\d+)?[smhd]?$/
fn is_duration(w: &str) -> bool {
    let t = w.as_bytes();
    let n = t.len();
    let mut i = 0;
    while i < n && is_digit(t[i]) {
        i += 1;
    }
    if i == 0 {
        return false;
    }
    if i < n && t[i] == b'.' && i + 1 < n && is_digit(t[i + 1]) {
        i += 1;
        while i < n && is_digit(t[i]) {
            i += 1;
        }
    }
    if i < n && (t[i] == b's' || t[i] == b'm' || t[i] == b'h' || t[i] == b'd') {
        i += 1;
    }
    i == n
}

// /^\/[a-z]+$/i
fn is_slash_word(w: &str) -> bool {
    let t = w.as_bytes();
    if t.len() < 2 || t[0] != b'/' {
        return false;
    }
    let mut i = 1;
    while i < t.len() {
        if !is_alpha(t[i]) {
            return false;
        }
        i += 1;
    }
    true
}

// /^\/[ckr]$/i
fn is_cmd_flag(w: &str) -> bool {
    let t = w.as_bytes();
    t.len() == 2 && t[0] == b'/' && (lower(t[1]) == b'c' || lower(t[1]) == b'k' || lower(t[1]) == b'r')
}

// w is "-" + a prefix of word (at least one letter), ASCII case-insensitive: /^-c(?:o(?:m…)?)?$/i
fn is_dash_prefix(w: &str, word: &str) -> bool {
    let (t, s) = (w.as_bytes(), word.as_bytes());
    if t.len() < 2 || t.len() > s.len() {
        return false;
    }
    let mut i = 0;
    while i < t.len() {
        if lower(t[i]) != s[i] {
            return false;
        }
        i += 1;
    }
    true
}

// /^-[A-Za-z]*[vV]/
fn is_lookup_flag(w: &str) -> bool {
    let t = w.as_bytes();
    if t.is_empty() || t[0] != b'-' {
        return false;
    }
    let mut i = 1;
    while i < t.len() && is_alpha(t[i]) {
        if t[i] == b'v' || t[i] == b'V' {
            return true;
        }
        i += 1;
    }
    false
}

// /^-[A-Za-z]*c[A-Za-z]*$/
fn is_command_flag(w: &str) -> bool {
    let t = w.as_bytes();
    if t.is_empty() || t[0] != b'-' {
        return false;
    }
    let mut found = false;
    let mut i = 1;
    while i < t.len() {
        if !is_alpha(t[i]) {
            return false;
        }
        if t[i] == b'c' {
            found = true;
        }
        i += 1;
    }
    found
}

// env -S forms: "-S", "--split-string", /^-S.+/, "--split-string="
fn is_split_option(w: &str) -> bool {
    let t = w.as_bytes();
    w == "-S" || w == "--split-string" || (t.len() > 2 && t[0] == b'-' && t[1] == b'S' && !is_term(t, 2)) || starts(w, "--split-string=")
}

// START_VALUE_OPTIONS.has(item.toLowerCase())
fn start_value(w: &str) -> bool {
    eq_fold(w, "-argumentlist") || eq_fold(w, "-workingdirectory") || eq_fold(w, "-verb") || eq_fold(w, "-windowstyle")
        || eq_fold(w, "-redirectstandardinput") || eq_fold(w, "-redirectstandardoutput") || eq_fold(w, "-redirectstandarderror")
        || eq_fold(w, "-credential") || eq_fold(w, "-environment")
}

// win32 key: lower-cased (KD-2) without .exe .cmd .bat .ps1; length of the key part of w
fn win_key_end(w: &str) -> usize {
    let n = w.len();
    if n >= 4 && (fold_at(w, n - 4, ".exe") || fold_at(w, n - 4, ".cmd") || fold_at(w, n - 4, ".bat") || fold_at(w, n - 4, ".ps1")) {
        return n - 4;
    }
    n
}

// key === lit (lit is lower case)
fn key_is(name: &str, windows: bool, lit: &str) -> bool {
    if windows { win_key_end(name) == lit.len() && fold_at(name, 0, lit) } else { name == lit }
}

fn engine_code(name: &str, windows: bool) -> i64 {
    if windows {
        let end = win_key_end(name);
        let key = push_lower(String::with_capacity(end), name, 0, end);
        engine_of(&key)
    } else {
        engine_of(name)
    }
}

fn key_of(name: &str, windows: bool) -> String {
    if windows {
        let end = win_key_end(name);
        push_lower(String::with_capacity(end), name, 0, end)
    } else {
        name.to_string()
    }
}

// start of lastPart(text)
fn last_part(w: &str, windows: bool) -> usize {
    let t = w.as_bytes();
    let mut i = t.len();
    while i > 0 {
        if t[i - 1] == b'/' || (windows && t[i - 1] == b'\\') {
            return i;
        }
        i -= 1;
    }
    0
}

// lastPart(w) as a String
fn last_name(w: &str, windows: bool) -> String {
    w[last_part(w, windows)..].to_string()
}

// skipLauncherOptions(words[a..b]): the new start
fn skip_launcher(words: &[String], a: usize, b: usize) -> usize {
    let mut next = a;
    while next < b && !is_unsure(&words[next]) {
        let item = words[next].as_str();
        if item.is_empty() || is_slash_word(item) {
            next += 1;
        } else if starts(item, "-") {
            next += if start_value(item) { 2 } else { 1 };
        } else {
            break;
        }
    }
    next.min(b)
}

fn push_text(mut out: String, w: &str) -> String {
    out.push_str(w);
    out
}

// words[a..b].join(' ')
fn join(words: &[String], a: usize, b: usize) -> String {
    let mut out = String::new();
    let mut i = a;
    while i < b {
        if i > a {
            out.push(' ');
        }
        out = push_text(out, &words[i]);
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- pairs
// shellCloseParen over t[..to]
fn close_paren(t: &[u8], from: usize, to: usize, windows: bool) -> i64 {
    let escape = if windows { b'`' } else { b'\\' };
    let mut depth: i64 = 0;
    let mut i = from;
    while i < to {
        let ch = t[i];
        if ch == escape {
            i += 1;
        } else if ch == b'\'' {
            let e = index_of(t, b'\'', i + 1, to);
            if e < 0 {
                return -1;
            }
            i = e as usize;
        } else if ch == b'"' {
            i += 1;
            while i < to && t[i] != b'"' {
                if t[i] == escape {
                    i += 1;
                }
                i += 1;
            }
            if i >= to {
                return -1;
            }
        } else if ch == b'(' {
            depth += 1;
        } else if ch == b')' {
            depth -= 1;
            if depth == 0 {
                return i as i64;
            }
        }
        i += 1;
    }
    -1
}

// shellCloseBrace
fn close_brace(t: &[u8], from: usize, windows: bool) -> i64 {
    let escape = if windows { b'`' } else { b'\\' };
    let n = t.len();
    let mut depth: i64 = 0;
    let mut i = from;
    while i < n {
        let ch = t[i];
        if ch == escape {
            i += 1;
        } else if ch == b'\'' {
            let e = index_of(t, b'\'', i + 1, n);
            if e < 0 {
                return -1;
            }
            i = e as usize;
        } else if ch == b'"' {
            i += 1;
            while i < n && t[i] != b'"' {
                if t[i] == escape {
                    i += 1;
                }
                i += 1;
            }
            if i >= n {
                return -1;
            }
        } else if ch == b'#' && (i == 0 || is_ws(t[i - 1])) {
            let e = index_of(t, b'\n', i, n);
            if e < 0 {
                return -1;
            }
            i = e as usize;
        } else if ch == b'{' {
            depth += 1;
        } else if ch == b'}' {
            depth -= 1;
            if depth == 0 {
                return i as i64;
            }
        }
        i += 1;
    }
    -1
}

// ---------------------------------------------------------------- heredocs
// t[a..b] onto out
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    out.push_str(&t[a..b]);
    out
}

// heredocSubstitutions(t[a..b]) joined by ' ' onto out
fn push_substitutions(mut out: String, src: &str, a: usize, b: usize) -> String {
    let t = src.as_bytes();
    let mut first = true;
    let mut i = a;
    while i < b {
        let ch = t[i];
        if ch == b'\\' {
            i += 1;
        } else if ch == b'$' && i + 1 < b && t[i + 1] == b'(' {
            let end = close_paren(t, i + 1, b, false);
            if end >= 0 {
                if !first {
                    out.push(' ');
                }
                first = false;
                out.push_str(&src[i..end as usize + 1]);
                i = end as usize;
            }
        } else if ch == b'`' {
            let mut end = i + 1;
            while end < b && t[end] != b'`' {
                end += if t[end] == b'\\' { 2 } else { 1 };
            }
            if end < b {
                if !first {
                    out.push(' ');
                }
                first = false;
                out.push_str(&src[i..end + 1]);
                i = end;
            }
        }
        i += 1;
    }
    out
}

// one heredoc match at p (the replaced span and its parts); end < 0 is no match
#[derive(Clone, Copy)]
struct Here {
    end: i64,
    quoted: bool,
    rest_start: usize,
    rest_end: usize,
    body_start: usize,
    body_end: usize,
}

fn no_here() -> Here {
    Here { end: -1, quoted: false, rest_start: 0, rest_end: 0, body_start: 0, body_end: 0 }
}

// `^[ \t]*TAG[ \t]*$` at e (multiline), TAG = t[ts..ts+tl]: the match end, or -1
fn closing_at(t: &[u8], e: usize, ts: usize, tl: usize) -> i64 {
    if !line_start(t, e) {
        return -1;
    }
    let mut j = skip_blank(t, e);
    if j + tl > t.len() {
        return -1;
    }
    let mut k = 0;
    while k < tl {
        if t[j + k] != t[ts + k] {
            return -1;
        }
        k += 1;
    }
    j = skip_blank(t, j + tl);
    if j == t.len() || is_term(t, j) { j as i64 } else { -1 }
}

// /(?<!<)<<(?!<)-?[ \t]*(['"]?)([A-Za-z_]\w*)\1([^\n]*)\n([\s\S]*?)^[ \t]*\2[ \t]*$/m at p
fn heredoc_at(t: &[u8], p: usize) -> Here {
    let n = t.len();
    if p + 1 >= n || t[p] != b'<' || t[p + 1] != b'<' || (p > 0 && t[p - 1] == b'<') || (p + 2 < n && t[p + 2] == b'<') {
        return no_here();
    }
    let mut q = p + 2;
    if q < n && t[q] == b'-' {
        q += 1;
    }
    q = skip_blank(t, q);
    let mut quote: u8 = 0;
    if q < n && (t[q] == b'\'' || t[q] == b'"') {
        quote = t[q];
        q += 1;
    }
    let ts = q;
    if ts >= n || !(is_alpha(t[ts]) || t[ts] == b'_') {
        return no_here();
    }
    let mut te = ts + 1;
    while te < n && is_word(t[te]) {
        te += 1;
    }
    if quote != 0 {
        if te >= n || t[te] != quote {
            return no_here();
        }
        let nl = index_of(t, b'\n', te + 1, n);
        if nl < 0 {
            return no_here();
        }
        let bs = nl as usize + 1;
        let mut e = bs;
        while e <= n {
            let end = closing_at(t, e, ts, te - ts);
            if end >= 0 {
                return Here { end, quoted: true, rest_start: te + 1, rest_end: nl as usize, body_start: bs, body_end: e };
            }
            e += 1;
        }
        return no_here();
    }
    let nl = index_of(t, b'\n', te, n);
    if nl < 0 {
        return no_here();
    }
    let bs = nl as usize + 1;
    let mut tl = te - ts;
    while tl >= 1 {
        let mut e = bs;
        while e <= n {
            let end = closing_at(t, e, ts, tl);
            if end >= 0 {
                return Here { end, quoted: false, rest_start: ts + tl, rest_end: nl as usize, body_start: bs, body_end: e };
            }
            e += 1;
        }
        tl -= 1;
    }
    no_here()
}

// source.replace(heredoc regex /gm, ...)
fn without_heredocs(src: &str) -> String {
    let t = src.as_bytes();
    let n = t.len();
    let mut out = String::with_capacity(n);
    let mut copied = 0;
    let mut p = 0;
    while p < n {
        let m = heredoc_at(t, p);
        if m.end >= 0 {
            out.push_str(&src[copied..p]);
            if !m.quoted {
                out.push(' ');
                out = push_substitutions(out, src, m.body_start, m.body_end);
                out.push(' ');
            }
            out.push_str(&src[m.rest_start..m.rest_end]);
            copied = m.end as usize;
            p = m.end as usize;
        } else {
            p += 1;
        }
    }
    out.push_str(&src[copied..n]);
    out
}

// /@(['"])[ \t]*\r?\n[\s\S]*?\r?\n[ \t]*\1@/ at p: the match end, or -1
fn here_string_at(t: &[u8], p: usize) -> i64 {
    let n = t.len();
    if p + 1 >= n || t[p] != b'@' || (t[p + 1] != b'\'' && t[p + 1] != b'"') {
        return -1;
    }
    let quote = t[p + 1];
    let mut j = skip_blank(t, p + 2);
    if j < n && t[j] == b'\r' && j + 1 < n && t[j + 1] == b'\n' {
        j += 2;
    } else if j < n && t[j] == b'\n' {
        j += 1;
    } else {
        return -1;
    }
    let mut e = j;
    while e < n {
        if t[e] == b'\n' {
            let k = skip_blank(t, e + 1);
            if k + 1 < n && t[k] == quote && t[k + 1] == b'@' {
                return (k + 2) as i64;
            }
        }
        e += 1;
    }
    -1
}

// source.replace(here-string regex /g, "''")
fn without_here_strings(src: &str) -> String {
    let t = src.as_bytes();
    let n = t.len();
    let mut out = String::with_capacity(n);
    let mut copied = 0;
    let mut p = 0;
    while p < n {
        let end = here_string_at(t, p);
        if end >= 0 {
            out.push_str(&src[copied..p]);
            out.push_str("''");
            copied = end as usize;
            p = end as usize;
        } else {
            p += 1;
        }
    }
    out.push_str(&src[copied..n]);
    out
}

// ---------------------------------------------------------------- env -S
fn env_escape(b: u8) -> u8 {
    if b == b'f' {
        12
    } else if b == b'n' {
        10
    } else if b == b'r' {
        13
    } else if b == b't' {
        9
    } else if b == b'v' {
        11
    } else {
        0
    }
}

fn push_word(lx: &mut Lexed, w: String) {
    lx.words.push(w);
}

// an unsure word ("\0")
fn unsure_word() -> String {
    "\0".to_string()
}

// envSplitWords(text) pushed onto lx.words; false is undefined
fn env_split(text: &str, windows: bool, lx: &mut Lexed) -> bool {
    let t = text.as_bytes();
    let n = t.len();
    let mut word = String::new();
    let mut in_word = false;
    let mut stopped = false;
    let mut i = 0;
    while i < n && !stopped {
        let ch = t[i];
        if ch == b'\'' {
            let end = index_of(t, b'\'', i + 1, n);
            if end < 0 {
                return false;
            }
            word.push_str(&text[i + 1..end as usize]);
            in_word = true;
            i = end as usize;
        } else if ch == b'"' {
            in_word = true;
            i += 1;
            while i < n && t[i] != b'"' {
                if t[i] == b'\\' && !windows {
                    if i + 1 >= n {
                        return false;
                    }
                    if t[i + 1] == b'c' {
                        stopped = true;
                        break;
                    }
                    if t[i + 1] == b'_' {
                        word.push(' ');
                        i += 1;
                    } else if env_escape(t[i + 1]) != 0 {
                        word.push(env_escape(t[i + 1]) as char);
                        i += 1;
                    } else {
                        let ce = char_end(t, i + 1);
                        word.push_str(&text[i + 1..ce]);
                        i = ce - 1;
                    }
                } else {
                    let ce = char_end(t, i);
                    word.push_str(&text[i..ce]);
                    i = ce - 1;
                }
                i += 1;
            }
            if !stopped && i >= n {
                return false;
            }
        } else if ch == b'\\' && !windows {
            if i + 1 >= n {
                return false;
            }
            if t[i + 1] == b'c' {
                stopped = true;
                break;
            }
            if t[i + 1] == b'_' {
                if in_word {
                    push_word(lx, std::mem::take(&mut word));
                    in_word = false;
                }
                i += 1;
            } else if env_escape(t[i + 1]) != 0 {
                word.push(env_escape(t[i + 1]) as char);
                in_word = true;
                i += 1;
            } else {
                let ce = char_end(t, i + 1);
                word.push_str(&text[i + 1..ce]);
                in_word = true;
                i = ce - 1;
            }
        } else if ch == b'#' && !in_word {
            break;
        } else if is_ws(ch) {
            if in_word {
                push_word(lx, std::mem::take(&mut word));
                in_word = false;
            }
        } else {
            let ce = char_end(t, i);
            word.push_str(&text[i..ce]);
            in_word = true;
            i = ce - 1;
        }
        i += 1;
    }
    if in_word {
        push_word(lx, word);
    }
    true
}

// ---------------------------------------------------------------- words
// /^\(\s*\)/ at i: the index of ")", or -1
fn empty_parens(t: &[u8], i: usize) -> i64 {
    let j = skip_ws(t, i + 1);
    if j < t.len() && t[j] == b')' { j as i64 } else { -1 }
}

fn push_end(lx: &mut Lexed, v: i64) {
    lx.ends.push(v);
}

fn push_nest(lx: &mut Lexed, s: i64, e: i64) {
    lx.nest.push(s);
    lx.nest.push(e);
}

// The scan loop: words of every simple command (ends[k] closes command k) and the nested texts as start/end pairs.
// false is undefined (an unmatched quote or substitution, or a final escape).
fn split_words(src: &str, windows: bool, lx: &mut Lexed) -> bool {
    let t = src.as_bytes();
    let n = t.len();
    let escape = if windows { b'`' } else { b'\\' };
    let mut word = String::new();
    let mut in_word = false;
    let mut unsure = false;
    let mut cmd_start: usize = 0;
    let mut i = 0;
    while i < n {
        let ch = t[i];
        if ch == escape {
            if i + 1 >= n {
                return false;
            }
            if windows && t[i + 1] == b'\r' && i + 2 < n && t[i + 2] == b'\n' {
                i += 2;
            } else if t[i + 1] != b'\n' {
                let ce = char_end(t, i + 1);
                word.push_str(&src[i + 1..ce]);
                in_word = true;
                i = ce - 1;
            } else {
                i += 1;
            }
        } else if ch == b'\'' {
            let mut k = i + 1;
            let mut run = k;
            let mut closed = false;
            while k < n {
                if t[k] == b'\'' {
                    if windows && k + 1 < n && t[k + 1] == b'\'' {
                        word.push_str(&src[run..k + 1]);
                        k += 2;
                        run = k;
                        continue;
                    }
                    closed = true;
                    break;
                }
                k += 1;
            }
            if !closed {
                return false;
            }
            word.push_str(&src[run..k]);
            in_word = true;
            i = k;
        } else if ch == b'"' {
            in_word = true;
            i += 1;
            while i < n {
                let c = t[i];
                if c == b'"' {
                    if windows && i + 1 < n && t[i + 1] == b'"' {
                        word.push('"');
                        i += 2;
                        continue;
                    }
                    break;
                }
                if c == escape && (windows || (i + 1 < n && (t[i + 1] == b'$' || t[i + 1] == b'`' || t[i + 1] == b'"' || t[i + 1] == b'\\' || t[i + 1] == b'\n'))) {
                    if i + 1 < n && (t[i + 1] != b'\n' || windows) {
                        let ce = char_end(t, i + 1);
                        word.push_str(&src[i + 1..ce]);
                        i = ce - 1;
                    } else {
                        i += 1;
                    }
                } else if !windows && c == b'`' {
                    let end = index_of(t, b'`', i + 1, n);
                    if end < 0 {
                        return false;
                    }
                    push_nest(lx, (i + 1) as i64, end);
                    unsure = true;
                    i = end as usize;
                } else if c == b'$' && i + 1 < n && t[i + 1] == b'(' {
                    let end = close_paren(t, i + 1, n, windows);
                    if end < 0 {
                        return false;
                    }
                    push_nest(lx, (i + 2) as i64, end);
                    unsure = true;
                    i = end as usize;
                } else {
                    if c == b'$' {
                        unsure = true;
                    }
                    let ce = char_end(t, i);
                    word.push_str(&src[i..ce]);
                    i = ce - 1;
                }
                i += 1;
            }
            if i >= n {
                return false;
            }
        } else if !windows && ch == b'`' {
            let end = index_of(t, b'`', i + 1, n);
            if end < 0 {
                return false;
            }
            push_nest(lx, (i + 1) as i64, end);
            unsure = true;
            in_word = true;
            i = end as usize;
        } else if ch == b'$' && i + 1 < n && t[i + 1] == b'(' {
            let end = close_paren(t, i + 1, n, windows);
            if end < 0 {
                return false;
            }
            push_nest(lx, (i + 2) as i64, end);
            unsure = true;
            in_word = true;
            i = end as usize;
        } else if ch == b'$' {
            unsure = true;
            word.push('$');
            in_word = true;
        } else if ch == b'#' && !in_word {
            let end = index_of(t, b'\n', i, n);
            if end < 0 {
                break;
            }
            i = end as usize - 1;
        } else if !windows && ch == b'(' && empty_parens(t, i) >= 0 && function_name(&lx.words, cmd_start, in_word) {
            if in_word {
                word = String::new();
                in_word = false;
                unsure = false;
            } else {
                lx.words.pop();
            }
            i = empty_parens(t, i) as usize;
        } else if ch == b';' || ch == b'&' || ch == b'|' || ch == b'\n' || ch == b'(' || ch == b')' {
            if in_word {
                push_word(lx, if unsure { unsure_word() } else { std::mem::take(&mut word) });
            }
            word = String::new();
            in_word = false;
            unsure = false;
            if lx.words.len() > cmd_start {
                push_end(lx, lx.words.len() as i64);
                cmd_start = lx.words.len();
            }
        } else if is_ws(ch) {
            if in_word {
                push_word(lx, if unsure { unsure_word() } else { std::mem::take(&mut word) });
            }
            word = String::new();
            in_word = false;
            unsure = false;
        } else {
            let ce = char_end(t, i);
            word.push_str(&src[i..ce]);
            in_word = true;
            i = ce - 1;
        }
        i += 1;
    }
    if in_word {
        push_word(lx, if unsure { unsure_word() } else { word });
    }
    if lx.words.len() > cmd_start {
        push_end(lx, lx.words.len() as i64);
    }
    true
}

// the words before "(" are one name, or "function" and a name (the word in progress counts; unsure words compare as "\0")
fn function_name(words: &[String], cmd_start: usize, in_word: bool) -> bool {
    let count = words.len() - cmd_start + if in_word { 1 } else { 0 };
    count == 1 || (count == 2 && words[cmd_start] == "function")
}

// ---------------------------------------------------------------- scan
// scan(source, windows, depth); measure 3 * (4 - depth) + 2
fn scan(source: &str, windows: bool, depth: i64, keys: &[String]) -> Hit {
    if depth > 3 {
        return no_hit();
    }
    let text = if windows { without_here_strings(source) } else { without_heredocs(source) };
    let mut lx = Lexed { words: Vec::new(), ends: Vec::new(), nest: Vec::new() };
    if !split_words(&text, windows, &mut lx) {
        return no_hit();
    }
    let fuel = text.len() as i64 + 2;
    let count = lx.ends.len();
    let mut start: usize = 0;
    let mut k = 0;
    while k < count {
        let end = lx.ends[k] as usize;
        let found = executed(&mut lx, start, end, windows, depth, keys, fuel);
        if found.kind != NONE {
            return found;
        }
        start = end;
        k += 1;
    }
    let mut j = 0;
    while j + 1 < lx.nest.len() {
        let (s, e) = (lx.nest[j] as usize, lx.nest[j + 1] as usize);
        let found = scan(&text[s..e], windows, depth + 1, keys);
        if found.kind != NONE {
            return found;
        }
        j += 2;
    }
    no_hit()
}

// scan(join(words[a..b]), depth + 1); measure 3 * (4 - depth)
fn scan_joined(words: &[String], a: usize, b: usize, windows: bool, depth: i64, keys: &[String]) -> Hit {
    let joined = join(words, a, b);
    scan(&joined, windows, depth + 1, keys)
}

fn script_hit(w: &str, windows: bool) -> Hit {
    Hit { kind: SCRIPT, name: last_name(w, windows) }
}

// w[from..] as a String
fn tail(w: &str, from: usize) -> String {
    push_span(String::new(), w, from, w.len())
}

// executed(words[from..to]); the TS tail calls (function body, launchers, wrappers, env -S) are turns of the loop,
// each one dropping at least one word (sum of word lengths + 1 falls, and starts below fuel). Measure 3 * (4 - depth) + 1.
fn executed(lx: &mut Lexed, from0: usize, to0: usize, windows: bool, depth: i64, keys: &[String], fuel0: i64) -> Hit {
    let mut from = from0;
    let mut to = to0;
    let mut fuel = fuel0;
    while fuel > 0 {
        fuel -= 1;
        let mut at = from;
        while at < to && !is_unsure(&lx.words[at]) && (is_assign(&lx.words[at]) || is_redirect(&lx.words[at])) {
            at += 1;
        }
        if at >= to || is_unsure(&lx.words[at]) {
            return no_hit();
        }
        if lx.words[at] == "function" && to > at + 1 {
            from = at + 2;
            if from < to && lx.words[from] == "{" {
                from += 1;
            }
            continue;
        }
        let name: String = last_name(&lx.words[at], windows);
        if is_shell_script(keys, &name) {
            return Hit { kind: SCRIPT, name };
        }
        if windows {
            if key_is(&name, true, ".") || key_is(&name, true, "call") || key_is(&name, true, "start") || key_is(&name, true, "start-process") || key_is(&name, true, "saps") {
                from = skip_launcher(&lx.words, at + 1, to);
                continue;
            }
            if key_is(&name, true, "iex") || key_is(&name, true, "invoke-expression") {
                return scan_joined(&lx.words, at + 1, to, windows, depth, keys);
            }
            if key_is(&name, true, "cmd") {
                let mut f = at + 1;
                while f < to && !is_cmd_flag(&lx.words[f]) {
                    f += 1;
                }
                if f >= to {
                    return no_hit();
                }
                return scan_joined(&lx.words, f + 1, to, windows, depth, keys);
            }
            if key_is(&name, true, "powershell") || key_is(&name, true, "pwsh") {
                let mut next = at + 1;
                while next < to {
                    let item = lx.words[next].as_str();
                    if is_unsure(item) {
                        return no_hit();
                    }
                    if is_dash_prefix(item, "-command") {
                        return scan_joined(&lx.words, next + 1, to, windows, depth, keys);
                    }
                    if is_dash_prefix(item, "-file") {
                        if next + 1 < to && is_shell_script(keys, &last_name(&lx.words[next + 1], windows)) {
                            return script_hit(&lx.words[next + 1], windows);
                        }
                        return no_hit();
                    }
                    next += 1;
                }
                return no_hit();
            }
        }
        let wrapper = wrapper_code(&name);
        if wrapper != W_NONE {
            if wrapper == W_COMMAND {
                let mut r = at + 1;
                while r < to {
                    if is_lookup_flag(&lx.words[r]) {
                        return no_hit();
                    }
                    r += 1;
                }
            }
            let mut next = at + 1;
            let mut split = false;
            while next < to && !is_unsure(&lx.words[next]) {
                let item = lx.words[next].as_str();
                if wrapper == W_ENV && is_split_option(item) {
                    let bare = item == "-S" || item == "--split-string";
                    if bare && (next + 1 >= to || is_unsure(&lx.words[next + 1])) {
                        return no_hit();
                    }
                    let text: String = if bare {
                        tail(&lx.words[next + 1], 0)
                    } else if starts(item, "--split-string=") {
                        tail(item, 15)
                    } else {
                        tail(item, 2)
                    };
                    if is_unsure(&text) {
                        return no_hit();
                    }
                    let after = if bare { next + 2 } else { next + 1 };
                    let base = lx.words.len();
                    if !env_split(&text, windows, lx) {
                        return no_hit();
                    }
                    let mut r = after;
                    while r < to {
                        let copy = tail(&lx.words[r], 0);
                        push_word(lx, copy);
                        r += 1;
                    }
                    from = base;
                    to = lx.words.len();
                    split = true;
                    break;
                }
                if starts(item, "-") && item != "-" {
                    next += if wrapper_value(wrapper, item) { 2 } else { 1 };
                } else if is_assign(item) || ((wrapper == W_TIMEOUT || wrapper == W_NICE) && is_duration(item)) {
                    next += 1;
                } else {
                    break;
                }
            }
            if !split {
                from = next.min(to);
            }
            continue;
        }
        let engine = engine_code(&name, windows);
        if engine != E_NONE && engine_run(engine, &lx.words, at + 1, to) {
            return Hit { kind: ENGINE, name: key_of(&name, windows) };
        }
        if name == "eval" {
            return scan_joined(&lx.words, at + 1, to, windows, depth, keys);
        }
        if is_interpreter(&name) {
            let mut next = at + 1;
            while next < to {
                let item = lx.words[next].as_str();
                if is_unsure(item) {
                    return no_hit();
                }
                if is_command_flag(item) {
                    if next + 1 >= to || is_unsure(&lx.words[next + 1]) {
                        return no_hit();
                    }
                    return scan(&lx.words[next + 1].clone(), windows, depth + 1, keys);
                }
                if !starts(item, "-") {
                    if is_shell_script(keys, &last_name(item, windows)) {
                        return script_hit(item, windows);
                    }
                    return no_hit();
                }
                next += 1;
            }
        }
        return no_hit();
    }
    no_hit()
}

// ---------------------------------------------------------------- function definitions
// one definition head: start (after the separator) and open (after the head and its white space); found false is none
#[derive(Clone, Copy)]
struct Head {
    found: bool,
    start: usize,
    open: usize,
}

fn is_head_sep(b: u8) -> bool {
    b == b';' || b == b'&' || b == b'|' || b == b'(' || b == b'{' || b == b'\n'
}

// [^\s;&|(){}] (POSIX) or [^\s;{(] (win32)
fn is_name_byte(b: u8, windows: bool) -> bool {
    if windows {
        !(is_ws(b) || b == b';' || b == b'{' || b == b'(')
    } else {
        !(is_ws(b) || b == b';' || b == b'&' || b == b'|' || b == b'(' || b == b')' || b == b'{' || b == b'}')
    }
}

// the definition alternatives at q: the end before the trailing \s*, or -1
fn head_body_at(t: &[u8], q: usize, windows: bool) -> i64 {
    let n = t.len();
    let word = b"function";
    let mut fun = q + 8 <= n;
    let mut k = 0;
    while fun && k < 8 {
        if (windows && lower(t[q + k]) != word[k]) || (!windows && t[q + k] != word[k]) {
            fun = false;
        }
        k += 1;
    }
    if fun && q + 8 < n && is_ws(t[q + 8]) {
        let r = skip_ws(t, q + 8);
        let mut c = r;
        while c < n && is_name_byte(t[c], windows) {
            c += 1;
        }
        if c > r {
            if !windows {
                let g = skip_ws(t, c);
                if g < n && t[g] == b'(' {
                    let g2 = skip_ws(t, g + 1);
                    if g2 < n && t[g2] == b')' {
                        c = g2 + 1;
                    }
                }
            }
            return c as i64;
        }
    }
    if windows || q >= n || !(is_alpha(t[q]) || t[q] == b'_') {
        return -1;
    }
    let mut c = q + 1;
    while c < n && (is_word(t[c]) || t[c] == b'.' || t[c] == b':' || t[c] == b'+' || t[c] == b'-') {
        c += 1;
    }
    c = skip_ws(t, c);
    if c >= n || t[c] != b'(' {
        return -1;
    }
    c = skip_ws(t, c + 1);
    if c >= n || t[c] != b')' {
        return -1;
    }
    (c + 1) as i64
}

// head.exec(text) (no g flag: the first match from 0)
fn find_head(t: &[u8], windows: bool) -> Head {
    let n = t.len();
    let mut p = 0;
    while p < n {
        if p == 0 {
            let end = head_body_at(t, skip_ws(t, 0), windows);
            if end >= 0 {
                return Head { found: true, start: 0, open: skip_ws(t, end as usize) };
            }
        }
        if is_head_sep(t[p]) {
            let end = head_body_at(t, skip_ws(t, p + 1), windows);
            if end >= 0 {
                return Head { found: true, start: p + 1, open: skip_ws(t, end as usize) };
            }
        }
        p += 1;
    }
    Head { found: false, start: 0, open: 0 }
}

// withoutFunctionDefinitions; None is undefined
fn without_function_definitions(source: &str, windows: bool) -> Option<String> {
    let mut text = source.to_string();
    let mut guard = 0;
    while guard < 1000 {
        let t = text.as_bytes();
        let n = t.len();
        let head = find_head(t, windows);
        if !head.found {
            return Some(text);
        }
        let mut open = head.open;
        if windows && open < n && t[open] == b'(' {
            let close = close_paren(t, open, n, true);
            if close < 0 {
                return None;
            }
            open = skip_ws(t, close as usize + 1);
        }
        if open >= n || t[open] != b'{' {
            return None;
        }
        let close = close_brace(t, open, windows);
        if close < 0 {
            return None;
        }
        let mut next = String::with_capacity(n);
        next.push_str(&text[..head.start]);
        next.push(';');
        next.push_str(&text[close as usize + 1..]);
        text = next;
        guard += 1;
    }
    None
}

// ---------------------------------------------------------------- entries
pub fn shell_delegation_target_name(source: &str, windows: bool, keys: &[String]) -> Option<String> {
    let hit = scan(source, windows, 0, keys);
    if hit.kind == NONE { None } else { Some(hit.name) }
}

pub fn shell_delegation_target_kind(source: &str, windows: bool, keys: &[String]) -> i64 {
    scan(source, windows, 0, keys).kind
}

pub fn shell_delegation_mark(source: &str, windows: bool, keys: &[String]) -> Option<String> {
    match without_function_definitions(source, windows) {
        None => None,
        Some(rest) => {
            let hit = scan(&rest, windows, 0, keys);
            if hit.kind == NONE { None } else { Some(hit.name) }
        }
    }
}
