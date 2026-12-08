// LMAP-UW: action name hints, irreversibility, clips, duplicate material, result text and approval-card decision from
// Lair 8abc683d7 src/backend/app-actions.ts. Hand Rust first, same shape as root.pruv (bytes as u8 / usize, chars via `chars()`).
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Done, Accepted, Blocked, Conflict, Partial, Failed, Unknown }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang { Ko, En }
#[derive(Clone, Debug)]
pub struct Detail { pub message: Option<String>, pub error: Option<String>, pub reason: Option<String>, pub conflicts: usize }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect { Read, Low, Change, Closed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grade { View, Setting, Read, Change, Closed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Ask, Workspace, Full }
#[derive(Clone, Debug)]
pub struct CardFacts { pub approve_plan: bool, pub question: bool, pub auto_approve: bool, pub effect: Effect, pub grade: Option<Grade>, pub cardless: bool, pub remote_computer: bool }
#[derive(Clone, Debug)]
pub struct DupArgs {
    pub text: Option<String>, pub item_id: Option<String>, pub turn_id: Option<String>, pub plan_turn_id: Option<String>,
    pub at_turn_id: Option<String>, pub input_text: Option<String>, pub send_text: Option<String>, pub send_extra: Option<String>,
}
struct Span { lo: usize, hi: usize }
struct Hit { index: usize, score: usize, units: usize }

// ---- JS String.prototype.trim set, UTF-16 unit counts and control checks (copied from bench/l3/schedpick, LMAP-TG).
fn space_width(text: &str, i: usize, wide: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if wide {
        if a < 32 || a == 127 { return 1; }
        if a == 194 && b.len() - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return 2; }
    }
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    if space_width(text, hi - 1, wide) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2, wide) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3, wide) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start, wide);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end, wide);
        if width == 0 { break; }
        end -= width;
    }
    end
}


// UTF-16 length of text[lo..hi] from UTF-8 bytes (4-byte sequences are two units), stopping once past `cap`.
fn units_over(text: &str, lo: usize, hi: usize, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    for &c in &b[lo..hi] {
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}


fn trim_range_empty(text: &str, wide: bool) -> bool {
    let n: usize = text.len();
    trim_start(text, 0, n, wide) == n
}

// ---- UTF-16 prefix cut. KD: when `cap` falls inside an astral pair JS keeps the lone high surrogate, this drops the char.
fn units_prefix(text: &str, cap: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            let w: usize = if c >= 240 { 2 } else { 1 };
            if units + w > cap { return cut; }
            units += w;
        }
        i += 1;
    }
    n
}

fn js_space(v: i64) -> bool {
    if v == 32 || (9 <= v && v <= 13) || v == 160 || v == 5760 || (8192 <= v && v <= 8202) { return true; }
    v == 8232 || v == 8233 || v == 8239 || v == 8287 || v == 12288 || v == 65279
}

// replace(/\s+/g, ' ')
fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if js_space(c as i64) {
            if !in_space { out.push(' '); in_space = true; }
        } else {
            in_space = false;
            out.push(c);
        }
    }
    out
}


// ---- nearActionNames (:260-268)
fn fold(c: u8) -> u8 { if 65 <= c && c <= 90 { c + 32 } else { c } }

fn is_word(c: u8) -> bool { (97 <= c && c <= 122) || (65 <= c && c <= 90) || (48 <= c && c <= 57) }

// Byte index of the first '.', or the length when there is none.
fn first_dot(raw: &str) -> usize {
    let b: &[u8] = raw.as_bytes();
    let n: usize = b.len();
    let mut i: usize = 0;
    while i < n {
        if b[i] == 46 { return i; }
        i += 1;
    }
    n
}

// The runs of [a-z0-9] (case folded) after the first '.' that are at least 3 bytes long.
fn words_of(raw: &str, dot: usize) -> Vec<Span> {
    let b: &[u8] = raw.as_bytes();
    let n: usize = b.len();
    let mut words: Vec<Span> = Vec::new();
    let mut start: usize = 0;
    let mut inside = false;
    let mut i: usize = dot + 1;
    while i <= n {
        let word = i < n && is_word(b[i]);
        if word {
            if !inside { start = i; inside = true; }
        } else if inside {
            if i - start >= 3 { words.push(Span { lo: start, hi: i }); }
            inside = false;
        }
        i += 1;
    }
    words
}

fn contains_fold(name: &str, raw: &str, lo: usize, hi: usize) -> bool {
    let x: &[u8] = name.as_bytes();
    let r: &[u8] = raw.as_bytes();
    let n: usize = x.len();
    let m: usize = hi - lo;
    if m > n { return false; }
    let mut s: usize = 0;
    while s + m <= n {
        let mut k: usize = 0;
        let mut same = true;
        while k < m {
            if fold(x[s + k]) != fold(r[lo + k]) { same = false; k = m; } else { k += 1; }
        }
        if same { return true; }
        s += 1;
    }
    false
}

// name.startsWith(area + '.') with area = raw[0..dot] (case sensitive).
fn in_area(name: &str, raw: &str, dot: usize) -> bool {
    let x: &[u8] = name.as_bytes();
    let r: &[u8] = raw.as_bytes();
    if x.len() <= dot { return false; }
    if x[dot] != 46 { return false; }
    let mut k: usize = 0;
    while k < dot {
        if x[k] != r[k] { return false; }
        k += 1;
    }
    true
}

// UTF-16 length from UTF-8 bytes (4-byte sequences are two units).
fn utf16_len(text: &str) -> usize {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        let c: u8 = b[i];
        if c < 128 || c >= 192 { units += if c >= 240 { 2 } else { 1 }; }
        i += 1;
    }
    units
}

fn hit_score(name: &str, raw: &str, words: &[Span], dot: usize) -> usize {
    let mut found: usize = 0;
    for w in words {
        let mut hit = false;
        if w.lo <= w.hi && w.hi <= raw.len() {
            hit = contains_fold(name, raw, w.lo, w.hi);
            if !hit && w.hi - w.lo >= 5 { hit = contains_fold(name, raw, w.lo, w.lo + 4); }
        }
        if hit { found += 1; }
    }
    let mut score: usize = found * 2;
    if in_area(name, raw, dot) { score += 1; }
    score
}

fn by_hit(a: &Hit, b: &Hit) -> Ordering {
    if a.score > b.score { return Ordering::Less; }
    if a.score < b.score { return Ordering::Greater; }
    if a.units < b.units { return Ordering::Less; }
    if a.units > b.units { return Ordering::Greater; }
    Ordering::Equal
}

pub fn near_action_names(catalog: &[String], raw: &str, max: usize) -> Vec<String> {
    let dot: usize = first_dot(raw);
    if dot >= raw.len() { return Vec::new(); }
    let words: Vec<Span> = words_of(raw, dot);
    if words.is_empty() { return Vec::new(); }
    let n: usize = catalog.len();
    let mut hits: Vec<Hit> = Vec::new();
    for i in 0..n {
        let name: &str = &catalog[i];
        let score: usize = hit_score(name, raw, &words, dot);
        if score >= 2 { hits.push(Hit { index: i, score, units: utf16_len(name) }); }
    }
    hits.sort_by(by_hit);
    let mut out: Vec<String> = Vec::new();
    let mut k: usize = 0;
    while k < hits.len() && k < max {
        let at: usize = hits[k].index;
        if at < n { out.push(catalog[at].to_string()); }
        k += 1;
    }
    out
}

// ---- isIrreversible (:270-280)
fn bytes_eq(text: &str, lo: usize, hi: usize, lit: &str) -> bool {
    let x: &[u8] = text.as_bytes();
    let y: &[u8] = lit.as_bytes();
    let m: usize = y.len();
    if hi - lo != m { return false; }
    let mut k: usize = 0;
    while k < m {
        if x[lo + k] != y[k] { return false; }
        k += 1;
    }
    true
}

fn part_hit(kind: &str, lo: usize, hi: usize) -> bool {
    bytes_eq(kind, lo, hi, "delete") || bytes_eq(kind, lo, hi, "remove") || bytes_eq(kind, lo, hi, "discard")
        || bytes_eq(kind, lo, hi, "restore") || bytes_eq(kind, lo, hi, "merge") || bytes_eq(kind, lo, hi, "clean")
        || bytes_eq(kind, lo, hi, "purge") || bytes_eq(kind, lo, hi, "clear") || bytes_eq(kind, lo, hi, "reset")
        || bytes_eq(kind, lo, hi, "overwrite")
}

fn kind_pattern(kind: &str) -> bool {
    let b: &[u8] = kind.as_bytes();
    let n: usize = b.len();
    let mut start: usize = 0;
    let mut i: usize = 0;
    while i <= n {
        let cut = i == n || b[i] == 45;
        if cut {
            if part_hit(kind, start, i) { return true; }
            start = i + 1;
        }
        i += 1;
    }
    false
}

pub fn is_irreversible(name: &str, kind: &str, reversible_pair: bool) -> bool {
    if bytes_eq(name, 0, name.len(), "app.remote-device-revoke-all") { return true; }
    if !kind_pattern(kind) { return false; }
    if kind.len() >= 4 && bytes_eq(kind, 0, 4, "undo") { return false; }
    !reversible_pair
}

// ---- clip (:297), clipBytes (:756-760)
fn push_clipped(mut out: String, value: &str, max: usize) -> String {
    let n: usize = value.len();
    if units_over(value, 0, n, max) {
        let cut: usize = if max > 0 { max - 1 } else { 0 };
        let p: usize = units_prefix(value, cut);
        out.push_str(&value[..p]);
        out.push('\u{2026}');
        return out;
    }
    out.push_str(value);
    out
}

pub fn clip(value: &str, max: usize) -> String { push_clipped(String::new(), value, max) }

pub fn clip_bytes(text: &str, bytes: usize) -> String {
    let n: usize = text.len();
    if n <= bytes { return text.to_string(); }
    let b: &[u8] = text.as_bytes();
    let mut end: usize = bytes;
    while end > 0 && !text.is_char_boundary(end) { end -= 1; }
    // The TS drops every trailing U+FFFD (EF BF BD), the cut one and real ones before it.
    while end >= 3 {
        if !(b[end - 3] == 239 && b[end - 2] == 191 && b[end - 1] == 189 && text.is_char_boundary(end - 3)) { break; }
        end -= 3;
    }
    text[..end].to_string()
}

// ---- dupMaterial (:913-931)
fn push_trim(mut out: String, value: &str) -> String {
    let n: usize = value.len();
    let start: usize = trim_start(value, 0, n, false);
    let end: usize = trim_end(value, start, n, false);
    out.push_str(&value[start..end]);
    out
}

// Field numbers: 0 text, 1 item_id, 2 turn_id, 3 plan_turn_id, 4 at_turn_id, 5 input_text, 6 send_text, 7 send_extra.
fn field_of(a: &DupArgs, which: usize) -> &Option<String> {
    match which {
        0 => &a.text, 1 => &a.item_id, 2 => &a.turn_id, 3 => &a.plan_turn_id,
        4 => &a.at_turn_id, 5 => &a.input_text, 6 => &a.send_text, _ => &a.send_extra,
    }
}

fn field_blank(a: &DupArgs, which: usize) -> bool {
    match field_of(a, which) { Some(v) => trim_range_empty(v, false), None => true }
}

fn push_field(out: String, a: &DupArgs, which: usize) -> String {
    match field_of(a, which) { Some(v) => push_trim(out, v), None => out }
}

pub fn dup_material(name: &str, args: &DupArgs) -> Option<String> {
    match name {
        "request.send" | "request.prepare-send" | "request.queue-edit" => {
            if field_blank(args, 0) { return None; }
            let mut out = push_field(String::new(), args, 1);
            out.push('\0');
            Some(push_field(out, args, 0))
        }
        "request.repeat-turn" => if field_blank(args, 2) { None } else { Some(push_field(String::new(), args, 2)) },
        "request.approve-plan" => if field_blank(args, 3) { None } else { Some(push_field(String::new(), args, 3)) },
        "request.queue-send" => if field_blank(args, 1) { None } else { Some(push_field(String::new(), args, 1)) },
        "request.queue-resume" => Some("resume".to_string()),
        "request.branch-create" => {
            let mut out = push_field(String::new(), args, 4);
            out.push('\0');
            out = push_field(out, args, 5);
            out.push('\0');
            out = push_field(out, args, 6);
            out.push('\0');
            Some(push_field(out, args, 7))
        }
        _ => None,
    }
}

// ---- outcomeLabel (:934-944), outcomeDetailParts (:957-965), outcomeLine (:947-949), outcomeDetail (:968-971)
pub fn outcome_label(outcome: Outcome, lang: Lang) -> String {
    let text = match lang {
        Lang::Ko => match outcome {
            Outcome::Done => "완료했습니다", Outcome::Accepted => "시작했습니다", Outcome::Blocked => "조건이 맞지 않아 바뀐 것이 없습니다",
            Outcome::Conflict => "충돌했습니다", Outcome::Partial => "일부만 바뀌었습니다", Outcome::Failed => "실패했습니다",
            Outcome::Unknown => "결과를 확인하지 못했습니다",
        },
        Lang::En => match outcome {
            Outcome::Done => "Done", Outcome::Accepted => "Started", Outcome::Blocked => "Conditions were not met; nothing changed",
            Outcome::Conflict => "Conflict", Outcome::Partial => "Only partly changed", Outcome::Failed => "Failed",
            Outcome::Unknown => "The result could not be confirmed",
        },
    };
    text.to_string()
}

// replace(/\s+/g, ' ') of the trimmed text, then clip(.., 160).
fn push_message(out: String, value: &str) -> String {
    let n: usize = value.len();
    let start: usize = trim_start(value, 0, n, false);
    let end: usize = trim_end(value, start, n, false);
    let squeezed: String = squeeze(&value[start..end]);
    push_clipped(out, &squeezed, 160)
}

// The first present field wins, even when it is empty.
fn picked(d: &Detail) -> Option<&String> {
    if d.message.is_some() { return d.message.as_ref(); }
    if d.error.is_some() { return d.error.as_ref(); }
    d.reason.as_ref()
}

fn message_blank(d: &Detail) -> bool {
    match picked(d) { Some(v) => trim_range_empty(v, false), None => true }
}

fn push_picked(out: String, d: &Detail) -> String {
    match picked(d) { Some(v) => push_message(out, v), None => out }
}

fn push_conflicts(mut out: String, count: usize, lang: Lang) -> String {
    match lang {
        Lang::Ko => { out.push_str("충돌 파일 "); out.push_str(&count.to_string()); out.push('개'); }
        Lang::En => { out.push_str(&count.to_string()); out.push_str(" conflicting files"); }
    }
    out
}

// The parts joined with ' · ' (before the final clip). Empty when there are no parts.
fn detail_joined(d: &Detail, lang: Lang) -> String {
    let mut out = String::new();
    let has_message = !message_blank(d);
    if has_message { out = push_picked(out, d); }
    if d.conflicts > 0 {
        if has_message { out.push_str(" · "); }
        out = push_conflicts(out, d.conflicts, lang);
    }
    out
}

pub fn outcome_line(outcome: Outcome, detail: &Detail, lang: Lang) -> String {
    let mut line = outcome_label(outcome, lang);
    let joined = detail_joined(detail, lang);
    if !joined.is_empty() {
        line.push_str(" · ");
        line.push_str(&joined);
    }
    push_clipped(String::new(), &line, 300)
}

pub fn outcome_detail(detail: &Detail, lang: Lang) -> Option<String> {
    let joined = detail_joined(detail, lang);
    if joined.is_empty() { return None; }
    Some(push_clipped(String::new(), &joined, 300))
}

// ---- effectOf (:1303-1307): the screen grade map; the table effect comes from the host.
pub fn effect_of(grade: Option<Grade>, table: Effect) -> Effect {
    match grade {
        Some(Grade::Closed) => Effect::Closed,
        Some(Grade::Read) => Effect::Read,
        Some(Grade::Change) => Effect::Change,
        Some(Grade::View) | Some(Grade::Setting) => Effect::Low,
        None => table,
    }
}

// ---- needsApprovalCard (:1310-1321) on host facts.
pub fn needs_card(facts: &CardFacts, mode: Mode) -> bool {
    if facts.approve_plan || facts.question { return true; }
    let workspace = mode == Mode::Workspace;
    let skipped = facts.auto_approve || facts.effect == Effect::Read || facts.grade == Some(Grade::View)
        || (workspace && facts.effect == Effect::Low) || facts.cardless || facts.remote_computer;
    !skipped
}
