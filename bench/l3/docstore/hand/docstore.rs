// LMAP-UD hand Rust: the decision half of Lair 5144fa1c7 src/documents/archive.ts (chunk row layout, range read, ended roots,
// cache drops, eviction plan), chunker.ts (grouping) and search.ts (BM25 index build, scoring). The host keeps every fs call,
// JSON, the Sets / Maps of caches, tokenizing (Unicode classes) and Math.log. Bytes are walked as u8 with usize positions.
#![allow(dead_code)]
use std::collections::HashMap;

// ---------------------------------------------------------------- chunk rows / range read
pub struct ChunkIn { pub text: String, pub has_ocr: bool }
pub struct ChunkRow { pub n: usize, pub chars: usize, pub o: usize, pub b: usize, pub ocr: bool }
pub struct Span { pub start: usize, pub end: usize, pub first: usize, pub rows: Vec<usize> }

/// `text.length` (UTF-16 units).
fn utf16_units(s: &str) -> usize {
    let mut u = 0;
    for c in s.chars() {
        u += c.len_utf16();
    }
    u
}

pub fn chunk_rows(chunks: &[ChunkIn]) -> Vec<ChunkRow> {
    let mut out = Vec::with_capacity(chunks.len());
    let mut offset = 0;
    for (i, chunk) in chunks.iter().enumerate() {
        let b = chunk.text.len();
        out.push(ChunkRow { n: i + 1, chars: utf16_units(&chunk.text), o: offset, b, ocr: chunk.has_ocr });
        offset += b;
    }
    out
}

/// archive.ts:110-120: the rows of the closed range `from..=to` (indices) and the byte span they cover; no row: all zero.
pub fn read_span(rows: &[ChunkRow], from: usize, to: usize) -> Span {
    let mut picked = Vec::new();
    let (mut first, mut start, mut end) = (0, 0, 0);
    for (i, row) in rows.iter().enumerate() {
        if row.n >= from && row.n <= to {
            if picked.is_empty() {
                first = i;
                start = row.o;
            }
            end = row.o + row.b;
            picked.push(i);
        }
    }
    Span { start, end, first, rows: picked }
}

/// `path === root || path.startsWith(root.endsWith(sep) ? root : root + sep)`
fn under(path: &str, root: &str, sep: u8) -> bool {
    let (p, r) = (path.as_bytes(), root.as_bytes());
    if !p.starts_with(r) {
        return false;
    }
    p.len() == r.len() || r.last() == Some(&sep) || p[r.len()] == sep
}

pub fn root_ended(path: &str, roots: &[String], sep: u8) -> bool {
    roots.iter().any(|root| under(path, root, sep))
}

pub fn drop_caches(paths: &[String], root: &str, sep: u8) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, path) in paths.iter().enumerate() {
        if under(path, root, sep) {
            out.push(i);
        }
    }
    out
}

// ---------------------------------------------------------------- evict (archive.ts:163-194) as a plan
pub struct Entry { pub name: String, pub is_dir: bool, pub mtime: i64, pub has_meta: bool, pub bytes: u64 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Skip, RemoveStale, Count }
pub struct ActRow { pub act: Act }
pub struct EvictPlan { pub acts: Vec<ActRow>, pub remove: Vec<usize> }
struct Counted { mtime: i64, index: usize }

/// VERSION_PATTERN /^[0-9a-f]{64}$/
fn is_version(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// /^\.(tmp|old)-/
fn is_temp_name(name: &str) -> bool {
    name.starts_with(".tmp-") || name.starts_with(".old-")
}

const STALE_MS: i64 = 3_600_000;

pub fn evict_plan(entries: &[Entry], now: i64, limit: u64, pinned: &[String], keep: &str) -> EvictPlan {
    let mut acts = Vec::with_capacity(entries.len());
    let mut counted = Vec::new();
    let mut total: u64 = 0;
    for (i, e) in entries.iter().enumerate() {
        let stale = e.mtime < now - STALE_MS;
        let act = if !e.is_dir {
            Act::Skip
        } else if !is_version(&e.name) {
            if is_temp_name(&e.name) && stale { Act::RemoveStale } else { Act::Skip }
        } else if !e.has_meta {
            if stale { Act::RemoveStale } else { Act::Skip }
        } else {
            total += e.bytes;
            counted.push(Counted { mtime: e.mtime, index: i });
            Act::Count
        };
        acts.push(ActRow { act });
    }
    counted.sort_by(|a, b| a.mtime.cmp(&b.mtime));
    let mut remove = Vec::new();
    for c in &counted {
        if total <= limit {
            break;
        }
        let e = &entries[c.index];
        if pinned.iter().any(|p| *p == e.name) || e.name == keep {
            continue;
        }
        remove.push(c.index);
        total -= e.bytes;
    }
    EvictPlan { acts, remove }
}

// ---------------------------------------------------------------- splitText / groupNumbered (chunker.ts)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocKind { Page, Lines, Block, Image }
pub struct Item { pub n: usize, pub text: String }
pub struct Draft { pub kind: LocKind, pub from: usize, pub to: usize, pub text: String }

/// `trim()` over ASCII white space (KD-1: the TS trims the Unicode set).
fn is_space(c: char) -> bool {
    c == ' ' || ('\t'..='\r').contains(&c)
}

fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `rest.length > max`, stopping at the first unit past `max`.
fn longer_than(s: &str, max: usize) -> bool {
    let mut u = 0;
    for c in s.chars() {
        u += c.len_utf16();
        if u > max {
            return true;
        }
    }
    false
}

/// `rest.lastIndexOf(ch, max)` for an ASCII `ch`: a unit index.
fn last_unit_of(s: &str, ch: char, max: usize) -> Option<usize> {
    let mut found = None;
    let mut u = 0;
    for c in s.chars() {
        if u > max {
            break;
        }
        if c == ch {
            found = Some(u);
        }
        u += c.len_utf16();
    }
    found
}

/// unit `cut - 1` is the first unit of a 4-byte char (a high surrogate)
fn high_before(s: &str, cut: usize) -> bool {
    let mut u = 0;
    for c in s.chars() {
        if u >= cut {
            return false;
        }
        if c.len_utf16() == 2 && u + 1 == cut {
            return true;
        }
        u += c.len_utf16();
    }
    false
}

/// the byte index of unit `cut` (the first char start at or after it)
fn byte_at(s: &str, cut: usize) -> usize {
    let mut u = 0;
    for (i, c) in s.char_indices() {
        if u >= cut {
            return i;
        }
        u += c.len_utf16();
    }
    s.len()
}

fn split_text(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = trim(text);
    while longer_than(rest, max) {
        let mut cut = last_unit_of(rest, '\n', max).map_or(-1, |u| u as i64);
        if 2 * cut < max as i64 {
            cut = last_unit_of(rest, ' ', max).map_or(-1, |u| u as i64);
        }
        if 2 * cut < max as i64 {
            cut = max as i64;
        }
        let mut cut = cut as usize;
        if high_before(rest, cut) {
            cut -= 1;
        }
        let at = byte_at(rest, cut.max(1));
        let piece = trim(&rest[..at]);
        if !piece.is_empty() {
            out.push(piece.to_string());
        }
        rest = trim(&rest[at..]);
    }
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}

fn flush(out: &mut Vec<Draft>, items: &[Item], kind: LocKind) {
    if items.is_empty() {
        return;
    }
    let mut joined = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            joined.push('\n');
        }
        joined.push_str(&item.text);
    }
    let text = trim(&joined);
    if !text.is_empty() {
        out.push(Draft { kind, from: items[0].n, to: items[items.len() - 1].n, text: text.to_string() });
    }
}

pub fn group_numbered(items: &[Item], max: usize, kind: LocKind) -> Vec<Draft> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut stop = 0;
    let mut size = 0;
    for (i, item) in items.iter().enumerate() {
        let n = utf16_units(&item.text);
        if n > max {
            flush(&mut out, &items[start..stop], kind);
            start = i + 1;
            stop = i + 1;
            size = 0;
            for piece in split_text(&item.text, max) {
                out.push(Draft { kind, from: item.n, to: item.n, text: piece });
            }
            continue;
        }
        if stop > start && size + n + 1 > max {
            flush(&mut out, &items[start..stop], kind);
            start = i;
            stop = i;
            size = 0;
        }
        stop = i + 1;
        size += n + 1;
    }
    flush(&mut out, &items[start..stop], kind);
    out
}

pub fn chunk_page(page: usize, text: &str, max: usize) -> Vec<Draft> {
    drafts_of(split_text(text, max), LocKind::Page, page)
}

pub fn chunk_image(text: &str, max: usize) -> Vec<Draft> {
    drafts_of(split_text(text, max), LocKind::Image, 0)
}

fn drafts_of(pieces: Vec<String>, kind: LocKind, n: usize) -> Vec<Draft> {
    pieces.into_iter().map(|text| Draft { kind, from: n, to: n, text }).collect()
}

// ---------------------------------------------------------------- search.ts buildIndex / scoreIndex
pub struct Doc { pub tokens: Vec<String> }
pub struct Posting { pub cell: usize, pub tf: usize }
pub struct Term { pub token: String, pub list: Vec<Posting> }
pub struct Index { pub count: usize, pub total: usize, pub lens: Vec<usize>, pub terms: Vec<Term> }

/// `avg = count ? Math.max(total / count, 1) : 1`
pub fn average(total: usize, count: usize) -> f64 {
    if count == 0 {
        return 1.0;
    }
    (total as f64 / count as f64).max(1.0)
}

/// per text the term counts, the postings `(cell, tf)` appended per term in the order the terms were first seen
pub fn build_index(docs: &[Doc]) -> Index {
    let mut slots: HashMap<&str, usize> = HashMap::new();
    let mut terms: Vec<Term> = Vec::new();
    let mut lens = Vec::with_capacity(docs.len());
    let mut total = 0;
    for (cell, doc) in docs.iter().enumerate() {
        for token in &doc.tokens {
            let slot = *slots.entry(token.as_str()).or_insert_with(|| {
                terms.push(Term { token: token.clone(), list: Vec::new() });
                terms.len() - 1
            });
            let list = &mut terms[slot].list;
            match list.last_mut() {
                Some(p) if p.cell == cell => p.tf += 1,
                _ => list.push(Posting { cell, tf: 1 }),
            }
        }
        lens.push(doc.tokens.len());
        total += doc.tokens.len();
    }
    Index { count: docs.len(), total, lens, terms }
}

pub struct Hit { pub slot: usize, pub df: usize }

/// the query token set in first-seen order against the terms (`df` = posting count)
pub fn query_hits(terms: &[Term], query: &[String]) -> Vec<Hit> {
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut out = Vec::new();
    for token in query {
        if !seen.insert(token.as_str()) {
            continue;
        }
        if let Some(slot) = terms.iter().position(|t| t.token == *token) {
            out.push(Hit { slot, df: terms[slot].list.len() });
        }
    }
    out
}

pub struct IdfHit { pub slot: usize, pub idf: f64 }
pub struct Score { pub cell: usize, pub score: f64 }

const K1: f64 = 1.2;
const B: f64 = 0.75;

/// one posting's BM25 part, the operation order of search.ts:60-61
pub fn term_score(tf: usize, len: usize, avg: f64, idf: f64) -> f64 {
    let norm = tf as f64 + K1 * (1.0 - B + B * len as f64 / avg);
    idf * tf as f64 * (K1 + 1.0) / norm
}

/// per hit the postings add to their cell; results come out in first-touch order (the JS Map order)
pub fn score_index(avg: f64, lens: &[usize], terms: &[Term], hits: &[IdfHit]) -> Vec<Score> {
    let mut acc = vec![0.0f64; lens.len()];
    let mut touched = vec![false; lens.len()];
    let mut order = Vec::new();
    for hit in hits {
        for post in &terms[hit.slot].list {
            acc[post.cell] += term_score(post.tf, lens[post.cell], avg, hit.idf);
            if !touched[post.cell] {
                touched[post.cell] = true;
                order.push(post.cell);
            }
        }
    }
    order.into_iter().map(|cell| Score { cell, score: acc[cell] }).collect()
}
