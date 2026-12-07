#![allow(dead_code)]
#[path = "@HAND@"] mod hand;
#[path = "@SOL@"] mod sol;
use std::io::{self, BufRead};
use std::str::{FromStr, SplitWhitespace};

#[cfg(llvm)]
use sol::{pruv_elements as elem, pruv_owned::PruvOwned as Buffer};
#[cfg(not(llvm))]
use sol as elem;

#[cfg(count_allocs)]
mod alloc_count {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    pub static CALLS: AtomicUsize = AtomicUsize::new(0);
    struct CountingAllocator;

    unsafe impl GlobalAlloc for CountingAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.alloc(layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.realloc(ptr, layout, size) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: CountingAllocator = CountingAllocator;
}

enum Input {
    Number(Vec<i64>),
    Omit(Vec<hand::Head>, Vec<i64>, bool),
    Range(Vec<hand::Span>, String),
    Extent(Option<i64>, Option<i64>, Option<i64>, usize, bool),
    Int(Option<i64>, i64),
    Text(String, i64),
    Strings(Vec<hand::StringSlot>, i64, i64),
    Hex(String),
    Loc(String, Option<i64>, Option<i64>, Option<i64>, Option<i64>, bool, bool),
    Excerpt(Vec<u16>, Option<i64>, Vec<i64>, Vec<hand::Window>),
    Label(hand::Loc),
    Source(String, String, String, String, String, String, Option<i64>, Option<i64>, bool, bool, bool),
    Skipped(Vec<hand::SkippedCandidate>),
    Trim(i64, i64, i64, i64, bool, bool, bool, bool),
    Budget(Option<i64>, Option<bool>, bool),
    Evidence(Vec<hand::SourceCandidate>, Vec<hand::RefCandidate>, Vec<hand::RefCandidate>, Vec<String>, i64, i64),
}

fn next<T: FromStr>(words: &mut SplitWhitespace) -> T where T::Err: std::fmt::Debug {
    words.next().unwrap().parse().unwrap()
}

fn option(words: &mut SplitWhitespace) -> Option<i64> {
    let word = words.next().unwrap();
    (word != "_").then(|| word.parse().unwrap())
}

fn decode(word: &str) -> String {
    if word == "_" { return String::new(); }
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn encode(s: &str) -> String {
    use std::fmt::Write;
    if s.is_empty() { return "_".into(); }
    let mut out = String::new();
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn parse_loc(w: &mut SplitWhitespace) -> hand::Loc {
    match w.next().unwrap() {
                    "page" => hand::Loc::Page { page: next(w) },
                    "block" => hand::Loc::Block { from: next(w), to: next(w) },
                    "lines" => hand::Loc::Lines { from: next(w), to: next(w) },
                    "cells" => hand::Loc::Cells { sheet: decode(w.next().unwrap()), range: decode(w.next().unwrap()) },
                    "image" => hand::Loc::Image,
                    _ => unreachable!(),
    }
}

fn parse(line: &str) -> Input {
    let mut w = line.split_whitespace();
    match w.next().unwrap() {
        "number" => Input::Number(w.map(|s| s.parse().unwrap()).collect()),
        op @ ("omit" | "cells") => {
            let heads = (0..next::<usize>(&mut w)).map(|_| {
                let n = next(&mut w);
                let loc = parse_loc(&mut w);
                hand::Head { n, loc }
            }).collect();
            Input::Omit(heads, w.map(|s| s.parse().unwrap()).collect(), op == "cells")
        }
        "range" => {
            let sep = decode(w.next().unwrap());
            let spans = (0..next::<usize>(&mut w)).map(|_| hand::Span { from: next(&mut w), to: next(&mut w) }).collect();
            Input::Range(spans, sep)
        }
        "extent" => Input::Extent(option(&mut w), option(&mut w), option(&mut w), next(&mut w), next::<u8>(&mut w) != 0),
        "int" => Input::Int(option(&mut w), next(&mut w)),
        "strings" => {
            let max = next(&mut w);
            let each = next(&mut w);
            let slots = (0..next::<usize>(&mut w)).map(|_| hand::StringSlot {
                index: next(&mut w), text: decode(w.next().unwrap()),
            }).collect();
            Input::Strings(slots, max, each)
        }
        "text" => Input::Text(decode(w.next().unwrap()), next(&mut w)),
        "hex" => Input::Hex(decode(w.next().unwrap())),
        "loc" => Input::Loc(next(&mut w), option(&mut w), option(&mut w), option(&mut w),
                           option(&mut w), next::<u8>(&mut w) != 0, next::<u8>(&mut w) != 0),
        "label" => Input::Label(parse_loc(&mut w)),
        "source" => Input::Source(decode(w.next().unwrap()), next(&mut w), next(&mut w), next(&mut w),
            decode(w.next().unwrap()), decode(w.next().unwrap()), option(&mut w), option(&mut w),
            next::<u8>(&mut w) != 0, next::<u8>(&mut w) != 0, next::<u8>(&mut w) != 0),
        "skipped" => Input::Skipped((0..next::<usize>(&mut w)).map(|_| hand::SkippedCandidate {
            name: decode(w.next().unwrap()), reason: decode(w.next().unwrap()),
            origin: match w.next().unwrap() {
                "request" => hand::Origin::Request,
                "project" => hand::Origin::Project,
                _ => hand::Origin::Unknown,
            },
        }).collect()),
        "trim" => Input::Trim(next(&mut w), next(&mut w), next(&mut w), next(&mut w),
                              next::<u8>(&mut w) != 0, next::<u8>(&mut w) != 0,
                              next::<u8>(&mut w) != 0, next::<u8>(&mut w) != 0),
        "budget" => Input::Budget(option(&mut w), option(&mut w).map(|b| b != 0), next::<u8>(&mut w) != 0),
        "evidence" => {
            let sources = (0..next::<usize>(&mut w)).map(|_| hand::SourceCandidate {
                number: option(&mut w), valid_fields: next::<u8>(&mut w) != 0,
            }).collect();
            let items = refs(&mut w);
            let cited = refs(&mut w);
            let unknown = (0..next::<usize>(&mut w)).map(|_| decode(w.next().unwrap())).collect();
            Input::Evidence(sources, items, cited, unknown, next(&mut w), next(&mut w))
        }
        "excerpt" => {
            let chunk = (0..next::<usize>(&mut w)).map(|_| next(&mut w)).collect();
            let line = option(&mut w);
            let wanted = (0..next::<usize>(&mut w)).map(|_| next(&mut w)).collect();
            let windows = (0..next::<usize>(&mut w)).map(|_| hand::Window {
                offset: next(&mut w),
                words: (0..next::<usize>(&mut w)).map(|_| next(&mut w)).collect(),
            }).collect();
            Input::Excerpt(chunk, line, wanted, windows)
        }
        _ => unreachable!(),
    }
}

fn refs(w: &mut SplitWhitespace) -> Vec<hand::RefCandidate> {
    (0..next::<usize>(w)).map(|_| hand::RefCandidate {
        source: option(w), chunk: option(w), valid_fields: next::<u8>(w) != 0,
        scope: match w.next().unwrap() {
            "prior" => hand::CiteScope::Prior,
            "invalid" => hand::CiteScope::Invalid,
            _ => hand::CiteScope::Current,
        },
    }).collect()
}

#[cfg(llvm)]
fn port_option(value: Option<i64>) -> elem::PruvOption<i64> {
    match value { Some(n) => elem::PruvOption::Some(n), None => elem::PruvOption::None }
}
#[cfg(not(llvm))]
fn port_option(value: Option<i64>) -> Option<i64> { value }

fn port_refs(rows: &[hand::RefCandidate]) -> RowBuffer<elem::RefCandidate> {
    collect_rows(rows.iter().map(|row| elem::RefCandidate {
        source: port_option(row.source), chunk: port_option(row.chunk), valid_fields: row.valid_fields,
        scope: match row.scope {
            hand::CiteScope::Current => elem::CiteScope::Current,
            hand::CiteScope::Prior => elem::CiteScope::Prior,
            hand::CiteScope::Invalid => elem::CiteScope::Invalid,
        },
    }))
}

#[cfg(llvm)]
type RowBuffer<T> = Buffer<T>;
#[cfg(not(llvm))]
type RowBuffer<T> = Vec<T>;

#[cfg(llvm)]
fn collect_rows<T: sol::pruv_owned::PruvElement>(rows: impl ExactSizeIterator<Item = T>) -> RowBuffer<T> {
    let mut result = Buffer::with_capacity(rows.len());
    for row in rows { result.push(row); }
    result
}
#[cfg(not(llvm))]
fn collect_rows<T>(rows: impl ExactSizeIterator<Item = T>) -> RowBuffer<T> {
    rows.collect()
}

fn spans(pairs: impl Iterator<Item = (i64, i64)>) -> String {
    pairs.map(|(a, b)| format!("{a}:{b}")).collect::<Vec<_>>().join(",")
}

fn part_kind(name: &str) -> &str {
    match name { "Page" => "page", "PartialPage" => "partialPage", "Block" => "block", "Lines" => "lines", _ => unreachable!() }
}

fn extent<T: std::fmt::Debug>(value: T) -> String {
    format!("{value:?}").replace('(', ":").replace(')', "")
}

fn cell_summary<'a>(cells: impl Iterator<Item = &'a str>, more: impl std::fmt::Display) -> String {
    format!("{}:{}", encode(&cells.collect::<Vec<_>>().join(", ")), more)
}
#[cfg(llvm)]
fn slot_str(s: &Buffer<u8>) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }
#[cfg(not(llvm))]
fn slot_str(s: &str) -> &str { s }

#[cfg(llvm)]
fn slot_buffer(s: &str) -> Buffer<u8> { Buffer::from_str(s) }
#[cfg(not(llvm))]
fn slot_buffer(s: &str) -> String { s.to_owned() }

#[cfg(llvm)]
fn buffer<T: Copy>(values: &[T]) -> Buffer<T> { Buffer::from_slice(values) }

#[cfg(not(llvm))]
fn buffer<T: Copy>(values: &[T]) -> Vec<T> { values.to_vec() }

#[cfg(llvm)]
fn heads(values: &[hand::Head]) -> Buffer<elem::Head> {
    let mut out = Buffer::with_capacity(values.len());
    for value in values { out.push(head(value)); }
    out
}

#[cfg(not(llvm))]
fn heads(values: &[hand::Head]) -> Vec<elem::Head> { values.iter().map(head).collect() }

fn head(value: &hand::Head) -> elem::Head {
    elem::Head { n: value.n, loc: port_loc(&value.loc) }
}

fn port_loc(loc: &hand::Loc) -> elem::Loc {
    match loc {
        hand::Loc::Page { page } => elem::Loc::Page(*page),
        hand::Loc::Block { from, to } => elem::Loc::Block(*from, *to),
        hand::Loc::Lines { from, to } => elem::Loc::Lines(*from, *to),
        hand::Loc::Cells { sheet, range } => {
            #[cfg(llvm)] { elem::Loc::Cells(Buffer::from_str(sheet), Buffer::from_str(range)) }
            #[cfg(not(llvm))] { elem::Loc::Cells(sheet.clone(), range.clone()) }
        }
        hand::Loc::Image => elem::Loc::Image,
    }
}

fn loc_text<T: std::fmt::Debug>(value: Option<T>) -> String {
    value.map_or_else(|| "_".into(), |v| format!("{v:?}").replace(", ", ":").replace("(", ":").replace(")", ""))
}

macro_rules! loc_kind {
    ($module:ident, $kind:expr) => {
        match $kind {
            "page" => $module::LocKind::Page, "block" => $module::LocKind::Block,
            "lines" => $module::LocKind::Lines, "cells" => $module::LocKind::Cells,
            "image" => $module::LocKind::Image, _ => $module::LocKind::Unknown,
        }
    };
}

macro_rules! source_enums {
    ($m:ident, $kind:expr, $origin:expr, $mode:expr) => {(
        match $kind {
            "pdf" => $m::DocKind::Pdf, "docx" => $m::DocKind::Docx, "xlsx" => $m::DocKind::Xlsx,
            "csv" => $m::DocKind::Csv, "text" => $m::DocKind::Text, "image" => $m::DocKind::Image,
            "unknown" => $m::DocKind::Unknown, _ => $m::DocKind::Invalid,
        },
        match $origin {
            "request" => $m::Origin::Request, "project" => $m::Origin::Project, _ => $m::Origin::Unknown,
        },
        match $mode {
            "full" => $m::SourceMode::Full, "search" => $m::SourceMode::Search, _ => $m::SourceMode::Invalid,
        },
    )};
}

macro_rules! label_text {
    ($m:ident, $value:expr, $cells:expr) => {
        match $value {
            $m::LocLabel::Page(n) => format!("page:{n}"),
            $m::LocLabel::Block(a, b) => format!("block:{a}:{b}"),
            $m::LocLabel::Lines(a, b) => format!("lines:{a}:{b}"),
            $m::LocLabel::Cells(s) => format!("cells:{}", $cells(&s)),
            $m::LocLabel::Image => "image".to_owned(),
        }
    };
}

fn evaluate(input: &Input, port: bool, calls: usize) -> (String, u128) {
    use std::hint::black_box;
    #[cfg(not(count_allocs))]
    use std::time::Instant;
    macro_rules! measure {
        ($call:expr, $render:expr) => {{
            #[cfg(not(count_allocs))]
            let (value, measurement) = {
                let now = Instant::now();
                for _ in 1..calls { black_box($call); }
                let value = black_box($call);
                (value, now.elapsed().as_nanos())
            };
            #[cfg(count_allocs)]
            let (value, measurement) = {
                use std::sync::atomic::Ordering::Relaxed;
                let _ = calls;
                let before = alloc_count::CALLS.load(Relaxed);
                let value = black_box($call);
                (value, (alloc_count::CALLS.load(Relaxed) - before) as u128)
            };
            (($render)(value), measurement)
        }};
    }
    match (input, port) {
        (Input::Number(v), false) => measure!(hand::number_ranges(black_box(v)), |r: Vec<hand::Span>| spans(r.iter().map(|s| (s.from, s.to)))),
        (Input::Number(v), true) => {
            let v = buffer(v);
            measure!(sol::number_ranges(black_box(&v)), |r: PortSpans| spans(r.as_slice().iter().map(|s| (s.from, s.to))))
        }
        (Input::Omit(h, v, false), false) => measure!(hand::omitted_parts(black_box(h), black_box(v)), |r: Vec<hand::Part>| r.iter().map(|p|
            format!("{}={}", part_kind(&format!("{:?}", p.kind)), spans(p.spans.iter().map(|s| (s.from, s.to)))))
            .collect::<Vec<_>>().join("|")),
        (Input::Omit(h, v, false), true) => {
            let h = heads(h);
            let v = buffer(v);
            measure!(sol::omitted_parts(black_box(&h), black_box(&v)), |r: PortParts| r.as_slice().iter().map(|p|
                format!("{}={}", match p.kind {
                    elem::PartKind::Page => "page", elem::PartKind::PartialPage => "partialPage",
                    elem::PartKind::Block => "block", elem::PartKind::Lines => "lines",
                }, spans(p.spans.as_slice().iter().map(|s| (s.from, s.to)))))
                .collect::<Vec<_>>().join("|"))
        }
        (Input::Omit(h, v, true), false) => measure!(hand::omitted_cells(black_box(h), black_box(v)), |r: hand::CellSummary| cell_summary(r.names.iter().map(String::as_str), r.more)),
        (Input::Omit(h, v, true), true) => {
            let h = heads(h);
            let v = buffer(v);
            measure!(sol::omitted_cells(black_box(&h), black_box(&v)), |r: elem::CellSummary| cell_summary(r.names.as_slice().iter().map(|v| slot_str(v)), r.more))
        }
        (Input::Range(v, sep), false) => measure!(hand::range_text(black_box(v), black_box(sep)), |r: String| encode(&r)),
        (Input::Range(v, sep), true) => {
            let v = buffer(&v.iter().map(|s| elem::Span { from: s.from, to: s.to }).collect::<Vec<_>>());
            measure!(sol::range_text(black_box(&v), black_box(sep)), port_text)
        }
        (Input::Extent(a, b, c, s, i), false) => measure!(hand::extent_of(black_box(*a), *b, *c, *s, *i), extent),
        (Input::Extent(a, b, c, s, i), true) => measure!(sol::extent_of(black_box(*a), *b, *c, *s as i64, *i), extent),
        (Input::Int(v, m), false) => measure!(hand::evidence_int(black_box(*v), *m), int_text),
        (Input::Int(v, m), true) => measure!(sol::evidence_int(black_box(*v), *m), int_text),
        (Input::Text(v, m), false) => measure!(hand::evidence_text(black_box(v), *m), |r: String| encode(&r)),
        (Input::Text(v, m), true) => measure!(sol::evidence_text(black_box(v), *m), port_text),
        (Input::Strings(v, max, each), false) => measure!(hand::evidence_strings(v, *max, *each),
            |r: Vec<hand::StringSlot>| r.iter().map(|v| format!("{}:{}", v.index, encode(&v.text)))
                .collect::<Vec<_>>().join("|")),
        (Input::Strings(v, max, each), true) => {
            let v = collect_rows(v.iter().map(|slot| elem::StringSlot {index: slot.index, text: slot_buffer(&slot.text)}));
            measure!(sol::evidence_strings(&v, *max, *each), |r: RowBuffer<elem::StringSlot>| r.as_slice().iter()
                .map(|v| format!("{}:{}", v.index, encode(slot_str(&v.text)))).collect::<Vec<_>>().join("|"))
        }
        (Input::Hex(v), false) => measure!(hand::hex64(black_box(v)), |r: bool| r.to_string()),
        (Input::Hex(v), true) => measure!(sol::hex64(black_box(v)), |r: bool| r.to_string()),
        (Input::Loc(k, a, b, c, d, sheet, range), false) => {
            let kind = || loc_kind!(hand, k.as_str());
            measure!(hand::normalize_loc(black_box(kind()), *a, *b, *c, *d, *sheet, *range), loc_text)
        }
        (Input::Loc(k, a, b, c, d, sheet, range), true) => {
            let kind = || loc_kind!(sol, k.as_str());
            measure!(sol::normalize_loc(black_box(kind()), *a, *b, *c, *d, *sheet, *range), loc_text)
        }
        (Input::Label(loc), false) => measure!(hand::loc_label(loc), |r| label_text!(hand, r, encode)),
        (Input::Label(loc), true) => {
            let loc = port_loc(loc);
            measure!(sol::loc_label(&loc), |r| label_text!(elem, r, |s| encode(slot_str(s))))
        }
        (Input::Source(name, kind, origin, mode, sv, v, included, total, attachment, project, source), false) => {
            let enums = || source_enums!(hand, kind.as_str(), origin.as_str(), mode.as_str());
            measure!({ let (kind, origin, mode) = enums(); hand::source_fields(name, kind, origin, mode, sv, v, *included, *total, *attachment, *project, *source) }, int_text)
        }
        (Input::Source(name, kind, origin, mode, sv, v, included, total, attachment, project, source), true) => {
            let enums = || source_enums!(sol, kind.as_str(), origin.as_str(), mode.as_str());
            measure!({ let (kind, origin, mode) = enums(); sol::source_fields(name, kind, origin, mode, sv, v, *included, *total, *attachment, *project, *source) }, int_text)
        }
        (Input::Skipped(rows), false) => measure!(hand::normalize_skipped(rows), |r: Vec<i64>| indices(&r)),
        (Input::Skipped(rows), true) => {
            let rows = collect_rows(rows.iter().map(|row| elem::SkippedCandidate {
                name: slot_buffer(&row.name), reason: slot_buffer(&row.reason),
                origin: match row.origin {
                    hand::Origin::Request => elem::Origin::Request,
                    hand::Origin::Project => elem::Origin::Project,
                    hand::Origin::Unknown => elem::Origin::Unknown,
                },
            }));
            measure!(sol::normalize_skipped(&rows), |r: RowBuffer<i64>| indices(r.as_slice()))
        }
        (Input::Trim(b, i, c, s, e, k, n, f), false) =>
            measure!(hand::trim_action(*b, *i, *c, *s, *e, *k, *n, *f), extent),
        (Input::Trim(b, i, c, s, e, k, n, f), true) =>
            measure!(sol::trim_action(*b, *i, *c, *s, *e, *k, *n, *f), extent),
        (Input::Budget(chars, known, note), false) =>
            measure!(hand::normalize_budget(*chars, *known, *note), int_text),
        (Input::Budget(chars, known, note), true) =>
            measure!(sol::normalize_budget(*chars, *known, *note), int_text),
        (Input::Evidence(s, i, c, unknown, id, cd), false) => {
            measure!(hand::normalize_evidence(s, i, c, unknown, *id, *cd), |out: Vec<hand::EvidencePick>| out.iter()
                .map(|row| format!("{row:?}").replace("(", ":").replace(")", "")).collect::<Vec<_>>().join("|"))
        }
        (Input::Evidence(s, i, c, unknown, id, cd), true) => {
            let sources = collect_rows(s.iter().map(|row| elem::SourceCandidate {
                number: port_option(row.number),
                fields: if row.valid_fields { elem::SourceFields::Valid } else { elem::SourceFields::Invalid },
            }));
            let items = port_refs(i);
            let cited = port_refs(c);
            measure!(sol::normalize_evidence(&sources, &items, &cited, &unknown, *id, *cd), |out: RowBuffer<elem::EvidencePickRow>|
                out.as_slice().iter().map(|row| {
                    let name = match row.pick {
                        elem::EvidencePick::Source => "Source", elem::EvidencePick::Item => "Item",
                        elem::EvidencePick::Cite => "Cite", elem::EvidencePick::Unknown => "Unknown", elem::EvidencePick::ItemsDropped => "ItemsDropped",
                        elem::EvidencePick::CitedDropped => "CitedDropped",
                    };
                    format!("{name}:{}", row.value)
                }).collect::<Vec<_>>().join("|"))
        }
        (Input::Excerpt(chunk, line, wanted, windows), false) => {
            let offsets = hand::excerpt_offsets(chunk, !wanted.is_empty());
            let windows: Vec<_> = offsets.into_iter().map(|offset| {
                let source = excerpt_window(windows, offset);
                hand::Window { offset, words: source.words.clone() }
            }).collect();
            measure!(hand::pick_excerpt(wanted, &windows), |n: usize| excerpt_text(chunk, *line, n))
        }
        (Input::Excerpt(chunk, line, wanted, windows), true) => {
            let offsets = sol::excerpt_offsets(chunk, !wanted.is_empty());
            let wanted = buffer(wanted);
            let windows = collect_rows(offsets.as_slice().iter().map(|&offset| {
                let source = excerpt_window(windows, offset as usize);
                elem::Window { offset, words: buffer(&source.words) }
            }));
            measure!(sol::pick_excerpt(&wanted, &windows), |n: i64| excerpt_text(chunk, *line, n as usize))
        }

    }
}

#[cfg(llvm)]
type PortSpans = Buffer<elem::Span>;
#[cfg(llvm)]
type PortParts = Buffer<elem::Part>;
#[cfg(not(llvm))]
type PortSpans = Vec<elem::Span>;
#[cfg(not(llvm))]
type PortParts = Vec<elem::Part>;
#[cfg(llvm)]
fn port_text(r: Buffer<u8>) -> String { encode(std::str::from_utf8(r.as_slice()).unwrap()) }
#[cfg(not(llvm))]
fn port_text(r: String) -> String { encode(&r) }

fn excerpt_window(windows: &[hand::Window], offset: usize) -> &hand::Window {
    &windows[windows.binary_search_by_key(&offset, |w| w.offset).unwrap()]
}

fn excerpt_text(chunk: &[u16], line: Option<i64>, offset: usize) -> String {
    let excerpt = String::from_utf16_lossy(&chunk[offset..chunk.len().min(offset + 400)]);
    let offset_text = if offset == 0 { "_".into() } else { offset.to_string() };
    let line = if offset == 0 { None } else {
        line.map(|line| line + chunk[..offset].iter().filter(|&&unit| unit == 10).count() as i64)
            .filter(|&line| line != 0)
    };
    format!("{}:{}:{}", encode(&excerpt), offset_text, int_text(line))
}

fn indices(rows: &[i64]) -> String {
    rows.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn int_text(v: Option<i64>) -> String { v.map_or_else(|| "_".into(), |x| x.to_string()) }

fn main() {
    let mut args = std::env::args().skip(1);
    let port = args.next().as_deref() == Some("port");
    let perf = args.next().map(|n| n.parse().unwrap());
    for line in io::stdin().lock().lines() {
        let (answer, ns) = evaluate(&parse(&line.unwrap()), port, perf.unwrap_or(1));
        if perf.is_some() { println!("{ns}"); }
        println!("{answer}");
    }
}
