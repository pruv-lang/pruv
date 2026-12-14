use crate::{claudehead, json::JsonDocument, tailtext, turns};

pub struct Item {
    pub text: String,
    pub status: String,
}
pub struct Plan {
    pub items: Vec<Item>,
    pub at: String,
    pub more: i64,
}
pub struct Record {
    pub turns: Vec<turns::Draft>,
    pub omitted: bool,
    pub title: String,
    pub model: String,
    pub plan: Plan,
    pub error: String,
}
pub fn empty_plan() -> Plan {
    Plan {
        items: vec![],
        at: String::new(),
        more: 0,
    }
}
pub fn fail(code: &str) -> Record {
    Record {
        turns: vec![],
        omitted: false,
        title: String::new(),
        model: String::new(),
        plan: empty_plan(),
        error: code.into(),
    }
}
pub fn finish(
    c: turns::Collector,
    omitted: bool,
    title: String,
    model: String,
    plan: Plan,
) -> Record {
    let (turns, trimmed) = turns::finish(c);
    Record {
        turns,
        omitted: omitted || trimmed,
        title,
        model,
        plan,
        error: String::new(),
    }
}
pub fn field(d: &JsonDocument, id: i64, key: &str) -> i64 {
    d.field(id, |s| crate::json::units(s).eq(key.encode_utf16()))
        .unwrap_or(-1)
}
pub fn kind(d: &JsonDocument, id: i64) -> i64 {
    d.value(id).map_or(-3, |r| r[0])
}
pub fn first(d: &JsonDocument, id: i64) -> i64 {
    if kind(d, id) == 5 && d.record(id)[3] > id + 1 {
        id + 1
    } else {
        -1
    }
}
pub fn next(d: &JsonDocument, id: i64) -> i64 {
    if let Ok(r) = d.value(id) {
        if r[4] >= 0 && r[3] < d.record(r[4])[3] {
            return r[3];
        }
    }
    -1
}
pub fn text(d: &JsonDocument, id: i64) -> String {
    if kind(d, id) != 4 {
        return String::new();
    }
    char::decode_utf16(crate::json::units(d.span(d.record(id))))
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}
pub fn get(d: &JsonDocument, id: i64, key: &str) -> String {
    text(d, field(d, id, key))
}
pub fn is(d: &JsonDocument, id: i64, key: &str, value: &str) -> bool {
    let v = field(d, id, key);
    kind(d, v) == 4 && crate::json::units(d.span(d.record(v))).eq(value.encode_utf16())
}
pub fn flag(d: &JsonDocument, id: i64, key: &str) -> bool {
    kind(d, field(d, id, key)) == 2
}
pub fn num(d: &JsonDocument, id: i64, fallback: i64) -> i64 {
    if kind(d, id) != 3 {
        return fallback;
    }
    std::str::from_utf8(d.span(d.record(id)))
        .unwrap()
        .parse()
        .unwrap_or(fallback)
}
fn number_time(s: &str) -> String {
    let Ok(mut value) = s.parse::<f64>() else {
        return String::new();
    };
    if value < 1e11 {
        value *= 1000.
    }
    if value >= MIN_MS as f64 && value <= MAX_MS as f64 {
        millis(value as i64)
    } else {
        String::new()
    }
}
fn time_string(s: &str) -> String {
    let t = es_trim(s);
    if !t.is_empty()
        && t.split_once('.').map_or_else(
            || t.bytes().all(|b| b.is_ascii_digit()),
            |(a, b)| {
                !a.is_empty()
                    && !b.is_empty()
                    && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
            },
        )
    {
        return number_time(t);
    }
    if s.len() == 20 && s.ends_with('Z') {
        let mut candidate = copy(&s[..19]);
        candidate.push_str(".000Z");
        if canon(candidate.as_bytes()) {
            return candidate;
        }
    }
    if canon(s.as_bytes()) {
        return copy(s);
    }
    String::new()
}
pub fn iso(d: &JsonDocument, id: i64) -> String {
    match kind(d, id) {
        3 => number_time(std::str::from_utf8(d.span(d.record(id))).unwrap()),
        4 => time_string(&text(d, id)),
        _ => String::new(),
    }
}
pub fn millis(ms: i64) -> String {
    if !(MIN_MS..=MAX_MS).contains(&ms) {
        return String::new();
    }
    String::from_utf8(format_iso(ms).to_vec()).unwrap()
}
pub fn copy(s: &str) -> String {
    s.to_owned()
}
pub fn stamp(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| copy(s))
}
pub fn line(s: &str) -> String {
    claudehead::one_line(s, 120)
}
pub fn units(s: &str) -> i64 {
    s.encode_utf16().count() as i64
}
pub fn short(s: &str, n: i64) -> String {
    let mut left = n;
    for (i, c) in s.char_indices() {
        left -= c.len_utf16() as i64;
        if left < 0 {
            return copy(&s[..i]);
        }
    }
    copy(s)
}
fn folder(s: &str) -> &str {
    let t = s.trim_end_matches('/');
    if t.is_empty() {
        s
    } else {
        t
    }
}
pub fn same_folder(a: &str, b: &str) -> bool {
    folder(a) == folder(b)
}
pub fn valid(s: &str) -> bool {
    tailtext::valid_thread(s)
}
pub fn join(out: &mut String, s: &str) {
    if !out.is_empty() {
        out.push_str("\n\n")
    }
    out.push_str(s)
}
// Calendar math shared with the Qwen hand reference.
fn es_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}

const MIN_MS: i64 = -62_167_219_200_000;
const MAX_MS: i64 = 253_402_300_799_999;

fn is_leap(y: u32) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

fn mdays(y: u32, m: u32) -> u32 {
    match m {
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn canon(s: &[u8]) -> bool {
    if s.len() != 24 {
        return false;
    }
    for (i, &c) in s.iter().enumerate() {
        let ok = match i {
            4 | 7 => c == b'-',
            10 => c == b'T',
            13 | 16 => c == b':',
            19 => c == b'.',
            23 => c == b'Z',
            _ => c.is_ascii_digit(),
        };
        if !ok {
            return false;
        }
    }
    let n = |a: usize, l: usize| -> u32 {
        s[a..a + l]
            .iter()
            .fold(0u32, |x, &c| x * 10 + (c - b'0') as u32)
    };
    let (y, mo, d, h, mi, sec) = (n(0, 4), n(5, 2), n(8, 2), n(11, 2), n(14, 2), n(17, 2));
    (1..=12).contains(&mo) && d >= 1 && d <= mdays(y, mo) && h <= 23 && mi <= 59 && sec <= 59
}

fn put_digits(o: &mut [u8; 24], at: usize, n: usize, mut v: i64) {
    for k in (0..n).rev() {
        o[at + k] = b'0' + (v % 10) as u8;
        v /= 10;
    }
}

/// `ms` within [MIN_MS, MAX_MS] -> "YYYY-MM-DDTHH:MM:SS.mmmZ".
fn format_iso(ms: i64) -> [u8; 24] {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    let secs = rem / 1000;
    let mut o = *b"0000-00-00T00:00:00.000Z";
    put_digits(&mut o, 0, 4, y);
    put_digits(&mut o, 5, 2, m);
    put_digits(&mut o, 8, 2, d);
    put_digits(&mut o, 11, 2, secs / 3600);
    put_digits(&mut o, 14, 2, secs % 3600 / 60);
    put_digits(&mut o, 17, 2, secs % 60);
    put_digits(&mut o, 20, 3, rem % 1000);
    o
}
