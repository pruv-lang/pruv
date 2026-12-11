#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod port;
@PORT_LANE@

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(size: usize) {
    CALLS.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            allocated(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let updated = System.realloc(ptr, layout, size);
        if !updated.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            allocated(size);
        }
        updated
    }
}

#[global_allocator]
static ALLOC: Meter = Meter;

fn decode(token: &str) -> String {
    assert!(token.starts_with('x'));
    let hex = &token[1..];
    assert_eq!(hex.len() % 2, 0);
    String::from_utf8(
        (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect(),
    ).unwrap()
}


fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut token = String::from("x");
    for byte in text.bytes() {
        write!(token, "{byte:02x}").unwrap();
    }
    token
}

fn t(key: &str, args: &[(&str, String)]) -> String {
    use std::fmt::Write;
    let mut text = format!("library.sources.{key}");
    for (name, value) in args {
        write!(text, "|{name}={value}").unwrap();
    }
    text
}

fn local(key: &str, raw: &str) -> String {
    format!("L:{}", if key.is_empty() { raw } else { key })
}

struct Fields<'a>(std::str::SplitWhitespace<'a>);
impl Fields<'_> {
    fn next(&mut self) -> &str { self.0.next().unwrap() }
    fn n(&mut self) -> usize { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.n() != 0 }
    fn text(&mut self) -> String { decode(self.next()) }
    fn list(&mut self) -> Vec<String> { (0..self.n()).map(|_| self.text()).collect() }
    fn pair(&mut self) -> Option<Vec<String>> {
        let present = self.flag();
        let keys = self.list();
        present.then_some(keys)
    }
}

struct Doc {
    phase: usize,
    kind: usize,
    pages: usize,
    blocks: usize,
    sheets: usize,
    lines: usize,
    blurry: usize,
    done: usize,
    total: usize,
    unit: String,
    unit_key: String,
    ocr: bool,
    units: usize,
    confidence: f64,
    reason: String,
    reason_key: String,
    missing: Vec<String>,
    missing_keys: Option<Vec<String>>,
    notes: Vec<String>,
    note_keys: Option<Vec<String>>,
}

impl Doc {
    fn read(f: &mut Fields<'_>) -> Self {
        Self {
            phase: f.n(), kind: f.n(), pages: f.n(), blocks: f.n(), sheets: f.n(), lines: f.n(),
            blurry: f.n(), done: f.n(), total: f.n(), unit: f.text(), unit_key: f.text(),
            ocr: f.flag(), units: f.n(), confidence: f.next().parse().unwrap(),
            reason: f.text(), reason_key: f.text(), missing: f.list(), missing_keys: f.pair(),
            notes: f.list(), note_keys: f.pair(),
        }
    }
}

fn localized<'a>(texts: &'a [String], keys: &'a Option<Vec<String>>) -> impl Iterator<Item = String> + 'a {
    let paired = keys.as_ref().filter(|keys| keys.len() == texts.len());
    texts.iter().enumerate().map(move |(i, raw)| match paired {
        Some(keys) if !keys[i].is_empty() => local(&keys[i], raw),
        _ => raw.clone(),
    })
}

macro_rules! kinds {
    ($lane:ident) => {
        [$lane::DocKind::Pdf, $lane::DocKind::Docx, $lane::DocKind::Xlsx, $lane::DocKind::Csv,
         $lane::DocKind::Text, $lane::DocKind::Image, $lane::DocKind::Unknown, $lane::DocKind::Unsupported]
    };
}

macro_rules! state {
    ($lane:ident, $s:expr) => {{
        use $lane::DocPhase::*;
        $lane::DocState {
            phase: match $s.phase { 0 => Queued, 1 => Reading, 2 => Done, 3 => Partial, 4 => Failed, _ => Unsupported },
            kind: { use $lane::DocKind::*;
                match $s.kind { 0 => Pdf, 1 => Docx, 2 => Xlsx, 3 => Csv, 4 => Text, 5 => Image, 6 => Unknown, _ => Unsupported } },
            pages: $s.pages, blocks: $s.blocks, sheets: $s.sheets, lines: $s.lines,
            blurry: $s.blurry, progress_done: $s.done, progress_total: $s.total,
            // The wire writes an absent `reasonI18n` or `key` as an empty text.
            reason_key: (!$s.reason_key.is_empty()).then(|| $s.reason_key.clone()),
        }
    }};
}

macro_rules! renderers {
    ($lane:ident, $fns:ident, $render_state:ident, $render_title:ident, $label:ident, $fail:ident) => {
        fn $render_state(line: $lane::StateLine, s: &Doc) -> String {
            use $lane::{ExtentKind, StateTextKind::*};
            let text = match line.kind {
                Queued => t("queued", &[]),
                Reading => t("reading", &[]),
                ReadingProgress => t("readingProgress", &[
                    ("done", line.count_a.to_string()), ("total", line.count_b.to_string()),
                    ("unit", encode(&local(&s.unit_key, &s.unit))),
                ]),
                Done => t("done", &[]),
                ImageBlurred => t("imageBlurred", &[]),
                Blurred => t("blurred", &[]),
                Partial => t("partial", &[]),
                NoText => t("noText", &[]),
                Failed => t("failed", &[]),
                Unsupported => t("unsupported", &[]),
                ImageRead => t("imageRead", &[]),
                ReadExtent => {
                    let (key, arg) = match line.extent {
                        ExtentKind::Pages => ("pages", "n"),
                        ExtentKind::Blocks => ("blocks", "n"),
                        ExtentKind::Sheets => ("sheets", "n"),
                        ExtentKind::Lines => ("lines", "lines"),
                        _ => panic!("missing extent"),
                    };
                    t("readExtent", &[("extent", encode(&t(key, &[(arg, line.count_a.to_string())])))])
                }
            };
            format!("{}\n{text}", ["reading", "done", "partial", "failed", "blur", "idle"][line.tone as usize])
        }

        fn $render_title(
            facts: $lane::TitleFacts, decisions: impl IntoIterator<Item = $fns::NoteLine>,
            confidence: impl FnOnce() -> String, s: &Doc,
        ) -> String {
            let mut lines = Vec::new();
            if facts.reason { lines.push(local(&s.reason_key, &s.reason)); }
            if facts.missing {
                let range = localized(&s.missing, &s.missing_keys).collect::<Vec<_>>().join(", ");
                lines.push(t("missing", &[("range", encode(&range))]));
            }
            let where_ = match facts.ocr {
                $lane::OcrLine::Image => Some(t("ocrImage", &[])),
                $lane::OcrLine::Scan => Some(t("ocrScan", &[("n", facts.units.to_string())])),
                _ => None,
            };
            if let Some(where_) = where_ {
                let mut row = format!("{where_} · {}", t("ocrConfidence", &[("n", confidence())]));
                if facts.blurry > 0 {
                    row.push_str(" · ");
                    row.push_str(&t("ocrBlurry", &[("n", facts.blurry.to_string())]));
                }
                lines.push(row);
            }
            for (note, decision) in localized(&s.notes, &s.note_keys).zip(decisions) {
                let note = match decision {
                    $fns::NoteLine::Original => note,
                    $fns::NoteLine::ShortBlur => t("noteBlurry", &[]),
                    $fns::NoteLine::Skip => continue,
                };
                lines.push(t("note", &[("note", encode(&note))]));
            }
            lines.join("\n")
        }

        fn $label(kind: usize) -> String {
            use $fns::LabelKind::*;
            match $fns::doc_kind_label(kinds!($fns)[kind]) {
                Pdf => "PDF".into(), Docx => "DOCX".into(), Xlsx => "XLSX".into(), Csv => "CSV".into(),
                Text => t("kindText", &[]), Image => t("kindImage", &[]), File => t("kindFile", &[]),
            }
        }

        fn $fail(reason: &str, key: &str) -> String {
            use $fns::FailKind::*;
            match $fns::fail_reason(reason) {
                OpenFailed => t("openFailed", &[]),
                FileChanged => t("fileChanged", &[]),
                Wire => local(key, reason),
            }
        }
    };
}
renderers!(hand, hand, hand_state, hand_title, hand_label, hand_fail);
renderers!(portt, portl, port_state, port_title, port_label, port_fail);

fn doc(s: &Doc) -> (String, String) {
    let h = state!(hand, s);
    let p = state!(portt, s);
    let borrowed = s.note_keys.as_deref();
    let n = s.notes.len();
    let hand = [
        hand_state(hand::doc_state_text(&h, n, borrowed), s),
        hand_state(hand::doc_chip_kind(&h, n, borrowed), s),
        hand_title(hand::title_facts(&h, &s.reason, s.missing.len(), s.ocr, s.units),
            hand::title_notes(h.kind, s.ocr, n, borrowed),
            || hand::confidence_round(s.confidence).to_string(), s),
    ];
    let port = [
        port_state(portl::doc_state_text(&p, n, &s.note_keys), s),
        port_state(portl::doc_chip_kind(&p, n, &s.note_keys), s),
        port_title(portl::title_facts(&p, &s.reason, s.missing.len(), s.ocr, s.units),
            portl::title_notes(kinds!(portl)[s.kind], s.ocr, n, &s.note_keys),
            || portl::confidence_round(s.confidence).to_string(), s),
    ];
    (hand.join("\n"), port.join("\n"))
}


fn cases() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = Fields(line.split_whitespace());
        let (hand, port) = match fields.next() {
            "doc" => doc(&Doc::read(&mut fields)),
            "label" => { let i = fields.n(); (hand_label(i), port_label(i)) }
            "fail" => {
                let reason = fields.text();
                let key = fields.text();
                (hand_fail(&reason, &key), port_fail(&reason, &key))
            }
            "col" => {
                let i = fields.n();
                let name = portl::col_name(i);
                (hand::col_name(i), std::str::from_utf8(@PORT_BYTES@).unwrap().to_owned())
            }
            other => panic!("unknown case {other}"),
        };
        assert!(fields.0.next().is_none());
        writeln!(out, "{}|{}", encode(&hand), encode(&port)).unwrap();
    }
}
fn measure(work: impl FnOnce()) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    CALLS.store(0, Relaxed);
    let start = Instant::now();
    work();
    let elapsed = start.elapsed().as_nanos();
    let calls = CALLS.load(Relaxed);
    let peak = PEAK.load(Relaxed) - baseline;
    println!("{elapsed} {calls} {peak}");
}


fn smoke_doc(i: usize) -> Doc {
    Doc {
        phase: i % 6, kind: (i / 6) % 8, pages: i % 31, blocks: 0, sheets: 0, lines: 0,
        blurry: usize::from(i % 19 == 0), done: i % 19, total: 19,
        unit: String::new(), unit_key: String::new(), ocr: false, units: 0, confidence: 0.0,
        reason: String::new(), reason_key: String::new(), missing: Vec::new(), missing_keys: None,
        notes: Vec::new(), note_keys: None,
    }
}

fn perf(lane: &str, cell: &str) {
    assert!(matches!(lane, "hand" | "pruv"));
    let hand = lane == "hand";
    match cell {
        "col_name" => measure(|| {
            let mut lengths = 0;
            for i in 0..100_000 {
                lengths += if hand { hand::col_name(black_box(i)).len() }
                    else { portl::col_name(black_box(i)).len() };
            }
            black_box(lengths);
        }),
        "doc_state_text" | "doc_chip_kind" => {
            let docs: Vec<_> = (0..48).map(smoke_doc).collect();
            let h: Vec<_> = docs.iter().map(|s| state!(hand, s)).collect();
            let p: Vec<_> = docs.iter().map(|s| state!(portt, s)).collect();
            let keys = vec![String::from("wireDocs.note.pdfBlurry")];
            let some_keys = Some(keys.clone());
            let no_keys: Option<Vec<String>> = None;
            let chip = cell == "doc_chip_kind";
            if hand {
                let entry = if chip { hand::doc_chip_kind } else { hand::doc_state_text };
                measure(|| for i in 0..100_000 {
                    let paired = (i / 6) % 3 == 0;
                    black_box(entry(black_box(&h[i % h.len()]), 1, paired.then_some(black_box(&keys[..]))));
                });
            } else {
                let entry = if chip { portl::doc_chip_kind } else { portl::doc_state_text };
                measure(|| for i in 0..100_000 {
                    let paired = (i / 6) % 3 == 0;
                    let notes = if paired { &some_keys } else { &no_keys };
                    black_box(entry(black_box(&p[i % p.len()]), 1, black_box(notes)));
                });
            }
        }
        "doc_kind_label" => {
            let h = kinds!(hand);
            let p = kinds!(portl);
            if hand {
                measure(|| for i in 0..2_000_000 {
                    black_box(hand::doc_kind_label(black_box(h[i % h.len()])));
                });
            } else {
                measure(|| for i in 0..2_000_000 {
                    black_box(portl::doc_kind_label(black_box(p[i % p.len()])));
                });
            }
        }
        "fail_reason" => {
            let reasons = ["", "changed", "한글🙂"];
            if hand {
                measure(|| for i in 0..2_000_000 {
                    black_box(hand::fail_reason(black_box(reasons[i % reasons.len()])));
                });
            } else {
                measure(|| for i in 0..2_000_000 {
                    black_box(portl::fail_reason(black_box(reasons[i % reasons.len()])));
                });
            }
        }
        "title_notes" => {
            let keys: Vec<String> = ["wireDocs.note.imageBlurry", "wireDocs.note.pdfBlurry", "", "wireDocs.note.other"]
                .iter().cycle().take(8).map(|s| s.to_string()).collect();
            let n = keys.len();
            let some_keys = Some(keys.clone());
            if hand {
                measure(|| for i in 0..100_000 {
                    black_box(hand::title_notes(black_box(hand::DocKind::Image), i % 2 == 0, n, Some(black_box(&keys[..]))));
                });
            } else {
                measure(|| for i in 0..100_000 {
                    black_box(portl::title_notes(black_box(portl::DocKind::Image), i % 2 == 0, n, black_box(&some_keys)));
                });
            }
        }
        _ => panic!("unknown cell {cell}"),
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_] => cases(),
        [_, mode, lane, cell] if mode == "perf" => perf(lane, cell),
        _ => panic!("expected perf <hand|pruv> <cell>"),
    }
}
