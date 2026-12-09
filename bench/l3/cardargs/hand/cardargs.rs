// LMAP-VE: doc-ref strip, capture card line, card line split, path card lines and the screen argument check from
// Lair afb593333 src/backend/app-actions.ts. Hand Rust first; root.pruv has the same shape.
#![allow(dead_code)]
use std::collections::HashMap;

pub struct Part { pub wire: bool, pub text: String }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target { Window, Area, Whole }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge { Top, Bottom, Left, Right }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CapKey { Window, StripDisplay, StripPrimary, AreaDisplay, AreaPrimary, WholeDisplay, WholePrimary }
// Raw rect numbers (None when not a number). Pruv takes them already rounded (LMAPPLAN103-G1).
pub struct Rect { pub x: Option<f64>, pub y: Option<f64>, pub width: Option<f64>, pub height: Option<f64> }
pub struct Capture { pub key: CapKey, pub edge: Option<Edge>, pub id: String, pub x: String, pub y: String, pub width: String, pub height: String, pub record_limit: bool }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    SaveCapture, SaveFileCopy, SaveVersionCopy, ExportSession, NoteExport, DelegationExport, SaveDiagnostics, BoardAddImage, ProviderKeyClear,
    McpSecretClear, BrowserPrint, BrowserPdf, RecordsBackup, RecordsImportInspect, RecordsImport, Other,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathKey { BackupFolder, SaveTo, SourceHead, Picture, ImportFolder, UploadsFolder, BrowserTab, AccountClear, SecretClear }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LabelKey {
    CaptureId, Turn, WorkspaceFile, ResultFile, GeneratedImage, ReplyImage, ReplyFile, ProjectSource, AttachmentId, Conversation, SourcePath,
    Version, Folder, NoteId, DelegationId, DiagnosticsId,
}
pub struct Label { pub key: LabelKey, pub value: String }
pub struct PathLine { pub key: PathKey, pub value: String, pub labels: Vec<Label> }
// The string fields of args and of args.target (`t_*`, all None when target is not a record); None when not a string.
pub struct Args {
    pub destination: Option<String>, pub path: Option<String>, pub folder: Option<String>, pub uploads: Option<String>, pub tab_id: Option<String>,
    pub account_id: Option<String>, pub key: Option<String>, pub capture_id: Option<String>, pub turn_id: Option<String>, pub version_id: Option<String>,
    pub session_id: Option<String>, pub id: Option<String>, pub delegation_id: Option<String>, pub t_workspace_path: Option<String>,
    pub t_result_path: Option<String>, pub t_generated_path: Option<String>, pub t_reply_image: Option<String>, pub t_reply_path: Option<String>,
    pub t_source_id: Option<String>, pub t_attachment_id: Option<String>, pub t_session_id: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty { Str, Num, Bool, Obj, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why { Reserved, Required, Unknown, TypeNumber, Type, TooLong, Value, TooLarge }
// A record property spec: `type`, numeric `maxLength`, array `enum` (strings), numeric `minimum` / `maximum`.
pub struct Spec { pub key: String, pub ty: Ty, pub max_len: Option<f64>, pub choices: Option<Vec<String>>, pub low: Option<f64>, pub high: Option<f64> }
// One defined argument in Object.entries order: typeof, the string value, the number value.
pub struct Arg { pub key: String, pub ty: Ty, pub text: String, pub num: Option<f64> }
pub struct Problem { pub why: Why, pub field: String, pub allowed: String }

// ---- JS String.prototype.trim set and UTF-16 unit counts (copied from bench/l3/actionpick, LMAP-UW, itself from
// bench/l3/schedpick LMAP-TG). `wide` is false everywhere in this piece.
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

// ---- clip (:297), copied unchanged from bench/l3/actionpick (LMAP-UW).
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

// ---- withoutDocRefs (:493-495)
const DOCS: &[u8] = b"docs/";
const SAME_DOC: &[u8] = "같은 문서".as_bytes();

// Width of `(` or `（` at i, else 0.
fn open_width(b: &[u8], i: usize) -> usize {
    if b[i] == 40 { return 1; }
    if b.len() - i >= 3 && b[i] == 239 && b[i + 1] == 188 && b[i + 2] == 136 { return 3; }
    0
}

// Width of `)` or `）` at i, else 0.
fn close_width(b: &[u8], i: usize) -> usize {
    if b[i] == 41 { return 1; }
    if b.len() - i >= 3 && b[i] == 239 && b[i + 1] == 188 && b[i + 2] == 137 { return 3; }
    0
}

fn starts_at(b: &[u8], i: usize, lit: &[u8]) -> bool { b.len() - i >= lit.len() && &b[i..i + lit.len()] == lit }

// First closing paren at or after `from` (b.len() when there is none).
fn next_close(b: &[u8], from: usize) -> usize {
    let mut i: usize = from;
    while i < b.len() && close_width(b, i) == 0 { i += 1; }
    i
}

// Pass 1: drop each `\s*[（(]\s*(?:같은 문서|docs\/)[^）)]*[）)]`. A match starts at the first space of a run (or at the
// paren); `close` caches the next closing paren, so once none is left the rest is copied as is.
fn strip_refs(text: &str) -> String {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut out: String = String::with_capacity(n);
    let mut copied: usize = 0;
    let mut close: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let open: usize = trim_start(text, i, n, false);
        let w: usize = if open < n { open_width(b, open) } else { 0 };
        if w > 0 {
            let inner: usize = trim_start(text, open + w, n, false);
            let lit: usize = if starts_at(b, inner, DOCS) { DOCS.len() } else if starts_at(b, inner, SAME_DOC) { SAME_DOC.len() } else { 0 };
            if lit > 0 {
                let from: usize = inner + lit;
                if close < from { close = next_close(b, from); }
                if close == n { break; }
                out.push_str(&text[copied..i]);
                i = close + close_width(b, close);
                copied = i;
                continue;
            }
        }
        i = if open > i { open } else { i + 1 };
    }
    out.push_str(&text[copied..]);
    out
}

// Pass 2: `.replace(/\s{2,}/g, ' ').trim()`: trim, then each inner run of two or more spaces becomes one ' '.
fn squeeze_runs(text: &str) -> String {
    let n: usize = text.len();
    let start: usize = trim_start(text, 0, n, false);
    let end: usize = trim_end(text, start, n, false);
    let mut out: String = String::with_capacity(end - start);
    let mut copied: usize = start;
    let mut i: usize = start;
    while i < end {
        let w: usize = space_width(text, i, false);
        if w == 0 { i += 1; continue; }
        let run: usize = trim_start(text, i, end, false);
        if run - i > w {
            out.push_str(&text[copied..i]);
            out.push(' ');
            copied = run;
        }
        i = run;
    }
    out.push_str(&text[copied..end]);
    out
}

pub fn without_doc_refs(text: &str) -> String {
    let mid: String = strip_refs(text);
    squeeze_runs(&mid)
}

// ---- splitCardLines (:559-566): the index of the first part of each line ('\n' string parts end a line).
pub fn split_lines(parts: &[Part]) -> Vec<usize> {
    let mut starts: Vec<usize> = Vec::new();
    starts.push(0);
    for (i, p) in parts.iter().enumerate() {
        if !p.wire && p.text == "\n" { starts.push(i + 1); }
    }
    starts
}

// ---- captureCardDetails (:525-547)
fn id_text(value: &Option<String>) -> String {
    match value {
        Some(v) if !v.is_empty() => clip(v, 80),
        _ => String::new(),
    }
}

// Math.round: the nearest integer, ties toward +Infinity.
fn js_round(x: f64) -> f64 {
    let f: f64 = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

// String(number) for a JS number.
fn js_number(v: f64) -> String {
    if v.is_nan() { return "NaN".to_string(); }
    if v.is_infinite() { return if v > 0.0 { "Infinity".to_string() } else { "-Infinity".to_string() }; }
    if v == 0.0 { return "0".to_string(); }
    let a: f64 = v.abs();
    if (1e-6..1e21).contains(&a) { return format!("{v}"); }
    let s: String = format!("{v:e}");
    match s.find('e') {
        Some(e) if s.as_bytes()[e + 1] != b'-' => format!("{}e+{}", &s[..e], &s[e + 1..]),
        _ => s,
    }
}

fn num_text(value: Option<f64>) -> String {
    match value {
        Some(v) if v.is_finite() => js_number(js_round(v)),
        _ => "?".to_string(),
    }
}

fn capture(key: CapKey, edge: Option<Edge>, id: String, record: bool) -> Capture {
    Capture { key, edge, id, x: String::new(), y: String::new(), width: String::new(), height: String::new(), record_limit: record }
}

pub fn capture_line(target: Target, window_id: &Option<String>, display: &Option<String>, edge: Option<Edge>, rect: &Rect, record: bool) -> Capture {
    match target {
        Target::Window => capture(CapKey::Window, None, id_text(window_id), record),
        Target::Area => {
            let shown: String = id_text(display);
            if let Some(e) = edge {
                let key: CapKey = if shown.is_empty() { CapKey::StripPrimary } else { CapKey::StripDisplay };
                return capture(key, Some(e), shown, record);
            }
            let key: CapKey = if shown.is_empty() { CapKey::AreaPrimary } else { CapKey::AreaDisplay };
            Capture { key, edge: None, id: shown, x: num_text(rect.x), y: num_text(rect.y), width: num_text(rect.width), height: num_text(rect.height), record_limit: record }
        }
        Target::Whole => {
            let shown: String = id_text(display);
            let key: CapKey = if shown.is_empty() { CapKey::WholePrimary } else { CapKey::WholeDisplay };
            capture(key, None, shown, record)
        }
    }
}

// ---- pathCardDetails (:572-624)
fn push_label(labels: &mut Vec<Label>, key: LabelKey, field: &Option<String>) {
    if let Some(v) = field {
        if !v.is_empty() { labels.push(Label { key, value: clip(v, 120) }); }
    }
}

fn push_path(out: &mut Vec<PathLine>, key: PathKey, field: &Option<String>) -> bool {
    match field {
        Some(v) if !v.is_empty() => {
            out.push(PathLine { key, value: clip(v, 300), labels: Vec::new() });
            true
        }
        _ => false,
    }
}

fn source_labels(action: Action, args: &Args) -> Vec<Label> {
    let mut labels: Vec<Label> = Vec::new();
    match action {
        Action::SaveCapture => {
            push_label(&mut labels, LabelKey::CaptureId, &args.capture_id);
            push_label(&mut labels, LabelKey::Turn, &args.turn_id);
        }
        Action::SaveFileCopy => {
            push_label(&mut labels, LabelKey::WorkspaceFile, &args.t_workspace_path);
            push_label(&mut labels, LabelKey::ResultFile, &args.t_result_path);
            push_label(&mut labels, LabelKey::GeneratedImage, &args.t_generated_path);
            push_label(&mut labels, LabelKey::ReplyImage, &args.t_reply_image);
            push_label(&mut labels, LabelKey::ReplyFile, &args.t_reply_path);
            push_label(&mut labels, LabelKey::ProjectSource, &args.t_source_id);
            push_label(&mut labels, LabelKey::AttachmentId, &args.t_attachment_id);
            push_label(&mut labels, LabelKey::Conversation, &args.t_session_id);
        }
        Action::SaveVersionCopy => {
            push_label(&mut labels, LabelKey::SourcePath, &args.path);
            push_label(&mut labels, LabelKey::Version, &args.version_id);
            push_label(&mut labels, LabelKey::Folder, &args.folder);
        }
        Action::ExportSession => push_label(&mut labels, LabelKey::Conversation, &args.session_id),
        Action::NoteExport => push_label(&mut labels, LabelKey::NoteId, &args.id),
        Action::DelegationExport => {
            push_label(&mut labels, LabelKey::DelegationId, &args.delegation_id);
            push_label(&mut labels, LabelKey::Conversation, &args.session_id);
        }
        Action::SaveDiagnostics => push_label(&mut labels, LabelKey::DiagnosticsId, &args.id),
        _ => {}
    }
    labels
}

pub fn path_card(action: Action, args: &Args) -> Vec<PathLine> {
    let mut out: Vec<PathLine> = Vec::new();
    let dest: PathKey = if action == Action::RecordsBackup { PathKey::BackupFolder } else { PathKey::SaveTo };
    push_path(&mut out, dest, &args.destination);
    let labels: Vec<Label> = source_labels(action, args);
    if !labels.is_empty() { out.push(PathLine { key: PathKey::SourceHead, value: String::new(), labels }); }
    if action == Action::BoardAddImage { push_path(&mut out, PathKey::Picture, &args.path); }
    if action == Action::RecordsImport || action == Action::RecordsImportInspect {
        if push_path(&mut out, PathKey::ImportFolder, &args.folder) { push_path(&mut out, PathKey::UploadsFolder, &args.uploads); }
    }
    if action == Action::BrowserPrint || action == Action::BrowserPdf { push_path(&mut out, PathKey::BrowserTab, &args.tab_id); }
    if action == Action::ProviderKeyClear { push_path(&mut out, PathKey::AccountClear, &args.account_id); }
    if action == Action::McpSecretClear { push_path(&mut out, PathKey::SecretClear, &args.key); }
    out
}

// ---- screenArgProblem (:711-753)
const ARGS_MAX_BYTES: usize = 4096;

fn problem(why: Why, field: &str, allowed: String) -> Option<Problem> { Some(Problem { why, field: field.to_string(), allowed }) }

// UTF-16 length of text over `max` (no cap on the count).
fn units_above(text: &str, max: usize) -> bool {
    let mut units: usize = 0;
    for &c in text.as_bytes() {
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > max { return true; }
        }
    }
    false
}

// value.length > maxLength (NaN never, a negative bound always).
fn too_long(text: &str, max: f64) -> bool {
    if max < 0.0 { return true; }
    if !(max < text.len() as f64) { return false; }
    units_above(text, max as usize)
}

fn outside(arg: &Arg, spec: &Spec) -> bool {
    if let Some(choices) = &spec.choices {
        if !(arg.ty == Ty::Str && choices.iter().any(|c| *c == arg.text)) { return true; }
    }
    match arg.num {
        Some(v) if arg.ty == Ty::Num => spec.low.is_some_and(|low| v < low) || spec.high.is_some_and(|high| v > high),
        _ => false,
    }
}

fn allowed_text(spec: &Spec) -> String {
    if let Some(choices) = &spec.choices { return choices.join(", "); }
    match (spec.low, spec.high) {
        (Some(low), Some(high)) => format!("{}..{}", js_number(low), js_number(high)),
        (Some(low), None) => format!(">= {}", js_number(low)),
        (None, Some(high)) => format!("<= {}", js_number(high)),
        (None, None) => "<= undefined".to_string(),
    }
}

pub fn screen_arg_problem(preview_sent: bool, required: &[String], args: &[Arg], specs: &[Spec], args_bytes: usize) -> Option<Problem> {
    if preview_sent { return problem(Why::Reserved, "preview", String::new()); }
    for key in required {
        if !args.iter().any(|a| a.key == *key) { return problem(Why::Required, key, String::new()); }
    }
    let mut by_key: HashMap<&str, &Spec> = HashMap::with_capacity(specs.len());
    for s in specs { by_key.insert(s.key.as_str(), s); }
    for arg in args {
        let Some(spec) = by_key.get(arg.key.as_str()) else {
            return Some(Problem { why: Why::Unknown, field: clip(&arg.key, 40), allowed: String::new() });
        };
        let finite: bool = arg.num.is_none_or(f64::is_finite);
        if arg.ty != spec.ty || !finite {
            let why: Why = if spec.ty == Ty::Num { Why::TypeNumber } else { Why::Type };
            return problem(why, &arg.key, String::new());
        }
        if arg.ty == Ty::Str {
            if let Some(max) = spec.max_len {
                if too_long(&arg.text, max) { return problem(Why::TooLong, &arg.key, String::new()); }
            }
        }
        if outside(arg, spec) { return problem(Why::Value, &arg.key, allowed_text(spec)); }
    }
    if args_bytes > ARGS_MAX_BYTES { return problem(Why::TooLarge, "", String::new()); }
    None
}
