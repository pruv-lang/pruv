//! LMAP-WM hand Rust: Lair 473016308 src/remote/phone-shapes.ts putI18nList (55-62), docLocOf (1215-1220), webEvidenceOf
//! (1222-1239), evidenceOf (1242-1264), evidenceOpenOf (1309-1316), replacePreviewOf (1322-1331), replacedOf (1334-1339),
//! with put (44-46), putI18n (49-52), scrubWireArgs (1187-1189), scrub (1191-1212) and src/shared/i18n/wire.ts isWireText
//! (39-46). Same types, fns and loops as root.pruv. Each shaper writes the `JSON.stringify` text of the Lair `Json` object
//! in one pass into one reserved `String` (keys in insertion order).
//! Copied read-only from bench/l3/delegview (LMAP-WJ): `space_at`, `space_before`, `units`, the `scrub` byte scan,
//! `hex_digit` / `push_escaped`, the writer (`lit`, `text_val`, `uint_val`, `put`, `put_uint`, `finite`, `is_wire_text`,
//! `push_arg`, `scrubbed_val`). `put_i18n` is split in two (`push_wire` writes the `{"key":..}` body) so the list writer can share it.
//! Bytes are u8, positions and counts usize.

// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)` (GAPFIX16-S4: no f64 payload enum).
pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

// One slot of a `fooI18n` list after the host's typeof reads: `null`, an object read as a WireText (Pruv runs isWireText), or anything else.
// A Vec of a payload enum (`Slot { Null, Text(WireText), Bad }`) is refused as a record field (LMAPPLAN117-G2).
pub enum SlotKind { Null, Text, Bad }
pub struct Slot { pub kind: SlotKind, pub text: Option<WireText> }

pub enum DocKind { Pdf, Docx, Xlsx, Csv, Text, Image, Unknown, Unsupported }
pub enum Origin { Request, Project }
pub enum SrcMode { Full, Search }

// DocLocView; docLocOf writes the kind's keys in the order page, from, to, sheet, range, row1, row2, col1, col2.
pub enum Loc { Page(usize), Block(usize, usize), Cells(String, String, usize, usize, usize, usize), Lines(usize, usize), Image }

pub struct Source {
    pub n: usize, pub name: String, pub kind: DocKind, pub origin: Origin,
    pub attachment_id: Option<String>, pub project_id: Option<String>, pub source_id: Option<String>,
    pub mode: SrcMode, pub included: usize, pub total: usize,
    pub omitted: Vec<String>, pub has_omitted_i18n: bool, pub omitted_i18n: Vec<Slot>,
    pub notes: Vec<String>, pub has_notes_i18n: bool, pub notes_i18n: Vec<Slot>,
}
pub struct Cite { pub s: usize, pub c: usize, pub loc: Loc, pub turn_id: Option<String> }
pub struct Skipped { pub name: String, pub origin: Origin, pub reason: String, pub reason_i18n: Option<WireText> }
pub struct Evidence {
    pub sources: Vec<Source>, pub cited: Vec<Cite>, pub unknown: Vec<String>,
    pub cited_dropped: Option<usize>, pub items_dropped: Option<usize>, pub sources_dropped: Option<usize>, pub skipped: Vec<Skipped>,
}

pub enum Control { Enforced, SearchOnly, Unforced }
pub enum SearchStatus { Fine, Empty, Failed, Unknown }
pub struct Search { pub i: usize, pub q: String, pub status: SearchStatus, pub error: Option<String> }
pub struct WSource { pub n: usize, pub url: String, pub host: String, pub title: Option<String>, pub out_of_scope: bool }
pub enum CiteState { Opened, Listed, OpenFailed, OpenUnknown, SameHost, Trimmed, Unknown }
pub struct Ref { pub n: usize, pub turn_id: Option<String> }
pub struct WCite { pub url: String, pub state: CiteState, pub cite_ref: Option<Ref>, pub out_of_scope: bool }
pub struct Dropped { pub searches: Option<usize>, pub sources: Option<usize>, pub cited: Option<usize> }
// `policy: { off?, sites?, control }` is flattened into Web: a direct record holding a Vec<String> beside Vec<record> siblings is refused (LMAPPLAN117-G1).
pub struct Web {
    pub off: bool, pub has_sites: bool, pub sites: Vec<String>, pub control: Control,
    pub searches: Vec<Search>, pub sources: Vec<WSource>, pub cited: Vec<WCite>, pub dropped: Option<Dropped>,
}

pub enum OReason { Changed, Missing, Removed, Unavailable }
pub struct At { pub offset: usize, pub line: Option<usize> }
pub struct Open {
    pub s: usize, pub c: usize, pub name: String, pub kind: DocKind, pub origin: Origin, pub loc: Loc, pub defined_in: String, pub matched: bool,
    pub reason: Option<OReason>, pub reason_text: Option<String>, pub excerpt: Option<String>, pub excerpt_at: Option<At>,
}

pub struct Match { pub line: usize, pub start: usize, pub end: usize, pub text: String, pub after: String, pub line_text: String, pub line_offset: Option<usize> }
pub struct RFile { pub path: String, pub version: String, pub matches: Vec<Match> }
pub struct PSkip { pub path: String, pub reason: String, pub reason_i18n: Option<WireText> }
pub struct Preview { pub files: Vec<RFile>, pub skipped: Vec<PSkip>, pub truncated: bool, pub truncated_reason: Option<String>, pub truncated_reason_i18n: Option<WireText> }

pub struct Done { pub path: String, pub count: usize }
pub struct RSkip { pub path: String, pub line: Option<usize>, pub reason: String, pub reason_i18n: Option<WireText> }
pub struct Replaced { pub files: Vec<Done>, pub skipped: Vec<RSkip> }

// Output bound: a push that would pass 2^39 bytes is dropped (out of the judged range; root.pruv proves its pushes this way).
const CAP: usize = 1 << 39;

/// Byte length of a JS white space / line terminator char starting at k, 0 if none.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
}

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
}

/// PATH_START lookbehind: start of text or one of white space, " ' ( : = [ , right before p.
fn behind_ok(t: &[u8], p: usize) -> bool {
    p == 0 || matches!(t[p - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') || space_before(t, 0, p) > 0
}

/// [A-Za-z][A-Za-z0-9+.-]*:// starting at p.
fn scheme_at(t: &[u8], p: usize) -> bool {
    if !t[p].is_ascii_alphabetic() { return false; }
    let mut j = p + 1;
    while j < t.len() && (t[j].is_ascii_alphanumeric() || matches!(t[j], b'+' | b'.' | b'-')) { j += 1; }
    j + 2 < t.len() && &t[j..j + 3] == b"://"
}

/// One of: scheme://, X:/ or X:\, two backslashes, ~/, or / followed by a non-space.
fn path_at(t: &[u8], p: usize) -> bool {
    let c = t[p];
    if c.is_ascii_alphabetic() {
        return scheme_at(t, p) || (p + 2 < t.len() && t[p + 1] == b':' && matches!(t[p + 2], b'/' | b'\\'));
    }
    match c {
        b'\\' => p + 1 < t.len() && t[p + 1] == b'\\',
        b'~' => p + 1 < t.len() && t[p + 1] == b'/',
        b'/' => p + 1 < t.len() && space_at(t, p + 1) == 0,
        _ => false,
    }
}

fn find_start(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    (0..b.len()).find(|&p| behind_ok(b, p) && path_at(b, p))
}

/// Index of the closing char for a path that starts at p inside ( ) with nesting, or inside matching quotes.
fn close_end(t: &str, p: usize, q: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &c) in t.as_bytes().iter().enumerate().skip(p) {
        if q == b')' {
            if c == b'(' { depth += 1; }
            else if c == b')' {
                if depth == 0 { return Some(i); }
                depth -= 1;
            }
        } else if c == q { return Some(i); }
    }
    None
}

/// head = text before p with trailing white space and " ' ( : = [ , removed.
fn head_end(t: &[u8], p: usize) -> usize {
    let mut e = p;
    while e > 0 {
        let sb = space_before(t, 0, e);
        if sb > 0 { e -= sb; }
        else if matches!(t[e - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') { e -= 1; }
        else { return e; }
    }
    e
}

/// scrub: cut paths and addresses out of free text (at most 20 passes).
fn scrub(text: &str) -> String {
    let mut out = text.to_string();
    for _ in 0..20 {
        let Some(p) = find_start(&out) else { return out };
        let q = match p.checked_sub(1).map(|i| out.as_bytes()[i]) {
            Some(b'(') => Some(b')'),
            Some(b @ (b'"' | b'\'')) => Some(b),
            _ => None,
        };
        if let Some(end) = q.and_then(|q| close_end(&out, p, q)) {
            out = format!("{}경로는 그 컴퓨터에서 확인{}", &out[..p], &out[end..]);
            continue;
        }
        let h = head_end(out.as_bytes(), p);
        let sep = if h > 0 { " " } else { "" };
        return format!("{}{sep}(경로·주소는 그 컴퓨터에서 확인해 줘)", &out[..h]);
    }
    out
}

fn hex_digit(v: u8) -> char { char::from(b"0123456789abcdef"[usize::from(v)]) }

/// Appends the body of `JSON.stringify(text)`: runs copied whole, `"` `\` and controls escaped.
fn push_escaped(out: &mut String, text: &str) {
    let mut run = 0;
    for (k, &c) in text.as_bytes().iter().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' { continue; }
        out.push_str(&text[run..k]);
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0c => out.push_str("\\f"),
            0x0d => out.push_str("\\r"),
            _ => { out.push_str("\\u00"); out.push(hex_digit(c >> 4)); out.push(hex_digit(c & 15)); }
        }
        run = k + 1;
    }
    out.push_str(&text[run..]);
}

fn lit(out: &mut String, s: &str) {
    if out.len() + s.len() <= CAP { out.push_str(s); }
}

// A JSON string value: quotes and the JSON.stringify body.
fn text_val(out: &mut String, v: &str) {
    if out.len() + 6 * v.len() + 8 <= CAP {
        out.push('"');
        push_escaped(out, v);
        out.push('"');
    }
}

// Decimal digits of a count through a 20-byte stack buffer.
fn uint_val(out: &mut String, n: usize) {
    if out.len() + 20 > CAP { return; }
    let mut buf = [0u8; 20];
    let mut k = buf.len();
    let mut v = n;
    loop {
        k -= 1;
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    out.push_str(std::str::from_utf8(&buf[k..]).unwrap());
}

// put: the key only when the value is there (undefined / null are None).
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
}

fn put_uint(out: &mut String, key: &str, v: Option<usize>) {
    if let Some(n) = v { lit(out, key); uint_val(out, n); }
}

// A scrubbed JSON string value; a text past the domain of `scrub` (1e6 bytes) writes "" (out of the judged range).
const SCRUB_CAP: usize = 1_000_000;

fn scrubbed_val(out: &mut String, t: &str) {
    if t.len() <= SCRUB_CAP { text_val(out, &scrub(t)); } else { lit(out, "\"\""); }
}

// Number.isFinite on the host's `String(n)` text.
fn finite(t: &str) -> bool {
    t != "NaN" && t != "Infinity" && t != "-Infinity"
}

// isWireText after the host's typeof reads: a non-empty key of at most 200 UTF-16 units, every arg a string or a finite number.
fn is_wire_text(w: &WireText) -> bool {
    if w.key.is_empty() || units(&w.key) > 200 { return false; }
    if !w.has_args { return true; }
    w.args.iter().all(|a| match &a.value {
        ArgVal::Str(_) => true,
        ArgVal::Num(t) => finite(t),
        ArgVal::Other => false,
    })
}

// One arg; with `scrub_args` a string value goes through `scrub` (scrubWireArgs), a number stays.
fn push_arg(out: &mut String, a: &WireArg, scrub_args: bool) {
    text_val(out, &a.name);
    lit(out, ":");
    match &a.value {
        ArgVal::Str(t) => if scrub_args { scrubbed_val(out, t) } else { text_val(out, t) },
        ArgVal::Num(t) => lit(out, t),
        ArgVal::Other => {}
    }
}

// putI18n(target, outKey, source, field, scrubArgs): `key` is `,"<outKey>I18n":`.
fn push_wire(out: &mut String, w: &WireText, scrub_args: bool) {
    lit(out, "{\"key\":");
    text_val(out, &w.key);
    if w.has_args {
        lit(out, ",\"args\":{");
        for (i, a) in w.args.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_arg(out, a, scrub_args);
        }
        lit(out, "}");
    }
    lit(out, "}");
}

fn put_i18n(out: &mut String, key: &str, v: &Option<WireText>, scrub_args: bool) {
    let Some(w) = v else { return };
    if !is_wire_text(w) { return; }
    lit(out, key);
    push_wire(out, w, scrub_args);
}

// putI18nList: the list is carried only when it has the raw length, every slot is null or a WireText, and some slot is not null.
// 0 null, 1 a WireText that passes isWireText, 2 refused (a Bad slot, a Text slot without text, or a failed isWireText).
fn slot_code(s: &Slot) -> i64 {
    match s.kind {
        SlotKind::Null => 0,
        SlotKind::Bad => 2,
        SlotKind::Text => match &s.text { Some(w) => { if !is_wire_text(w) { return 2; } 1 } None => 2 },
    }
}

fn slots_ok(has: bool, slots: &[Slot], raw: &[String]) -> bool {
    if !has || slots.len() != raw.len() { return false; }
    let mut some = false;
    for s in slots {
        let c = slot_code(s);
        if c == 2 { return false; }
        if c == 1 { some = true; }
    }
    some
}

fn push_slot(out: &mut String, s: &Slot) {
    match s.kind {
        SlotKind::Text => { if let Some(w) = &s.text { push_wire(out, w, true); } }
        SlotKind::Null => lit(out, "null"),
        SlotKind::Bad => lit(out, "null"),
    }
}

// `key` is `,"<outKey>I18n":`.
fn put_i18n_list(out: &mut String, key: &str, has: bool, slots: &[Slot], raw: &[String]) {
    if !slots_ok(has, slots, raw) { return; }
    lit(out, key);
    lit(out, "[");
    for (i, s) in slots.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_slot(out, s);
    }
    lit(out, "]");
}

fn bool_val(out: &mut String, b: bool) { lit(out, if b { "true" } else { "false" }); }

fn push_kind(out: &mut String, k: &DocKind) {
    lit(out, match k {
        DocKind::Pdf => "\"pdf\"", DocKind::Docx => "\"docx\"", DocKind::Xlsx => "\"xlsx\"", DocKind::Csv => "\"csv\"", DocKind::Text => "\"text\"",
        DocKind::Image => "\"image\"", DocKind::Unknown => "\"unknown\"", DocKind::Unsupported => "\"unsupported\"",
    });
}

fn push_origin(out: &mut String, o: &Origin) { lit(out, match o { Origin::Request => "\"request\"", Origin::Project => "\"project\"" }); }

fn push_mode(out: &mut String, m: &SrcMode) { lit(out, match m { SrcMode::Full => "\"full\"", SrcMode::Search => "\"search\"" }); }

fn push_control(out: &mut String, c: &Control) { lit(out, match c { Control::Enforced => "\"enforced\"", Control::SearchOnly => "\"search-only\"", Control::Unforced => "\"none\"" }); }

fn push_status(out: &mut String, s: &SearchStatus) {
    lit(out, match s { SearchStatus::Fine => "\"ok\"", SearchStatus::Empty => "\"empty\"", SearchStatus::Failed => "\"failed\"", SearchStatus::Unknown => "\"unknown\"" });
}

fn push_state(out: &mut String, s: &CiteState) {
    lit(out, match s {
        CiteState::Opened => "\"opened\"", CiteState::Listed => "\"listed\"", CiteState::OpenFailed => "\"open-failed\"", CiteState::OpenUnknown => "\"open-unknown\"",
        CiteState::SameHost => "\"same-host\"", CiteState::Trimmed => "\"trimmed\"", CiteState::Unknown => "\"unknown\"",
    });
}

fn push_oreason(out: &mut String, r: &OReason) {
    lit(out, match r { OReason::Changed => "\"changed\"", OReason::Missing => "\"missing\"", OReason::Removed => "\"removed\"", OReason::Unavailable => "\"unavailable\"" });
}

// docLocOf
fn push_loc(out: &mut String, loc: &Loc) {
    match loc {
        Loc::Page(page) => { lit(out, "{\"kind\":\"page\",\"page\":"); uint_val(out, *page); }
        Loc::Block(from, to) => { lit(out, "{\"kind\":\"block\",\"from\":"); uint_val(out, *from); lit(out, ",\"to\":"); uint_val(out, *to); }
        Loc::Cells(sheet, range, row1, row2, col1, col2) => {
            lit(out, "{\"kind\":\"cells\",\"sheet\":"); text_val(out, sheet);
            lit(out, ",\"range\":"); text_val(out, range);
            lit(out, ",\"row1\":"); uint_val(out, *row1);
            lit(out, ",\"row2\":"); uint_val(out, *row2);
            lit(out, ",\"col1\":"); uint_val(out, *col1);
            lit(out, ",\"col2\":"); uint_val(out, *col2);
        }
        Loc::Lines(from, to) => { lit(out, "{\"kind\":\"lines\",\"from\":"); uint_val(out, *from); lit(out, ",\"to\":"); uint_val(out, *to); }
        Loc::Image => { lit(out, "{\"kind\":\"image\""); }
    }
    lit(out, "}");
}

// `[...list.map(scrub)]` plus the i18n list, for one source list (omitted / notes).
fn push_scrubbed_list(out: &mut String, key: &str, i18n_key: &str, list: &[String], has: bool, slots: &[Slot]) {
    if list.is_empty() { return; }
    lit(out, key);
    lit(out, "[");
    for (i, t) in list.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        scrubbed_val(out, t);
    }
    lit(out, "]");
    put_i18n_list(out, i18n_key, has, slots, list);
}

fn push_source(out: &mut String, s: &Source) {
    lit(out, "{\"n\":"); uint_val(out, s.n);
    lit(out, ",\"name\":"); text_val(out, &s.name);
    lit(out, ",\"kind\":"); push_kind(out, &s.kind);
    lit(out, ",\"origin\":"); push_origin(out, &s.origin);
    put(out, ",\"attachmentId\":", &s.attachment_id);
    put(out, ",\"projectId\":", &s.project_id);
    put(out, ",\"sourceId\":", &s.source_id);
    lit(out, ",\"mode\":"); push_mode(out, &s.mode);
    lit(out, ",\"included\":"); uint_val(out, s.included);
    lit(out, ",\"total\":"); uint_val(out, s.total);
    push_scrubbed_list(out, ",\"omitted\":", ",\"omittedI18n\":", &s.omitted, s.has_omitted_i18n, &s.omitted_i18n);
    push_scrubbed_list(out, ",\"notes\":", ",\"notesI18n\":", &s.notes, s.has_notes_i18n, &s.notes_i18n);
    lit(out, "}");
}

fn push_cite(out: &mut String, c: &Cite) {
    lit(out, "{\"s\":"); uint_val(out, c.s);
    lit(out, ",\"c\":"); uint_val(out, c.c);
    lit(out, ",\"loc\":"); push_loc(out, &c.loc);
    put(out, ",\"turnId\":", &c.turn_id);
    lit(out, "}");
}

fn push_skip(out: &mut String, k: &Skipped) {
    lit(out, "{\"name\":"); text_val(out, &k.name);
    lit(out, ",\"origin\":"); push_origin(out, &k.origin);
    lit(out, ",\"reason\":"); scrubbed_val(out, &k.reason);
    put_i18n(out, ",\"reasonI18n\":", &k.reason_i18n, true);
    lit(out, "}");
}

fn push_skipped(out: &mut String, items: &[Skipped]) {
    lit(out, "[");
    for (i, k) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_skip(out, k);
    }
    lit(out, "]");
}

fn push_search(out: &mut String, s: &Search) {
    lit(out, "{\"i\":"); uint_val(out, s.i);
    lit(out, ",\"q\":"); text_val(out, &s.q);
    lit(out, ",\"status\":"); push_status(out, &s.status);
    if let Some(e) = &s.error {
        if !e.is_empty() { lit(out, ",\"error\":"); scrubbed_val(out, e); }
    }
    lit(out, "}");
}

fn push_searches(out: &mut String, items: &[Search]) {
    for (i, s) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_search(out, s);
    }
}

fn push_wsource(out: &mut String, s: &WSource) {
    lit(out, "{\"n\":"); uint_val(out, s.n);
    lit(out, ",\"url\":"); text_val(out, &s.url);
    lit(out, ",\"host\":"); text_val(out, &s.host);
    put(out, ",\"title\":", &s.title);
    if s.out_of_scope { lit(out, ",\"outOfScope\":true"); }
    lit(out, "}");
}

fn push_wsources(out: &mut String, items: &[WSource]) {
    for (i, s) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_wsource(out, s);
    }
}

fn push_wcite(out: &mut String, c: &WCite) {
    lit(out, "{\"url\":"); text_val(out, &c.url);
    lit(out, ",\"state\":"); push_state(out, &c.state);
    if let Some(r) = &c.cite_ref {
        lit(out, ",\"ref\":{\"n\":"); uint_val(out, r.n);
        put(out, ",\"turnId\":", &r.turn_id);
        lit(out, "}");
    }
    if c.out_of_scope { lit(out, ",\"outOfScope\":true"); }
    lit(out, "}");
}

fn push_wcites(out: &mut String, items: &[WCite]) {
    for (i, c) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_wcite(out, c);
    }
}

// webEvidenceOf
fn push_web(out: &mut String, web: &Web) {
    lit(out, "{\"policy\":{\"control\":"); push_control(out, &web.control);
    if web.off { lit(out, ",\"off\":true"); }
    if web.has_sites {
        lit(out, ",\"sites\":[");
        for (i, t) in web.sites.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            text_val(out, t);
        }
        lit(out, "]");
    }
    lit(out, "},\"searches\":[");
    push_searches(out, &web.searches);
    lit(out, "],\"sources\":[");
    push_wsources(out, &web.sources);
    lit(out, "],\"cited\":[");
    push_wcites(out, &web.cited);
    lit(out, "]");
    if let Some(d) = &web.dropped {
        lit(out, ",\"dropped\":{");
        let mut first = true;
        if let Some(n) = d.searches { lit(out, "\"searches\":"); uint_val(out, n); first = false; }
        if let Some(n) = d.sources { if !first { lit(out, ","); } lit(out, "\"sources\":"); uint_val(out, n); first = false; }
        if let Some(n) = d.cited { if !first { lit(out, ","); } lit(out, "\"cited\":"); uint_val(out, n); }
        lit(out, "}");
    }
    lit(out, "}");
}

fn push_sources(out: &mut String, items: &[Source]) {
    for (i, s) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_source(out, s);
    }
}

fn push_cites(out: &mut String, items: &[Cite]) {
    for (i, c) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_cite(out, c);
    }
}

fn push_unknown(out: &mut String, items: &[String]) {
    for (i, t) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        text_val(out, t);
    }
}

// evidenceOf(evidence): `web` is the separate `has_web` / `web` entry params (Option<Web> holds Vecs: GAPFIX11-D1).
pub fn evidence_of(ev: &Evidence, has_web: bool, web: &Web) -> String {
    let mut o = String::with_capacity(256 + 640 * ev.sources.len() + 160 * ev.cited.len() + 64 * ev.unknown.len() + 192 * ev.skipped.len()
        + if has_web { 512 + 192 * web.searches.len() + 256 * web.sources.len() + 192 * web.cited.len() } else { 0 });
    lit(&mut o, "{\"sources\":[");
    push_sources(&mut o, &ev.sources);
    lit(&mut o, "],\"cited\":[");
    push_cites(&mut o, &ev.cited);
    lit(&mut o, "],\"unknown\":[");
    push_unknown(&mut o, &ev.unknown);
    lit(&mut o, "]");
    put_uint(&mut o, ",\"citedDropped\":", ev.cited_dropped);
    put_uint(&mut o, ",\"itemsDropped\":", ev.items_dropped);
    put_uint(&mut o, ",\"sourcesDropped\":", ev.sources_dropped);
    if !ev.skipped.is_empty() {
        lit(&mut o, ",\"skipped\":");
        push_skipped(&mut o, &ev.skipped);
    }
    if has_web {
        lit(&mut o, ",\"web\":");
        push_web(&mut o, web);
    }
    lit(&mut o, "}");
    o
}

// evidenceOpenOf(open)
pub fn evidence_open_of(open: &Open) -> String {
    let mut o = String::with_capacity(512 + open.name.len() + open.defined_in.len() + open.excerpt.as_ref().map_or(0, |t| t.len()));
    lit(&mut o, "{\"s\":"); uint_val(&mut o, open.s);
    lit(&mut o, ",\"c\":"); uint_val(&mut o, open.c);
    lit(&mut o, ",\"name\":"); text_val(&mut o, &open.name);
    lit(&mut o, ",\"kind\":"); push_kind(&mut o, &open.kind);
    lit(&mut o, ",\"origin\":"); push_origin(&mut o, &open.origin);
    lit(&mut o, ",\"loc\":"); push_loc(&mut o, &open.loc);
    lit(&mut o, ",\"definedIn\":"); text_val(&mut o, &open.defined_in);
    lit(&mut o, ",\"match\":"); bool_val(&mut o, open.matched);
    if let Some(r) = &open.reason { lit(&mut o, ",\"reason\":"); push_oreason(&mut o, r); }
    if let Some(t) = &open.reason_text {
        if !t.is_empty() { lit(&mut o, ",\"reasonText\":"); scrubbed_val(&mut o, t); }
    }
    put(&mut o, ",\"excerpt\":", &open.excerpt);
    if let Some(at) = &open.excerpt_at {
        lit(&mut o, ",\"excerptAt\":{\"offset\":"); uint_val(&mut o, at.offset);
        put_uint(&mut o, ",\"line\":", at.line);
        lit(&mut o, "}");
    }
    lit(&mut o, "}");
    o
}

fn push_match(out: &mut String, m: &Match) {
    lit(out, "{\"line\":"); uint_val(out, m.line);
    lit(out, ",\"start\":"); uint_val(out, m.start);
    lit(out, ",\"end\":"); uint_val(out, m.end);
    lit(out, ",\"text\":"); text_val(out, &m.text);
    lit(out, ",\"after\":"); text_val(out, &m.after);
    lit(out, ",\"lineText\":"); text_val(out, &m.line_text);
    put_uint(out, ",\"lineOffset\":", m.line_offset);
    lit(out, "}");
}

fn push_rfile(out: &mut String, f: &RFile) {
    lit(out, "{\"path\":"); text_val(out, &f.path);
    lit(out, ",\"version\":"); text_val(out, &f.version);
    lit(out, ",\"matches\":[");
    for (j, m) in f.matches.iter().enumerate() {
        if j > 0 { lit(out, ","); }
        push_match(out, m);
    }
    lit(out, "]}");
}

fn push_rfiles(out: &mut String, items: &[RFile]) {
    for (i, f) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_rfile(out, f);
    }
}

fn push_pskip(out: &mut String, k: &PSkip) {
    lit(out, "{\"path\":"); text_val(out, &k.path);
    lit(out, ",\"reason\":"); scrubbed_val(out, &k.reason);
    put_i18n(out, ",\"reasonI18n\":", &k.reason_i18n, true);
    lit(out, "}");
}

fn push_pskips(out: &mut String, items: &[PSkip]) {
    for (i, k) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_pskip(out, k);
    }
}

// replacePreviewOf(preview)
pub fn replace_preview_of(p: &Preview) -> String {
    let mut o = String::with_capacity(256 + 4096 * p.files.len() + 192 * p.skipped.len());
    lit(&mut o, "{\"files\":[");
    push_rfiles(&mut o, &p.files);
    lit(&mut o, "],\"skipped\":[");
    push_pskips(&mut o, &p.skipped);
    lit(&mut o, "],\"truncated\":"); bool_val(&mut o, p.truncated);
    if let Some(t) = &p.truncated_reason {
        if !t.is_empty() {
            lit(&mut o, ",\"truncatedReason\":");
            scrubbed_val(&mut o, t);
            put_i18n(&mut o, ",\"truncatedReasonI18n\":", &p.truncated_reason_i18n, true);
        }
    }
    lit(&mut o, "}");
    o
}

fn push_done(out: &mut String, f: &Done) {
    lit(out, "{\"path\":"); text_val(out, &f.path);
    lit(out, ",\"count\":"); uint_val(out, f.count);
    lit(out, "}");
}

fn push_dones(out: &mut String, items: &[Done]) {
    for (i, f) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_done(out, f);
    }
}

fn push_rskip(out: &mut String, k: &RSkip) {
    lit(out, "{\"path\":"); text_val(out, &k.path);
    put_uint(out, ",\"line\":", k.line);
    lit(out, ",\"reason\":"); scrubbed_val(out, &k.reason);
    put_i18n(out, ",\"reasonI18n\":", &k.reason_i18n, true);
    lit(out, "}");
}

fn push_rskips(out: &mut String, items: &[RSkip]) {
    for (i, k) in items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_rskip(out, k);
    }
}

// replacedOf(replaced)
pub fn replaced_of(r: &Replaced) -> String {
    let mut o = String::with_capacity(128 + 96 * r.files.len() + 192 * r.skipped.len());
    lit(&mut o, "{\"files\":[");
    push_dones(&mut o, &r.files);
    lit(&mut o, "],\"skipped\":[");
    push_rskips(&mut o, &r.skipped);
    lit(&mut o, "]}");
    o
}
