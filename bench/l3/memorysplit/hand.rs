// Lair 83dad069e. ECMAScript whitespace helpers shared with unifieddiff.
use std::collections::{HashMap, HashSet};

fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn space_before(t: &str, lo: usize, hi: usize) -> usize {
    let c = t.as_bytes()[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t.as_bytes()[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t.as_bytes()[hi - 3], t.as_bytes()[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226
                && d == 128
                && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

fn trim_start(t: &str, mut a: usize, b: usize) -> usize {
    while a < b {
        let n = space_at(t, a);
        if n == 0 || a + n > b {
            break;
        }
        a += n;
    }
    a
}

fn trim_end(t: &str, a: usize, mut b: usize) -> usize {
    while b > a {
        let n = space_before(t, a, b);
        if n == 0 {
            break;
        }
        b -= n;
    }
    b
}

fn part(s: &str, lo: usize, hi: usize) -> &str {
    &s[lo..hi]
}

pub struct MemorySplitItem {
    pub text: String,
    pub section: Option<String>,
    pub noise: bool,
}
pub struct MemorySplitResult {
    pub items: Vec<MemorySplitItem>,
    pub dropped: usize,
    pub more: bool,
}

fn trim(s: &str) -> &str {
    let lo = trim_start(s, 0, s.len());
    part(s, lo, trim_end(s, lo, s.len()))
}

fn clip(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut left = max;
    for (i, c) in s.char_indices() {
        if c.len_utf16() > left {
            return &s[..i];
        }
        left -= c.len_utf16();
    }
    s
}

fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    // A removed control still separates two whitespace runs before trimming.
    let mut run = 0;
    let mut newline = false;
    for c in s.chars() {
        if c == '\r' || c == '\n' || c == '\u{2028}' || c == '\u{2029}' {
            newline = true;
        } else if c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}') {
            if !newline && last > 0 && c >= ' ' {
                out.push(c)
            }
        } else {
            if newline {
                out.truncate(run);
                if last > 0 {
                    out.push(' ')
                }
                newline = false;
            }
            if !c.is_control() {
                out.push(c);
                last = out.len();
            }
            run = out.len();
        }
    }
    out.truncate(last);
    out
}

fn redacted(s: &str) -> bool {
    // With no label, or after an optional short label.
    let mut after = 0;
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if c == ':' || c == '：' {
            after = i + c.len_utf8();
            break;
        }
        units += c.len_utf16();
        if units > 80 {
            break;
        }
    }
    redacted_body(s) || (after > 0 && redacted_body(&s[after..]))
}

fn redacted_body(s: &str) -> bool {
    let mut found = false;
    let mut skip = 0;
    for (i, c) in s.char_indices() {
        if i < skip {
            continue;
        }
        if c.is_ascii_lowercase() || c.is_ascii_digit() || ('가'..='힣').contains(&c) {
            if found || !s[i..].starts_with("redacted") {
                return false;
            }
            found = true;
            skip = i + 8;
        }
    }
    found
}

fn noise_of(s: &str) -> bool {
    if s.ends_with(':') || s.ends_with('：') {
        return true;
    }
    let low = s.to_lowercase();
    low.contains("no stored memories")
        || low.contains("no saved memories")
        || s.contains("저장된 기억이 없")
        || redacted(&low)
        || (s.encode_utf16().count() <= 200
            && (low.contains("complete set")
                || low.contains("complete list")
                || s.contains("전부입니다")
                || s.contains("모두입니다")))
}

fn boundary(s: &str) -> bool {
    let width = if s.starts_with('–') || s.starts_with('—') {
        3
    } else if s.starts_with('-') || s.starts_with('*') || s.starts_with('=') || s.starts_with('_') {
        1
    } else {
        return false;
    };
    if s.len() < 3 * width {
        return false;
    }
    for i in width..s.len() {
        if s.as_bytes()[i] != s.as_bytes()[i - width] {
            return false;
        }
    }
    true
}

fn heading(s: &str) -> Option<&str> {
    let mut n = 0;
    while n < s.len() && s.as_bytes()[n] == 35 {
        n += 1
    }
    if n == 0 || n > 6 || n == s.len() || !matches!(s.as_bytes()[n], 32 | 9) {
        return None;
    }
    let mut end = s.len();
    while end > n && s.as_bytes()[end - 1] == 35 {
        end -= 1
    }
    Some(trim(&s[n..end]))
}

fn colon(s: &str) -> usize {
    if s.ends_with(':') {
        1
    } else if s.ends_with('：') {
        3
    } else {
        0
    }
}

fn bold_title(s: &str) -> Option<&str> {
    let end = s.len() - colon(s);
    if end <= 4 || !(s.starts_with("**") || s.starts_with("__")) {
        return None;
    }
    let mark = &s[..2];
    if !s[..end].ends_with(mark) {
        return None;
    }
    let inner = trim(&s[2..end - 2]);
    if inner.is_empty() || inner.contains(mark) {
        None
    } else {
        Some(inner)
    }
}

fn colon_title(s: &str) -> Option<&str> {
    let cut = colon(s);
    if cut == 0 {
        return None;
    }
    let name = trim(&s[..s.len() - cut]);
    if name.is_empty()
        || name.encode_utf16().count() > 40
        || name.contains(':')
        || name.contains('：')
    {
        None
    } else {
        Some(name)
    }
}

fn unknown(s: &str) -> bool {
    s.len() >= 9 && s.as_bytes()[..9].eq_ignore_ascii_case(b"[unknown]")
}

fn date(s: &str) -> bool {
    if unknown(s) {
        return true;
    }
    let b = s.as_bytes();
    if b.len() < 6 || b[0] != 91 || !b[1].is_ascii_digit() {
        return false;
    }
    let mut i = 2;
    while i < b.len() && i <= 32 {
        let c = b[i];
        if c == 93 {
            return i >= 5;
        }
        if !c.is_ascii_digit() && !b"./:TZtz -".contains(&c) {
            return false;
        }
        i += 1;
    }
    false
}

fn marker_start(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if s.starts_with("• ") || s.starts_with("•\t") {
        return Some(3);
    }
    if b.len() >= 2 && matches!(b[0], 45 | 42) && matches!(b[1], 32 | 9) {
        return Some(1);
    }
    let mut i = 0;
    while i < 3 && i < b.len() && b[i].is_ascii_digit() {
        i += 1
    }
    if i > 0 && i + 1 < b.len() && matches!(b[i], 46 | 41) && space_at(s, i + 1) > 0 {
        return Some(i + 1);
    }
    if date(s) {
        Some(0)
    } else {
        None
    }
}

fn marker(s: &str) -> Option<&str> {
    let start = marker_start(s)?;
    let rest = trim(&s[start..]);
    if rest.is_empty() {
        return None;
    }
    if !unknown(rest) {
        return Some(rest);
    }
    let tail = trim(&rest[9..]);
    let n = if tail.starts_with('-') || tail.starts_with(':') {
        1
    } else if tail.starts_with('–') || tail.starts_with('—') {
        3
    } else {
        0
    };
    let value = trim(&tail[n..]);
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

struct Line {
    end: usize,
    next: usize,
}

fn line_at(s: &str, start: usize) -> Line {
    let b = s.as_bytes();
    let mut end = start;
    while end < b.len() && b[end] != 10 && b[end] != 13 {
        end += 1
    }
    let mut next = end + 1;
    if next < b.len() && b[end] == 13 && b[next] == 10 {
        next += 1
    }
    Line { end, next }
}
struct Unwrapped {
    text: String,
    dropped: usize,
}

fn unwrap_fence(s: &str) -> Option<Unwrapped> {
    if !s.contains("```") && !s.contains("~~~") {
        return None;
    }
    let mut text = String::new();
    let (mut at, mut fence, mut inside, mut outside, mut dropped) = (0, 0, 0, 0, 0);
    while at <= s.len() {
        let line = line_at(s, at);
        let raw = &s[at..line.end];
        at = line.next;
        let head = trim(raw);
        let mark = if head.starts_with("```") {
            1
        } else if head.starts_with("~~~") {
            2
        } else {
            0
        };
        if fence == 0 {
            if mark != 0 {
                fence = mark;
                if inside > 0 {
                    text.push('\n')
                }
            } else {
                outside += raw.encode_utf16().count() + 1;
                if !head.is_empty() {
                    dropped += 1
                }
            }
        } else if mark == fence && head.len() == 3 {
            fence = 0
        } else {
            if inside > 0 {
                text.push('\n')
            }
            text.push_str(raw);
            inside += raw.encode_utf16().count() + 1;
        }
    }
    if inside == 0 || inside < outside {
        None
    } else {
        Some(Unwrapped { text, dropped })
    }
}

fn collect(out: &mut MemorySplitResult, seen: &mut HashSet<String>, raw: &str, section: &str) {
    let text = normalize(clip(raw, 2000));
    if text.is_empty() || seen.contains(&text) {
        return;
    }
    if out.items.len() >= 200 {
        out.more = true;
        return;
    }
    seen.insert(text.clone());
    let name = if section.is_empty() {
        None
    } else {
        Some(clip(section, 80).to_owned())
    };
    let noise = noise_of(&text);
    out.items.push(MemorySplitItem {
        text,
        section: name,
        noise,
    });
}

fn title(s: &str, marked: bool) -> Option<&str> {
    if let Some(t) = heading(s) {
        return Some(t);
    }
    if marked {
        return None;
    }
    if let Some(t) = bold_title(s) {
        return Some(t);
    }
    colon_title(s)
}

fn markdown(s: &str, out: &mut MemorySplitResult, seen: &mut HashSet<String>) {
    let mut section = String::new();
    let mut current = String::new();
    let mut size = 0;
    let mut at = 0;
    while at <= s.len() {
        let line = line_at(s, at);
        let raw = &s[at..line.end];
        at = line.next;
        let t = trim(raw);
        let stop = t.is_empty() || boundary(t);
        let m = marker(t);
        let name = title(t, m.is_some());
        // Every ECMAScript whitespace scalar occupies one UTF-16 unit.
        let mut nested = false;
        if m.is_some() && !raw.is_empty() {
            let first = space_at(raw, 0);
            nested = first > 0 && first < raw.len() && space_at(raw, first) > 0;
        }
        if stop || name.is_some() || (m.is_some() && !nested) {
            if !current.is_empty() {
                collect(out, seen, &current, &section);
                current.clear();
                size = 0
            }
            if stop {
                continue;
            }
            if let Some(label) = name {
                section = clip(label, 80).to_owned();
                continue;
            }
        }
        if size >= 2000 {
            continue;
        }
        size = add(&mut current, size, m.unwrap_or(t));
    }
    if !current.is_empty() {
        collect(out, seen, &current, &section)
    }
}

fn add(current: &mut String, size: usize, value: &str) -> usize {
    let piece = clip(value, 2000);
    if size > 0 {
        current.push(' ')
    }
    current.push_str(piece);
    size + piece.encode_utf16().count() + 1
}

// A container links to its parent while open, then past its last descendant.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Array,
    Object,
    Text,
    Other,
}
struct Token {
    kind: Kind,
    text: String,
    next: usize,
}
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    First,
    Key,
    Value,
    After,
}

fn whitespace(s: &str, mut i: usize) -> usize {
    while i < s.len() && matches!(s.as_bytes()[i], 32 | 9 | 10 | 13) {
        i += 1
    }
    i
}

fn digits(s: &str, mut i: usize) -> usize {
    while i < s.len() && s.as_bytes()[i].is_ascii_digit() {
        i += 1
    }
    i
}

fn primitive(s: &str, start: usize) -> usize {
    let tail = &s[start..];
    if tail.starts_with("true") || tail.starts_with("null") {
        return start + 4;
    }
    if tail.starts_with("false") {
        return start + 5;
    }
    let b = s.as_bytes();
    let mut i = start;
    if b[i] == 45 {
        i += 1
    }
    if i == b.len() || !b[i].is_ascii_digit() {
        return start;
    }
    i = if b[i] == 48 { i + 1 } else { digits(s, i) };
    if i < b.len() && b[i] == 46 {
        let end = digits(s, i + 1);
        if end == i + 1 {
            return start;
        }
        i = end;
    }
    if i < b.len() && matches!(b[i], 69 | 101) {
        i += 1;
        if i < b.len() && matches!(b[i], 43 | 45) {
            i += 1
        }
        let end = digits(s, i);
        if i == end {
            return start;
        }
        i = end;
    }
    i
}

fn hex4(s: &str, i: usize) -> i64 {
    if i + 4 > s.len() {
        return -1;
    }
    let mut n = 0;
    for j in i..i + 4 {
        let b = s.as_bytes()[j];
        let d = match b {
            48..=57 => b - 48,
            65..=70 => b - 55,
            97..=102 => b - 87,
            _ => return -1,
        };
        n = n * 16 + d as i64;
    }
    n
}

fn quoted(s: &str, start: usize, text: &mut String) -> usize {
    let b = s.as_bytes();
    let mut i = start + 1;
    while i < b.len() {
        let run = i;
        while i < b.len() && b[i] >= 32 && b[i] != 34 && b[i] != 92 {
            i += 1
        }
        if i == b.len() || b[i] < 32 {
            return start;
        }
        text.push_str(&s[run..i]);
        if b[i] == 34 {
            return i + 1;
        }
        if i + 1 == b.len() {
            return start;
        }
        let esc = b[i + 1];
        i += 2;
        let v = match esc {
            34 | 47 | 92 => esc as i64,
            98 => 8,
            102 => 12,
            110 => 10,
            114 => 13,
            116 => 9,
            117 => {
                let mut u = hex4(s, i);
                if u < 0 {
                    return start;
                }
                i += 4;
                if (55296..=56319).contains(&u) && i + 6 <= b.len() && b[i] == 92 && b[i + 1] == 117
                {
                    let low = hex4(s, i + 2);
                    if (56320..=57343).contains(&low) {
                        u = 65536 + (u - 55296) * 1024 + low - 56320;
                        i += 6
                    }
                }
                if (55296..=57343).contains(&u) {
                    u = 65533
                }
                u
            }
            _ => return start,
        };
        text.push(char::from_u32(v as u32).unwrap());
    }
    start
}

fn parse(s: &str, nodes: &mut Vec<Token>) -> bool {
    let mut i = whitespace(s, 0);
    let mut parent = 0;
    let mut phase = Phase::Value;
    while i < s.len() {
        let c = s.as_bytes()[i];
        let object = parent > 0 && nodes[parent - 1].kind == Kind::Object;
        if phase == Phase::After || phase == Phase::First {
            if parent == 0 {
                return false;
            }
            if c == if object { 125 } else { 93 } {
                let slot = parent - 1;
                parent = nodes[slot].next;
                nodes[slot].next = nodes.len();
                phase = Phase::After;
                i = whitespace(s, i + 1);
                continue;
            }
            if phase == Phase::After {
                if c != 44 {
                    return false;
                }
                phase = if object { Phase::Key } else { Phase::Value };
                i = whitespace(s, i + 1);
                continue;
            }
            phase = if object { Phase::Key } else { Phase::Value };
        }
        if phase == Phase::Key && c != 34 {
            return false;
        }
        let mut text = String::new();
        let mut kind = Kind::Other;
        let mut next = nodes.len() + 1;
        if c == 91 || c == 123 {
            kind = if c == 91 { Kind::Array } else { Kind::Object };
            next = parent;
            parent = nodes.len() + 1;
            phase = Phase::First;
            i += 1;
        } else {
            let end = if c == 34 {
                kind = Kind::Text;
                quoted(s, i, &mut text)
            } else {
                primitive(s, i)
            };
            if end == i {
                return false;
            }
            i = end;
            if phase == Phase::Key {
                i = whitespace(s, i);
                if i == s.len() || s.as_bytes()[i] != 58 {
                    return false;
                }
                i += 1;
                phase = Phase::Value;
            } else {
                phase = Phase::After
            }
        }
        nodes.push(Token { kind, text, next });
        i = whitespace(s, i);
    }
    parent == 0 && phase == Phase::After
}

#[derive(Clone, Copy)]
struct Field {
    key: usize,
    value: usize,
    order: i64,
}

fn order(key: &str) -> i64 {
    if key.is_empty() || key.len() > 10 || (key.len() > 1 && key.starts_with('0')) {
        return 4294967295;
    }
    let mut n = 0;
    for b in key.bytes() {
        if !b.is_ascii_digit() {
            return 4294967295;
        }
        n = n * 10 + (b - 48) as i64;
        if n >= 4294967295 {
            return 4294967295;
        }
    }
    n
}

fn field_order(field: Field) -> i64 {
    field.order
}

fn fields(nodes: &[Token], id: usize) -> Vec<Field> {
    let mut slots = HashMap::new();
    let mut list: Vec<Field> = Vec::new();
    let mut numeric = false;
    let mut j = id + 1;
    while j < nodes[id].next {
        let key = nodes[j].text.as_str();
        if let Some(&pos) = slots.get(key) {
            let pos: usize = pos;
            list[pos].value = j + 1;
        } else {
            slots.insert(key, list.len());
            let rank = order(key);
            if rank < 4294967295 {
                numeric = true
            }
            list.push(Field {
                key: j,
                value: j + 1,
                order: rank,
            });
        }
        j = nodes[j + 1].next;
    }
    if numeric {
        list.sort_by_key(|f| field_order(*f))
    }
    list
}

fn priority(key: &str) -> usize {
    match key {
        "memory" => 0,
        "content" => 1,
        "text" => 2,
        "fact" => 3,
        "value" => 4,
        _ => 5,
    }
}

fn entry(
    nodes: &[Token],
    id: usize,
    section: &str,
    out: &mut MemorySplitResult,
    seen: &mut HashSet<String>,
    count: &mut usize,
) {
    if *count > 800 {
        return;
    }
    let node = &nodes[id];
    if node.kind == Kind::Text {
        collect(out, seen, &node.text, section);
        *count += 1;
        return;
    }
    if node.kind != Kind::Object {
        return;
    }
    let list = fields(nodes, id);
    let mut best = 5;
    let mut chosen = id;
    for &f in &list {
        let rank = priority(&nodes[f.key].text);
        if rank < best && nodes[f.value].kind == Kind::Text {
            best = rank;
            chosen = f.value
        }
    }
    if best < 5 {
        collect(out, seen, &nodes[chosen].text, section);
        *count += 1;
        return;
    }
    for &f in &list {
        let v = &nodes[f.value];
        if v.kind == Kind::Text && !trim(&v.text).is_empty() {
            let k = &nodes[f.key].text;
            let mut pair = String::with_capacity(k.len() + 2 + v.text.len());
            pair.push_str(k);
            pair.push_str(": ");
            pair.push_str(&v.text);
            collect(out, seen, &pair, section);
            *count += 1;
        }
    }
}

fn group(
    nodes: &[Token],
    id: usize,
    section: &str,
    out: &mut MemorySplitResult,
    seen: &mut HashSet<String>,
    count: &mut usize,
) {
    if nodes[id].kind != Kind::Array {
        entry(nodes, id, section, out, seen, count);
        return;
    }
    let mut j = id + 1;
    while j < nodes[id].next && *count <= 800 {
        entry(nodes, j, section, out, seen, count);
        j = nodes[j].next;
    }
}

fn from_json(s: &str, out: &mut MemorySplitResult, seen: &mut HashSet<String>) -> bool {
    let start = whitespace(s, 0);
    if start == s.len() || !matches!(s.as_bytes()[start], 91 | 123) {
        return false;
    }
    let mut nodes = Vec::new();
    if !parse(s, &mut nodes) {
        return false;
    }
    let mut count = 0;
    if nodes[0].kind == Kind::Array {
        group(&nodes, 0, "", out, seen, &mut count)
    } else {
        let list = fields(&nodes, 0);
        for &f in &list {
            if count > 800 {
                break;
            }
            let section = clip(trim(&nodes[f.key].text), 80);
            group(&nodes, f.value, section, out, seen, &mut count);
        }
    }
    count > 0
}

fn split(s: &str, dropped: usize) -> MemorySplitResult {
    let mut out = MemorySplitResult {
        items: Vec::new(),
        dropped,
        more: false,
    };
    let mut seen = HashSet::new();
    if !from_json(s, &mut out, &mut seen) {
        markdown(s, &mut out, &mut seen)
    }
    out
}
pub fn split_memory_text(input: &str) -> MemorySplitResult {
    match unwrap_fence(input) {
        Some(u) => split(&u.text, u.dropped),
        None => split(input, 0),
    }
}
