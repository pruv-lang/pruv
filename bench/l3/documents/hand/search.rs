use super::unicode::*;
use std::collections::HashMap;

fn cjk(c: char) -> bool {
    is_hangul(c) || is_han(c) || is_hiragana(c) || is_katakana(c)
}
pub fn needs_code_point_index(json: &str) -> bool {
    let mut state = 0;
    for c in json.chars() {
        if c == '"' {
            state = 1
        } else if state == 1 && c as u32 > 65535 && cjk(c) {
            state = 2
        } else if state == 2 {
            state = 3
        } else if state == 3 {
            return true;
        } else {
            state = 0
        }
    }
    false
}
fn emit<'a>(s: &'a str, east: bool, count: usize, out: &mut Vec<&'a str>) {
    if !east || count <= 8 {
        out.push(s)
    }
    if east && count > 2 {
        let mut prev = 0;
        for (i, c) in s.char_indices() {
            if i > 0 {
                out.push(&s[prev..i + c.len_utf8()])
            }
            prev = i
        }
    }
}
fn tokens<'a>(s: &'a str, out: &mut Vec<&'a str>) {
    let (mut start, mut count, mut east) = (0, 0, false);
    for (i, c) in s.char_indices() {
        let word = is_letter(c) || c.is_numeric();
        let e = word && cjk(c);
        if count > 0 && (!word || e != east) {
            emit(&s[start..i], east, count, out);
            count = 0
        }
        if word {
            if count == 0 {
                start = i;
                east = e
            }
            count += 1
        }
    }
    if count > 0 {
        emit(&s[start..], east, count, out)
    }
}
pub fn tokenize(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut parts = vec![];
    tokens(&lower, &mut parts);
    parts.into_iter().map(str::to_owned).collect()
}
struct Posting {
    cell: i64,
    tf: i64,
}
struct List {
    postings: Vec<Posting>,
}
pub struct Index {
    count: i64,
    avg: f64,
    lens: Vec<i64>,
    ids: HashMap<String, i64>,
    lists: Vec<List>,
}
fn add(idx: &mut Index, key: &str, cell: i64) {
    if let Some(&slot) = idx.ids.get(key) {
        let list = &mut idx.lists[slot as usize].postings;
        if let Some(last) = list.last_mut() {
            if last.cell == cell {
                last.tf += 1;
                return;
            }
        }
        list.push(Posting { cell, tf: 1 })
    } else {
        idx.ids.insert(key.to_owned(), idx.lists.len() as i64);
        let mut postings = Vec::new();
        postings.push(Posting { cell, tf: 1 });
        idx.lists.push(List { postings })
    }
}
pub fn build(texts: &[String]) -> Index {
    let mut idx = Index {
        count: texts.len() as i64,
        avg: 1.,
        lens: Vec::with_capacity(texts.len()),
        ids: HashMap::new(),
        lists: vec![],
    };
    let mut total = 0;
    for (i, text) in texts.iter().enumerate() {
        let lower = text.to_lowercase();
        let mut parts = vec![];
        tokens(&lower, &mut parts);
        for token in &parts {
            add(&mut idx, token, i as i64)
        }
        idx.lens.push(parts.len() as i64);
        total += parts.len();
    }
    if total > texts.len() && !texts.is_empty() {
        idx.avg = total as f64 / texts.len() as f64
    }
    idx
}
pub struct Score {
    pub cell: i64,
    pub score: f64,
}
pub fn score_index(idx: &Index, query: &str) -> Vec<Score> {
    let lower = query.to_lowercase();
    let mut parts = vec![];
    tokens(&lower, &mut parts);
    let mut seen = HashMap::new();
    let mut scores: Vec<Score> = vec![];
    let mut slots: HashMap<i64, i64> = HashMap::new();
    for token in parts {
        if seen.contains_key(token) {
            continue;
        }
        seen.insert(token, true);
        if let Some(&slot) = idx.ids.get(token) {
            let list = &idx.lists[slot as usize].postings;
            let df = list.len() as f64;
            let idf = (1. + (idx.count as f64 - df + 0.5) / (df + 0.5)).ln();
            for p in list {
                let tf = p.tf as f64;
                let norm = tf + 1.2 * (0.25 + 0.75 * idx.lens[p.cell as usize] as f64 / idx.avg);
                let delta = idf * tf * 2.2 / norm;
                if let Some(&k) = slots.get(&p.cell) {
                    scores[k as usize].score += delta
                } else {
                    slots.insert(p.cell, scores.len() as i64);
                    scores.push(Score {
                        cell: p.cell,
                        score: delta,
                    })
                }
            }
        }
    }
    scores
}
pub fn search(texts: &[String], query: &str) -> Vec<Score> {
    score_index(&build(texts), query)
}
fn array_index(key: &str) -> Option<i64> {
    if key.len() > 10 || key.len() > 1 && key.starts_with('0') {
        return None;
    }
    key.parse::<i64>().ok().filter(|n| *n < u32::MAX as i64)
}
fn write_term(out: &mut String, key: &str, list: &List, comma: bool) {
    use std::fmt::Write;
    if comma {
        out.push(',')
    }
    out.push('"');
    out.push_str(key);
    out.push_str("\":[");
    for (i, p) in list.postings.iter().enumerate() {
        if i > 0 {
            out.push(',')
        }
        write!(out, "{},{}", p.cell, p.tf).unwrap();
    }
    out.push(']')
}
pub fn build_index(texts: &[String]) -> String {
    use std::fmt::Write;
    let idx = build(texts);
    let mut out = String::from("{\"v\":1,\"count\":");
    write!(out, "{},\"avg\":{},\"lens\":[", idx.count, idx.avg).unwrap();
    for (i, n) in idx.lens.iter().enumerate() {
        if i > 0 {
            out.push(',')
        }
        write!(out, "{n}").unwrap()
    }
    out.push_str("],\"terms\":{");
    let mut names = vec![String::new(); idx.ids.len()];
    let mut nums = vec![];
    for (key, slot) in idx.ids {
        if let Some(n) = array_index(&key) {
            nums.push((n, slot))
        }
        names[slot as usize] = key
    }
    nums.sort_unstable_by_key(|x| x.0);
    let mut comma = false;
    for (_, slot) in nums {
        let name = std::mem::take(&mut names[slot as usize]);
        write_term(&mut out, &name, &idx.lists[slot as usize], comma);
        comma = true;
    }
    for (i, name) in names.iter().enumerate() {
        if !name.is_empty() {
            write_term(&mut out, name, &idx.lists[i], comma);
            comma = true
        }
    }
    out.push_str("}}");
    out
}
