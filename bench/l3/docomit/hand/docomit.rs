#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span { pub from: i64, pub to: i64 }
pub enum Loc {
    Page { page: i64 }, Block { from: i64, to: i64 }, Lines { from: i64, to: i64 },
    Cells { sheet: String, range: String }, Image,
}
pub struct Head { pub n: i64, pub loc: Loc }
#[derive(Debug)]
pub enum PartKind { Page, PartialPage, Block, Lines }
pub struct Part { pub kind: PartKind, pub spans: Vec<Span> }
#[derive(Debug)]
pub enum Extent { Pages(i64), Blocks(i64), Lines(i64), Sheets(usize), Image, Empty }

fn span_order(a: &Span, b: &Span) -> std::cmp::Ordering {
    a.from.cmp(&b.from)
}

fn merge_spans(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(span_order);
    let mut result = Vec::new();
    let mut pending: Option<Span> = None;
    for span in spans {
        if let Some(last) = pending.take() {
            if span.from <= last.to.saturating_add(1) {
                pending = Some(Span { from: last.from, to: last.to.max(span.to) });
                continue;
            }
            result.push(last);
        }
        pending = Some(span);
    }
    if let Some(last) = pending { result.push(last); }
    result
}

pub fn number_ranges(values: &[i64]) -> Vec<Span> {
    let mut spans = Vec::with_capacity(values.len());
    for &value in values { spans.push(Span { from: value, to: value }); }
    merge_spans(spans)
}

pub fn omitted_parts(heads: &[Head], included: &[i64]) -> Vec<Part> {
    use std::collections::HashSet;
    let mut kept = HashSet::new();
    for &n in included { kept.insert(n); }
    let mut pages = Vec::new();
    let mut some = HashSet::new();
    let mut miss = HashSet::new();
    let mut blocks = Vec::new();
    let mut lines = Vec::new();
    for head in heads {
        let keep = kept.contains(&head.n);
        match &head.loc {
            Loc::Page { page } => {
                if !some.contains(page) && !miss.contains(page) { pages.push(*page); }
                if keep { some.insert(*page); } else { miss.insert(*page); }
            }
            Loc::Block { from, to } if !keep => blocks.push(Span { from: *from, to: *to }),
            Loc::Lines { from, to } if !keep => lines.push(Span { from: *from, to: *to }),
            _ => {}
        }
    }
    let mut missing = Vec::new();
    let mut partial = Vec::new();
    for page in pages {
        if !some.contains(&page) { missing.push(page); }
        else if miss.contains(&page) { partial.push(page); }
    }
    let mut parts = Vec::new();
    if !missing.is_empty() { parts.push(Part { kind: PartKind::Page, spans: number_ranges(&missing) }); }
    if !partial.is_empty() { parts.push(Part { kind: PartKind::PartialPage, spans: number_ranges(&partial) }); }
    if !blocks.is_empty() { parts.push(Part { kind: PartKind::Block, spans: merge_spans(blocks) }); }
    if !lines.is_empty() { parts.push(Part { kind: PartKind::Lines, spans: merge_spans(lines) }); }
    parts
}

fn cell_name(sheet: &str, range: &str) -> String {
    let mut name = String::new();
    if sheet.len() + range.len() >= 1099511627776 { return name; }
    name.push_str(sheet);
    name.push_str("!");
    name.push_str(range);
    name
}

pub struct CellSummary { pub names: Vec<String>, pub more: usize }

pub fn omitted_cells(heads: &[Head], included: &[i64]) -> CellSummary {
    let mut kept = std::collections::HashSet::new();
    for &n in included { kept.insert(n); }
    let mut cells = Vec::new();
    let mut more = 0;
    for head in heads {
        if kept.contains(&head.n) { continue; }
        if let Loc::Cells { sheet, range } = &head.loc {
            if cells.len() < 5 { cells.push(cell_name(sheet, range)); }
            else { more += 1; }
        }
    }
    CellSummary { names: cells, more }
}

pub fn range_text(spans: &[Span], sep: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for (i, span) in spans.iter().enumerate() {
        if i > 0 { out.push_str(", "); }
        write!(out, "{}", span.from).unwrap();
        if span.from != span.to {
            out.push_str(sep);
            write!(out, "{}", span.to).unwrap();
        }
    }
    out
}

pub fn extent_of(pages: Option<i64>, blocks: Option<i64>, lines: Option<i64>, sheets: usize, image: bool) -> Extent {
    if let Some(n) = pages { if n != 0 { return Extent::Pages(n); } }
    if let Some(n) = blocks { if n != 0 { return Extent::Blocks(n); } }
    if let Some(n) = lines { if n != 0 { return Extent::Lines(n); } }
    if sheets != 0 { return Extent::Sheets(sheets); }
    if image { return Extent::Image; }
    Extent::Empty
}

pub fn evidence_int(value: Option<i64>, min: i64) -> Option<i64> {
    match value {
        Some(n) if n >= min && (-9007199254740991..=9007199254740991).contains(&n) => Some(n),
        _ => None,
    }
}

pub fn evidence_text(value: &str, max: i64) -> String {
    let mut out = String::new();
    let mut units = 0;
    let mut i = 0;
    while i < value.len() {
        let byte = value.as_bytes()[i];
        let mut end = i + 1;
        while !value.is_char_boundary(end) { end += 1; }
        if byte != 0 {
            let width = if byte >= 240 { 2 } else { 1 };
            if units + width > max { break; }
            out.push_str(&value[i..end]);
            units += width;
        }
        i = end;
    }
    out
}

pub fn hex64(value: &str) -> bool {
    if value.len() != 64 { return false; }
    for b in value.bytes() {
        if !(b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) { return false; }
    }
    true
}

pub enum LocKind { Page, Block, Lines, Cells, Image, Unknown }

#[derive(Debug)]
pub enum LocBounds { Page(i64), Block(i64, i64), Lines(i64, i64), Cells(i64, i64, i64, i64), Image }

pub fn normalize_loc(kind: LocKind, a: Option<i64>, b: Option<i64>, c: Option<i64>, d: Option<i64>,
                     sheet_present: bool, range_nonempty: bool) -> Option<LocBounds> {
    match kind {
        LocKind::Image => Some(LocBounds::Image),
        LocKind::Page => evidence_int(a, 1).map(LocBounds::Page),
        LocKind::Unknown => None,
        _ => {
            let from = evidence_int(a, 1)?;
            let to = evidence_int(b, 1)?;
            if to < from { return None; }
            match kind {
                LocKind::Block => Some(LocBounds::Block(from, to)),
                LocKind::Lines => Some(LocBounds::Lines(from, to)),
                LocKind::Cells => {
                    if !sheet_present || !range_nonempty { return None; }
                    let col1 = evidence_int(c, 1)?;
                    let col2 = evidence_int(d, 1)?;
                    (col2 >= col1).then_some(LocBounds::Cells(from, to, col1, col2))
                }
                _ => None,
            }
        }
    }
}

pub struct Window { pub offset: usize, pub words: Vec<i64> }

pub fn pick_excerpt(wanted: &[i64], windows: &[Window]) -> usize {
    use std::collections::HashSet;
    let mut terms = HashSet::new();
    for &term in wanted { terms.insert(term); }
    let mut best = 0;
    let mut best_score = 0;
    for window in windows {
        let mut found = HashSet::new();
        for &word in &window.words {
            if terms.contains(&word) { found.insert(word); }
        }
        if found.len() > best_score {
            best = window.offset;
            best_score = found.len();
        }
    }
    best
}

pub struct SourceCandidate { pub number: Option<i64>, pub valid_fields: bool }

#[derive(Clone, Copy)]
pub enum CiteScope { Current, Prior, Invalid }

pub struct RefCandidate {
    pub source: Option<i64>,
    pub chunk: Option<i64>,
    pub valid_fields: bool,
    pub scope: CiteScope,
}

#[derive(Debug)]
pub enum EvidencePick { Source(usize), Item(usize), Cite(usize), Unknown(usize), ItemsDropped(i64), CitedDropped(i64) }

fn reference_key(row: &RefCandidate) -> Option<String> {
    if !row.valid_fields { return None; }
    let source = evidence_int(row.source, 1)?;
    let chunk = evidence_int(row.chunk, 1)?;
    Some(format!("{source}-{chunk}"))
}

fn is_unknown(value: &str) -> bool {
    let bytes = value.as_bytes();
    if !(4..=14).contains(&bytes.len()) || bytes[0] != b'S' { return false; }
    let mut i = 1;
    while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
    if i < 2 || i > 7 || i == bytes.len() || bytes[i] != b'-' { return false; }
    let right = i + 1;
    if !(1..=6).contains(&(bytes.len() - right)) { return false; }
    while i + 1 < bytes.len() {
        i += 1;
        if !bytes[i].is_ascii_digit() { return false; }
    }
    true
}

pub fn normalize_evidence(sources: &[SourceCandidate], items: &[RefCandidate], cited: &[RefCandidate],
                          unknown: &[String], items_dropped: i64, cited_dropped: i64) -> Vec<EvidencePick> {
    use std::collections::HashSet;
    let mut picks = Vec::new();
    let mut numbers = HashSet::new();
    for (i, source) in sources.iter().enumerate() {
        if picks.len() >= 64 { break; }
        if !source.valid_fields { continue; }
        if let Some(n) = evidence_int(source.number, 1) {
            if numbers.insert(n) { picks.push(EvidencePick::Source(i)); }
        }
    }
    let mut items_kept = 0;
    let mut item_count = items_dropped;
    let mut item_keys = HashSet::new();
    for (i, row) in items.iter().enumerate() {
        if let Some(key) = reference_key(row) {
            if !row.source.is_some_and(|n| numbers.contains(&n)) || !item_keys.insert(key) { continue; }
            if items_kept >= 400 { item_count += 1; }
            else { picks.push(EvidencePick::Item(i)); items_kept += 1; }
        }
    }
    let mut cited_kept = 0;
    let mut cite_count = cited_dropped;
    let mut cited_keys = HashSet::new();
    for (i, row) in cited.iter().enumerate() {
        if let Some(key) = reference_key(row) {
            match row.scope {
                CiteScope::Invalid => continue,
                CiteScope::Prior => {}
                CiteScope::Current => {
                    if !row.source.is_some_and(|n| numbers.contains(&n)) ||
                       (item_count == 0 && !item_keys.contains(&key)) { continue; }
                }
            }
            if !cited_keys.insert(key) { continue; }
            if cited_kept >= 30 { cite_count += 1; }
            else { picks.push(EvidencePick::Cite(i)); cited_kept += 1; }
        }
    }
    let mut seen_unknown = HashSet::new();
    for (i, value) in unknown.iter().enumerate() {
        if seen_unknown.len() >= 30 { break; }
        if is_unknown(value) && !cited_keys.contains(&value[1..]) && seen_unknown.insert(value.as_str()) {
            picks.push(EvidencePick::Unknown(i));
        }
    }
    picks.push(EvidencePick::ItemsDropped(item_count));
    picks.push(EvidencePick::CitedDropped(cite_count));
    picks
}

pub struct StringSlot { pub text: String, pub index: i64 }

pub fn evidence_strings(slots: &[StringSlot], max: i64, each: i64) -> Vec<StringSlot> {
    let mut out = Vec::new();
    for slot in slots {
        if out.len() >= max as usize { break; }
        if slot.text.is_empty() { continue; }
        out.push(StringSlot { text: evidence_text(&slot.text, each), index: slot.index });
    }
    out
}

pub enum Origin { Request, Project, Unknown }

pub struct SkippedCandidate {
    pub name: String,
    pub reason: String,
    pub origin: Origin,
}

pub fn normalize_skipped(rows: &[SkippedCandidate]) -> Vec<i64> {
    let mut picked = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if picked.len() >= 16 { break; }
        match row.origin {
            Origin::Request | Origin::Project => {
                if !evidence_text(&row.name, 200).is_empty() && !evidence_text(&row.reason, 300).is_empty() {
                    picked.push(index as i64);
                }
            }
            Origin::Unknown => {}
        }
    }
    picked
}

#[derive(Debug)]
pub enum TrimAction { Done, CutItems(i64), DropExcerpts, DropCite, DropSkipped, ShortenNotes, ClearNotes, DropSource }

pub fn trim_action(bytes: i64, items: i64, cited: i64, sources: i64,
                   excerpts_done: bool, skipped_done: bool, short_done: bool, clear_done: bool) -> TrimAction {
    if bytes <= 65536 { return TrimAction::Done; }
    if items > 0 { return TrimAction::CutItems((items / 4).max(1)); }
    if !excerpts_done { return TrimAction::DropExcerpts; }
    if cited > 0 { return TrimAction::DropCite; }
    if !skipped_done { return TrimAction::DropSkipped; }
    if !short_done { return TrimAction::ShortenNotes; }
    if !clear_done { return TrimAction::ClearNotes; }
    if sources > 0 { return TrimAction::DropSource; }
    TrimAction::Done
}

pub fn normalize_budget(chars: Option<i64>, known: Option<bool>, note_present: bool) -> Option<i64> {
    if known.is_none() || !note_present { return None; }
    evidence_int(chars, 0)
}

#[derive(Debug)]
pub enum LocLabel { Page(i64), Block(i64, i64), Lines(i64, i64), Cells(String), Image }

pub fn loc_label(loc: &Loc) -> LocLabel {
    match loc {
        Loc::Page { page } => LocLabel::Page(*page),
        Loc::Block { from, to } => LocLabel::Block(*from, *to),
        Loc::Lines { from, to } => LocLabel::Lines(*from, *to),
        Loc::Cells { sheet, range } => LocLabel::Cells(cell_name(sheet, range)),
        Loc::Image => LocLabel::Image,
    }
}

pub enum DocKind { Pdf, Docx, Xlsx, Csv, Text, Image, Unknown, Invalid }
pub enum SourceMode { Full, Search, Invalid }

pub fn source_fields(name: &str, kind: DocKind, origin: Origin, mode: SourceMode,
                     source_version: &str, version: &str, included: Option<i64>, total: Option<i64>,
                     attachment: bool, project: bool, source: bool) -> Option<i64> {
    if matches!(kind, DocKind::Invalid) || matches!(mode, SourceMode::Invalid) { return None; }
    match origin {
        Origin::Request if attachment => {}
        Origin::Project if project && source => {}
        _ => return None,
    }
    if !hex64(source_version) || !hex64(version) || evidence_text(name, 200).is_empty() { return None; }
    let included = evidence_int(included, 0)?;
    let total = evidence_int(total, 0)?;
    Some(total.max(included))
}

pub fn excerpt_offsets(chunk: &[u16], wanted: bool) -> Vec<usize> {
    let mut out = vec![0];
    if !wanted || chunk.len() <= 400 { return out; }
    let mut cursor = 0;
    let mut line_head = None;
    let mut at = 100;
    while at < chunk.len() {
        while cursor < at {
            if chunk[cursor] == 10 { line_head = Some(cursor + 1); }
            cursor += 1;
        }
        let from = match line_head {
            Some(head) if at - head <= 150 => head,
            _ => at,
        };
        out.push(from);
        at += 100;
    }
    out
}
