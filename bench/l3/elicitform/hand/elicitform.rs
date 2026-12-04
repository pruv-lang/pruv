// LMAP-AQ hand Rust: the form checks of Lair 6b68cbdf src/logic/elicitation.ts, written before the Pruv port
// (README.md has the piece table).
// - Every check takes a `&str` and walks its UTF-8 bytes. Every regex here is ASCII (`\d` without `u` is [0-9]), so a
//   byte loop is exact: a non-ASCII character is never in a class, and a multi-byte character is never ASCII.
// - points counts code points: one per byte that does not continue a UTF-8 sequence. A Rust str holds no lone
//   surrogate (TS counts one point for it): KD-1.
// - validEmail: indexOf('@') and lastIndexOf('@') are UTF-16 offsets, but they are only compared with 1 and with each
//   other, so the byte offsets give the same answers. local.length is UTF-16 units: the dot-atom regex admits only ASCII,
//   so it is checked first, and after it the byte length is the unit length.
// - textProblem is lines 103-110 of checkElicitationContent (the text branch after `typeof value !== 'string'`) as a
//   reason code: 0 ok, 1 tooLong (ELICITATION_TEXT), 2 minLength, 3 tooLong (maxLength), 4 email, 5 uri, 6 date,
//   7 dateTime. min / max -1 = undefined; format 0 = undefined, 1 email, 2 uri, 3 date, 4 date-time.
#![allow(dead_code, unused_assignments)]

/// ELICITATION_TEXT (a fn: `pub const` is not exported, LMAPAL-G2).
pub fn elicitation_text() -> i64 {
    4000
}

/// Code points of `value` (the schema length).
pub fn points(value: &str) -> i64 {
    let s = value.as_bytes();
    let mut total = 0;
    let mut k = 0;
    while k < s.len() {
        if s[k] < 0x80 || s[k] >= 0xC0 {
            total += 1;
        }
        k += 1;
    }
    total
}

/// A real calendar date (leap years included).
pub fn calendar_date(year: i64, month: i64, day: i64) -> bool {
    if month < 1 || month > 12 || day < 1 {
        return false;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days: [i64; 12] = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    day <= days[(month - 1) as usize]
}

// ---------------------------------------------------------------- byte classes
pub fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}
pub fn is_alpha(c: u8) -> bool {
    c.is_ascii_alphabetic()
}
pub fn is_alnum(c: u8) -> bool {
    is_digit(c) || is_alpha(c)
}
fn is_hex(c: u8) -> bool {
    is_digit(c) || (b'A'..=b'F').contains(&c) || (b'a'..=b'f').contains(&c)
}
/// `[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]` (dot-atom text)
fn is_atext(c: u8) -> bool {
    is_alnum(c)
        || c == b'!' || c == b'#' || c == b'$' || c == b'%' || c == b'&' || c == b'\'' || c == b'*' || c == b'+'
        || c == b'/' || c == b'=' || c == b'?' || c == b'^' || c == b'_' || c == b'`' || c == b'{' || c == b'|'
        || c == b'}' || c == b'~' || c == b'-'
}
/// `[A-Za-z0-9+.-]` (scheme after the first letter)
fn is_scheme(c: u8) -> bool {
    is_alnum(c) || c == b'+' || c == b'.' || c == b'-'
}
/// `[A-Za-z0-9\-._~:/?#[\]@!$&'()*+,;=%]`
fn is_uri(c: u8) -> bool {
    is_alnum(c)
        || c == b'-' || c == b'.' || c == b'_' || c == b'~' || c == b':' || c == b'/' || c == b'?' || c == b'#'
        || c == b'[' || c == b']' || c == b'@' || c == b'!' || c == b'$' || c == b'&' || c == b'\'' || c == b'('
        || c == b')' || c == b'*' || c == b'+' || c == b',' || c == b';' || c == b'=' || c == b'%'
}

// ---------------------------------------------------------------- dates
/// `Number` of the two digits at `at`.
fn two(s: &[u8], at: usize) -> i64 {
    (s[at] - b'0') as i64 * 10 + (s[at + 1] - b'0') as i64
}
/// `\d{4}-\d{2}-\d{2}` at s[at..at + 10] and a calendar date (validDate on match[1]).
fn date_at(s: &[u8], at: usize) -> bool {
    if !is_digit(s[at]) || !is_digit(s[at + 1]) || !is_digit(s[at + 2]) || !is_digit(s[at + 3]) || s[at + 4] != b'-'
        || !is_digit(s[at + 5]) || !is_digit(s[at + 6]) || s[at + 7] != b'-' || !is_digit(s[at + 8])
        || !is_digit(s[at + 9])
    {
        return false;
    }
    calendar_date(two(s, at) * 100 + two(s, at + 2), two(s, at + 5), two(s, at + 8))
}
/// `\d{2}` at `at`.
fn two_digits(s: &[u8], at: usize) -> bool {
    is_digit(s[at]) && is_digit(s[at + 1])
}

pub fn valid_date(value: &str) -> bool {
    let s = value.as_bytes();
    s.len() == 10 && date_at(s, 0)
}

/// RFC 3339 date-time: `^(\d{4}-\d{2}-\d{2})[Tt](\d{2}):(\d{2}):(\d{2})(?:\.\d+)?(?:[Zz]|[+-](\d{2}):(\d{2}))$`, a
/// calendar date, hour <= 23, minute and second <= 59, zone hour <= 23 and zone minute <= 59.
pub fn valid_date_time(value: &str) -> bool {
    let s = value.as_bytes();
    let n = s.len();
    if n < 20 || !date_at(s, 0) {
        return false;
    }
    if (s[10] != b'T' && s[10] != b't') || !two_digits(s, 11) || s[13] != b':' || !two_digits(s, 14) || s[16] != b':'
        || !two_digits(s, 17)
    {
        return false;
    }
    let mut k = 19;
    if s[k] == b'.' {
        k += 1;
        let from = k;
        while k < n && is_digit(s[k]) {
            k += 1;
        }
        if k == from {
            return false;
        }
    }
    if k >= n {
        return false;
    }
    let mut zoned = false;
    if (s[k] == b'Z' || s[k] == b'z') && k + 1 == n {
        zoned = false;
    } else if (s[k] == b'+' || s[k] == b'-') && k + 6 == n && two_digits(s, k + 1) && s[k + 3] == b':'
        && two_digits(s, k + 4)
    {
        zoned = true;
    } else {
        return false;
    }
    if two(s, 11) > 23 || two(s, 14) > 59 || two(s, 17) > 59 {
        return false;
    }
    !zoned || (two(s, k + 1) <= 23 && two(s, k + 4) <= 59)
}

// ---------------------------------------------------------------- email
/// `^[atext]+(?:\.[atext]+)*$` on s[lo..hi]
fn dot_atom(s: &[u8], lo: usize, hi: usize) -> bool {
    if lo == hi {
        return false;
    }
    let mut dot = true;
    let mut k = lo;
    while k < hi {
        if s[k] == b'.' {
            if dot {
                return false;
            }
            dot = true;
        } else if is_atext(s[k]) {
            dot = false;
        } else {
            return false;
        }
        k += 1;
    }
    !dot
}
/// `^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$` on s[lo..hi]
fn label(s: &[u8], lo: usize, hi: usize) -> bool {
    if hi - lo < 1 || hi - lo > 63 || !is_alnum(s[lo]) || !is_alnum(s[hi - 1]) {
        return false;
    }
    let mut k = lo + 1;
    while k + 1 < hi {
        if !is_alnum(s[k]) && s[k] != b'-' {
            return false;
        }
        k += 1;
    }
    true
}

/// A strict subset: an unquoted dot-atom local part and two or more dot-separated domain labels.
pub fn valid_email(value: &str) -> bool {
    let s = value.as_bytes();
    let n = s.len();
    // indexOf('@'): at == n is -1
    let mut at = 0;
    while at < n && s[at] != b'@' {
        at += 1;
    }
    if at == n || at < 1 {
        return false;
    }
    // at !== lastIndexOf('@')
    let mut k = at + 1;
    while k < n {
        if s[k] == b'@' {
            return false;
        }
        k += 1;
    }
    // the regex first: it admits ASCII only, so the byte length below is local.length
    if !dot_atom(s, 0, at) || at > 64 {
        return false;
    }
    // split('.'): every label, and at least two
    let mut labels = 0;
    let mut lo = at + 1;
    while lo <= n {
        let mut hi = lo;
        while hi < n && s[hi] != b'.' {
            hi += 1;
        }
        if !label(s, lo, hi) {
            return false;
        }
        labels += 1;
        if hi == n {
            break;
        }
        lo = hi + 1;
    }
    labels >= 2
}

// ---------------------------------------------------------------- uri
/// RFC 3986 URI with a scheme: allowed characters, `%HH` only, at most one `#`, `[` and `]` in pairs.
pub fn valid_uri(value: &str) -> bool {
    let s = value.as_bytes();
    let n = s.len();
    // ^[A-Za-z][A-Za-z0-9+.-]*:
    if n == 0 || !is_alpha(s[0]) {
        return false;
    }
    let mut k = 1;
    while k < n && is_scheme(s[k]) {
        k += 1;
    }
    if k == n || s[k] != b':' {
        return false;
    }
    // ^[class]*$, %(?![0-9A-Fa-f]{2}), the `#` count and the `[`/`]` count in one pass
    let mut hashes = 0;
    let mut brackets = 0;
    let mut i = 0;
    while i < n {
        let c = s[i];
        if !is_uri(c) {
            return false;
        }
        if c == b'%' && !(i + 2 < n && is_hex(s[i + 1]) && is_hex(s[i + 2])) {
            return false;
        }
        if c == b'#' {
            hashes += 1;
        }
        if c == b'[' || c == b']' {
            brackets += 1;
        }
        i += 1;
    }
    hashes <= 1 && brackets % 2 == 0
}

// ---------------------------------------------------------------- the text branch of checkElicitationContent
pub fn text_problem(value: &str, min: i64, max: i64, format: i64) -> i64 {
    if points(value) > elicitation_text() {
        return 1;
    } else if min != -1 && points(value) < min {
        return 2;
    } else if max != -1 && points(value) > max {
        return 3;
    } else if format == 1 && !valid_email(value) {
        return 4;
    } else if format == 2 && !valid_uri(value) {
        return 5;
    } else if format == 3 && !valid_date(value) {
        return 6;
    } else if format == 4 && !valid_date_time(value) {
        return 7;
    }
    0
}
