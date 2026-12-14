use super::search;
use std::fmt::Write;

#[derive(Clone, Copy)]
pub struct Ocr {
    pub confidence: f64,
    pub blurry: bool,
}
#[derive(Clone)]
pub enum Loc {
    Page(i64),
    Lines(i64, i64),
    Block(i64, i64),
    Cells(String, String, i64, i64, i64, i64),
    Image,
}
pub struct Chunk {
    pub loc: Loc,
    pub text: String,
    pub ocr: Option<Ocr>,
}
pub struct Block {
    pub n: i64,
    pub kind: String,
    pub chars: i64,
}
pub fn repair_index(
    json: &str,
    v: i64,
    status_present: bool,
    current: bool,
    rows: &[Row],
    bin: &[u8],
) -> String {
    if !(valid_meta(v, status_present) && current) && search::needs_code_point_index(json) {
        let mut texts = Vec::with_capacity(rows.len());
        for r in rows {
            if r.o >= 0 && r.o <= bin.len() as i64 && r.b >= 0 && r.b <= bin.len() as i64 - r.o {
                texts.push(
                    String::from_utf8_lossy(&bin[r.o as usize..(r.o + r.b) as usize]).into_owned(),
                );
            }
        }
        search::build_index(&texts)
    } else {
        json.to_owned()
    }
}
pub fn binary(chunks: &[Chunk]) -> Vec<u8> {
    let mut bin = vec![];
    for c in chunks {
        bin.extend_from_slice(c.text.as_bytes())
    }
    bin
}
fn quote(out: &mut String, s: &str) {
    const HEX: &[u8] = b"0123456789abcdef";
    out.push('"');
    let mut start = 0;
    for (i, b) in s.bytes().enumerate() {
        let escape = match b {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            8 => "\\b",
            12 => "\\f",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0..=31 => "",
            _ => continue,
        };
        out.push_str(&s[start..i]);
        if escape.is_empty() {
            out.push_str("\\u00");
            out.push(char::from(HEX[usize::from(b / 16)]));
            out.push(char::from(HEX[usize::from(b % 16)]));
        } else {
            out.push_str(escape);
        }
        start = i + 1;
    }
    out.push_str(&s[start..]);
    out.push('"');
}
fn loc_json(j: &mut String, loc: &Loc) {
    match loc {
        Loc::Page(page) => write!(j, "{{\"kind\":\"page\",\"page\":{page}").unwrap(),
        Loc::Lines(a, b) => write!(j, "{{\"kind\":\"lines\",\"from\":{a},\"to\":{b}").unwrap(),
        Loc::Block(a, b) => write!(j, "{{\"kind\":\"block\",\"from\":{a},\"to\":{b}").unwrap(),
        Loc::Cells(sheet, range, r1, r2, c1, c2) => {
            j.push_str("{\"kind\":\"cells\",\"sheet\":");
            quote(j, sheet);
            j.push_str(",\"range\":");
            quote(j, range);
            write!(
                j,
                ",\"row1\":{r1},\"row2\":{r2},\"col1\":{c1},\"col2\":{c2}"
            )
            .unwrap();
        }
        Loc::Image => j.push_str("{\"kind\":\"image\""),
    }
    j.push('}')
}
fn units(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}
pub fn chunk_table(chunks: &[Chunk]) -> String {
    let mut j = String::from("[");
    let mut offset = 0;
    for (i, c) in chunks.iter().enumerate() {
        if i > 0 {
            j.push(',')
        }
        write!(j, "{{\"n\":{},\"loc\":", i + 1).unwrap();
        loc_json(&mut j, &c.loc);
        write!(j, ",\"chars\":{}", units(&c.text)).unwrap();
        if let Some(o) = c.ocr {
            write!(
                j,
                ",\"ocr\":{{\"confidence\":{},\"blurry\":{}}}",
                o.confidence, o.blurry
            )
            .unwrap()
        }
        write!(j, ",\"o\":{offset},\"b\":{}}}", c.text.len()).unwrap();
        offset += c.text.len();
    }
    j.push(']');
    j
}
pub fn block_table(rows: &[Block]) -> String {
    let mut j = String::from("[");
    for (i, b) in rows.iter().enumerate() {
        if i > 0 {
            j.push(',')
        }
        write!(j, "{{\"n\":{},\"kind\":", b.n).unwrap();
        quote(&mut j, &b.kind);
        write!(j, ",\"chars\":{}}}", b.chars).unwrap();
    }
    j.push(']');
    j
}
/// `path === root || path.startsWith(root.endsWith(sep) ? root : root + sep)`
pub fn under(path: &str, root: &str, sep: u8) -> bool {
    let (p, r) = (path.as_bytes(), root.as_bytes());
    if !p.starts_with(r) {
        return false;
    }
    p.len() == r.len() || r.last() == Some(&sep) || p[r.len()] == sep
}

pub fn root_ended(path: &str, roots: &[String], sep: u8) -> bool {
    roots.iter().any(|root| under(path, root, sep))
}

// ---------------------------------------------------------------- evict (archive.ts:163-194) as a plan
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub mtime: f64,
    pub v: i64,
    pub status_present: bool,
    pub bytes: f64,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Skip,
    RemoveStale,
    Count,
}
pub struct ActRow {
    pub act: Act,
}
pub struct EvictPlan {
    pub acts: Vec<ActRow>,
    pub remove: Vec<usize>,
}
struct Counted {
    mtime: f64,
    index: usize,
}

/// VERSION_PATTERN /^[0-9a-f]{64}$/
pub fn is_version(name: &str) -> bool {
    name.len() == 64
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// /^\.(tmp|old)-/
fn is_temp_name(name: &str) -> bool {
    name.starts_with(".tmp-") || name.starts_with(".old-")
}

const STALE_MS: f64 = 3_600_000.0;

pub fn evict_plan(
    entries: &[Entry],
    now: i64,
    limit: f64,
    pinned: &[String],
    keep: &str,
) -> EvictPlan {
    let mut acts = Vec::with_capacity(entries.len());
    let mut counted = Vec::new();
    let mut total: f64 = 0.0;
    for (i, e) in entries.iter().enumerate() {
        let stale = now as f64 - e.mtime > STALE_MS;
        let act = if !e.is_dir {
            Act::Skip
        } else if !is_version(&e.name) {
            if is_temp_name(&e.name) && stale {
                Act::RemoveStale
            } else {
                Act::Skip
            }
        } else if !valid_meta(e.v, e.status_present) {
            if stale {
                Act::RemoveStale
            } else {
                Act::Skip
            }
        } else {
            total += e.bytes;
            counted.push(Counted {
                mtime: e.mtime,
                index: i,
            });
            Act::Count
        };
        acts.push(ActRow { act });
    }
    counted.sort_by(|a, b| a.mtime.partial_cmp(&b.mtime).unwrap());
    let mut remove = Vec::new();
    let mut pins = std::collections::HashMap::new();
    if total > limit {
        for key in pinned {
            pins.insert(key.as_str(), true);
        }
    }
    for c in &counted {
        if total <= limit {
            break;
        }
        let e = &entries[c.index];
        if e.name == keep || pins.contains_key(e.name.as_str()) {
            continue;
        }
        remove.push(c.index);
        total -= e.bytes;
    }
    EvictPlan { acts, remove }
}

pub fn valid_meta(v: i64, status_present: bool) -> bool {
    v == 1 && status_present
}
pub fn archive_bytes(
    bin: &[u8],
    table: &str,
    index: &str,
    blocks: &Option<String>,
    preview: &Option<String>,
) -> i64 {
    (bin.len()
        + table.len()
        + index.len()
        + blocks.as_ref().map_or(0, String::len)
        + preview.as_ref().map_or(0, String::len)) as i64
}
pub struct Row {
    pub n: i64,
    pub loc: Loc,
    pub chars: i64,
    pub ocr: Option<Ocr>,
    pub o: i64,
    pub b: i64,
}
pub struct Span {
    pub start: i64,
    pub end: i64,
}
pub struct Read {
    pub n: i64,
    pub loc: Loc,
    pub chars: i64,
    pub ocr: Option<Ocr>,
    pub text: Option<String>,
}
pub fn read_span(rows: &[Row], first: i64, last: i64) -> Option<Span> {
    let (mut start, mut end) = (-1, 0);
    for r in rows {
        if r.n < first || r.n > last {
            continue;
        }
        if !(0..=1 << 40).contains(&r.o) || !(0..=1 << 40).contains(&r.b) {
            return None;
        }
        if start < 0 {
            start = r.o
        }
        end = r.o + r.b;
    }
    (start >= 0 && start <= end).then_some(Span { start, end })
}
pub fn read_chunks(
    rows: &[Row],
    first: i64,
    last: i64,
    start: i64,
    span: &[u8],
    heads: bool,
) -> Vec<Read> {
    let mut out = vec![];
    for r in rows {
        if !heads && (r.n < first || r.n > last) {
            continue;
        }
        let text = if heads {
            None
        } else {
            if r.o < start
                || r.o - start > span.len() as i64
                || r.b < 0
                || r.b > span.len() as i64 - (r.o - start)
            {
                continue;
            }
            let lo = (r.o - start) as usize;
            Some(String::from_utf8_lossy(&span[lo..lo + r.b as usize]).into_owned())
        };
        out.push(Read {
            n: r.n,
            loc: r.loc.clone(),
            chars: r.chars,
            ocr: r.ocr,
            text,
        });
    }
    out
}
pub struct Stamp {
    pub path: String,
    pub mtime: f64,
}
pub struct Cache {
    pub rows: Vec<Stamp>,
}
pub struct Caches {
    pub ended: Vec<String>,
    pub tables: Cache,
    pub indexes: Cache,
}
pub enum Access {
    Ended,
    Hit(i64),
    Miss,
    Fill(i64, bool),
}
pub fn set_ended(s: &mut Caches, root: &str, ended: bool) {
    if root.is_empty() {
        return;
    }
    if let Some(i) = s.ended.iter().position(|r| r == root) {
        if !ended {
            s.ended.remove(i);
        }
    } else if ended {
        s.ended.push(root.to_owned())
    }
}
fn access(cache: &mut Cache, path: &str, time: f64, cap: usize, fill: bool) -> Access {
    let n = cache.rows.len();
    for (i, e) in cache.rows.iter_mut().enumerate() {
        if e.path == path {
            if !fill {
                return if e.mtime == time {
                    Access::Hit(i as i64)
                } else {
                    Access::Miss
                };
            }
            e.mtime = time;
            return Access::Fill(i as i64, false);
        }
    }
    if !fill {
        return Access::Miss;
    }
    if n >= cap {
        cache.rows.remove(0);
    }
    let slot = cache.rows.len();
    cache.rows.push(Stamp {
        path: path.to_owned(),
        mtime: time,
    });
    Access::Fill(slot as i64, n >= cap)
}
pub fn cache_access(
    s: &mut Caches,
    dir: &str,
    path: &str,
    time: f64,
    index: bool,
    fill: bool,
    sep: u8,
) -> Access {
    if root_ended(dir, &s.ended, sep) {
        return Access::Ended;
    }
    if index {
        access(&mut s.indexes, path, time, 4, fill)
    } else {
        access(&mut s.tables, path, time, 8, fill)
    }
}
fn drop_paths(cache: &mut Cache, root: &str, sep: u8) -> i64 {
    let mut dropped = 0;
    for i in (0..cache.rows.len()).rev() {
        if under(&cache.rows[i].path, root, sep) {
            cache.rows.remove(i);
            dropped += 1
        }
    }
    dropped
}
pub fn drop_caches(s: &mut Caches, root: &str, sep: u8) -> i64 {
    drop_paths(&mut s.tables, root, sep) + drop_paths(&mut s.indexes, root, sep)
}
pub fn cache_sizes(s: &Caches) -> (i64, i64) {
    (s.tables.rows.len() as i64, s.indexes.rows.len() as i64)
}

pub enum Action {
    Remove(String),
    Make(String),
    Write(String, String),
    Rename(String, String),
}
pub fn write_plan(
    tmp: &str,
    version: &str,
    has_blocks: bool,
    has_html: bool,
    replacing: bool,
) -> Vec<Action> {
    use Action::*;
    let mut actions = Vec::with_capacity(11);
    actions.push(Remove(tmp.into()));
    actions.push(Make(tmp.into()));
    actions.push(Write(tmp.into(), "chunks.bin".into()));
    actions.push(Write(tmp.into(), "chunks.json".into()));
    actions.push(Write(tmp.into(), "index.json".into()));
    if has_blocks {
        actions.push(Write(tmp.into(), "blocks.json".into()))
    }
    if has_html {
        actions.push(Write(tmp.into(), "preview.html".into()))
    }
    actions.push(Write(tmp.into(), "meta.json".into()));
    if replacing {
        let mut old = String::from(".old-");
        old.push_str(tmp);
        actions.push(Rename(version.into(), old.clone()));
        actions.push(Rename(tmp.into(), version.into()));
        actions.push(Remove(old));
    } else {
        actions.push(Rename(tmp.into(), version.into()))
    }
    actions
}

// DOC-3. This reference is checked separately against TypeScript.
pub enum Arg {
    Text(String, String),
    Number(String, f64),
}
pub enum Wire {
    Null,
    Msg(String, Vec<Arg>),
}
pub struct Sheet {
    pub name: String,
    pub rows: i64,
    pub cols: i64,
}
pub struct Summary {
    pub units: i64,
    pub confidence: f64,
    pub blurry: i64,
}
pub struct DocRef {
    pub version: String,
    pub root: Option<String>,
}
pub struct Status {
    pub kind: String,
    pub state: String,
    pub source: Option<String>,
    pub version: Option<String>,
    pub doc: Option<DocRef>,
    pub chunks: Option<i64>,
    pub chars: Option<i64>,
    pub loc_kind: Option<String>,
    pub missing: Vec<String>,
    pub notes: Vec<String>,
    pub missing_i18n: Option<Vec<Wire>>,
    pub notes_i18n: Option<Vec<Wire>>,
    pub reason: Option<String>,
    pub reason_i18n: Wire,
    pub pages: Option<i64>,
    pub blocks: Option<i64>,
    pub lines: Option<i64>,
    pub sheets: Option<Vec<Sheet>>,
    pub ocr: Option<Summary>,
    pub size: Option<i64>,
}
fn message(out: &mut String, wire: &Wire) {
    let Wire::Msg(key, args) = wire else {
        out.push_str("null");
        return;
    };
    out.push_str(r#"{"key":"#);
    quote(out, key);
    if !args.is_empty() {
        out.push_str(r#","args":{"#);
        for (i, arg) in args.iter().enumerate() {
            if i > 0 {
                out.push(',')
            }
            match arg {
                Arg::Text(k, t) => {
                    quote(out, k);
                    out.push(':');
                    quote(out, t);
                }
                Arg::Number(k, n) => {
                    quote(out, k);
                    write!(out, ":{n}").unwrap();
                }
            }
        }
        out.push('}');
    }
    out.push('}');
}
fn array<T>(out: &mut String, items: &[T], emit: impl Fn(&mut String, &T)) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',')
        }
        emit(out, item);
    }
    out.push(']');
}
fn optional_number(out: &mut String, key: &str, n: Option<i64>) {
    if let Some(n) = n {
        write!(out, r#","{key}":{n}"#).unwrap();
    }
}
pub fn meta_json(extractor: &str, now: i64, bytes: i64, s: &Status) -> String {
    let mut out = String::from(r#"{"v":1,"codePointIndex":true,"extractor":"#);
    let j = &mut out;
    quote(j, extractor);
    write!(
        j,
        r#","createdAt":{now},"bytes":{bytes},"status":{{"kind":"#
    )
    .unwrap();
    quote(j, &s.kind);
    j.push_str(r#","state":"#);
    quote(j, &s.state);
    if let Some(source) = &s.source {
        j.push_str(r#","sourceVersion":"#);
        quote(j, source);
    }
    if let Some(version) = &s.version {
        j.push_str(r#","version":"#);
        quote(j, version);
    }
    if let Some(doc) = &s.doc {
        j.push_str(r#","ref":{"version":"#);
        quote(j, &doc.version);
        if let Some(root) = &doc.root {
            j.push_str(r#","root":"#);
            quote(j, root);
        }
        j.push('}');
    }
    optional_number(j, "chunkCount", s.chunks);
    optional_number(j, "charCount", s.chars);
    if let Some(loc) = &s.loc_kind {
        j.push_str(r#","locKind":"#);
        quote(j, loc);
    }
    j.push_str(r#","missing":"#);
    array(j, &s.missing, |out, t| quote(out, t));
    j.push_str(r#","notes":"#);
    array(j, &s.notes, |out, t| quote(out, t));
    if let Some(w) = &s.missing_i18n {
        j.push_str(r#","missingI18n":"#);
        array(j, w, message);
    }
    if let Some(w) = &s.notes_i18n {
        j.push_str(r#","notesI18n":"#);
        array(j, w, message);
    }
    if let Some(reason) = &s.reason {
        j.push_str(r#","reason":"#);
        quote(j, reason);
    }
    if !matches!(s.reason_i18n, Wire::Null) {
        j.push_str(r#","reasonI18n":"#);
        message(j, &s.reason_i18n);
    }
    optional_number(j, "pages", s.pages);
    optional_number(j, "blocks", s.blocks);
    optional_number(j, "lines", s.lines);
    if let Some(sheets) = &s.sheets {
        j.push_str(r#","sheets":"#);
        array(j, sheets, |out, sheet| {
            out.push_str(r#"{"name":"#);
            quote(out, &sheet.name);
            write!(out, r#","rows":{},"cols":{}}}"#, sheet.rows, sheet.cols).unwrap();
        });
    }
    if let Some(o) = &s.ocr {
        write!(
            j,
            r#","ocr":{{"units":{},"confidence":{},"blurry":{}}}"#,
            o.units, o.confidence, o.blurry
        )
        .unwrap();
    }
    optional_number(j, "size", s.size);
    j.push_str("}}");
    out
}
