// Hand Rust for Lair src/renderer/sources.ts at fc7754176 (LMAP-ADX). The host renders the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocPhase { Queued, Reading, Done, Partial, Failed, Unsupported }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocKind { Pdf, Docx, Xlsx, Csv, Text, Image, Unknown, Unsupported }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateTone { Reading, Done, Partial, Failed, Blur, Idle }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateTextKind { Queued, Reading, ReadingProgress, Done, ImageBlurred, Blurred, Partial, NoText, Failed, Unsupported, ImageRead, ReadExtent }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtentKind { Absent, Pages, Blocks, Sheets, Lines }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind { Pdf, Docx, Xlsx, Csv, Text, Image, File }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailKind { OpenFailed, FileChanged, Wire }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcrLine { Absent, Image, Scan }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteLine { Original, ShortBlur, Skip }

#[derive(Clone, Debug)]
pub struct DocState {
    pub phase: DocPhase, pub kind: DocKind, pub pages: usize, pub blocks: usize,
    pub sheets: usize, pub lines: usize, pub blurry: usize, pub progress_done: usize, pub progress_total: usize,
    pub reason_key: Option<String>
}
#[derive(Debug)]
pub struct StateLine {
    pub kind: StateTextKind, pub tone: StateTone, pub extent: ExtentKind, pub count_a: usize, pub count_b: usize
}
struct Extent { kind: ExtentKind, count: usize }
#[derive(Debug)]
pub struct TitleFacts { pub reason: bool, pub missing: bool, pub ocr: OcrLine, pub units: usize, pub blurry: usize }

// BEGIN PORT
fn note_matches(notes_len: usize, keys: Option<&[String]>, i: usize, expected: &str) -> bool {
    match keys {
        Some(ks) => { return ks.len() == notes_len && i < ks.len() && ks[i] == expected; }
        None => { return false; }
    }
}

fn blurred(s: &DocState, notes_len: usize, keys: Option<&[String]>) -> bool {
    if s.blurry > 0 { return true; }
    match keys {
        Some(ks) => { if ks.len() != notes_len { return false; } }
        None => { return false; }
    }
    let mut i: usize = 0;
    while i < notes_len {
        if note_matches(notes_len, keys, i, "wireDocs.note.imageBlurry")
            || note_matches(notes_len, keys, i, "wireDocs.note.pdfBlurry") { return true; }
        i = i + 1;
    }
    return false;
}

fn line(kind: StateTextKind, tone: StateTone, extent: ExtentKind, a: usize, b: usize) -> StateLine {
    return StateLine { kind: kind, tone: tone, extent: extent, count_a: a, count_b: b };
}

pub fn doc_state_text(s: &DocState, notes_len: usize, keys: Option<&[String]>) -> StateLine {
    if s.phase == DocPhase::Queued { return line(StateTextKind::Queued, StateTone::Reading, ExtentKind::Absent, 0, 0); }
    if s.phase == DocPhase::Reading {
        if s.progress_total > 0 { return line(StateTextKind::ReadingProgress, StateTone::Reading, ExtentKind::Absent, s.progress_done, s.progress_total); }
        return line(StateTextKind::Reading, StateTone::Reading, ExtentKind::Absent, 0, 0);
    }
    if s.phase == DocPhase::Done {
        if blurred(s, notes_len, keys) {
            if s.kind == DocKind::Image { return line(StateTextKind::ImageBlurred, StateTone::Blur, ExtentKind::Absent, 0, 0); }
            return line(StateTextKind::Blurred, StateTone::Blur, ExtentKind::Absent, 0, 0);
        }
        return line(StateTextKind::Done, StateTone::Done, ExtentKind::Absent, 0, 0);
    }
    if s.phase == DocPhase::Partial {
        match &s.reason_key {
            Some(k) => { if k == "wireDocs.reason.noReadableText" { return line(StateTextKind::NoText, StateTone::Idle, ExtentKind::Absent, 0, 0); } }
            None => {}
        }
        return line(StateTextKind::Partial, StateTone::Partial, ExtentKind::Absent, 0, 0);
    }
    if s.phase == DocPhase::Failed { return line(StateTextKind::Failed, StateTone::Failed, ExtentKind::Absent, 0, 0); }
    return line(StateTextKind::Unsupported, StateTone::Idle, ExtentKind::Absent, 0, 0);
}

fn extent_label(s: &DocState) -> Extent {
    if s.kind == DocKind::Image { return Extent { kind: ExtentKind::Absent, count: 0 }; }
    if s.pages > 0 { return Extent { kind: ExtentKind::Pages, count: s.pages }; }
    if s.blocks > 0 { return Extent { kind: ExtentKind::Blocks, count: s.blocks }; }
    if s.sheets > 0 { return Extent { kind: ExtentKind::Sheets, count: s.sheets }; }
    if s.lines > 0 { return Extent { kind: ExtentKind::Lines, count: s.lines }; }
    return Extent { kind: ExtentKind::Absent, count: 0 };
}

pub fn doc_chip_kind(s: &DocState, notes_len: usize, keys: Option<&[String]>) -> StateLine {
    let base: StateLine = doc_state_text(s, notes_len, keys);
    if s.phase == DocPhase::Done && base.tone == StateTone::Done {
        if s.kind == DocKind::Image { return line(StateTextKind::ImageRead, StateTone::Done, ExtentKind::Absent, 0, 0); }
        let ext: Extent = extent_label(s);
        if ext.kind != ExtentKind::Absent {
            return line(StateTextKind::ReadExtent, StateTone::Done, ext.kind, ext.count, 0);
        }
    }
    return base;
}

pub fn title_facts(s: &DocState, reason: &str, missing_len: usize, has_ocr: bool, units: usize) -> TitleFacts {
    if has_ocr && units > 0 && (s.phase == DocPhase::Done || s.phase == DocPhase::Partial) {
        let ocr: OcrLine = if s.kind == DocKind::Image { OcrLine::Image } else { OcrLine::Scan };
        return TitleFacts { reason: !reason.is_empty(), missing: missing_len > 0, ocr: ocr, units: units, blurry: s.blurry };
    }
    return TitleFacts { reason: !reason.is_empty(), missing: missing_len > 0, ocr: OcrLine::Absent, units: 0, blurry: 0 };
}

fn title_note(kind: DocKind, has_ocr: bool, notes_len: usize, keys: Option<&[String]>, i: usize) -> NoteLine {
    if kind == DocKind::Image && note_matches(notes_len, keys, i, "wireDocs.note.imageBlurry") {
        if has_ocr { return NoteLine::Skip; }
        return NoteLine::ShortBlur;
    }
    return NoteLine::Original;
}

pub fn title_notes(kind: DocKind, has_ocr: bool, notes_len: usize, keys: Option<&[String]>) -> Vec<NoteLine> {
    let mut out: Vec<NoteLine> = Vec::new();
    out.reserve(notes_len);
    let mut i: usize = 0;
    while i < notes_len {
        out.push(title_note(kind, has_ocr, notes_len, keys, i));
        i = i + 1;
    }
    return out;
}

pub fn confidence_round(confidence: f64) -> usize {
    let whole: f64 = confidence.floor();
    return (if confidence - whole >= 0.5 { whole + 1.0 } else { whole }) as usize;
}

pub fn doc_kind_label(kind: DocKind) -> LabelKind {
    if kind == DocKind::Pdf { return LabelKind::Pdf; }
    if kind == DocKind::Docx { return LabelKind::Docx; }
    if kind == DocKind::Xlsx { return LabelKind::Xlsx; }
    if kind == DocKind::Csv { return LabelKind::Csv; }
    if kind == DocKind::Text { return LabelKind::Text; }
    if kind == DocKind::Image { return LabelKind::Image; }
    return LabelKind::File;
}

pub fn fail_reason(reason: &str) -> FailKind {
    if reason.is_empty() { return FailKind::OpenFailed; }
    if reason == "changed" { return FailKind::FileChanged; }
    return FailKind::Wire;
}

pub fn col_name(index: usize) -> String {
    let mut value: usize = index;
    let mut digits: [u8; 5] = [0, 0, 0, 0, 0];
    let mut used: usize = 0;
    while value > 0 {
        digits[used] = 65 + ((value - 1) % 26) as u8;
        used = used + 1;
        value = (value - 1) / 26;
    }
    if used == 0 { return String::from("A"); }
    let mut name: String = String::from("");
    while used > 0 {
        used = used - 1;
        name.push(char::from(digits[used]));
    }
    return name;
}
