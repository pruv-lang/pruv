use std::collections::{HashMap, HashSet};
use std::fmt::Write;

pub const OTHER_CHANNEL_WINDOW: usize = 8;
pub const OTHER_CHANNEL_LIMIT: usize = 5;
pub struct Entry {
    pub name: String,
    pub channel: String,
    pub desc: bool,
    pub ko: String,
    pub en: String,
    pub english: String,
    pub doc: String,
    pub keys: Vec<String>,
    pub item: String,
}
pub struct Row {
    pub id: usize,
    pub lower: String,
    pub text: String,
    pub keys: Vec<String>,
    pub desc: bool,
}
pub struct Posting {
    pub ids: Vec<usize>,
}
pub struct Index {
    pub rows: Vec<Row>,
    pub grams: HashMap<i64, Posting>,
    pub defaults: Vec<usize>,
}
struct Pick {
    id: usize,
    channel: i64,
    desc: bool,
    round: usize,
}
struct Score {
    whole: i64,
    parts: i64,
    hits: i64,
    total: i64,
}

fn channel_rank(ch: &str) -> i64 {
    match ch {
        "request" => 0,
        "changes" => 1,
        "bridge" => 2,
        "project-files" => 3,
        "common-memory" => 4,
        "memory" => 5,
        "common-rules" => 6,
        "project-rules" => 7,
        "comments" => 8,
        "coedit" => 9,
        "notes" => 10,
        "boards" => 11,
        "history" => 12,
        "app" => 13,
        "screen" => 14,
        _ => 15,
    }
}

// UTF-16 places supplementary characters before BMP U+E000..U+FFFF.
fn weight(b: u8) -> i64 {
    if b == 238 || b == 239 {
        return b as i64 + 8;
    }
    b as i64
}
fn compare(a: &str, b: &str) -> i64 {
    for i in 0..a.len().min(b.len()) {
        if a.as_bytes()[i] != b.as_bytes()[i] {
            return weight(a.as_bytes()[i]) - weight(b.as_bytes()[i]);
        }
    }
    a.len() as i64 - b.len() as i64
}
fn default_actions(mut picks: Vec<Pick>) -> Vec<usize> {
    picks.sort_by_key(|p| (p.channel, !p.desc));
    let mut prev = -1;
    let mut round = 0;
    for p in &mut picks {
        if prev != p.channel {
            prev = p.channel;
            round = 0;
        }
        p.round = round;
        round += 1;
    }
    picks.sort_by_key(|p| p.round);
    let mut out = Vec::with_capacity(picks.len());
    for p in &picks {
        out.push(p.id);
    }
    out
}
fn append(text: &mut String, s: &str) {
    if s.is_empty() {
        return;
    }
    if !text.is_empty() {
        text.push(' ');
    }
    text.push_str(s);
}
fn search_fields(e: &Entry, id: usize) -> Row {
    let mut text = String::new();
    append(&mut text, &e.ko);
    append(&mut text, &e.en);
    append(&mut text, &e.english);
    append(&mut text, &e.doc);
    let mut keys = Vec::with_capacity(e.keys.len());
    for key in &e.keys {
        keys.push(key.to_lowercase());
    }
    Row {
        id,
        lower: e.name.to_lowercase(),
        text: text.to_lowercase(),
        keys,
        desc: e.desc,
    }
}
fn index_field(grams: &mut HashMap<i64, Posting>, s: &str, id: usize) {
    let mut prev = -1;
    for u in s.encode_utf16() {
        if prev >= 0 {
            let key = prev * 65536 + u as i64;
            match grams.get_mut(&key) {
                Some(list) => {
                    if list.ids.last() != Some(&id) {
                        list.ids.push(id);
                    }
                }
                None => {
                    grams.insert(key, Posting { ids: vec![id] });
                }
            }
        }
        prev = u as i64;
    }
}
fn name_order(entries: &[Entry]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&a, &b| compare(&entries[a].name, &entries[b].name).cmp(&0));
    order
}
pub fn make_index(entries: &[Entry]) -> Index {
    let order = name_order(entries);
    let mut rows = Vec::with_capacity(entries.len());
    let mut picks = Vec::with_capacity(entries.len());
    let mut grams = HashMap::new();
    for &id in &order {
        let e = &entries[id];
        let row = search_fields(e, id);
        let channel = channel_rank(&e.channel);
        if channel < 15 {
            picks.push(Pick {
                id,
                channel,
                desc: e.desc,
                round: 0,
            });
        }
        index_field(&mut grams, &row.lower, rows.len());
        index_field(&mut grams, &row.text, rows.len());
        for k in &row.keys {
            index_field(&mut grams, k, rows.len());
        }
        rows.push(row);
    }
    Index {
        rows,
        grams,
        defaults: default_actions(picks),
    }
}
fn delimiter(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}' || ",.;:/·'\"()".contains(c)
}
fn tokens<'a>(s: &'a str, out: &mut Vec<&'a str>) {
    let mut start = 0;
    for (i, c) in s.char_indices() {
        if delimiter(c) {
            if i > start {
                out.push(&s[start..i]);
            }
            start = i + c.len_utf8();
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
}
fn segment(name: &str, w: &str) -> bool {
    for part in name.split('.') {
        for bit in part.split('-') {
            if bit == w {
                return true;
            }
        }
    }
    false
}
fn weigh_row(row: &Row, w: &str, split: bool, term: &mut Score) {
    let mut value = 0;
    if row.lower.contains(w) {
        value = if segment(&row.lower, w) { 5 } else { 3 };
    }
    if row.text.contains(w) {
        value += 2;
    }
    for k in &row.keys {
        if k.contains(w) {
            value += 1;
            break;
        }
    }
    if value == 0 {
        return;
    }
    if split {
        term.parts = (term.parts + value) & 65535;
        term.hits = (term.hits + 1) & 65535;
    } else {
        term.whole = value;
    }
}
fn weigh(idx: &Index, w: &str, split: bool, scores: &mut [Score]) {
    let mut prev = -1;
    let mut best = -1;
    let mut size = idx.rows.len();
    for u in w.encode_utf16() {
        if prev >= 0 {
            let key = prev * 65536 + u as i64;
            let Some(list) = idx.grams.get(&key) else {
                return;
            };
            if list.ids.len() < size {
                best = key;
                size = list.ids.len();
            }
        }
        prev = u as i64;
    }
    if best < 0 {
        for i in 0..idx.rows.len() {
            weigh_row(&idx.rows[i], w, split, &mut scores[i]);
        }
    } else if let Some(list) = idx.grams.get(&best) {
        for &i in &list.ids {
            weigh_row(&idx.rows[i], w, split, &mut scores[i]);
        }
    }
}
pub fn rank_actions(idx: &Index, query: &str) -> Vec<usize> {
    let lower = query.to_lowercase();
    let mut words = Vec::new();
    tokens(&lower, &mut words);
    let mut ranked = Vec::with_capacity(idx.rows.len());
    if words.is_empty() {
        for &id in &idx.defaults {
            ranked.push(id);
        }
        return ranked;
    }
    let mut seen = HashSet::new();
    for &t in &words {
        seen.insert(t);
    }
    let mut scores = Vec::with_capacity(idx.rows.len());
    for _ in 0..idx.rows.len() {
        scores.push(Score {
            whole: 0,
            parts: 0,
            hits: 0,
            total: 0,
        });
    }
    let mut parts = Vec::new();
    for &t in &words {
        weigh(idx, t, false, &mut scores);
        if t.contains('-') {
            parts.clear();
            for p in t.split('-') {
                if !p.is_empty() && !seen.contains(p) {
                    parts.push(p);
                }
            }
            for &p in &parts {
                seen.insert(p);
                weigh(idx, p, true, &mut scores);
            }
        }
        for s in &mut scores {
            let extra = if s.parts > s.whole {
                s.parts + 3 * s.hits
            } else if s.whole > 0 {
                s.whole + 3
            } else {
                0
            };
            s.total = (s.total + extra) & 4294967295;
            s.parts = 0;
            s.hits = 0;
            s.whole = 0;
        }
    }
    for (i, s) in scores.iter_mut().enumerate() {
        if s.total > 0 {
            if idx.rows[i].desc {
                s.total = (s.total + 1) & 4294967295;
            }
            ranked.push(i);
        }
    }
    ranked.sort_by_key(|&i| -scores[i].total);
    for i in &mut ranked {
        *i = idx.rows[*i].id;
    }
    ranked
}
fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\x08' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\x0c' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32).unwrap(),
            _ => out.push(c),
        }
    }
    out.push('"');
}
fn hints(entries: &[Entry], ranked: &[usize], channel: &str) -> String {
    let mut other = String::new();
    let mut count = 0;
    for &id in ranked.iter().take(OTHER_CHANNEL_WINDOW) {
        let e = &entries[id];
        if e.channel == channel {
            continue;
        }
        if count == 0 {
            other.push_str(",\"otherChannels\":[");
        } else {
            other.push(',');
        }
        other.push_str("{\"channel\":");
        quote(&mut other, &e.channel);
        other.push_str(",\"name\":");
        quote(&mut other, &e.name);
        other.push('}');
        count += 1;
        if count == OTHER_CHANNEL_LIMIT {
            break;
        }
    }
    if count > 0 {
        other.push(']');
    }
    other
}
pub fn native_action_search(
    idx: &Index,
    entries: &[Entry],
    query: &str,
    channel: &str,
    offset: usize,
    limit: usize,
    budget: usize,
) -> Option<String> {
    if query.is_empty() || query.contains('\0') {
        return None;
    }
    let ranked = rank_actions(idx, query);
    page(entries, &ranked, channel, offset, limit, budget)
}
pub fn page(
    entries: &[Entry],
    ranked: &[usize],
    channel: &str,
    offset: usize,
    limit: usize,
    budget: usize,
) -> Option<String> {
    let off = offset.min(entries.len());
    let mut other = String::new();
    if !channel.is_empty() && off == 0 {
        other = hints(entries, ranked, channel);
    }
    let mut size = 2 + other.len() + usize::from(!other.is_empty());
    let mut out = String::from("{\"actions\":[");
    let mut matched = 0;
    let mut count = 0;
    for &id in ranked {
        let e = &entries[id];
        if !channel.is_empty() && channel != e.channel {
            continue;
        }
        matched += 1;
        if matched <= off || count == limit || size > budget {
            continue;
        }
        size += e.item.len() + 1;
        if size > budget {
            continue;
        }
        if count > 0 {
            out.push(',');
        }
        out.push_str(&e.item);
        count += 1;
    }
    if count == 0 && matched > off {
        return None;
    }
    write!(out, "],\"matched\":{matched}").unwrap();
    let next = off + count;
    if next < matched {
        write!(out, ",\"truncated\":true,\"nextOffset\":{next}").unwrap();
    }
    out.push_str(&other);
    write!(out, ",\"total\":{}}}", entries.len()).unwrap();
    Some(out)
}
