#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocPhase { Queued, Reading, Done, Partial, Failed, Unsupported }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocKind { Pdf, Docx, Xlsx, Csv, Text, Image, Unknown, Unsupported }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateTone { Reading, Done, Partial, Failed, Blur, Idle }
#[derive(Debug)]
pub enum StateTextKind { Queued, Reading, ReadingProgress, Done, ImageBlurred, Blurred, Partial, Failed, Unsupported, ImageRead, ReadExtent }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtentKind { None, Pages, Blocks, Sheets, Lines }
#[derive(Debug)]
pub enum LabelKind { Pdf, Docx, Xlsx, Csv, Text, Image, File }
#[derive(Debug)]
pub enum FailKind { OpenFailed, FileChanged, Wire }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcrLine { None, Image, Scan }
#[derive(Debug)]
pub enum NoteLine { Original, ShortBlur, Skip }

#[derive(Clone, Copy, Debug)]
pub struct DocState {
    pub phase: DocPhase,
    pub kind: DocKind,
    pub pages: usize,
    pub blocks: usize,
    pub sheets: usize,
    pub lines: usize,
    pub blurry: usize,
    pub progress_done: usize,
    pub progress_total: usize,
}
#[derive(Debug)]
pub struct StateLine {
    pub kind: StateTextKind,
    pub tone: StateTone,
    pub extent: ExtentKind,
    pub count_a: usize,
    pub count_b: usize,
}
#[derive(Debug)]
pub struct TitleFacts {
    pub reason: bool,
    pub missing: bool,
    pub ocr: OcrLine,
    pub units: usize,
    pub blurry: usize,
}

const IMAGE_BLURRY: &str = "wireDocs.note.imageBlurry";
const PDF_BLURRY: &str = "wireDocs.note.pdfBlurry";

fn note_key(notes_len: usize, paired: Option<&[String]>, i: usize) -> Option<&str> {
    let keys = paired?;
    if keys.len() != notes_len { return None; }
    keys.get(i).map(String::as_str)
}

fn blurred(state: DocState, notes_len: usize, paired: Option<&[String]>) -> bool {
    if state.blurry > 0 { return true; }
    let mut i = 0;
    while i < notes_len {
        if matches!(note_key(notes_len, paired, i), Some(IMAGE_BLURRY | PDF_BLURRY)) {
            return true;
        }
        i += 1;
    }
    false
}

fn line(kind: StateTextKind, tone: StateTone) -> StateLine {
    StateLine { kind, tone, extent: ExtentKind::None, count_a: 0, count_b: 0 }
}

pub fn doc_state_text(state: DocState, notes_len: usize, paired: Option<&[String]>) -> StateLine {
    use StateTextKind as Text;
    use StateTone as Tone;
    match state.phase {
        DocPhase::Queued => line(Text::Queued, Tone::Reading),
        DocPhase::Reading if state.progress_total > 0 => StateLine {
            count_a: state.progress_done, count_b: state.progress_total,
            ..line(Text::ReadingProgress, Tone::Reading)
        },
        DocPhase::Reading => line(Text::Reading, Tone::Reading),
        DocPhase::Done if blurred(state, notes_len, paired) => {
            let kind = if state.kind == DocKind::Image { Text::ImageBlurred } else { Text::Blurred };
            line(kind, Tone::Blur)
        }
        DocPhase::Done => line(Text::Done, Tone::Done),
        DocPhase::Partial => line(Text::Partial, Tone::Partial),
        DocPhase::Failed => line(Text::Failed, Tone::Failed),
        DocPhase::Unsupported => line(Text::Unsupported, Tone::Idle),
    }
}

fn extent_label(state: DocState) -> (ExtentKind, usize) {
    if state.kind == DocKind::Image { (ExtentKind::None, 0) }
    else if state.pages > 0 { (ExtentKind::Pages, state.pages) }
    else if state.blocks > 0 { (ExtentKind::Blocks, state.blocks) }
    else if state.sheets > 0 { (ExtentKind::Sheets, state.sheets) }
    else if state.lines > 0 { (ExtentKind::Lines, state.lines) }
    else { (ExtentKind::None, 0) }
}

pub fn doc_chip_kind(state: DocState, notes_len: usize, paired: Option<&[String]>) -> StateLine {
    let base = doc_state_text(state, notes_len, paired);
    if state.phase == DocPhase::Done && base.tone == StateTone::Done {
        if state.kind == DocKind::Image {
            return line(StateTextKind::ImageRead, StateTone::Done);
        }
        let (extent, count) = extent_label(state);
        if extent != ExtentKind::None {
            return StateLine { extent, count_a: count, ..line(StateTextKind::ReadExtent, StateTone::Done) };
        }
    }
    base
}

pub fn title_facts(state: DocState, reason: &str, missing_len: usize, has_ocr: bool, units: usize) -> TitleFacts {
    let ocr = if has_ocr && units > 0 && matches!(state.phase, DocPhase::Done | DocPhase::Partial) {
        if state.kind == DocKind::Image { OcrLine::Image } else { OcrLine::Scan }
    } else { OcrLine::None };
    let visible = ocr != OcrLine::None;
    TitleFacts {
        reason: !reason.is_empty(), missing: missing_len > 0, ocr,
        units: if visible { units } else { 0 },
        blurry: if visible { state.blurry } else { 0 },
    }
}

fn title_note(kind: DocKind, has_ocr: bool, notes_len: usize, paired: Option<&[String]>, i: usize) -> NoteLine {
    if kind == DocKind::Image && note_key(notes_len, paired, i) == Some(IMAGE_BLURRY) {
        if has_ocr { NoteLine::Skip } else { NoteLine::ShortBlur }
    } else { NoteLine::Original }
}

pub fn title_notes(kind: DocKind, has_ocr: bool, notes_len: usize, paired: Option<&[String]>) -> Vec<NoteLine> {
    let mut lines = Vec::with_capacity(notes_len);
    let mut i = 0;
    while i < notes_len {
        lines.push(title_note(kind, has_ocr, notes_len, paired, i));
        i += 1;
    }
    lines
}

pub fn confidence_round(confidence: f64) -> usize {
    let whole = confidence.floor();
    (if confidence - whole >= 0.5 { whole + 1.0 } else { whole }) as usize
}

pub fn doc_kind_label(kind: DocKind) -> LabelKind {
    match kind {
        DocKind::Pdf => LabelKind::Pdf, DocKind::Docx => LabelKind::Docx,
        DocKind::Xlsx => LabelKind::Xlsx, DocKind::Csv => LabelKind::Csv,
        DocKind::Text => LabelKind::Text, DocKind::Image => LabelKind::Image,
        DocKind::Unknown | DocKind::Unsupported => LabelKind::File,
    }
}

pub fn fail_reason(reason: &str) -> FailKind {
    match reason {
        "" => FailKind::OpenFailed,
        "changed" => FailKind::FileChanged,
        _ => FailKind::Wire,
    }
}

pub fn col_name(index: usize) -> String {
    let mut value = index;
    let mut digits = [0u8; 5];
    let mut used = 0;
    while value > 0 {
        digits[used] = b'A' + ((value - 1) % 26) as u8;
        used += 1;
        value = (value - 1) / 26;
    }
    if used == 0 { return String::from("A"); }
    let mut name = String::new();
    while used > 0 {
        used -= 1;
        name.push(char::from(digits[used]));
    }
    name
}
