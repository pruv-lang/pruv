// LMAP-BM hand Rust: Lair a82308fe src/backend/grok-home.ts, the pure pieces (tool tables, grokAsks, CONFIG,
// hookCommand / hookFile, RG_START_FAILURE / isRipgrepStartFailure, isGrepTool, the verdict of grepStartFailure,
// WORKER_SANDBOX / workerSandboxToml), written first. Text is UTF-8 and is scanned as bytes. Constants are fns
// (LMAPAL-G2), the verdict is one entry per field (LMAPAH-G1), `name: string | undefined` is a (has, text) pair
// (LMAPAS-G1), `process.platform` is an i64 code (2 = win32). `trim()` and `\s` are ASCII 9..13 and 32 (KD-1).
// The tail from `redacted` on is bench/l3/keyredact/hand/keyredact.rs copied unchanged (redactProviderKeys and the
// fns it calls, plus is_ws / trim_lo / trim_hi / json_escaped). The fns are in the same order as root.pruv.
#![allow(dead_code)]

const MAX_TEXT: i64 = 1073741824;

// ASK_TOOLS (l52)
fn ask_tool_at(i: i64) -> &'static str {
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
    let mut i: i64 = 0;
    while i < 9 {
        out.push(ask_tool_at(i).to_string());
        i = i + 1;
    }
    return out;
}

// DENY_TOOLS (l55)
fn deny_tool_at(i: i64) -> &'static str {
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
    let mut i: i64 = 0;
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
    let mut i: i64 = 0;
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
pub fn hook_command(decision: &str, reason: &str, platform: i64) -> String {
    let mut out = String::with_capacity(decision.len() + reason.len() + 40);
    if platform == 2 {
        out.push_str("echo '");
    } else {
        out.push_str("printf '%s' '");
    }
    out.push_str("{\"decision\":\"");
    out.push_str(&json_escaped(decision));
    out.push_str("\",\"reason\":\"");
    out.push_str(&json_escaped(reason));
    out.push_str("\"}'");
    return out;
}

// exact(names) of hookFile (l105): `^(a|b|…)$`; the names hold no char JSON.stringify escapes
fn push_exact(mut out: String, deny: bool) -> String {
    out.push_str("^(");
    let n: i64 = if deny { 4 } else { 9 };
    let mut i: i64 = 0;
    while i < n {
        if i > 0 {
            out.push('|');
        }
        if deny {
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
fn push_entry(mut out: String, deny: bool, text: &str, platform: i64) -> String {
    out.push_str("      {\n        \"matcher\": \"");
    out = push_exact(out, deny);
    if !deny {
        out.push_str("|__");
    }
    out.push_str("\",\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"");
    let command = hook_command(if deny { "deny" } else { "ask" }, text, platform);
    out.push_str(&json_escaped(&command));
    out.push_str("\",\n            \"timeout\": 10\n          }\n        ]\n      }");
    return out;
}

// hookFile (l104): ask / deny are engineText(ENGINE_TEXT.grokHook, 'en').ask / .deny
pub fn hook_file(ask: &str, deny: &str, platform: i64) -> String {
    let mut out = String::with_capacity(720 + 2 * (ask.len() + deny.len()));
    out.push_str("{\n  \"hooks\": {\n    \"PreToolUse\": [\n");
    out = push_entry(out, false, ask, platform);
    out.push_str(",\n");
    out = push_entry(out, true, deny, platform);
    out.push_str("\n    ]\n  }\n}\n");
    return out;
}

// WORKER_SANDBOX (l246)
pub fn worker_sandbox() -> &'static str {
    return "lair-worker-strict";
}

// the five phrases of RG_START_FAILURE (l251), lower case
fn rg_phrase_at(i: i64) -> &'static str {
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
fn lower_ascii(b: u8) -> u8 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    return b;
}

// phrase (lower case ASCII) occurs in text, ASCII case folded
fn has_phrase(text: &str, phrase: &str) -> bool {
    let t = text.as_bytes();
    let p = phrase.as_bytes();
    let mut i: usize = 0;
    while i + p.len() <= t.len() {
        let mut k: usize = 0;
        while k < p.len() && lower_ascii(t[i + k]) == p[k] {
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
    let mut i: i64 = 0;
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
    return lower_ascii(t[lo]) == 103 && lower_ascii(t[lo + 1]) == 114 && lower_ascii(t[lo + 2]) == 101
        && lower_ascii(t[lo + 3]) == 112;
}

// text.replace(/\s+/g, ' ') with ASCII \s (KD-1)
fn collapse_ws(text: &str) -> String {
    let t = text.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < t.len() {
        if is_ws(t[i]) {
            out = push_span(out, text, from, i);
            out.push(' ');
            i = i + 1;
            while i < t.len() && is_ws(t[i]) {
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
fn cut_units(t: &str, units: i64) -> usize {
    let b = t.as_bytes();
    if b.len() as i64 <= units {
        return b.len();
    }
    let mut n: i64 = 0;
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        let w: i64 = if c >= 240 { 2 } else if c < 128 || c >= 192 { 1 } else { 0 };
        if w > 0 && n + w > units {
            return k;
        }
        n = n + w;
        k = k + 1;
    }
    return k;
}

// the kind of grepStartFailure (l268) over the trimmed err / body: 0 none (undefined), 1 start, 2 error
fn verdict_of(has_code: bool, code: i64, err: &str, body: &str) -> i64 {
    if has_code && (code == 0 || code == 1) {
        return 0;
    }
    if has_code && code < 0 {
        return 1;
    }
    if !has_code {
        if rg_start_failure(err) || rg_start_failure(body) {
            return 1;
        }
        if err.len() > 0 {
            return 2;
        }
        return 0;
    }
    if rg_start_failure(err) {
        return 1;
    }
    return 2;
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

// grepStartFailure(update).kind: err / body are stderrText(raw.stderr) / toolOutputText(content, rest) before trim
pub fn grep_verdict_kind(has_code: bool, code: i64, err: &str, body: &str, keys: &[String], escaped: &[String]) -> i64 {
    let elo = trim_lo(err);
    let ehi = trim_hi(err, elo);
    let blo = trim_lo(body);
    let bhi = trim_hi(body, blo);
    return verdict_of(has_code, code, &err[elo..ehi], &body[blo..bhi]);
}

// grepStartFailure(update).text ("" when the kind is none)
pub fn grep_verdict_text(has_code: bool, code: i64, err: &str, body: &str, keys: &[String], escaped: &[String]) -> String {
    let elo = trim_lo(err);
    let ehi = trim_hi(err, elo);
    let blo = trim_lo(body);
    let bhi = trim_hi(body, blo);
    if verdict_of(has_code, code, &err[elo..ehi], &body[blo..bhi]) == 0 {
        return String::new();
    }
    return grep_short(&err[elo..ehi], &body[blo..bhi], keys, escaped);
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
                out.push(hex_digit(b / 16));
                out.push(hex_digit(b % 16));
            }
            from = i + 1;
        }
        i = i + 1;
    }
    out = push_span(out, vendor, from, v.len());
    out.push_str("\"]\n");
    return out;
}

// ---------------------------------------------------------------- bench/l3/keyredact/hand/keyredact.rs, unchanged
// REDACTED (l27)
pub fn redacted() -> &'static str {
    return "<redacted>";
}

fn is_ws(b: u8) -> bool {
    return b == 32 || (b >= 9 && b <= 13);
}

fn trim_lo(t: &str) -> usize {
    let b = t.as_bytes();
    let mut i: usize = 0;
    while i < b.len() && is_ws(b[i]) {
        i = i + 1;
    }
    return i;
}

fn trim_hi(t: &str, lo: usize) -> usize {
    let b = t.as_bytes();
    let mut i: usize = b.len();
    while i > lo && is_ws(b[i - 1]) {
        i = i - 1;
    }
    return i;
}

// out += t[a..b] (a and b are always char boundaries: the cuts are at ASCII bytes or run ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && (out.len() + (b - a)) as i64 <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    return out;
}

fn hex_digit(d: u8) -> char {
    if d < 10 {
        return (48 + d) as char;
    }
    return (87 + d) as char;
}

// JSON.stringify(value).slice(1, -1): `"` `\` and the controls below 0x20 are escaped; the rest is copied
fn json_escaped(value: &str) -> String {
    let v = value.as_bytes();
    let mut out = String::with_capacity(v.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < v.len() {
        let b = v[i];
        if b == 34 || b == 92 || b < 32 {
            out = push_span(out, value, from, i);
            out.push('\\');
            if b == 34 || b == 92 {
                out.push(b as char);
            } else if b == 8 {
                out.push('b');
            } else if b == 9 {
                out.push('t');
            } else if b == 10 {
                out.push('n');
            } else if b == 12 {
                out.push('f');
            } else if b == 13 {
                out.push('r');
            } else {
                out.push_str("u00");
                out.push(hex_digit(b / 16));
                out.push(hex_digit(b % 16));
            }
            from = i + 1;
        }
        i = i + 1;
    }
    return push_span(out, value, from, v.len());
}

// text.indexOf(form, from) over bytes (form not empty)
fn index_of(text: &[u8], form: &[u8], from: usize) -> i64 {
    let first = form[0];
    let mut i: usize = from;
    while i + form.len() <= text.len() {
        if text[i] == first {
            let mut k: usize = 1;
            while k < form.len() && text[i + k] == form[k] {
                k = k + 1;
            }
            if k == form.len() {
                return i as i64;
            }
        }
        i = i + 1;
    }
    return -1;
}

// failureTable (l321) over the bytes of the pattern; fail[i] is written in order, so a push per i
pub fn failure_table(pattern: &str) -> Vec<i64> {
    let p = pattern.as_bytes();
    let mut fail: Vec<i64> = Vec::new();
    fail.reserve(p.len());
    if p.len() > 0 {
        fail.push(0);
    }
    let mut k: usize = 0;
    let mut i: usize = 1;
    while i < p.len() {
        while k > 0 && p[i] != p[k] {
            k = fail[k - 1] as usize;
        }
        if p[i] == p[k] {
            k = k + 1;
        }
        fail.push(k as i64);
        i = i + 1;
    }
    return fail;
}

// occurrenceRuns (l249): every occurrence (overlapping ones too) of form, touching / overlapping ones merged
fn occurrence_runs(text: &str, form: &str) -> Vec<i64> {
    let t = text.as_bytes();
    let f = form.as_bytes();
    let mut runs: Vec<i64> = Vec::new();
    let first = index_of(t, f, 0);
    if first < 0 {
        return runs;
    }
    let mut i: usize = first as usize;
    let fail = failure_table(form);
    let mut q: usize = 0;
    let mut open = false;
    let mut begin: i64 = 0;
    let mut end: i64 = 0;
    while i < t.len() {
        if q == 0 {
            let next = index_of(t, f, i);
            if next < 0 {
                break;
            }
            i = next as usize;
        }
        let c = t[i];
        while q > 0 && f[q] != c {
            q = fail[q - 1] as usize;
        }
        if f[q] == c {
            q = q + 1;
        }
        i = i + 1;
        if q == f.len() {
            let start = (i - f.len()) as i64;
            if open && end >= start {
                end = i as i64;
            } else {
                if open {
                    runs.push(begin);
                    runs.push(end);
                }
                open = true;
                begin = start;
                end = i as i64;
            }
            q = fail[q - 1] as usize;
        }
    }
    if open {
        runs.push(begin);
        runs.push(end);
    }
    return runs;
}

// mergeRunLists (l277); a and b are even-length start-sorted run lists
pub fn merge_run_lists(a: &[i64], b: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut x: usize = 0;
    let mut y: usize = 0;
    let mut open = false;
    let mut lo: i64 = 0;
    let mut hi: i64 = 0;
    while x < a.len() || y < b.len() {
        let start: i64;
        let end: i64;
        if y >= b.len() || (x < a.len() && a[x] <= b[y]) {
            start = a[x];
            end = a[x + 1];
            x = x + 2;
        } else {
            start = b[y];
            end = b[y + 1];
            y = y + 2;
        }
        if open && start <= hi {
            if end > hi {
                hi = end;
            }
        } else {
            if open {
                out.push(lo);
                out.push(hi);
            }
            open = true;
            lo = start;
            hi = end;
        }
    }
    if open {
        out.push(lo);
        out.push(hi);
    }
    return out;
}

// one step of the loop of redactFoundValues (l300..305): a non-empty form's runs merged into runs
fn form_runs(text: &str, form: &str, mut runs: Vec<i64>) -> Vec<i64> {
    if form.len() > 0 && form.len() as i64 <= MAX_TEXT {
        let next = occurrence_runs(text, form);
        if next.len() > 0 {
            if runs.len() > 0 && runs.len() as i64 <= MAX_TEXT && next.len() as i64 <= MAX_TEXT {
                runs = merge_run_lists(&runs, &next);
            } else {
                runs = next;
            }
        }
    }
    return runs;
}

// the loop of redactFoundValues (l297): the runs of every form merged into runs
fn runs_of(text: &str, forms: &[String], mut runs: Vec<i64>) -> Vec<i64> {
    let mut k: usize = 0;
    while k < forms.len() {
        runs = form_runs(text, &forms[k], runs);
        k = k + 1;
    }
    return runs;
}

// replaceRuns (l310)
fn replace_runs(text: &str, runs: &[i64], mark: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last: usize = 0;
    let mut k: usize = 0;
    while k + 1 < runs.len() {
        out = push_span(out, text, last, runs[k] as usize);
        if (out.len() + mark.len()) as i64 <= MAX_TEXT {
            out.push_str(mark);
        }
        last = runs[k + 1] as usize;
        k = k + 2;
    }
    return push_span(out, text, last, text.len());
}

// redactProviderKeys (l239): keys = everKeys, escaped = everKeysEscaped
pub fn redact_provider_keys(text: &str, keys: &[String], escaped: &[String]) -> String {
    if keys.len() == 0 || text.len() == 0 {
        return text.to_string();
    }
    let runs = runs_of(text, keys, Vec::new());
    let all = runs_of(text, escaped, runs);
    if all.len() == 0 {
        return text.to_string();
    }
    let mark: &str = redacted();
    return replace_runs(text, &all, mark);
}
