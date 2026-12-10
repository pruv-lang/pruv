// LMAP-DV / LMAP-ZX hand Rust: Lair dc75b4738 src/backend/ai-targets.ts redaction (`safeText`, `safeId`) and limit staleness
// (`windowStale`, the verdict half of `limitsView`, the decision half of `accountView`, `shouldRefreshLimits`), written
// first. Text is UTF-8 `&str`; each `.replace(PATTERN, …)` is one byte walk into one owned String, in TS order. JS `\s`
// is the exact Unicode set over UTF-8 (`space_at`), `\b` is the ASCII word test, `slice(0, max)` counts UTF-16 units
// from UTF-8 bytes. The `redactProviderKeys` call tree (`Run` .. `redact_provider_keys`) is copied unchanged from
// bench/l3/keyredact/hand as of LMAP-ZP (local main 16f942a9); `Date.parse` is the isotime `ms_from_iso`, copied below
// as `mod isotime` from bench/l3/ckptkeep/hand. The top-level fns and types are in the same order as root.pruv (run.py
// checks the signatures).
#![allow(dead_code)]

const MAX_TEXT: usize = 1073741824;

// LIMITS_STALE_MS (l14; limit-now.ts l3)
pub fn limits_stale_ms() -> i64 {
    return 30 * 60 * 1000;
}

// LIMITS_RETRY_MS (l16; limit-now.ts l4)
pub fn limits_retry_ms() -> i64 {
    return 5 * 60 * 1000;
}

// NAME_MAX, LABEL_MAX, NOTE_MAX (l172..174)
pub fn name_max() -> usize {
    return 80;
}

pub fn label_max() -> usize {
    return 120;
}

pub fn note_max() -> usize {
    return 300;
}

// REDACTED (l178)
pub fn redacted_mark() -> &'static str {
    return "[가림]";
}

// the EMAIL_PATTERN replacement (l188)
pub fn mail_mark() -> &'static str {
    return "[메일 가림]";
}

// REQUEST_ONLY_WINDOW_IDS (src/logic/limit-now.ts l10) as a table
pub fn request_only_count() -> usize {
    return 1;
}

pub fn request_only_id(k: usize) -> &'static str {
    if k == 0 {
        return "grok-free";
    }
    return "";
}

// ---------------------------------------------------------------- copied from bench/l3/keyredact/hand (LMAP-ZP)
// one [start, end) byte run to mask
pub struct Run {
    pub start: usize,
    pub end: usize,
}

// REDACTED (l27)
pub fn redacted() -> &'static str {
    "<redacted>"
}

// out += t[a..b] (a and b are always char boundaries: the cuts are at ASCII bytes or run ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && out.len() + (b - a) <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    out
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

// ---------------------------------------------------------------- the four patterns
// JS `\s` on UTF-8: the byte length of the white space char that starts at i, or 0 (the textguards `space_at` set)
fn space_at(t: &[u8], i: usize) -> usize {
    let n = t.len();
    let c = t[i];
    if (9 <= c && c <= 13) || c == 32 {
        return 1;
    }
    if c == 194 && i + 1 < n && t[i + 1] == 160 {
        return 2;
    }
    if i + 2 < n {
        let d = t[i + 1];
        let e = t[i + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && (e <= 138 || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    return 0;
}

// `\w` (no u / i flag): [A-Za-z0-9_]
fn is_word(b: u8) -> bool {
    return (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95;
}

// [A-Za-z0-9_-]
fn is_blob(b: u8) -> bool {
    return is_word(b) || b == 45;
}

// `\b` before t[i] when t[i] is a word char: no word char just before
fn word_start(t: &[u8], i: usize) -> bool {
    return i == 0 || !is_word(t[i - 1]);
}

// t[i..] starts with lit (byte loop, LMAPCA-G1)
fn has_at(t: &[u8], i: usize, lit: &str) -> bool {
    let l = lit.as_bytes();
    if i + l.len() > t.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < l.len() {
        if t[i + k] != l[k] {
            return false;
        }
        k = k + 1;
    }
    return true;
}

// the end of a `[^\s@]+` run from i: the first white space or `@` at or after i
fn part_end(t: &[u8], i: usize) -> usize {
    let mut k = i;
    while k < t.len() && t[k] != 64 && space_at(t, k) == 0 {
        k = k + 1;
    }
    return k;
}

// `[^\s@]+\.[^\s@]+` fills lo..hi: a `.` with a char before and after it inside the run
fn has_dot(t: &[u8], lo: usize, hi: usize) -> bool {
    let mut d = lo + 1;
    while d + 1 < hi {
        if t[d] == 46 {
            return true;
        }
        d = d + 1;
    }
    return false;
}

// .replace(EMAIL_PATTERN, '[메일 가림]'): a match only starts at a run start and ends at the end of the run after `@`
// (t[i] is neither white space nor `@`, so the run is searched from i + 1)
fn mail_pass(text: &str) -> String {
    let t = text.as_bytes();
    let n = t.len();
    let mut out = String::with_capacity(n);
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let w = space_at(t, i);
        if w > 0 {
            i = i + w;
        } else if t[i] == 64 {
            i = i + 1;
        } else {
            let a = part_end(t, i + 1);
            if a < n && t[a] == 64 {
                let b = part_end(t, a + 1);
                if has_dot(t, a + 1, b) {
                    out = push_span(out, text, from, i);
                    if out.len() + mail_mark().len() <= MAX_TEXT {
                        out.push_str(mail_mark());
                    }
                    from = b;
                    i = b;
                } else {
                    i = a + 1;
                }
            } else {
                i = a;
            }
        }
    }
    return push_span(out, text, from, n);
}

// `[^\s'"`]`: not white space, `'`, `"` or a backtick
fn path_char(t: &[u8], k: usize) -> bool {
    let b = t[k];
    return b != 39 && b != 34 && b != 96 && space_at(t, k) == 0;
}

// PATH_PATTERN at i: the match end
fn path_end(t: &[u8], i: usize) -> Option<usize> {
    let n = t.len();
    let mut k: usize;
    if has_at(t, i, "/Users/") {
        k = i + 7;
    } else if has_at(t, i, "/home/") {
        k = i + 6;
    } else if has_at(t, i, "~/") {
        k = i + 2;
    } else if i + 2 < n && ((t[i] >= 65 && t[i] <= 90) || (t[i] >= 97 && t[i] <= 122)) && word_start(t, i)
        && t[i + 1] == 58 && t[i + 2] == 92 {
        k = i + 3;
    } else {
        return None;
    }
    while k < n && path_char(t, k) {
        k = k + 1;
    }
    return Some(k);
}

// .replace(PATH_PATTERN, '[가림]')
fn path_pass(text: &str) -> String {
    let t = text.as_bytes();
    let n = t.len();
    let mut out = String::with_capacity(n);
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < n {
        match path_end(t, i) {
            Some(e) => {
                out = push_span(out, text, from, i);
                if out.len() + redacted_mark().len() <= MAX_TEXT {
                    out.push_str(redacted_mark());
                }
                from = e;
                i = e;
            }
            None => i = i + 1,
        }
    }
    return push_span(out, text, from, n);
}

// the TOKEN_PREFIX_PATTERN prefixes, `sk[-_]` as two rows
fn token_prefix_count() -> usize {
    return 9;
}

fn token_prefix(k: usize) -> &'static str {
    if k == 0 {
        return "sk-";
    } else if k == 1 {
        return "sk_";
    } else if k == 2 {
        return "xai-";
    } else if k == 3 {
        return "ghp_";
    } else if k == 4 {
        return "gho_";
    } else if k == 5 {
        return "github_pat_";
    } else if k == 6 {
        return "AKIA";
    } else if k == 7 {
        return "AIza";
    }
    return "Bearer ";
}

// TOKEN_PREFIX_PATTERN at i: the match end (at most one prefix fits at i: they differ by their first 3 bytes)
fn token_end(t: &[u8], i: usize) -> Option<usize> {
    let n = t.len();
    if !word_start(t, i) {
        return None;
    }
    let mut k: usize = 0;
    while k < token_prefix_count() {
        let p = token_prefix(k);
        if has_at(t, i, p) {
            let s = i + p.len();
            let mut e = s;
            while e < n && is_blob(t[e]) {
                e = e + 1;
            }
            if e - s >= 16 {
                return Some(e);
            }
            return None;
        }
        k = k + 1;
    }
    return None;
}

// .replace(TOKEN_PREFIX_PATTERN, '[가림]')
fn token_pass(text: &str) -> String {
    let t = text.as_bytes();
    let n = t.len();
    let mut out = String::with_capacity(n);
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < n {
        match token_end(t, i) {
            Some(e) => {
                out = push_span(out, text, from, i);
                if out.len() + redacted_mark().len() <= MAX_TEXT {
                    out.push_str(redacted_mark());
                }
                from = e;
                i = e;
            }
            None => i = i + 1,
        }
    }
    return push_span(out, text, from, n);
}

// .replace(LONG_BLOB_PATTERN, '[가림]'): a maximal [A-Za-z0-9_-] run of 33 or more bytes
fn blob_pass(text: &str) -> String {
    let t = text.as_bytes();
    let n = t.len();
    let mut out = String::with_capacity(n);
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < n {
        if is_blob(t[i]) {
            let mut e = i;
            while e < n && is_blob(t[e]) {
                e = e + 1;
            }
            if e - i >= 33 {
                out = push_span(out, text, from, i);
                if out.len() + redacted_mark().len() <= MAX_TEXT {
                    out.push_str(redacted_mark());
                }
                from = e;
            }
            i = e;
        } else {
            i = i + 1;
        }
    }
    return push_span(out, text, from, n);
}

// slice(0, max) over UTF-16 units: the byte end of the longest prefix of at most max units; a cut inside a 4-byte char
// (a surrogate pair) ends before the char (KD-2)
fn cut_at(t: &[u8], max: usize) -> usize {
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < t.len() {
        let b = t[i];
        let w: usize = if b >= 240 { 2 } else if b < 128 || b >= 192 { 1 } else { 0 };
        if w > max - units {
            return i;
        }
        units = units + w;
        i = i + 1;
    }
    return i;
}

// safeText (l186); max None is `max === undefined`
pub fn safe_text(value: &str, keys: &[String], escaped: &[String], max: Option<usize>) -> String {
    let a = redact_provider_keys(value, keys, escaped);
    let b = mail_pass(&a);
    let c = path_pass(&b);
    let d = token_pass(&c);
    let mut e = blob_pass(&d);
    match max {
        None => return e,
        Some(units) => {
            let m = cut_at(e.as_bytes(), units);
            e.truncate(m);
            return e;
        }
    }
}

// safeId (l193)
pub fn safe_id(value: &str, keys: &[String], escaped: &[String]) -> String {
    let a = redact_provider_keys(value, keys, escaped);
    let b = mail_pass(&a);
    let c = path_pass(&b);
    return token_pass(&c);
}

// ---------------------------------------------------------------- limits
// windowStale (l210)
pub fn window_stale(checked_at: &str, now: i64) -> bool {
    match isotime::ms_from_iso(checked_at) {
        None => return true,
        Some(t) => return now - t > limits_stale_ms(),
    }
}

// REQUEST_ONLY_WINDOW_IDS.includes(id)
fn is_request_only(id: &str) -> bool {
    let mut k: usize = 0;
    while k < request_only_count() {
        if id == request_only_id(k) {
            return true;
        }
        k = k + 1;
    }
    return false;
}

// limitsView (l216), the verdicts
pub struct LimitsFlags {
    pub known: bool,
    pub stale: bool,
    pub checking: bool,
    pub failed: bool,
}

// stale_of[k] is windowStale of window k; batch_checked_at is `limits?.checkedAt` ("" reads as absent)
pub fn limits_flags(applicable: bool, window_ids: &[String], stale_of: &[bool], batch_checked_at: &Option<String>,
                    checking: bool, failed: bool, now: i64) -> LimitsFlags {
    let n = window_ids.len();
    let mut polled: usize = 0;
    let mut any = false;
    let mut k: usize = 0;
    while k < n {
        if !is_request_only(&window_ids[k]) {
            polled = polled + 1;
            if stale_of[k] {
                any = true;
            }
        }
        k = k + 1;
    }
    let mut stale = false;
    if applicable {
        if polled > 0 {
            stale = any;
        } else {
            match batch_checked_at {
                None => stale = true,
                Some(at) => {
                    if at.len() == 0 {
                        stale = true;
                    } else {
                        stale = window_stale(at, now);
                    }
                }
            }
        }
    }
    return LimitsFlags { known: n > 0, stale: stale, checking: checking, failed: failed };
}

// the account kind (l26)
#[derive(PartialEq)]
pub enum AccountKind {
    Default,
    Extra,
    Provider,
}

// modelsSource (l55)
pub enum ModelsSource {
    Engine,
    Saved,
    Reported,
}

pub struct ModelsView {
    pub inherit: bool,
    pub with_speeds: bool,
    pub source: ModelsSource,
}

// accountView (l233), the model decisions: inherit = the engine list is shown, with_speeds = the shown models carry
// speeds (read only when some model is shown). own_models is `account.models?.length ?? 0` (the engine list is never
// empty here), saved_ids is `savedAccounts` (absent = empty)
pub fn account_models(own_models: usize, has_allow: bool, kind: AccountKind, saved_ids: &[String],
                      account_id: &str) -> ModelsView {
    let own = own_models > 0;
    let inherit = !own && has_allow;
    let shown = own || inherit;
    let with_speeds = shown && (own || kind == AccountKind::Default);
    let mut source = ModelsSource::Engine;
    if own {
        let mut saved = false;
        let mut k: usize = 0;
        while k < saved_ids.len() {
            if saved_ids[k] == account_id {
                saved = true;
            }
            k = k + 1;
        }
        if saved {
            source = ModelsSource::Saved;
        } else {
            source = ModelsSource::Reported;
        }
    }
    return ModelsView { inherit: inherit, with_speeds: with_speeds, source: source };
}

// shouldRefreshLimits (l287); attempted_at "" reads as absent
pub fn should_refresh_limits(applicable: bool, stale: bool, checking: bool, attempted_at: &Option<String>, now: i64) -> bool {
    if !applicable || !stale || checking {
        return false;
    }
    match attempted_at {
        None => return true,
        Some(a) => match isotime::ms_from_iso(a) {
            None => return true,
            Some(t) => return now - t > limits_retry_ms(),
        },
    }
}

// ---------------------------------------------------------------- isotime ms_from_iso (copied from bench/l3/ckptkeep/hand)
mod isotime {
    const DAY_MS: i64 = 86_400_000;

    fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
        let mut v = 0;
        for &c in &b[at..at + n] {
            if !c.is_ascii_digit() {
                return None;
            }
            v = v * 10 + (c - b'0') as i64;
        }
        Some(v)
    }

    // isotime ms_from_iso (R-6k-1): the two ISO forms Lair writes, None for any other text
    pub fn ms_from_iso(text: &str) -> Option<i64> {
        let b = text.as_bytes();
        let n = b.len();
        if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
            return None;
        }
        let day = days_from_civil(y, m, d) * DAY_MS;
        if n == 10 {
            return Some(day);
        }
        if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
            return None;
        }
        let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
        if h > 24 || mi > 59 || s > 59 {
            return None;
        }
        let mut zone = 19;
        let mut f = 0;
        if n == 24 || n == 29 {
            if b[19] != b'.' {
                return None;
            }
            f = digits(b, 20, 3)?;
            zone = 23;
        }
        if h == 24 && (mi | s | f) != 0 {
            return None;
        }
        let off = if n == 20 || n == 24 {
            if b[zone] != b'Z' {
                return None;
            }
            0
        } else {
            let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
            if b[zone + 3] != b':' {
                return None;
            }
            let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
            if oh > 23 || om > 59 {
                return None;
            }
            sign * (oh * 3_600_000 + om * 60_000)
        };
        Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
    }
}
