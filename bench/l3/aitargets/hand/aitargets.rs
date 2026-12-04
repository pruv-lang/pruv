// LMAP-DV hand Rust: Lair b64726c5 src/backend/ai-targets.ts redaction (`safeText`, `safeId`) and limit staleness
// (`windowStale`, the verdict half of `limitsView`, the decision half of `accountView`, `shouldRefreshLimits`), written
// first. Text is UTF-8 `&str`; each `.replace(PATTERN, …)` is one byte walk into one owned String, in TS order. JS `\s`
// is the exact Unicode set over UTF-8 (`space_at`), `\b` is the ASCII word test, `slice(0, max)` counts UTF-16 units
// from UTF-8 bytes. `redactProviderKeys` and its private fns are copied unchanged from bench/l3/keyredact/hand
// (LMAP-AY); `Date.parse` is the isotime `ms_from_iso`, copied below as `mod isotime` from bench/l3/ckptkeep/hand.
// The top-level fns are in the same order as root.pruv (run.py checks the names).
#![allow(dead_code)]

const MAX_TEXT: i64 = 1073741824;

// LIMITS_STALE_MS (l13)
pub fn limits_stale_ms() -> i64 {
    return 30 * 60 * 1000;
}

// LIMITS_RETRY_MS (l15)
pub fn limits_retry_ms() -> i64 {
    return 5 * 60 * 1000;
}

// NAME_MAX, LABEL_MAX, NOTE_MAX (l171..173)
pub fn name_max() -> i64 {
    return 80;
}

pub fn label_max() -> i64 {
    return 120;
}

pub fn note_max() -> i64 {
    return 300;
}

// REDACTED (l177)
pub fn redacted_mark() -> &'static str {
    return "[가림]";
}

// the EMAIL_PATTERN replacement (l188)
pub fn mail_mark() -> &'static str {
    return "[메일 가림]";
}

// REQUEST_ONLY_WINDOW_IDS (src/logic/limit-now.ts l7) as a table
pub fn request_only_count() -> i64 {
    return 1;
}

pub fn request_only_id(k: i64) -> &'static str {
    if k == 0 {
        return "grok-free";
    }
    return "";
}

// ---------------------------------------------------------------- copied from bench/l3/keyredact/hand (LMAP-AY)
// REDACTED (provider-accounts.ts l27)
pub fn redacted() -> &'static str {
    return "<redacted>";
}

// out += t[a..b] (a and b are always char boundaries: the cuts are at ASCII bytes or run ends)
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && (out.len() + (b - a)) as i64 <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    return out;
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
    while d < hi - 1 {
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
                    if (out.len() + mail_mark().len()) as i64 <= MAX_TEXT {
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

// PATH_PATTERN at i: the match end, or -1
fn path_end(t: &[u8], i: usize) -> i64 {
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
        return -1;
    }
    while k < n && path_char(t, k) {
        k = k + 1;
    }
    return k as i64;
}

// .replace(PATH_PATTERN, '[가림]')
fn path_pass(text: &str) -> String {
    let t = text.as_bytes();
    let n = t.len();
    let mut out = String::with_capacity(n);
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let e = path_end(t, i);
        if e >= 0 {
            out = push_span(out, text, from, i);
            if (out.len() + redacted_mark().len()) as i64 <= MAX_TEXT {
                out.push_str(redacted_mark());
            }
            from = e as usize;
            i = e as usize;
        } else {
            i = i + 1;
        }
    }
    return push_span(out, text, from, n);
}

// the TOKEN_PREFIX_PATTERN prefixes, `sk[-_]` as two rows
fn token_prefix_count() -> i64 {
    return 9;
}

fn token_prefix(k: i64) -> &'static str {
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

// TOKEN_PREFIX_PATTERN at i: the match end, or -1 (at most one prefix fits at i: they differ by their first 3 bytes)
fn token_end(t: &[u8], i: usize) -> i64 {
    let n = t.len();
    if !word_start(t, i) {
        return -1;
    }
    let mut k: i64 = 0;
    while k < token_prefix_count() {
        let p = token_prefix(k);
        if has_at(t, i, p) {
            let s = i + p.len();
            let mut e = s;
            while e < n && is_blob(t[e]) {
                e = e + 1;
            }
            if e - s >= 16 {
                return e as i64;
            }
            return -1;
        }
        k = k + 1;
    }
    return -1;
}

// .replace(TOKEN_PREFIX_PATTERN, '[가림]')
fn token_pass(text: &str) -> String {
    let t = text.as_bytes();
    let n = t.len();
    let mut out = String::with_capacity(n);
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let e = token_end(t, i);
        if e >= 0 {
            out = push_span(out, text, from, i);
            if (out.len() + redacted_mark().len()) as i64 <= MAX_TEXT {
                out.push_str(redacted_mark());
            }
            from = e as usize;
            i = e as usize;
        } else {
            i = i + 1;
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
                if (out.len() + redacted_mark().len()) as i64 <= MAX_TEXT {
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
fn cut_at(t: &[u8], max: i64) -> usize {
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < t.len() {
        let b = t[i];
        let w: i64 = if b >= 240 { 2 } else if b < 128 || b >= 192 { 1 } else { 0 };
        if w > max - units {
            return i;
        }
        units = units + w;
        i = i + 1;
    }
    return i;
}

// safeText (l185); max < 0 is `max === undefined`
pub fn safe_text(value: &str, keys: &[String], escaped: &[String], max: i64) -> String {
    let a = redact_provider_keys(value, keys, escaped);
    let b = mail_pass(&a);
    let c = path_pass(&b);
    let d = token_pass(&c);
    let mut e = blob_pass(&d);
    if max < 0 {
        return e;
    }
    let m = cut_at(e.as_bytes(), max);
    e.truncate(m);
    return e;
}

// safeId (l192)
pub fn safe_id(value: &str, keys: &[String], escaped: &[String]) -> String {
    let a = redact_provider_keys(value, keys, escaped);
    let b = mail_pass(&a);
    let c = path_pass(&b);
    return token_pass(&c);
}

// ---------------------------------------------------------------- limits
// windowStale (l209)
pub fn window_stale(checked_at: &str, now: i64) -> bool {
    match isotime::ms_from_iso(checked_at) {
        None => return true,
        Some(t) => return now - t > limits_stale_ms(),
    }
}

// REQUEST_ONLY_WINDOW_IDS.includes(id)
fn is_request_only(id: &str) -> bool {
    let mut k: i64 = 0;
    while k < request_only_count() {
        if id == request_only_id(k) {
            return true;
        }
        k = k + 1;
    }
    return false;
}

// limitsView (l215), the verdicts: bit 0 known, 1 stale, 2 checking, 3 failed. window_stale[k] is windowStale of
// window k; has_batch is `limits?.checkedAt` present ("" reads as absent)
pub fn limits_flags(applicable: i64, window_ids: &[String], stale_of: &[i64], has_batch: i64, batch_checked_at: &str,
                    checking: i64, failed: i64, now: i64) -> i64 {
    let n = window_ids.len();
    let mut polled: i64 = 0;
    let mut any = false;
    let mut k: usize = 0;
    while k < n {
        if !is_request_only(&window_ids[k]) {
            polled = polled + 1;
            if stale_of[k] != 0 {
                any = true;
            }
        }
        k = k + 1;
    }
    let mut stale = false;
    if applicable != 0 {
        if polled > 0 {
            stale = any;
        } else if has_batch == 0 || batch_checked_at.len() == 0 {
            stale = true;
        } else {
            stale = window_stale(batch_checked_at, now);
        }
    }
    let mut bits: i64 = 0;
    if n > 0 {
        bits = bits + 1;
    }
    if stale {
        bits = bits + 2;
    }
    if checking != 0 {
        bits = bits + 4;
    }
    if failed != 0 {
        bits = bits + 8;
    }
    return bits;
}

// accountView (l232), the model decisions: bit 0 the engine list is inherited, bit 1 the models shown carry speeds
// (withSpeeds, read only when some model is shown), bits 2..3 modelsSource (0 engine, 1 saved, 2 reported).
// own_models is `account.models?.length ?? 0`, kind 0 default / 1 extra / 2 provider (the engine list is
// never empty here), saved_ids is `savedAccounts` (absent = empty)
pub fn account_models(own_models: i64, has_allow: i64, kind: i64, saved_ids: &[String], account_id: &str) -> i64 {
    let own = own_models > 0;
    let inherit = !own && has_allow != 0;
    let shown = own || inherit;
    let mut bits: i64 = 0;
    if inherit {
        bits = bits + 1;
    }
    if shown && (own || kind == 0) {
        bits = bits + 2;
    }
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
            bits = bits + 4;
        } else {
            bits = bits + 8;
        }
    }
    return bits;
}

// shouldRefreshLimits (l286); attempted_at "" reads as absent
pub fn should_refresh_limits(applicable: i64, stale: i64, checking: i64, attempted_at: Option<&str>, now: i64) -> bool {
    if applicable == 0 || stale == 0 || checking != 0 {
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
