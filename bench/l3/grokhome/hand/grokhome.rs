// LMAP-BM / LMAP-ZW hand Rust: Lair dc75b4738 src/backend/grok-home.ts, the pure pieces (tool tables, grokAsks,
// CONFIG, hookCommand / hookFile, RG_START_FAILURE / isRipgrepStartFailure, isGrepTool, the verdict of
// grepStartFailure, WORKER_SANDBOX / workerSandboxToml), written first. Text is UTF-8 and is scanned as bytes.
// Constants are fns (LMAPAL-G2); `name: string | undefined` is a (has, text) pair because Pruv refuses an
// `Option<str>` param (LMAPUZ-G1). `trim()` and `\s` are ASCII 9..13 and 32 (KD-1). The tail from `Run` on is
// bench/l3/keyredact/hand/keyredact.rs as of LMAP-ZP (local main b8380fd0), copied unchanged (redactProviderKeys
// and the fns it calls, plus is_ws / trim_lo / trim_hi / hex_digit / json_escaped). Same order as root.pruv.
#![allow(dead_code)]

const MAX_TEXT: usize = 1073741824;

// `process.platform`: only win32 changes the text here
#[derive(Clone, Copy, PartialEq)]
pub enum Platform {
    Darwin,
    Win32,
    Other,
}

// `decision: 'ask' | 'deny'`
#[derive(Clone, Copy, PartialEq)]
pub enum Decision {
    Ask,
    Deny,
}

#[derive(Clone, Copy, PartialEq)]
pub enum IssueKind {
    Start,
    Error,
}

// GrokSearchIssue: the result of grepStartFailure
pub struct GrepIssue {
    pub kind: IssueKind,
    pub text: String,
}

// ASK_TOOLS (l52)
fn ask_tool_at(i: usize) -> &'static str {
    if i == 0 {
        return "run_terminal_command";
    } else if i == 1 {
        return "write";
    } else if i == 2 {
        return "search_replace";
    } else if i == 3 {
        return "use_tool";
    } else if i == 4 {
        return "image_gen";
    } else if i == 5 {
        return "image_edit";
    } else if i == 6 {
        return "image_to_video";
    } else if i == 7 {
        return "reference_to_video";
    }
    return "workflow";
}

pub fn ask_tools() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(9);
    let mut i: usize = 0;
    while i < 9 {
        out.push(ask_tool_at(i).to_string());
        i = i + 1;
    }
    return out;
}

// DENY_TOOLS (l55)
fn deny_tool_at(i: usize) -> &'static str {
    if i == 0 {
        return "scheduler_create";
    } else if i == 1 {
        return "scheduler_delete";
    } else if i == 2 {
        return "send_feedback";
    }
    return "ask_user_question";
}

pub fn deny_tools() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(4);
    let mut i: usize = 0;
    while i < 4 {
        out.push(deny_tool_at(i).to_string());
        i = i + 1;
    }
    return out;
}

// tool.includes('__')
fn has_pair(tool: &str) -> bool {
    let t = tool.as_bytes();
    let mut i: usize = 0;
    while i + 1 < t.len() {
        if t[i] == 95 && t[i + 1] == 95 {
            return true;
        }
        i = i + 1;
    }
    return false;
}

// grokAsks (l59): ASK_SET.has(tool) is a linear find over the 9 names (LMAPBB-G1)
pub fn grok_asks(tool: &str) -> bool {
    let mut i: usize = 0;
    while i < 9 {
        if tool == ask_tool_at(i) {
            return true;
        }
        i = i + 1;
    }
    return has_pair(tool);
}

// CONFIG (l63)
pub fn config() -> &'static str {
    return "# Lair가 관리하는 파일이다. 앱이 요청마다 이 내용으로 다시 쓴다(Lair docs/notes/grok-engine-2026-09-24.md).\n[cli]\nauto_update = false\n\n[marketplace]\nofficial_marketplace_auto_installed = true\ndefault_skills_installs_purged = true\n\n[features]\ntelemetry = false\nfeedback = false\n\n[telemetry]\ntrace_upload = false\n\n[compat.claude]\nmcps = false\nhooks = false\n\n[compat.cursor]\nmcps = false\nhooks = false\n\n[session]\nload_envrc = false\n\n[toolset.bash]\nauto_background_on_timeout = false\n\n[ui]\npermission_mode = \"ask\"\n";
}

// hookCommand (l96): JSON.stringify({ decision, reason }) in `echo '…'` (win32) or `printf '%s' '…'`
pub fn hook_command(decision: Decision, reason: &str, platform: Platform) -> String {
    let mut word: &str = "ask";
    if decision == Decision::Deny {
        word = "deny";
    }
    let mut out = String::with_capacity(reason.len() + 44);
    if platform == Platform::Win32 {
        out.push_str("echo '");
    } else {
        out.push_str("printf '%s' '");
    }
    out.push_str("{\"decision\":\"");
    out.push_str(&json_escaped(word));
    out.push_str("\",\"reason\":\"");
    out.push_str(&json_escaped(reason));
    out.push_str("\"}'");
    return out;
}

// exact(names) of hookFile (l105): `^(a|b|…)$`; the names hold no char JSON.stringify escapes
fn push_exact(mut out: String, decision: Decision) -> String {
    out.push_str("^(");
    let mut n: usize = 9;
    if decision == Decision::Deny {
        n = 4;
    }
    let mut i: usize = 0;
    while i < n {
        if i > 0 {
            out.push('|');
        }
        if decision == Decision::Deny {
            out.push_str(deny_tool_at(i));
        } else {
            out.push_str(ask_tool_at(i));
        }
        i = i + 1;
    }
    out.push_str(")$");
    return out;
}

// one PreToolUse entry of hookFile, as JSON.stringify(…, null, 2) prints it at depth 3
fn push_entry(mut out: String, decision: Decision, text: &str, platform: Platform) -> String {
    out.push_str("      {\n        \"matcher\": \"");
    out = push_exact(out, decision);
    if decision == Decision::Ask {
        out.push_str("|__");
    }
    out.push_str("\",\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"");
    let command = hook_command(decision, text, platform);
    out.push_str(&json_escaped(&command));
    out.push_str("\",\n            \"timeout\": 10\n          }\n        ]\n      }");
    return out;
}

// hookFile (l104): ask / deny are engineText(ENGINE_TEXT.grokHook, 'en').ask / .deny
pub fn hook_file(ask: &str, deny: &str, platform: Platform) -> String {
    let mut out = String::with_capacity(720 + 2 * (ask.len() + deny.len()));
    out.push_str("{\n  \"hooks\": {\n    \"PreToolUse\": [\n");
    out = push_entry(out, Decision::Ask, ask, platform);
    out.push_str(",\n");
    out = push_entry(out, Decision::Deny, deny, platform);
    out.push_str("\n    ]\n  }\n}\n");
    return out;
}

// WORKER_SANDBOX (l246)
pub fn worker_sandbox() -> &'static str {
    return "lair-worker-strict";
}

// the five phrases of RG_START_FAILURE (l251), lower case
fn rg_phrase_at(i: usize) -> &'static str {
    if i == 0 {
        return "failed to launch rg";
    } else if i == 1 {
        return "ripgrep could not start";
    } else if i == 2 {
        return "ripgrep is not available on this worker";
    } else if i == 3 {
        return "failed to spawn ripgrep";
    }
    return "ensure ripgrep is installed";
}

// /i without the u flag folds ASCII only (README "Case folding")
fn lower_ascii(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    return c;
}

// phrase (lower case ASCII) occurs in text, ASCII case folded
fn has_phrase(text: &str, phrase: &str) -> bool {
    let t = text.as_bytes();
    let p = phrase.as_bytes();
    let mut i: usize = 0;
    while i + p.len() <= t.len() {
        let mut k: usize = 0;
        while k < p.len() {
            let c = t[i + k];
            let w = p[k];
            if lower_ascii(c) != w {
                break;
            }
            k = k + 1;
        }
        if k == p.len() {
            return true;
        }
        i = i + 1;
    }
    return false;
}

// RG_START_FAILURE.test(text) (l251)
pub fn rg_start_failure(text: &str) -> bool {
    let mut i: usize = 0;
    while i < 5 {
        if has_phrase(text, rg_phrase_at(i)) {
            return true;
        }
        i = i + 1;
    }
    return false;
}

// isRipgrepStartFailure (l252)
pub fn is_ripgrep_start_failure(detail: &str) -> bool {
    return rg_start_failure(detail);
}

// isGrepTool (l254): name?.trim().toLowerCase() === 'grep'
pub fn is_grep_tool(has: bool, name: &str) -> bool {
    if !has {
        return false;
    }
    let lo = trim_lo(name);
    let hi = trim_hi(name, lo);
    let t = name.as_bytes();
    if hi - lo != 4 {
        return false;
    }
    let g = t[lo];
    let r = t[lo + 1];
    let e = t[lo + 2];
    let p = t[lo + 3];
    return lower_ascii(g) == 103 && lower_ascii(r) == 114 && lower_ascii(e) == 101 && lower_ascii(p) == 112;
}

// text.replace(/\s+/g, ' ') with ASCII \s (KD-1)
fn collapse_ws(text: &str) -> String {
    let t = text.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < t.len() {
        let c = t[i];
        if is_ws(c) {
            out = push_span(out, text, from, i);
            out.push(' ');
            i = i + 1;
            while i < t.len() {
                let d = t[i];
                if !is_ws(d) {
                    break;
                }
                i = i + 1;
            }
            from = i;
        } else {
            i = i + 1;
        }
    }
    return push_span(out, text, from, t.len());
}

// the byte end of the first `units` UTF-16 units; a char that does not fit whole is left out (KD-S)
fn cut_units(t: &str, units: usize) -> usize {
    let b = t.as_bytes();
    if b.len() <= units {
        return b.len();
    }
    let mut n: usize = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        let mut w: usize = 0;
        if c >= 240 {
            w = 2;
        } else if c < 128 || c >= 192 {
            w = 1;
        }
        if w > 0 && n + w > units {
            return k;
        }
        n = n + w;
        k = k + 1;
    }
    return k;
}

// the kind of grepStartFailure (l268) over the trimmed err / body; None is undefined. The exit code can be negative.
fn verdict_of(code: Option<i64>, err: &str, body: &str) -> Option<IssueKind> {
    match code {
        Some(c) => {
            if c == 0 || c == 1 {
                return None;
            }
            if c < 0 {
                return Some(IssueKind::Start);
            }
            if rg_start_failure(err) {
                return Some(IssueKind::Start);
            }
            return Some(IssueKind::Error);
        }
        None => {
            if rg_start_failure(err) || rg_start_failure(body) {
                return Some(IssueKind::Start);
            }
            if err.len() > 0 {
                return Some(IssueKind::Error);
            }
            return None;
        }
    }
}

// the text of grepStartFailure (l274) over the trimmed err / body:
// redactProviderKeys((err || body).replace(/\s+/g, ' ')).slice(0, 300)
fn grep_short(err: &str, body: &str, keys: &[String], escaped: &[String]) -> String {
    let flat = if err.len() > 0 { collapse_ws(err) } else { collapse_ws(body) };
    let mut short = redact_provider_keys(&flat, keys, escaped);
    let end = cut_units(&short, 300);
    short.truncate(end);
    return short;
}

// grepStartFailure(update): err / body are stderrText(raw.stderr) / toolOutputText(content, rest) before trim
pub fn grep_start_failure(code: Option<i64>, err: &str, body: &str, keys: &[String], escaped: &[String]) -> Option<GrepIssue> {
    let elo = trim_lo(err);
    let ehi = trim_hi(err, elo);
    let blo = trim_lo(body);
    let bhi = trim_hi(body, blo);
    match verdict_of(code, &err[elo..ehi], &body[blo..bhi]) {
        Some(kind) => {
            let text = grep_short(&err[elo..ehi], &body[blo..bhi], keys, escaped);
            return Some(GrepIssue { kind: kind, text: text });
        }
        None => {
            return None;
        }
    }
}

// workerSandboxToml (l319): `\` `"` \n \t \r, the other C0 and 0x7f as \u00xx (lower case hex)
pub fn worker_sandbox_toml(vendor: &str) -> String {
    let v = vendor.as_bytes();
    let mut out = String::with_capacity(v.len() + 160);
    out.push_str("# Lair가 관리하는 파일이다. 앱이 요청마다 이 내용으로 다시 쓴다.\n[profiles.");
    out.push_str(worker_sandbox());
    out.push_str("]\nextends = \"strict\"\nread_write = [\"");
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < v.len() {
        let b = v[i];
        if b == 34 || b == 92 || b < 32 || b == 127 {
            out = push_span(out, vendor, from, i);
            out.push('\\');
            if b == 34 || b == 92 {
                out.push(b as char);
            } else if b == 10 {
                out.push('n');
            } else if b == 9 {
                out.push('t');
            } else if b == 13 {
                out.push('r');
            } else {
                out.push_str("u00");
                out.push(hex_digit(b / 16) as char);
                out.push(hex_digit(b % 16) as char);
            }
            from = i + 1;
        }
        i = i + 1;
    }
    out = push_span(out, vendor, from, v.len());
    out.push_str("\"]\n");
    return out;
}

// ---------------------------------------------------------------- bench/l3/keyredact/hand/keyredact.rs (b8380fd0), unchanged
// one [start, end) byte run to mask
pub struct Run {
    pub start: usize,
    pub end: usize,
}

// REDACTED (l27)
pub fn redacted() -> &'static str {
    "<redacted>"
}

fn is_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

fn trim_lo(t: &str) -> usize {
    let b = t.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        let c = b[i];
        if !is_ws(c) {
            break;
        }
        i += 1;
    }
    i
}

fn trim_hi(t: &str, lo: usize) -> usize {
    let b = t.as_bytes();
    let mut i: usize = b.len();
    while i > lo {
        let c = b[i - 1];
        if !is_ws(c) {
            break;
        }
        i -= 1;
    }
    i
}

// out += t[a..b] (a and b are always char boundaries: the cuts are at ASCII bytes or run ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && out.len() + (b - a) <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    out
}

fn hex_digit(d: u8) -> u8 {
    if d < 10 {
        return 48 + d;
    }
    87 + d
}

// JSON.stringify(value).slice(1, -1): `"` `\` and the controls below 0x20 are escaped; the rest is copied
fn json_escaped(value: &str) -> String {
    let v = value.as_bytes();
    let mut out = String::with_capacity(v.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < v.len() {
        let c = v[i];
        if c == 34 || c == 92 || c < 32 {
            out = push_span(out, value, from, i);
            out.push('\\');
            if c == 34 || c == 92 {
                out.push(c as char);
            } else if c == 8 {
                out.push('b');
            } else if c == 9 {
                out.push('t');
            } else if c == 10 {
                out.push('n');
            } else if c == 12 {
                out.push('f');
            } else if c == 13 {
                out.push('r');
            } else {
                out.push_str("u00");
                out.push(hex_digit(c / 16) as char);
                out.push(hex_digit(c % 16) as char);
            }
            from = i + 1;
        }
        i += 1;
    }
    push_span(out, value, from, v.len())
}

// text.indexOf(form, from) over bytes (form not empty)
fn index_of(text: &[u8], form: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + form.len() <= text.len() {
        if text[i] == form[0] {
            let mut k: usize = 1;
            while k < form.len() && text[i + k] == form[k] {
                k += 1;
            }
            if k == form.len() {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

// failureTable over the bytes of the pattern; fail[i] is written in order, so a push per i
pub fn failure_table(pattern: &str) -> Vec<usize> {
    let p = pattern.as_bytes();
    let mut fail: Vec<usize> = Vec::with_capacity(p.len());
    if !p.is_empty() {
        fail.push(0);
    }
    let mut k: usize = 0;
    let mut i: usize = 1;
    while i < p.len() {
        while k > 0 && p[i] != p[k] {
            k = fail[k - 1];
        }
        if p[i] == p[k] {
            k += 1;
        }
        fail.push(k);
        i += 1;
    }
    fail
}

// occurrenceRuns: every occurrence (overlapping ones too) of form, touching / overlapping ones merged
fn occurrence_runs(text: &str, form: &str) -> Vec<Run> {
    let t = text.as_bytes();
    let f = form.as_bytes();
    let mut runs: Vec<Run> = Vec::new();
    let Some(first) = index_of(t, f, 0) else { return runs };
    let mut i = first;
    let fail = failure_table(form);
    let mut q: usize = 0;
    let mut open = false;
    let mut begin: usize = 0;
    let mut end: usize = 0;
    while i < t.len() {
        if q == 0 {
            let Some(next) = index_of(t, f, i) else { break };
            i = next;
        }
        while q > 0 && f[q] != t[i] {
            q = fail[q - 1];
        }
        if f[q] == t[i] {
            q += 1;
        }
        i += 1;
        if q == f.len() {
            let start = i - f.len();
            if open && end >= start {
                end = i;
            } else {
                if open {
                    runs.push(Run { start: begin, end });
                }
                open = true;
                begin = start;
                end = i;
            }
            q = fail[q - 1];
        }
    }
    if open {
        runs.push(Run { start: begin, end });
    }
    runs
}

// mergeRunLists: two start-sorted run lists, overlapping or touching runs become one
pub fn merge_run_lists(a: &[Run], b: &[Run]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut x: usize = 0;
    let mut y: usize = 0;
    let mut open = false;
    let mut lo: usize = 0;
    let mut hi: usize = 0;
    while x < a.len() || y < b.len() {
        let start: usize;
        let end: usize;
        if y >= b.len() || (x < a.len() && a[x].start <= b[y].start) {
            start = a[x].start;
            end = a[x].end;
            x += 1;
        } else {
            start = b[y].start;
            end = b[y].end;
            y += 1;
        }
        if open && start <= hi {
            if end > hi {
                hi = end;
            }
        } else {
            if open {
                out.push(Run { start: lo, end: hi });
            }
            open = true;
            lo = start;
            hi = end;
        }
    }
    if open {
        out.push(Run { start: lo, end: hi });
    }
    out
}

// one step of the loop of redactFoundValues: a non-empty form's runs merged into runs
fn form_runs(text: &str, form: &str, mut runs: Vec<Run>) -> Vec<Run> {
    if !form.is_empty() && form.len() <= MAX_TEXT {
        let next = occurrence_runs(text, form);
        if !next.is_empty() {
            if !runs.is_empty() && runs.len() <= MAX_TEXT && next.len() <= MAX_TEXT {
                runs = merge_run_lists(&runs, &next);
            } else {
                runs = next;
            }
        }
    }
    runs
}

fn runs_of(text: &str, forms: &[String], mut runs: Vec<Run>) -> Vec<Run> {
    for form in forms {
        runs = form_runs(text, form, runs);
    }
    runs
}

// replaceRuns
fn replace_runs(text: &str, runs: &[Run], mark: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last: usize = 0;
    for r in runs {
        out = push_span(out, text, last, r.start);
        if out.len() + mark.len() <= MAX_TEXT {
            out.push_str(mark);
        }
        last = r.end;
    }
    push_span(out, text, last, text.len())
}

// redactProviderKeys (l249): keys = everKeys, escaped = everKeysEscaped
pub fn redact_provider_keys(text: &str, keys: &[String], escaped: &[String]) -> String {
    if keys.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let runs = runs_of(text, keys, Vec::new());
    let all = runs_of(text, escaped, runs);
    if all.is_empty() {
        return text.to_string();
    }
    let mark: &str = redacted();
    replace_runs(text, &all, mark)
}
