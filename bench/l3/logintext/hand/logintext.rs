// LMAP-BO hand Rust (written first): Lair 62c32494 src/backend/agy-login.ts and src/backend/claude-login.ts, the login
// terminal texts. agy: `BOUNDARY` / `HOLD_MAX` / `CODE_MAX` / `QUERY_OVERLAP` (29-32, 80), `QUERY` + `replyTo` (79/82),
// the `queryTail` cut (277), `PARTIAL` (90), `ANSI` / `CONTROL` / `clean` (91-98), `METHOD_SCREEN` (101), `URL_AT`
// (102) with the scanUrl settled rule (259), `LINK_TARGET` (104), `CODE` (105). claude: `CLAUDE_LOGIN_PAGE` (16),
// `guard` (58), `lastLines` (67), `WRONG_CODE` (74), the `visit:` URL find (193). spawn / pty / timers / the start*
// bodies / `isAgyLoginPage` / `basename` stay on the host. Texts are UTF-8, scanned by byte; offsets the host reads
// (`partial_tail`, the `skip` of `query_replies`) are UTF-16 units, cursors the host only hands back
// (`*_end` / `from`) are bytes. The fns are in the same order as root.pruv (run.py checks the names). README.md has
// the rows.
#![allow(dead_code)]

const MAX_TEXT: i64 = 1073741824;

// BOUNDARY (agy l29)
pub fn boundary() -> i64 {
    return 4096;
}

// HOLD_MAX (agy l31)
pub fn hold_max() -> i64 {
    return 16 * 1024;
}

// CODE_MAX (agy l32)
pub fn code_max() -> i64 {
    return 2048;
}

// QUERY_OVERLAP (agy l80)
pub fn query_overlap() -> i64 {
    return 16;
}

// UTF-16 length of UTF-8 text
fn units(t: &str) -> i64 {
    let t = t.as_bytes();
    let mut n: i64 = 0;
    let mut i: usize = 0;
    while i < t.len() {
        let b = t[i];
        if b >= 240 {
            n = n + 2;
        } else if b < 128 || b >= 192 {
            n = n + 1;
        }
        i = i + 1;
    }
    return n;
}

// ASCII white space (KD-1: JS `\s` / `trim()` also take U+00A0, U+FEFF, U+2028, U+3000, ...)
fn is_ws(b: u8) -> bool {
    return b == 32 || (b >= 9 && b <= 13);
}

// out += t[a..b]
fn push_span(mut out: String, t: &str, a: usize, b: usize) -> String {
    if a <= b && b <= t.len() && t.is_char_boundary(a) && t.is_char_boundary(b) && (out.len() + (b - a)) as i64 <= MAX_TEXT {
        out.push_str(&t[a..b]);
    }
    return out;
}

// `w` (lower case ASCII) at `at`, ASCII case-insensitive (regex `i` without `u` folds no non-ASCII char to ASCII)
fn fold_at(b: &[u8], at: usize, w: &[u8]) -> bool {
    if at + w.len() > b.len() {
        return false;
    }
    let mut k = 0;
    while k < w.len() {
        let c = b[at + k];
        let lower = if c >= 65 && c <= 90 { c + 32 } else { c };
        if lower != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

// `w` at `at`, exact
fn same_at(b: &[u8], at: usize, w: &[u8]) -> bool {
    at + w.len() <= b.len() && b[at..at + w.len()] == *w
}

// ---------------------------------------------------------------- QUERY + replyTo (agy l79, l82)

// QUERY at the ESC at `i`: the match end, or 0. `\x1b\[(?:>?0?c|6n|\?u)|\x1b\]1[01];\?(?:\x07|\x1b\\)`
fn query_at(b: &[u8], i: usize) -> usize {
    if i + 1 >= b.len() {
        return 0;
    }
    if b[i + 1] == 91 {
        let mut j = i + 2;
        if j < b.len() && b[j] == 62 {
            j += 1;
        }
        if j < b.len() && b[j] == 48 {
            j += 1;
        }
        if j < b.len() && b[j] == 99 {
            return j + 1;
        }
        if same_at(b, i + 2, b"6n") || same_at(b, i + 2, b"?u") {
            return i + 4;
        }
        return 0;
    }
    if b[i + 1] == 93 && i + 6 < b.len() && b[i + 2] == 49 && (b[i + 3] == 48 || b[i + 3] == 49) && b[i + 4] == 59 && b[i + 5] == 63 {
        if b[i + 6] == 7 {
            return i + 7;
        }
        if i + 7 < b.len() && b[i + 6] == 27 && b[i + 7] == 92 {
            return i + 8;
        }
    }
    return 0;
}

// out += replyTo(t[s..e])
fn push_reply(mut out: String, t: &str, s: usize, e: usize) -> String {
    let b = t.as_bytes();
    if b[e - 2] == 54 && b[e - 1] == 110 {
        out.push_str("\u{1b}[1;1R");
    } else if b[e - 2] == 63 && b[e - 1] == 117 {
        out.push_str("\u{1b}[?0u");
    } else if b[s + 1] == 93 {
        out.push_str("\u{1b}]");
        out = push_span(out, t, s + 2, s + 4);
        out.push_str(";rgb:0000/0000/0000\u{7}");
    } else if b[s + 2] == 62 {
        out.push_str("\u{1b}[>41;354;0c");
    } else {
        out.push_str("\u{1b}[?62;22c");
    }
    return out;
}

// onData l272-276 over `scan = queryTail + raw`: the replies written, in order, for the QUERY matches that end after
// the first `skip` UTF-16 units (the queryTail part)
pub fn query_replies(text: &str, skip: i64) -> String {
    let b = text.as_bytes();
    let mut n: i64 = 0;
    let mut sb: usize = 0;
    while sb < b.len() && n < skip {
        let c = b[sb];
        if c >= 240 {
            n += 2;
        } else if c < 128 || c >= 192 {
            n += 1;
        }
        sb += 1;
        while sb < b.len() && b[sb] >= 128 && b[sb] < 192 {
            sb += 1;
        }
    }
    let mut out: String = String::new();
    let mut i: usize = 0;
    while i < b.len() {
        if b[i] == 27 {
            let e = query_at(b, i);
            if e > 0 {
                if e > sb {
                    out = push_reply(out, text, i, e);
                }
                i = e;
                continue;
            }
        }
        i += 1;
    }
    return out;
}

// `scan.slice(-QUERY_OVERLAP)` cut on a code point boundary (KD-4: a pair cut at the start is dropped whole)
pub fn query_tail(text: &str) -> String {
    let b = text.as_bytes();
    let mut n: i64 = 0;
    let mut i: usize = b.len();
    while i > 0 {
        let mut j = i - 1;
        while j > 0 && b[j] >= 128 && b[j] < 192 {
            j -= 1;
        }
        let w: i64 = if b[j] >= 240 { 2 } else { 1 };
        if n + w > query_overlap() {
            break;
        }
        n += w;
        i = j;
    }
    let mut out: String = String::with_capacity(b.len() - i);
    out = push_span(out, text, i, b.len());
    return out;
}

// ---------------------------------------------------------------- PARTIAL (agy l90)

// PARTIAL from the ESC at `p` to the end: `\x1b(?:\[[0-?]*[ -/]*|\][^\x07\x1b]*\x1b?)?$`
fn partial_from(b: &[u8], p: usize) -> bool {
    if p + 1 == b.len() {
        return true;
    }
    let mut j = p + 2;
    if b[p + 1] == 91 {
        while j < b.len() && b[j] >= 48 && b[j] <= 63 {
            j += 1;
        }
        while j < b.len() && b[j] >= 32 && b[j] <= 47 {
            j += 1;
        }
        return j == b.len();
    }
    if b[p + 1] == 93 {
        while j < b.len() && b[j] != 7 && b[j] != 27 {
            j += 1;
        }
        return j == b.len() || (j + 1 == b.len() && b[j] == 27);
    }
    return false;
}

// onData l268-269: `PARTIAL.exec(raw)` held when 0 < length <= HOLD_MAX: the UTF-16 index of the held tail, else -1.
// Only the last ESC, or the one before it when the last ESC is the last byte, can start a match (any other ESC after
// the start breaks all three forms), so the leftmost match is found from the end.
pub fn partial_tail(text: &str) -> i64 {
    let b = text.as_bytes();
    let mut q = b.len();
    while q > 0 && b[q - 1] != 27 {
        q -= 1;
    }
    if q == 0 {
        return -1;
    }
    let last = q - 1;
    let mut start = b.len();
    if last + 1 == b.len() {
        let mut p = last;
        while p > 0 && b[p - 1] != 27 {
            p -= 1;
        }
        if p > 0 && partial_from(b, p - 1) {
            start = p - 1;
        } else {
            start = last;
        }
    } else if partial_from(b, last) {
        start = last;
    }
    if start == b.len() {
        return -1;
    }
    if units(&text[start..]) > hold_max() {
        return -1;
    }
    return units(&text[..start]);
}

// ---------------------------------------------------------------- ANSI / CONTROL / clean (agy l91-98)

// ANSI at the ESC at `i`: (kind, end), kind 0 = '' , 1 = '\n', 2 = ' ', 3 = no match.
// `\x1b(?:\[[0-?]*[ -/]*([@-~])|\][^\x07\x1b]*(?:\x07|\x1b\\)|[@-Z\\-_])`; the CSI classes are disjoint, so the greedy
// runs are the only try; a failed OSC falls to the one-char form (`]` is in `\\-_`), a failed CSI does not (`[` is not).
fn ansi_at(b: &[u8], i: usize) -> (u8, usize) {
    if i + 1 >= b.len() {
        return (3, 0);
    }
    let c = b[i + 1];
    if c == 91 {
        let mut j = i + 2;
        while j < b.len() && b[j] >= 48 && b[j] <= 63 {
            j += 1;
        }
        while j < b.len() && b[j] >= 32 && b[j] <= 47 {
            j += 1;
        }
        if j < b.len() && b[j] >= 64 && b[j] <= 126 {
            let f = b[j];
            if f == 72 || f == 102 || f == 65 || f == 66 || f == 69 || f == 70 || f == 100 {
                return (1, j + 1);
            }
            if f == 67 || f == 71 {
                return (2, j + 1);
            }
            return (0, j + 1);
        }
        return (3, 0);
    }
    if c == 93 {
        let mut j = i + 2;
        while j < b.len() && b[j] != 7 && b[j] != 27 {
            j += 1;
        }
        if j < b.len() && b[j] == 7 {
            return (0, j + 1);
        }
        if j + 1 < b.len() && b[j] == 27 && b[j + 1] == 92 {
            return (0, j + 2);
        }
        return (0, i + 2);
    }
    if (c >= 64 && c <= 90) || (c >= 92 && c <= 95) {
        return (0, i + 2);
    }
    return (3, 0);
}

// `raw.replace(ANSI, ...)`
fn strip_ansi(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut out: String = String::with_capacity(b.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        if b[i] == 27 {
            let (kind, e) = ansi_at(b, i);
            if kind != 3 {
                out = push_span(out, raw, from, i);
                if kind == 1 {
                    out.push_str("\n");
                } else if kind == 2 {
                    out.push_str(" ");
                }
                i = e;
                from = e;
                continue;
            }
        }
        i += 1;
    }
    out = push_span(out, raw, from, b.len());
    return out;
}

// `.replace(/\r\n?/g, '\n').replace(CONTROL, '')` in one pass (CONTROL has no `\r` / `\n`)
fn fix_controls(m: &str) -> String {
    let b = m.as_bytes();
    let mut out: String = String::with_capacity(b.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let c = b[i];
        if c == 13 {
            out = push_span(out, m, from, i);
            out.push_str("\n");
            i += 1;
            if i < b.len() && b[i] == 10 {
                i += 1;
            }
            from = i;
            continue;
        }
        if (c < 32 && c != 9 && c != 10) || c == 127 {
            out = push_span(out, m, from, i);
            i += 1;
            from = i;
            continue;
        }
        i += 1;
    }
    out = push_span(out, m, from, b.len());
    return out;
}

// clean (l96)
pub fn clean(raw: &str) -> String {
    let mid: String = strip_ansi(raw);
    return fix_controls(&mid);
}

// ---------------------------------------------------------------- METHOD_SCREEN (agy l101)

// `[>❯›]\s*1\.\s*Google OAuth` (i) at `p`
fn method_at(b: &[u8], p: usize) -> bool {
    let mut j = p;
    if j < b.len() && b[j] == 62 {
        j += 1;
    } else if same_at(b, j, "❯".as_bytes()) || same_at(b, j, "›".as_bytes()) {
        j += 3;
    } else {
        return false;
    }
    while j < b.len() && is_ws(b[j]) {
        j += 1;
    }
    if !same_at(b, j, b"1.") {
        return false;
    }
    j += 2;
    while j < b.len() && is_ws(b[j]) {
        j += 1;
    }
    return fold_at(b, j, b"google oauth");
}

// METHOD_SCREEN.test: `Select login method[\s\S]{0,300}?` then the marker; the gap is 0..300 UTF-16 units
pub fn method_screen(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i: usize = 0;
    while i + 19 <= b.len() {
        if fold_at(b, i, b"select login method") {
            let mut p = i + 19;
            let mut u: i64 = 0;
            while p <= b.len() {
                if method_at(b, p) {
                    return true;
                }
                if p >= b.len() {
                    break;
                }
                let c = b[p];
                if c >= 240 {
                    u += 2;
                    p += 4;
                } else if c >= 224 {
                    u += 1;
                    p += 3;
                } else if c >= 192 {
                    u += 1;
                    p += 2;
                } else {
                    u += 1;
                    p += 1;
                }
                if u > 300 {
                    break;
                }
            }
        }
        i += 1;
    }
    return false;
}

// ---------------------------------------------------------------- URL_AT + scanUrl (agy l102, l256)

// `[\w\-.~:/?#[\]@!$&()*+,;=%]`
fn url_char(c: u8) -> bool {
    return (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || (c >= 48 && c <= 57) || c == 95 || c == 45 || c == 46
        || c == 126 || c == 58 || c == 47 || c == 63 || c == 35 || c == 91 || c == 93 || c == 64 || c == 33
        || c == 36 || c == 38 || c == 40 || c == 41 || c == 42 || c == 43 || c == 44 || c == 59 || c == 61 || c == 37;
}

// the next URL_AT match at or after byte `from` that scanUrl does not skip: (start, end), or (-1, -1).
// `(?<!\S)`: no byte before, or ASCII white space before (KD-1). Not settled: a match ending at the end is skipped.
fn url_next(t: &str, from: i64, settled: bool) -> (i64, i64) {
    let b = t.as_bytes();
    let w: &[u8] = b"https://accounts.google.com/o/oauth2/auth?";
    let mut i: usize = from as usize;
    while i < b.len() {
        if b[i] == 104 && (i == 0 || is_ws(b[i - 1])) && same_at(b, i, w) {
            let j = i + w.len();
            let mut e = j;
            while e < b.len() && url_char(b[e]) {
                e += 1;
            }
            if e > j {
                if !settled && e == b.len() {
                    return (-1, -1);
                }
                return (i as i64, e as i64);
            }
        }
        i += 1;
    }
    return (-1, -1);
}

// scanUrl entries (the match | undefined result as one entry per field, LMAPAH-G1); `from` is 0 or a returned end
pub fn url_at_has(text: &str, from: i64, settled: bool) -> bool {
    let (s, _e) = url_next(text, from, settled);
    return s >= 0;
}

pub fn url_at_text(text: &str, from: i64, settled: bool) -> String {
    let (s, e) = url_next(text, from, settled);
    if s < 0 {
        return String::new();
    }
    let mut out: String = String::with_capacity((e - s) as usize);
    out = push_span(out, text, s as usize, e as usize);
    return out;
}

pub fn url_at_end(text: &str, from: i64, settled: bool) -> i64 {
    let (_s, e) = url_next(text, from, settled);
    return e;
}

// ---------------------------------------------------------------- LINK_TARGET (agy l104)

// the next LINK_TARGET match at or after byte `from`: (group start, match end), or (-1, -1).
// `\x1b\]8;[^;\x07\x1b]*;(https:\/\/accounts\.google\.com\/[^\x07\x1b\s]+)(?:\x07|\x1b\\)`
fn link_next(t: &str, from: i64) -> (i64, i64) {
    let b = t.as_bytes();
    let w: &[u8] = b"https://accounts.google.com/";
    let mut i: usize = from as usize;
    while i < b.len() {
        if b[i] == 27 && i + 3 < b.len() && b[i + 1] == 93 && b[i + 2] == 56 && b[i + 3] == 59 {
            let mut j = i + 4;
            while j < b.len() && b[j] != 59 && b[j] != 7 && b[j] != 27 {
                j += 1;
            }
            if j < b.len() && b[j] == 59 && same_at(b, j + 1, w) {
                let k = j + 1 + w.len();
                let mut g = k;
                while g < b.len() && b[g] != 7 && b[g] != 27 && !is_ws(b[g]) {
                    g += 1;
                }
                if g > k {
                    if g < b.len() && b[g] == 7 {
                        return ((j + 1) as i64, (g + 1) as i64);
                    }
                    if g + 1 < b.len() && b[g] == 27 && b[g + 1] == 92 {
                        return ((j + 1) as i64, (g + 2) as i64);
                    }
                }
            }
        }
        i += 1;
    }
    return (-1, -1);
}

pub fn link_target_has(text: &str, from: i64) -> bool {
    let (s, _e) = link_next(text, from);
    return s >= 0;
}

// group 1 (the URL)
pub fn link_target_text(text: &str, from: i64) -> String {
    let (s, e) = link_next(text, from);
    if s < 0 {
        return String::new();
    }
    let b = text.as_bytes();
    let mut g = (e - 1) as usize;
    if b[g] != 7 {
        g = g - 1;
    }
    let mut out: String = String::with_capacity(g - s as usize);
    out = push_span(out, text, s as usize, g);
    return out;
}

pub fn link_target_end(text: &str, from: i64) -> i64 {
    let (_s, e) = link_next(text, from);
    return e;
}

// ---------------------------------------------------------------- CODE (agy l105, l317)

// `CODE.test(code) && code.length <= CODE_MAX` on the trimmed code: 1..2048 UTF-16 units, no white space (ASCII,
// KD-1), no C0, DEL or C1 (U+0080..U+009F = C2 80..C2 9F)
pub fn code_ok(code: &str) -> bool {
    let b = code.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        let c = b[i];
        if c <= 32 || c == 127 {
            return false;
        }
        if c == 194 && i + 1 < b.len() && b[i + 1] >= 128 && b[i + 1] <= 159 {
            return false;
        }
        i += 1;
    }
    let n = units(code);
    return n >= 1 && n <= code_max();
}

// ---------------------------------------------------------------- CLAUDE_LOGIN_PAGE (claude l16)

// `[\w/.-]`
fn path_char(c: u8) -> bool {
    return (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || (c >= 48 && c <= 57) || c == 95 || c == 47 || c == 46 || c == 45;
}

// `[\w%&=.~+-]`
fn query_char(c: u8) -> bool {
    return (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || (c >= 48 && c <= 57) || c == 95 || c == 37 || c == 38
        || c == 61 || c == 46 || c == 126 || c == 43 || c == 45;
}

// `^https:\/\/(?:claude\.com|claude\.ai)\/[\w/.-]*oauth\/authorize\?[\w%&=.~+-]+$`: `?` is not a path char, so the
// path run ends at the `?` and must end in `oauth/authorize`
pub fn claude_login_page(text: &str) -> bool {
    let b = text.as_bytes();
    let h: usize;
    if same_at(b, 0, b"https://claude.com/") {
        h = 19;
    } else if same_at(b, 0, b"https://claude.ai/") {
        h = 18;
    } else {
        return false;
    }
    let mut r = h;
    while r < b.len() && path_char(b[r]) {
        r += 1;
    }
    if r >= b.len() || b[r] != 63 || r < h + 15 || !same_at(b, r - 15, b"oauth/authorize") {
        return false;
    }
    let mut k = r + 1;
    if k >= b.len() {
        return false;
    }
    while k < b.len() {
        if !query_char(b[k]) {
            return false;
        }
        k += 1;
    }
    return true;
}

// ---------------------------------------------------------------- guard (claude l58)

// `guard` passes: CLAUDE_CONFIG_DIR set, equal to the home, and the home is `.../engine-homes/claude/<id>`;
// `basename(home)`, `basename(dirname(home))`, `basename(dirname(dirname(home)))` are host-read params
pub fn guard_ok(config_dir: &str, home: &str, id: &str, base: &str, parent_base: &str, grand_base: &str) -> bool {
    return config_dir != "" && config_dir == home && base == id && parent_base == "claude" && grand_base == "engine-homes";
}

// ---------------------------------------------------------------- lastLines (claude l67)

// `https:\/\/\S+` at `i`: the match end, or 0 (`\S` = not ASCII white space, KD-1)
fn https_end(b: &[u8], i: usize) -> usize {
    if b[i] != 104 || !same_at(b, i, b"https://") {
        return 0;
    }
    let mut e = i + 8;
    while e < b.len() && !is_ws(b[e]) {
        e += 1;
    }
    if e == i + 8 {
        return 0;
    }
    return e;
}

// `Opening browser to sign in[.…]*|If the browser didn't open, visit:\s*\(주소\)|Paste code here if prompted\s*>` (gi)
// at `i`: the match end, or 0
fn notice_end(b: &[u8], i: usize) -> usize {
    if fold_at(b, i, b"opening browser to sign in") {
        let mut e = i + 26;
        while e < b.len() && (b[e] == 46 || same_at(b, e, "…".as_bytes())) {
            if b[e] == 46 {
                e += 1;
            } else {
                e += 3;
            }
        }
        return e;
    }
    if fold_at(b, i, b"if the browser didn't open, visit:") {
        let mut e = i + 34;
        while e < b.len() && is_ws(b[e]) {
            e += 1;
        }
        if same_at(b, e, "(주소)".as_bytes()) {
            return e + 8;
        }
        return 0;
    }
    if fold_at(b, i, b"paste code here if prompted") {
        let mut e = i + 27;
        while e < b.len() && is_ws(b[e]) {
            e += 1;
        }
        if e < b.len() && b[e] == 62 {
            return e + 1;
        }
    }
    return 0;
}

// the longest prefix of at most `maximum` UTF-16 units on a code point boundary (KD-3: `slice(0, 300)` can leave a
// lone high surrogate; the pair is dropped whole)
fn cut_at(t: &str, maximum: i64) -> usize {
    let b = t.as_bytes();
    let mut n: i64 = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let c = b[i];
        if c >= 240 {
            if n + 2 > maximum {
                break;
            }
            n += 2;
        } else if c < 128 || c >= 192 {
            if n + 1 > maximum {
                break;
            }
            n += 1;
        }
        i += 1;
    }
    if !t.is_char_boundary(i) {
        return 0;
    }
    return i;
}

// `text.replace(/https:\/\/\S+/g, '(주소)')`
fn mark_urls(t: &str) -> String {
    let b = t.as_bytes();
    let mut out: String = String::with_capacity(b.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let e = https_end(b, i);
        if e > 0 {
            out = push_span(out, t, from, i);
            out.push_str("(주소)");
            i = e;
            from = e;
            continue;
        }
        i += 1;
    }
    out = push_span(out, t, from, b.len());
    return out;
}

// the three notices -> `\n`
fn drop_notices(t: &str) -> String {
    let b = t.as_bytes();
    let mut out: String = String::with_capacity(b.len());
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let e = notice_end(b, i);
        if e > 0 {
            out = push_span(out, t, from, i);
            out.push_str("\n");
            i = e;
            from = e;
            continue;
        }
        i += 1;
    }
    out = push_span(out, t, from, b.len());
    return out;
}

// `.trim().split('\n').map(line => line.trim()).filter(Boolean).slice(-3).join(' ').slice(0, 300)` (the outer `trim()`
// changes nothing after the per-line trim and filter)
fn join_last(t: &str) -> String {
    let c = t.as_bytes();
    let mut count: i64 = 0;
    let mut l1: usize = 0;
    let mut h1: usize = 0;
    let mut l2: usize = 0;
    let mut h2: usize = 0;
    let mut l3: usize = 0;
    let mut h3: usize = 0;
    let mut k: usize = 0;
    while k <= c.len() {
        let mut e = k;
        while e < c.len() && c[e] != 10 {
            e += 1;
        }
        let mut lo = k;
        while lo < e && is_ws(c[lo]) {
            lo += 1;
        }
        let mut hi = e;
        while hi > lo && is_ws(c[hi - 1]) {
            hi -= 1;
        }
        if lo < hi {
            l1 = l2;
            h1 = h2;
            l2 = l3;
            h2 = h3;
            l3 = lo;
            h3 = hi;
            count += 1;
        }
        k = e + 1;
    }
    let mut out: String = String::with_capacity(c.len());
    if count >= 3 {
        out = push_span(out, t, l1, h1);
        out.push_str(" ");
    }
    if count >= 2 {
        out = push_span(out, t, l2, h2);
        out.push_str(" ");
    }
    if count >= 1 {
        out = push_span(out, t, l3, h3);
    }
    let cut = cut_at(&out, 300);
    if cut == out.len() {
        return out;
    }
    let mut short: String = String::with_capacity(cut);
    short = push_span(short, &out, 0, cut);
    return short;
}

// lastLines (l67)
pub fn last_lines(text: &str) -> String {
    if text.len() == 0 {
        return String::new();
    }
    let a: String = mark_urls(text);
    let s: String = drop_notices(&a);
    return join_last(&s);
}

// ---------------------------------------------------------------- WRONG_CODE (claude l74)

// `/invalid code|login failed/i.test(text)`
pub fn wrong_code(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        if fold_at(b, i, b"invalid code") || fold_at(b, i, b"login failed") {
            return true;
        }
        i += 1;
    }
    return false;
}

// ---------------------------------------------------------------- the `visit:` URL (claude l193)

// `/https:\/\/\S+/.exec(output.slice(indexOf('visit:') or 0))`: (start, end), or (-1, -1)
fn login_next(t: &str) -> (i64, i64) {
    let b = t.as_bytes();
    let mut from: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        if b[i] == 118 && same_at(b, i, b"visit:") {
            from = i;
            break;
        }
        i += 1;
    }
    i = from;
    while i < b.len() {
        let e = https_end(b, i);
        if e > 0 {
            return (i as i64, e as i64);
        }
        i += 1;
    }
    return (-1, -1);
}

pub fn login_url_has(text: &str) -> bool {
    let (s, _e) = login_next(text);
    return s >= 0;
}

pub fn login_url_text(text: &str) -> String {
    let (s, e) = login_next(text);
    if s < 0 {
        return String::new();
    }
    let mut out: String = String::with_capacity((e - s) as usize);
    out = push_span(out, text, s as usize, e as usize);
    return out;
}
