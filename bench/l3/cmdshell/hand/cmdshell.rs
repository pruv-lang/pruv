// LMAP-EX hand Rust: Lair 5ee126a9 src/backend/command-run.ts (TRUSTED_SHELL_FOLDERS l17, chooseShell l26,
// MODEL_AUTH_ENV l55, commandEnvironment l62, commandResultFile l105, the runCommand outcome half l119) and
// src/backend/shell-delegation-guard.ts (shellGuardFolder l20, scriptText l24, isGuardFile l32, writeIfChanged l40,
// guardFileName l48, prepareShellDelegationGuard l56), the decision halves. Written first; root.pruv has the same fns
// in the same order. Codes: platform 0 darwin, 1 linux, 2 win32, 3 other; shell 0 PowerShell, 1 the given $SHELL,
// 2 /bin/zsh, 3 /bin/sh; phase 0 not-started, 1 reported, 2 unconfirmed.
#![allow(dead_code)]
use std::collections::HashSet;
use std::fmt::Write;

// ---------------------------------------------------------------- shared byte helpers
/// ASCII upper case of a byte (the non-u /i regex fold: no non-ASCII char folds onto ASCII).
fn upper(b: u8) -> u8 {
    if b >= 97 && b <= 122 {
        return b - 32;
    }
    b
}

/// Whether t starts with lit, byte for byte.
fn starts(t: &str, lit: &str) -> bool {
    let (t, l) = (t.as_bytes(), lit.as_bytes());
    if l.len() > t.len() {
        return false;
    }
    let mut k = 0;
    while k < l.len() {
        if t[k] != l[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// Whether t[at..at + len(lit)] equals the upper-case ASCII lit after upper-casing.
fn fold_at(t: &str, at: usize, lit: &str) -> bool {
    let (t, l) = (t.as_bytes(), lit.as_bytes());
    let mut k = 0;
    while k < l.len() {
        if upper(t[at + k]) != l[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// Whether t[from..] holds no JS line terminator (\n, \r, U+2028, U+2029): `.` does not match them.
fn no_terminator(t: &str, from: usize) -> bool {
    let b = t.as_bytes();
    let mut i = from;
    while i < b.len() {
        let c = b[i];
        if c == 10 || c == 13 {
            return false;
        }
        if c == 0xE2 && i + 2 < b.len() && b[i + 1] == 0x80 && (b[i + 2] == 0xA8 || b[i + 2] == 0xA9) {
            return false;
        }
        i += 1;
    }
    true
}

/// out += t with every `'` written as `'\''` (the shell single-quote escape).
fn push_quoted(mut out: String, t: &str) -> String {
    let b = t.as_bytes();
    let mut from = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == 39 {
            out.push_str(&t[from..i]);
            out.push_str("'\\''");
            from = i + 1;
        }
        i += 1;
    }
    out.push_str(&t[from..]);
    out
}


/// An owned copy of a text (the set takes owned keys).
fn own(s: &str) -> String {
    s.to_owned()
}

// ---------------------------------------------------------------- command-run.ts
/// TRUSTED_SHELL_FOLDERS.some(folder => path.startsWith(folder)) (l17, l34, l38)
fn under_trusted(path: &str) -> bool {
    let folders: [&str; 4] = ["/bin/", "/usr/bin/", "/usr/local/bin/", "/opt/homebrew/bin/"];
    let mut k = 0;
    while k < 4 {
        if starts(path, folders[k]) {
            return true;
        }
        k += 1;
    }
    false
}

/// chooseShell (l26-41): the shell code. given = env.SHELL ('' when absent), real = realpathSync(given) ('' when it
/// threw), is_file = statSync(real).isFile() (false when it threw), zsh = existsSync('/bin/zsh').
pub fn shell_pick(platform: i64, given: &str, real: &str, is_file: bool, zsh: bool) -> i64 {
    if platform == 2 {
        return 0;
    }
    if given.len() > 0 && under_trusted(given) && is_file && under_trusted(real) {
        return 1;
    }
    if zsh {
        return 2;
    }
    3
}

/// The posix `-lc` text (l43-45): the guard PATH prefix (guard '' = no folder), then the command.
pub fn lc_arg(guard: &str, command: &str) -> String {
    let mut o = String::new();
    if guard.len() > 0 {
        o.push_str("PATH='");
        o = push_quoted(o, guard);
        o.push_str("':\"$PATH\"; export PATH\n");
    }
    o.push_str(command);
    o
}

/// The win32 `-Command` text (l30).
pub fn ps_command(command: &str) -> String {
    let mut o = String::new();
    o.push_str("$global:LASTEXITCODE = $null\n");
    o.push_str(command);
    o.push_str("\n$__lairOk = $?\nif ($null -ne $LASTEXITCODE) { exit $LASTEXITCODE }\nif ($__lairOk) { exit 0 } else { exit 1 }");
    o
}

/// MODEL_AUTH_ENV.test(key) (l55)
fn model_auth(key: &str) -> bool {
    let names: [&str; 18] = ["CLAUDE_CODE_OAUTH_TOKEN", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX",
        "CLAUDE_CONFIG_DIR", "CODEX_HOME", "CODEX_API_KEY", "CODEX_ACCESS_TOKEN", "OPENAI_API_KEY", "OPENAI_BASE_URL",
        "OPENAI_API_BASE", "OPENAI_ORG_ID", "OPENAI_ORGANIZATION", "OPENAI_PROJECT", "OPENAI_FEDERATION_RULE_ID",
        "OPENAI_IDENTITY_TOKEN_FILE", "OPENAI_WORKLOAD_IDENTITY_CONTEXT", "GEMINI_API_KEY", "KIRO_HOME"];
    let heads: [&str; 3] = ["ANTHROPIC_", "GROK_", "XAI_"];
    let mut k = 0;
    while k < 18 {
        if key.len() == names[k].len() && fold_at(key, 0, names[k]) {
            return true;
        }
        k += 1;
    }
    let mut h = 0;
    while h < 3 {
        if key.len() >= heads[h].len() && fold_at(key, 0, heads[h]) && no_terminator(key, heads[h].len()) {
            return true;
        }
        h += 1;
    }
    false
}

/// Whether commandEnvironment keeps the key (l64-66).
pub fn env_keep(key: &str) -> bool {
    if key.len() >= 10 && fold_at(key, 0, "LAIR_NEXT_") {
        return false;
    }
    if key.len() >= 12 && fold_at(key, 0, "LAIR_REMOTE_") {
        return false;
    }
    if key == "ELECTRON_RUN_AS_NODE" || key == "NODE_OPTIONS" {
        return false;
    }
    !model_auth(key)
}

/// env_keep over the host key column: 1 keep, 0 drop.
pub fn env_keep_mask(keys: &Vec<String>) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < keys.len() {
        out.push(env_keep(&keys[i]) as i64);
        i += 1;
    }
    out
}

/// commandResultFile (l105)
pub fn result_file(output: &str) -> String {
    let mut o = String::new();
    o.push_str(output);
    o.push_str(".result.json");
    o
}

/// The settled phase of runCommand per event (0 fork threw, 1 ready timer, 2 run / stop send threw, 3 exit with
/// spawnError, 4 child error, 5 child exit without report, 6 exit report): `failed()` l133-136 and the callers.
pub fn outcome_phase(event: i64, run_sent: bool, run_delivered: bool, unconfirmed: bool) -> i64 {
    if event == 6 {
        return 1;
    }
    if event == 2 {
        if run_delivered {
            return 2;
        }
        return 0;
    }
    if event == 3 {
        if unconfirmed {
            return 2;
        }
        return 0;
    }
    if run_sent {
        return 2;
    }
    0
}

/// `reaped`: the report's `message.reaped !== false` (field 0 = literal false), `reaped: false` on the child exit,
/// else `phase !== 'unconfirmed'`.
pub fn outcome_reaped(event: i64, phase: i64, reaped_field: i64) -> bool {
    if event == 6 {
        return reaped_field != 0;
    }
    if event == 5 {
        return false;
    }
    phase != 2
}

/// `stopped`: the report's `stopSent || message.stopped !== undefined`, else stopSent.
pub fn outcome_stopped(event: i64, stop_sent: bool, stopped_field: bool) -> bool {
    if event == 6 {
        return stop_sent || stopped_field;
    }
    stop_sent
}

// ---------------------------------------------------------------- shell-delegation-guard.ts
/// EXIT_CODE (l13)
pub fn exit_code() -> i64 {
    64
}

/// MESSAGE_KO (l14)
pub fn message_ko() -> &'static str {
    "이 앱 안에서는 셸로 모델 위임을 실행하지 않습니다. 앱의 위임 도구(delegate)로 맡기세요."
}

/// MESSAGE_EN (l15)
pub fn message_en() -> &'static str {
    "Model delegation is not run from the shell inside this app. Hand the task off with the app's delegation tool (delegate)."
}

/// The shellGuardFolder decision (l20, l67, l70): the folder is set when a name is registered.
pub fn guard_active(count: i64) -> bool {
    count > 0
}

/// scriptText (l24-29)
pub fn script_text(win32: bool) -> String {
    let mut o = String::new();
    if win32 {
        o.push_str("@echo off\r\nchcp 65001 >nul\r\necho ");
        o.push_str(message_ko());
        o.push_str(" 1>&2\r\necho ");
        o.push_str(message_en());
        o.push_str(" 1>&2\r\nexit /b ");
        let _ = write!(o, "{}", exit_code());
        o.push_str("\r\n");
        return o;
    }
    o.push_str("#!/bin/sh\nprintf '%s\\n' '");
    o.push_str(message_ko());
    o.push_str("' >&2\nprintf '%s\\n' '");
    o = push_quoted(o, message_en());
    o.push_str("' >&2\nexit ");
    let _ = write!(o, "{}", exit_code());
    o.push_str("\n");
    o
}

/// isGuardFile (l32-37): kind 0 lstat threw, 1 a file read as content, 2 not a file, 3 the read threw;
/// -1 undefined, 0 false, 1 true.
pub fn guard_file_state(kind: i64, content: &str, text: &str) -> i64 {
    if kind == 0 {
        return -1;
    }
    if kind != 1 {
        return 0;
    }
    (content == text) as i64
}

/// The mode prepareShellDelegationGuard writes with (l69).
pub fn guard_mode(win32: bool) -> i64 {
    if win32 {
        return 420;
    }
    493
}

/// writeIfChanged (l40-45): 0 skip (log), 1 write, 2 write + chmod, 3 chmod, 4 nothing.
pub fn write_step(state: i64, mode: i64) -> i64 {
    if state == 0 {
        return 0;
    }
    if state == -1 {
        if mode != 420 {
            return 2;
        }
        return 1;
    }
    if mode != 420 {
        return 3;
    }
    4
}

/// guardFileName (l48-50): win32 drops one `.sh` `.cmd` `.bat` `.ps1` `.exe` suffix (ASCII case-insensitive) and
/// adds `.cmd`.
pub fn guard_name(name: &str, win32: bool) -> String {
    let mut o = String::new();
    if !win32 {
        o.push_str(name);
        return o;
    }
    let exts: [&str; 5] = ["SH", "CMD", "BAT", "PS1", "EXE"];
    let b = name.as_bytes();
    let mut cut = b.len();
    let mut k = 0;
    while k < 5 {
        let n = exts[k].len();
        if b.len() > n && b[b.len() - n - 1] == 46 && fold_at(name, b.len() - n, exts[k]) {
            cut = b.len() - n - 1;
            break;
        }
        k += 1;
    }
    o.push_str(&name[..cut]);
    o.push_str(".cmd");
    o
}

/// The prepareShellDelegationGuard sets (l61, l66, l69) over host columns (wanted = guard_name of each registered name,
/// existing = readdir): slot i < len(wanted) is 1 for the first occurrence (write it), 0 for a duplicate; slot
/// len(wanted) + j is 1 when existing[j] is not wanted (remove it when its guard_file_state is 1).
pub fn guard_plan(wanted: &Vec<String>, existing: &Vec<String>) -> Vec<i64> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < wanted.len() {
        out.push(seen.insert(own(&wanted[i])) as i64);
        i += 1;
    }
    let mut j = 0;
    while j < existing.len() {
        out.push(!seen.contains(existing[j].as_str()) as i64);
        j += 1;
    }
    out
}
