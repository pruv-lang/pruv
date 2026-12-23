//! Node-API bridge exposing verified Pruv functions to Node and Electron.
//!
//! JS strings are converted to UTF-8 by Node-API; lone surrogates become
//! U+FFFD. All byte limits below count UTF-8 bytes, not UTF-16 code units.
//!
//! Generated wrappers translate checked entry failures into JS exceptions.
//! Hand-written wrappers convert N-API values and map verified domain failures to JS errors.

use napi::bindgen_prelude::Utf16String;
use napi_derive::napi;

#[rustfmt::skip]
#[path = "../gen/number_ranges_gen.rs"]
#[allow(dead_code, clippy::all)]
mod number_ranges_gen;

#[rustfmt::skip]
#[path = "../gen/cut_cell_gen.rs"]
#[allow(dead_code, clippy::all)]
mod cut_cell_gen;

#[rustfmt::skip]
#[path = "../gen/sheet_range_gen.rs"]
#[allow(dead_code, clippy::all)]
mod sheet_range_gen;

#[rustfmt::skip]
#[path = "../gen/page_ranges_gen.rs"]
#[allow(dead_code, clippy::all)]
mod page_ranges_gen;

#[rustfmt::skip]
#[path = "../gen/grouped_number_gen.rs"]
#[allow(dead_code, clippy::all)]
mod grouped_number_gen;

#[rustfmt::skip]
#[path = "../gen/under_root_gen.rs"]
#[allow(dead_code, clippy::all)]
mod under_root_gen;

#[rustfmt::skip]
#[path = "../gen/cap_keep_gen.rs"]
#[allow(dead_code, clippy::all)]
mod cap_keep_gen;

#[rustfmt::skip]
#[path = "../gen/evict_stop_gen.rs"]
#[allow(dead_code, clippy::all)]
mod evict_stop_gen;

#[rustfmt::skip]
#[path = "../gen/index_terms_gen.rs"]
#[allow(dead_code, clippy::all)]
mod index_terms_gen;

#[rustfmt::skip]
#[path = "../gen/note_pairs_gen.rs"]
#[allow(dead_code, clippy::all)]
mod note_pairs_gen;

#[rustfmt::skip]
#[path = "../gen/cell_date_gen.rs"]
#[allow(dead_code, clippy::all)]
mod cell_date_gen;

#[rustfmt::skip]
#[path = "../gen/cell_str_gen.rs"]
#[allow(dead_code, clippy::all)]
mod cell_str_gen;

#[rustfmt::skip]
#[path = "../gen/cell_int_gen.rs"]
#[allow(dead_code, clippy::all)]
mod cell_int_gen;

#[rustfmt::skip]
#[path = "../gen/extract_version_gen.rs"]
#[allow(dead_code, clippy::all)]
mod extract_version_gen;

#[rustfmt::skip]
#[path = "../gen/chunk_page_gen.rs"]
#[allow(dead_code, clippy::all)]
mod chunk_page_gen;

#[rustfmt::skip]
#[path = "../gen/image_counts_gen.rs"]
#[allow(dead_code, clippy::all)]
mod image_counts_gen;

#[rustfmt::skip]
#[path = "../gen/text_lines_gen.rs"]
#[allow(dead_code, clippy::all)]
mod text_lines_gen;

#[rustfmt::skip]
#[path = "../gen/luhn_gen.rs"]
#[allow(dead_code, clippy::all)]
mod luhn_gen;

#[rustfmt::skip]
#[path = "../gen/chat_ref_gen.rs"]
#[allow(dead_code, clippy::all)]
mod chat_ref_gen;

#[rustfmt::skip]
#[path = "../gen/toml_string_gen.rs"]
#[allow(dead_code, clippy::all)]
mod toml_string_gen;

#[rustfmt::skip]
#[path = "../gen/strip_user_info_gen.rs"]
#[allow(dead_code, clippy::all)]
mod strip_user_info_gen;

#[rustfmt::skip]
#[path = "../gen/valid_thread_gen.rs"]
#[allow(dead_code, clippy::all)]
mod valid_thread_gen;

#[rustfmt::skip]
#[path = "../gen/clip_chars_gen.rs"]
#[allow(dead_code, clippy::all)]
mod clip_chars_gen;
#[rustfmt::skip]
#[path = "../gen/align_offset_gen.rs"]
#[allow(dead_code, clippy::all)]
mod align_offset_gen;
#[rustfmt::skip]
#[path = "../gen/stamp_gen.rs"]
#[allow(dead_code, clippy::all)]
mod stamp_gen;
#[rustfmt::skip]
#[path = "../gen/one_line_gen.rs"]
#[allow(dead_code, clippy::all)]
mod one_line_gen;

#[rustfmt::skip]
#[path = "../gen/doc_labels_gen.rs"]
#[allow(dead_code, clippy::all)]
mod doc_labels_gen;

#[rustfmt::skip]
#[path = "../gen/join_ranges_gen.rs"]
#[allow(dead_code, clippy::all)]
mod join_ranges_gen;

#[rustfmt::skip]
#[path = "../gen/kind_of_gen.rs"]
#[allow(dead_code, clippy::all)]
mod kind_of_gen;

#[rustfmt::skip]
#[path = "../gen/clip_sheet_gen.rs"]
#[allow(dead_code, clippy::all)]
mod clip_sheet_gen;

#[rustfmt::skip]
#[path = "../gen/clip_bytes_gen.rs"]
#[allow(dead_code, clippy::all)]
mod clip_bytes_gen;

#[rustfmt::skip]
#[path = "../gen/host_within_gen.rs"]
#[allow(dead_code, clippy::all)]
mod host_within_gen;

#[rustfmt::skip]
#[path = "../gen/version_at_least_gen.rs"]
#[allow(dead_code, clippy::all)]
mod version_at_least_gen;

#[rustfmt::skip]
#[path = "../gen/col_letters_gen.rs"]
#[allow(dead_code, clippy::all)]
mod col_letters_gen;

#[rustfmt::skip]
#[path = "../gen/term_plain_gen.rs"]
#[allow(dead_code, clippy::all)]
mod term_plain_gen;

#[rustfmt::skip]
#[path = "../gen/decode_bytes_gen.rs"]
#[allow(dead_code, clippy::all)]
mod decode_bytes_gen;

#[rustfmt::skip]
#[path = "../gen/zip_total_gen.rs"]
#[allow(dead_code, clippy::all)]
mod zip_total_gen;

#[rustfmt::skip]
#[path = "../gen/encode_png_gen.rs"]
#[allow(dead_code, clippy::all)]
mod encode_png_gen;

#[rustfmt::skip]
#[path = "../gen/split_text_gen.rs"]
#[allow(dead_code, clippy::all)]
mod split_text_gen;

#[rustfmt::skip]
#[path = "../gen/group_text_gen.rs"]
#[allow(dead_code, clippy::all)]
mod group_text_gen;

#[rustfmt::skip]
#[path = "../gen/image_shrink_gen.rs"]
#[allow(dead_code, clippy::all)]
mod image_shrink_gen;

#[rustfmt::skip]
#[path = "../gen/node_rules_gen.rs"]
#[allow(dead_code, clippy::all)]
mod rules;

// Every JS integer domain excludes i64::MIN. Non-round-tripping conversions map there
// so the entry predicate can reject them in argument order.
#[inline]
fn integer(v: f64) -> i64 {
    let n = v as i64;
    if n as f64 == v {
        n
    } else {
        i64::MIN
    }
}

fn integers(
    values: Vec<f64>,
    valid: impl Fn(i64) -> bool,
    error: &'static str,
) -> napi::Result<Vec<i64>> {
    values
        .into_iter()
        .map(|value| {
            let n = integer(value);
            if valid(n) {
                Ok(n)
            } else {
                Err(napi::Error::new(napi::Status::InvalidArg, error))
            }
        })
        .collect()
}

fn argument(
    func: &str,
    name: &str,
    v: f64,
    rule: fn(i64) -> (bool, i64, i64),
) -> napi::Result<i64> {
    let n = integer(v);
    let (valid, lo, hi) = rule(n);
    if valid {
        Ok(n)
    } else {
        Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("{func}: {name} must be an integer in {lo}..={hi}"),
        ))
    }
}

fn term_args(name: &str, state: f64, data: &str) -> napi::Result<i64> {
    if !rules::terminal_state(integer(state)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("{name}: state must be an integer in 0..=11"),
        ));
    }
    if !rules::input_size(data.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("{name}: data must be at most 1000000000000 UTF-8 bytes"),
        ));
    }
    Ok(state as i64)
}

/// Cleaned text of one chunk; feed the next chunk with `termState` of this one.
#[napi(js_name = "termPlain")]
pub fn term_plain(state: f64, data: String) -> napi::Result<String> {
    let st = term_args("termPlain", state, &data)?;
    Ok(term_plain_gen::term_plain(st, &data))
}

/// Streaming state after one chunk (0..=11).
#[napi(js_name = "termState")]
pub fn term_state(state: f64, data: String) -> napi::Result<i64> {
    let st = term_args("termState", state, &data)?;
    Ok(term_plain_gen::term_state(st, &data))
}

#[napi(js_name = "versionAtLeast")]
pub fn version_at_least(a: String, b: String) -> napi::Result<bool> {
    if !rules::short_text(a.len() as i64) || !rules::short_text(b.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "versionAtLeast: a and b must be at most 4096 UTF-8 bytes each",
        ));
    }
    Ok(version_at_least_gen::version_at_least(&a, &b))
}

#[napi(js_name = "colLetters")]
pub fn col_letters(col: f64) -> napi::Result<String> {
    if !rules::column(integer(col)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "colLetters: col must be an integer in 0..=1000000000000000",
        ));
    }
    Ok(col_letters_gen::col_letters(col as i64))
}

#[napi(js_name = "clipBytes")]
pub fn clip_bytes(text: String, max: i64) -> napi::Result<String> {
    if !rules::clip_size(max) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "clipBytes: max must be in 0..=1000000",
        ));
    }
    if !rules::clip_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "clipBytes: text must be at most 1000000 UTF-8 bytes",
        ));
    }
    Ok(clip_bytes_gen::clip_bytes(&text, max))
}

// Index = decode_tagged encoding tag: 0 UTF-8 BOM, 1 UTF-16LE BOM, 2 UTF-16BE BOM, 3 valid UTF-8, 4 EUC-KR.
const ENCODINGS: [&str; 5] = ["utf-8", "utf-16le", "utf-16be", "utf-8", "cp949"];

fn decode_input(name: &str, data: &[u8]) -> napi::Result<()> {
    if !rules::input_size(data.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("{name}: data must be at most 1000000000000 bytes"),
        ));
    }
    Ok(())
}

#[napi(object)]
pub struct Decoded {
    pub text: String,
    pub encoding: String,
}

/// decodeBytes: BOM, then strict UTF-8, else EUC-KR (WHATWG decoders via encoding_rs).
#[napi(js_name = "decodeBytes")]
pub fn decode_bytes(data: napi::bindgen_prelude::Uint8Array) -> napi::Result<Decoded> {
    decode_input("decodeBytes", &data)?;
    let (kind, text) = decode_bytes_gen::decode_tagged(&data);
    Ok(Decoded {
        text,
        encoding: ENCODINGS[kind as usize].to_string(),
    })
}

/// A NUL byte in the first 8 KiB.
#[napi(js_name = "looksBinary")]
pub fn looks_binary(data: napi::bindgen_prelude::Uint8Array) -> napi::Result<bool> {
    decode_input("looksBinary", &data)?;
    Ok(decode_bytes_gen::looks_binary(&data))
}

/// Downsampled PNG scanlines (filter byte 0 + samples per row) for encodePng.
#[napi(object)]
pub struct PngScanlines {
    pub width: f64,
    pub height: f64,
    pub raw: napi::bindgen_prelude::Buffer,
}

/// The pixel part of encodePng: null when no pixels are left after downsampling.
/// width, height >= 1 with width * height <= 2^40, kind 1..=3, maxPixels 1..=2^36 (integers).
#[napi(js_name = "pngScanlines")]
pub fn png_scanlines(
    data: napi::bindgen_prelude::Uint8Array,
    width: f64,
    height: f64,
    kind: f64,
    max_pixels: f64,
) -> napi::Result<Option<PngScanlines>> {
    let w = argument("pngScanlines", "width", width, rules::positive_limit_bounds)?;
    let h = argument(
        "pngScanlines",
        "height",
        height,
        rules::positive_limit_bounds,
    )?;
    if !rules::png_area(w, h) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "pngScanlines: width * height must be at most 1099511627776",
        ));
    }
    let k = argument("pngScanlines", "kind", kind, rules::png_kind_bounds)?;
    let mx = argument(
        "pngScanlines",
        "maxPixels",
        max_pixels,
        rules::pixel_limit_bounds,
    )?;
    let (width, height, raw) = encode_png_gen::png_scanlines_sized(&data, w, h, k, mx);
    if raw.is_empty() {
        return Ok(None);
    }
    Ok(Some(PngScanlines {
        width: width as f64,
        height: height as f64,
        raw: raw.into(),
    }))
}

/// splitText: pieces of at most `max` UTF-16 code units, cut at the last newline, else the last
/// space, at or after max / 2, else at max (never inside a surrogate pair), each trimmed of JS
/// whitespace. The text crosses as its UTF-16 code units (one copy, no UTF-8 transcoding); Pruv returns
/// the unit ranges [start0, end0, ...] and index.mjs slices the string with them. `max` is an integer
/// in 2..=2^40.
#[napi(js_name = "splitTextBounds")]
pub fn split_text_bounds(text: Utf16String, max: f64) -> napi::Result<Vec<f64>> {
    if !rules::split_limit(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "splitText: max must be an integer in 2..=1099511627776",
        ));
    }
    if !rules::split_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "splitText: text must be at most 500000000000 UTF-16 units",
        ));
    }
    Ok(split_text_gen::split_bounds(&text, max as i64)
        .into_iter()
        .map(|x| x as f64)
        .collect())
}

#[napi(object)]
pub struct GroupPiece {
    /// Index (0-based) of the first and last item in the piece.
    pub from: f64,
    pub to: f64,
    pub text: String,
}

/// groupNumbered: gather items from the top into pieces of at
/// most `max` UTF-16 units (each item counts its length + 1), an item longer than `max` split alone by
/// splitText. Pruv returns item indexes and byte ranges into the items joined with '\n'.
#[napi(js_name = "groupTexts")]
pub fn group_texts(texts: Vec<String>, max: f64) -> napi::Result<Vec<GroupPiece>> {
    if !rules::split_limit(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "groupTexts: max must be an integer in 2..=1099511627776",
        ));
    }
    let mut ends = vec![0; texts.len()];
    let joined = rules::group_input(&texts, &mut ends).ok_or_else(|| {
        napi::Error::new(
            napi::Status::InvalidArg,
            "groupTexts: texts joined with newlines must be at most 250000000000 UTF-8 bytes",
        )
    })?;
    let r = group_text_gen::group_bounds(&joined, &ends, max as i64);
    let groups = rules::render_groups(&joined, &r).ok_or_else(|| {
        napi::Error::new(
            napi::Status::GenericFailure,
            "groupTexts: malformed item ends",
        )
    })?;
    Ok(groups
        .into_iter()
        .map(|p| GroupPiece {
            from: p.first as f64,
            to: p.last as f64,
            text: p.text,
        })
        .collect())
}

/// readOrientation: the EXIF orientation (1..=8) from the first APP1 Exif segment of a JPEG,
/// 1 when there is none or it is malformed. At most 2^40 bytes.
#[napi(js_name = "jpegOrientation")]
pub fn jpeg_orientation(bytes: napi::bindgen_prelude::Uint8Array) -> napi::Result<i64> {
    if !rules::buffer_size(bytes.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "jpegOrientation: data must be at most 1099511627776 bytes",
        ));
    }
    Ok(image_shrink_gen::jpeg_orientation(&bytes))
}

/// Upright, shrunk RGBA pixels (alpha 255).
#[napi(object)]
pub struct ShrunkPixels {
    pub width: f64,
    pub height: f64,
    pub data: napi::bindgen_prelude::Buffer,
}

/// The pixel part of shrinkJpeg between jpeg-js decode and encode: long side cut to 2000 by box
/// averaging, then the EXIF orientation applied. null when nothing changes (long side at most
/// 2000 and orientation 1). width, height 1..=65535 (every JPEG), orientation 1..=8, data 4 * w * h bytes.
#[napi(js_name = "shrinkPixels")]
pub fn shrink_pixels(
    data: napi::bindgen_prelude::Uint8Array,
    width: f64,
    height: f64,
    orientation: f64,
) -> napi::Result<Option<ShrunkPixels>> {
    let w = argument("shrinkPixels", "width", width, rules::image_side_bounds)?;
    let h = argument("shrinkPixels", "height", height, rules::image_side_bounds)?;
    let o = argument(
        "shrinkPixels",
        "orientation",
        orientation,
        rules::orientation_bounds,
    )?;
    if !rules::rgba(data.len() as i64, w, h) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "shrinkPixels: data must be 4 * width * height bytes",
        ));
    }
    let (sw, sh, out) = image_shrink_gen::shrink_pixels_sized(&data, w, h, o);
    if out.is_empty() {
        return Ok(None);
    }
    Ok(Some(ShrunkPixels {
        width: sw as f64,
        height: sh as f64,
        data: out.into(),
    }))
}

/// numberRanges: "3-5, 8", cut at a range boundary with ", …" past 400 characters.
#[napi(js_name = "numberRanges")]
pub fn number_ranges(numbers: Vec<f64>) -> napi::Result<String> {
    let v = integers(
        numbers,
        rules::decimal,
        "numberRanges: numbers must be integers in -1000000000000000..=1000000000000000",
    )?;
    Ok(number_ranges_gen::number_ranges(&v))
}

/// joinRangeParts: the parts joined with ", "; past 400 UTF-16 units cut at a part boundary and
/// followed by ", …". Pruv gets the concatenated parts and the byte end of every part. A lone surrogate
/// reaches Pruv as U+FFFD (one unit either way, so the length rule is unchanged).
#[napi(js_name = "joinRangeParts")]
pub fn join_range_parts(parts: Vec<String>) -> napi::Result<String> {
    let mut ends = vec![0; parts.len()];
    let text = rules::range_input(&parts, &mut ends).ok_or_else(|| {
        napi::Error::new(
            napi::Status::InvalidArg,
            "joinRangeParts: parts must be at most 1000000000000 UTF-8 bytes in total",
        )
    })?;
    Ok(join_ranges_gen::join_ranges(&text, &ends))
}

/// The cell cut of a sheet preview: a text longer than 200 UTF-16 units becomes its first 200 units and
/// "…". When unit 200 is the first half of a surrogate pair the result has U+FFFD there
/// (a lone high surrogate is U+FFFD once encoded as UTF-8). A lone surrogate in the input reaches Pruv as
/// U+FFFD (one unit either way).
#[napi(js_name = "cutCell")]
pub fn cut_cell(text: String) -> napi::Result<String> {
    if !rules::input_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "cutCell: text must be at most 1000000000000 UTF-8 bytes",
        ));
    }
    Ok(cut_cell_gen::cut_cell(&text))
}

/// The window arithmetic of a sheet preview: [row, col, rowCount, colCount] for a sheet of
/// totalRows x totalCols and the request fields row, col, rows, cols (undefined or null takes the
/// default: 1, 1, 200, 50). The window is proved inside the sheet and the counts within 0..=500 / 0..=100.
#[napi(js_name = "sheetRange")]
pub fn sheet_range(
    total_rows: f64,
    total_cols: f64,
    row: Option<f64>,
    col: Option<f64>,
    rows: Option<f64>,
    cols: Option<f64>,
) -> napi::Result<Vec<f64>> {
    let tr = argument(
        "sheetRange",
        "totalRows",
        total_rows,
        rules::input_size_bounds,
    )?;
    let tc = argument(
        "sheetRange",
        "totalCols",
        total_cols,
        rules::input_size_bounds,
    )?;
    let mut given = 0i64;
    let mut v = [0i64; 4];
    for (k, (name, f)) in [("row", row), ("col", col), ("rows", rows), ("cols", cols)]
        .into_iter()
        .enumerate()
    {
        if let Some(x) = f {
            v[k] = argument("sheetRange", name, x, rules::safe_integer_bounds)?;
            given |= 1 << k;
        }
    }
    let r = sheet_range_gen::sheet_range(tr, tc, v[0], v[1], v[2], v[3], given);
    Ok(r.iter().map(|&x| x as f64).collect())
}

/// rangeText: page numbers as "3~5쪽, 8쪽", no length cap.
#[napi(js_name = "pageRanges")]
pub fn page_ranges(pages: Vec<f64>) -> napi::Result<String> {
    if !rules::entry_count(pages.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "pageRanges: at most 10000000 pages",
        ));
    }
    let v = integers(
        pages,
        rules::decimal,
        "pageRanges: pages must be integers in -1000000000000000..=1000000000000000",
    )?;
    Ok(page_ranges_gen::page_ranges(&v))
}

/// groupedNumber: an integer as toLocaleString('en-US'), e.g. "1,000,000".
#[napi(js_name = "groupedNumber")]
pub fn grouped_number(value: f64) -> napi::Result<String> {
    // -0 is refused: toLocaleString gives "-0" there, which no i64 carries.
    if !rules::group_number(integer(value), value.is_sign_negative()) {
        return Err(napi::Error::new(napi::Status::InvalidArg,
            "groupedNumber: value must be an integer in -1000000000000000..=1000000000000000 (not -0)"));
    }
    Ok(grouped_number_gen::grouped_number(value as i64))
}

/// under: path equals root or starts with root plus this platform's
/// separator (root itself when it already ends with one).
#[napi(js_name = "under")]
pub fn under(path: String, root: String) -> napi::Result<bool> {
    if !rules::input_size(path.len() as i64) || !rules::input_size(root.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "under: path and root must be at most 1000000000000 UTF-8 bytes",
        ));
    }
    Ok(under_root_gen::under(
        &path,
        &root,
        std::path::MAIN_SEPARATOR as i64,
    ))
}

/// The cut of a character limit: how many chunks to keep when their character
/// counts are added from the front and the first chunk whose running total goes over max is dropped
/// with everything after it.
#[napi(js_name = "capKeep")]
pub fn cap_keep(lens: Vec<f64>, max: f64) -> napi::Result<i64> {
    if !rules::entry_count(lens.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "capKeep: at most 10000000 chunks",
        ));
    }
    if !rules::decimal(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "capKeep: max must be an integer in -1000000000000000..=1000000000000000",
        ));
    }
    let v = integers(
        lens,
        rules::small_count,
        "capKeep: lengths must be integers in 0..=1000000000",
    )?;
    Ok(cap_keep_gen::cap_keep(&v, max as i64))
}

/// The choice an eviction makes: over the stored versions oldest first, the index
/// where the walk stops because the total left is within the limit. free[k] is bytes[k] for a deletable
/// version and 0 for a pinned one or the one to keep; the caller deletes the deletable versions before the index.
#[napi(js_name = "evictStop")]
pub fn evict_stop(bytes: Vec<f64>, free: Vec<f64>, limit: f64) -> napi::Result<i64> {
    let bad = |m: &str| {
        Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("evictStop: {m}"),
        ))
    };
    if !rules::entry_count(bytes.len() as i64) {
        return bad("at most 10000000 versions");
    }
    if !rules::paired(free.len() as i64, bytes.len() as i64) {
        return bad("bytes and free must have the same length");
    }
    if !rules::decimal(integer(limit)) {
        return bad("limit must be an integer in -1000000000000000..=1000000000000000");
    }
    let mut b = Vec::with_capacity(bytes.len());
    let mut f = Vec::with_capacity(free.len());
    for (x, y) in bytes.into_iter().zip(free) {
        if !rules::small_count(integer(x)) {
            return bad("sizes must be integers in 0..=1000000000");
        }
        if !rules::can_free(x as i64, integer(y)) {
            return bad("each free entry must be 0 or the size");
        }
        b.push(x as i64);
        f.push(y as i64);
    }
    Ok(evict_stop_gen::evict_stop(&b, &f, limit as i64))
}

/// The integer part of a search index for one chunk: tok[k] is the id of token k
/// (0 <= id < vocab). The result is [m, id_1, count_1, ..., id_m, count_m], the distinct ids in order of first
/// appearance with their counts.
#[napi(js_name = "indexTerms")]
pub fn index_terms(tok: Vec<f64>, vocab: f64) -> napi::Result<Vec<f64>> {
    let bad = |m: &str| {
        Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("indexTerms: {m}"),
        ))
    };
    if !rules::entry_count(tok.len() as i64) {
        return bad("at most 10000000 tokens");
    }
    if !rules::vocabulary(integer(vocab)) {
        return bad("vocab must be an integer in 1..=10000000");
    }
    let t = integers(
        tok,
        |x| rules::token_id(x, vocab as i64),
        "indexTerms: ids must be integers in 0..vocab",
    )?;
    Ok(index_terms_gen::index_terms(&t, vocab as i64)
        .into_iter()
        .map(|x| x as f64)
        .collect())
}

/// The key list beside a draft list after a run of calls.
#[napi(js_name = "notePairs")]
pub fn note_pairs(n0: f64, has: f64, pre: Vec<f64>, keys: Vec<f64>) -> napi::Result<Vec<f64>> {
    let bad = |m: &str| {
        Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("notePairs: {m}"),
        ))
    };
    if !rules::entry_count(integer(n0)) {
        return bad("n0 must be an integer in 0..=10000000");
    }
    if !rules::flag(integer(has)) {
        return bad("has must be 0 or 1");
    }
    if !rules::entry_count(pre.len() as i64) || !rules::entry_count(keys.len() as i64) {
        return bad("at most 10000000 entries and 10000000 calls");
    }
    if !rules::initial_entries(has as i64, pre.len() as i64) {
        return bad("pre must be empty when has is 0");
    }
    let error = "notePairs: entries and keys must be integers in 0..=1000000000";
    let p = integers(pre, rules::small_count, error)?;
    let k = integers(keys, rules::small_count, error)?;
    Ok(note_pairs_gen::note_pairs(n0 as i64, has as i64, &p, &k)
        .into_iter()
        .map(|x| x as f64)
        .collect())
}

/// A spreadsheet date cell: "YYYY-MM-DD" in UTC, plus " HH:MM" when the
/// hour, minute or second is nonzero. ms is the Date's time value.
#[napi(js_name = "cellDate")]
pub fn cell_date(ms: f64) -> napi::Result<String> {
    if !rules::timestamp(integer(ms)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "cellDate: ms must be an integer in -8640000000000000..=8640000000000000",
        ));
    }
    Ok(cell_date_gen::cell_date(ms as i64))
}

/// A spreadsheet number cell on safe integers:
/// String(Number(n.toPrecision(15))), so a 16-digit integer is rounded to 15 significant digits (ties away
/// from zero). -0 gives "0".
#[napi(js_name = "cellInt")]
pub fn cell_int_text(n: f64) -> napi::Result<String> {
    if !rules::safe_integer(integer(n)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "cellInt: n must be an integer in -9007199254740991..=9007199254740991",
        ));
    }
    Ok(cell_int_gen::cell_int(n as i64))
}

/// sha256 on a string: SHA-256 of its UTF-8 bytes as 64 lowercase hex
/// digits. A lone surrogate in the input reaches Pruv as U+FFFD.
#[napi(js_name = "sha256Hex")]
pub fn sha256_hex(text: String) -> napi::Result<String> {
    if !rules::hash_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "sha256Hex: text must be at most 536870912 UTF-8 bytes",
        ));
    }
    Ok(extract_version_gen::sha256_hex(&text))
}

/// extractVersionOf: SHA-256 hex of
/// `${sourceVersion}\n${kind}\n${variant}\n${EXTRACTOR_VERSION}`; variant left out (or null) is ''.
#[napi(js_name = "extractVersionOf")]
pub fn extract_version_of(
    source_version: String,
    kind: String,
    variant: Option<String>,
) -> napi::Result<String> {
    let variant = variant.unwrap_or_default();
    if !rules::version_part(source_version.len() as i64)
        || !rules::version_part(kind.len() as i64)
        || !rules::version_part(variant.len() as i64)
    {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "extractVersionOf: each part must be at most 134217728 UTF-8 bytes",
        ));
    }
    Ok(extract_version_gen::extract_version_of(
        &source_version,
        &kind,
        &variant,
    ))
}

/// chunkPage without the draft objects: the splitText pieces of one PDF
/// page. The text crosses as UTF-16 units; Pruv returns [page, start, end] records (unit ranges) and
/// proves each carries `page`; index.mjs slices the string. `page` is a safe integer, `max` an integer
/// in 2..=2^40, text at most 3e11 UTF-16 units.
#[napi(js_name = "chunkPageBounds")]
pub fn chunk_page_bounds(page: f64, text: Utf16String, max: f64) -> napi::Result<Vec<f64>> {
    if !rules::safe_integer(integer(page)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "chunkPage: page must be an integer in -9007199254740991..=9007199254740991",
        ));
    }
    if !rules::split_limit(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "chunkPage: max must be an integer in 2..=1099511627776",
        ));
    }
    if !rules::page_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "chunkPage: text must be at most 300000000000 UTF-16 units",
        ));
    }
    Ok(chunk_page_gen::chunk_page(page as i64, &text, max as i64)
        .into_iter()
        .map(|x| x as f64)
        .collect())
}

/// chunkImage without the draft objects: the splitText pieces of one
/// OCR image text, as unit ranges like splitTextBounds. `max` is an integer in 2..=2^40, text at most
/// 5e11 UTF-16 units.
#[napi(js_name = "chunkImageBounds")]
pub fn chunk_image_bounds(text: Utf16String, max: f64) -> napi::Result<Vec<f64>> {
    if !rules::split_limit(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "chunkImage: max must be an integer in 2..=1099511627776",
        ));
    }
    if !rules::split_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "chunkImage: text must be at most 500000000000 UTF-16 units",
        ));
    }
    Ok(chunk_page_gen::chunk_image(&text, max as i64)
        .into_iter()
        .map(|x| x as f64)
        .collect())
}

/// csvName: the file name after the last '/' or '\', without its extension; "표" if nothing is left.
#[napi(js_name = "csvName")]
pub fn csv_name(name: String) -> String {
    doc_labels_gen::csv_name(&name)
}

fn count_max(name: &str, max: f64) -> napi::Result<i64> {
    if !rules::small_count(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("{name}: max must be an integer in 0..=1000000000"),
        ));
    }
    Ok(max as i64)
}

/// The list text: the first max items as "3 (2), 5 (1)".
#[napi(js_name = "countListText")]
pub fn count_list_text(pages: Vec<f64>, counts: Vec<f64>, max: f64) -> napi::Result<String> {
    if !rules::paired(pages.len() as i64, counts.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "countListText: pages and counts must have the same length",
        ));
    }
    let max = count_max("countListText", max)?;
    let error =
        "countListText: pages and counts must be integers in -1000000000000000..=1000000000000000";
    let p = integers(pages, rules::decimal, error)?;
    let c = integers(counts, rules::decimal, error)?;
    Ok(doc_labels_gen::count_list(&p, &c, max))
}

/// The number of items left out: max(0, n - max) for n items.
#[napi(js_name = "countListMore")]
pub fn count_list_more(n: f64, max: f64) -> napi::Result<f64> {
    if !rules::input_size(integer(n)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "countListMore: n must be an integer in 0..=1000000000000",
        ));
    }
    let max = count_max("countListMore", max)?;
    Ok(doc_labels_gen::count_list_more(n as i64, max) as f64)
}

/// The first 20 items as "3쪽 2개, 5쪽 1개" and
/// " 외 N쪽" for the items past 20.
#[napi(js_name = "imageCountText")]
pub fn image_count_text(pages: Vec<f64>, counts: Vec<f64>) -> napi::Result<String> {
    if !rules::paired(pages.len() as i64, counts.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "imageCountText: pages and counts must have the same length",
        ));
    }
    let error =
        "imageCountText: pages and counts must be integers in -1000000000000000..=1000000000000000";
    let p = integers(pages, rules::decimal, error)?;
    let c = integers(counts, rules::decimal, error)?;
    Ok(image_counts_gen::image_counts(&p, &c))
}

/// tomlString: a TOML basic string, `"` and `\` escaped with `\` and
/// U+0000..U+001F, U+007F, U+2028, U+2029 written as `\u` with four lowercase hex digits.
#[napi(js_name = "tomlString")]
pub fn toml_string(value: String) -> napi::Result<String> {
    if !rules::text_size(value.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "tomlString: value must be at most 100000000000 UTF-8 bytes",
        ));
    }
    Ok(toml_string_gen::toml_string(&value))
}

/// stripUserInfo: drops the user info of URLs, i.e. what
/// `/\b([a-z][a-z0-9+.-]*:\/\/)[^\s/]*@/gi` matches after the scheme and `://`.
#[napi(js_name = "stripUserInfo")]
pub fn strip_user_info(text: String) -> napi::Result<String> {
    if !rules::text_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "stripUserInfo: text must be at most 100000000000 UTF-8 bytes",
        ));
    }
    Ok(strip_user_info_gen::strip_user_info(&text))
}

/// validThread: whether the text has the conversation number
/// shape `/^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$/` that may be used as a file name.
#[napi(js_name = "validThread")]
pub fn valid_thread(text: String) -> napi::Result<bool> {
    if !rules::text_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "validThread: text must be at most 100000000000 UTF-8 bytes",
        ));
    }
    Ok(valid_thread_gen::valid_thread(&text))
}

/// clipChars: the text cut to at most `chars` UTF-16 units,
/// one unit shorter when the cut would split a surrogate pair.
#[napi(js_name = "clipChars")]
pub fn clip_chars(text: String, chars: f64) -> napi::Result<String> {
    if !rules::text_size(integer(chars)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "clipChars: chars must be an integer in 0..=100000000000",
        ));
    }
    if !rules::text_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "clipChars: text must be at most 100000000000 UTF-8 bytes",
        ));
    }
    Ok(clip_chars_gen::clip_chars(&text, chars as i64))
}

/// alignOffset: a UTF-16 offset moved back one unit when it sits
/// between the two halves of a surrogate pair.
#[napi(js_name = "alignOffset")]
pub fn align_offset(text: String, offset: f64) -> napi::Result<i64> {
    if !rules::text_size(integer(offset)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "alignOffset: offset must be an integer in 0..=100000000000",
        ));
    }
    if !rules::text_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "alignOffset: text must be at most 100000000000 UTF-8 bytes",
        ));
    }
    Ok(align_offset_gen::align_offset(&text, offset as i64))
}

/// oneLine: whitespace runs folded to one space, trimmed and cut
/// to at most `max` UTF-16 units, stopping before a surrogate pair the cut would split.
#[napi(js_name = "oneLine")]
pub fn one_line(text: String, max: f64) -> napi::Result<String> {
    if !rules::text_size(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "oneLine: max must be an integer in 0..=100000000000",
        ));
    }
    if !rules::text_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "oneLine: text must be at most 100000000000 UTF-8 bytes",
        ));
    }
    Ok(one_line_gen::one_line(&text, max as i64))
}

/// The blank 1560 x 920 RGBA board (dark grey).
#[napi(js_name = "clipSheetBackground")]
pub fn clip_sheet_background() -> napi::bindgen_prelude::Buffer {
    clip_sheet_gen::clip_sheet_background().into()
}

/// One cell of the clip sheet drawn onto a copy of `sheet`: the picture box-fitted to
/// out_w x out_h and centred in the 768 x 432 cell, the label strip and the number box.
/// sheet 5740800 bytes, index 0..=3, width/height 1..=65535, data 4 * width * height bytes,
/// out_w 1..=768, out_h 1..=432, label at most 1000000 and number at most 4096 UTF-8 bytes.
#[napi(js_name = "clipSheetCell")]
#[allow(clippy::too_many_arguments)]
pub fn clip_sheet_cell(
    sheet: napi::bindgen_prelude::Uint8Array,
    index: f64,
    data: napi::bindgen_prelude::Uint8Array,
    width: f64,
    height: f64,
    out_w: f64,
    out_h: f64,
    label: String,
    number: String,
) -> napi::Result<napi::bindgen_prelude::Buffer> {
    if !clip_sheet_gen::valid_sheet_size(sheet.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "clipSheetCell: sheet must be 5740800 bytes",
        ));
    }
    let i = argument("clipSheetCell", "index", index, rules::tile_bounds)?;
    let w = argument("clipSheetCell", "width", width, rules::image_side_bounds)?;
    let h = argument("clipSheetCell", "height", height, rules::image_side_bounds)?;
    let ow = argument("clipSheetCell", "out_w", out_w, rules::tile_width_bounds)?;
    let oh = argument("clipSheetCell", "out_h", out_h, rules::tile_height_bounds)?;
    if !rules::rgba(data.len() as i64, w, h) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "clipSheetCell: data must be 4 * width * height bytes",
        ));
    }
    if !rules::clip_size(label.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "clipSheetCell: label must be at most 1000000 UTF-8 bytes",
        ));
    }
    if !rules::short_text(number.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "clipSheetCell: number must be at most 4096 UTF-8 bytes",
        ));
    }
    // The public JS API promises a fresh board. Native callers can reuse theirs.
    let mut board = sheet.to_vec();
    clip_sheet_gen::clip_sheet_cell_into(&mut board, i, &data, w, h, ow, oh, &label, &number);
    Ok(board.into())
}

fn name_ok(func: &str, name: &str) -> napi::Result<()> {
    if !rules::input_size(name.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("{func}: name must be at most 1000000000000 UTF-8 bytes"),
        ));
    }
    Ok(())
}

/// kindOf as a code: 0 unknown, 1 pdf, 2 docx, 3 xlsx, 4 csv, 5 image, 6 text, 7 unsupported.
#[napi(js_name = "kindCode")]
pub fn kind_code(name: String) -> napi::Result<i64> {
    name_ok("kindCode", &name)?;
    Ok(kind_of_gen::kind_of(&name))
}

/// UTF-16 index where the extension text starts, or -1 when it is empty.
#[napi(js_name = "extensionAt")]
pub fn extension_at(name: String) -> napi::Result<i64> {
    name_ok("extensionAt", &name)?;
    Ok(kind_of_gen::extension_at(&name))
}

#[rustfmt::skip]
#[path = "../gen/row_pieces_gen.rs"]
#[allow(dead_code, clippy::all)]
mod row_pieces_gen;

#[napi(object)]
pub struct RowPiece {
    pub row: f64,
    /// First and last column (1-based) whose text is in the piece.
    pub col1: f64,
    pub col2: f64,
    pub text: String,
}

/// The pieces of one sheet row from the text of every cell: "행 {rowNo}: " followed by the
/// non-empty cells joined with " | ", a cell labelled "{letters}=" unless it continues the previous or
/// next column (column 1 is never labelled at the start of a piece), each piece at most `max` UTF-16
/// units of text after the head, a long cell split by splitText first. Pruv returns columns and byte
/// ranges into the joined text, then renders each row with its column labels.
#[napi(js_name = "rowTextPieces")]
pub fn row_text_pieces(texts: Vec<String>, row_no: f64, max: f64) -> napi::Result<Vec<RowPiece>> {
    if !rules::coordinate(integer(row_no)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "rowTextPieces: rowNo must be an integer in 1..=1000000000000000",
        ));
    }
    if !rules::positive_limit(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "rowTextPieces: max must be an integer in 1..=1099511627776",
        ));
    }
    let mut ends = vec![0; texts.len()];
    let joined =
        rules::row_input(&texts, &mut ends).ok_or_else(|| {
            napi::Error::new(napi::Status::InvalidArg,
            "rowTextPieces: texts joined with newlines must be at most 180000000000 UTF-8 bytes")
        })?;
    let row = row_no as i64;
    let r = row_pieces_gen::row_bounds(&joined, &ends, row, max as i64);
    if r.first() == Some(&-1) {
        return Err(napi::Error::new(
            napi::Status::GenericFailure,
            "rowTextPieces: malformed item ends",
        ));
    }
    let rows = sheet_chunks_gen::render_rows(&joined, &r, row).ok_or_else(|| {
        napi::Error::new(
            napi::Status::GenericFailure,
            "rowTextPieces: malformed item ends",
        )
    })?;
    Ok(rows
        .into_iter()
        .map(|p| RowPiece {
            row: row_no,
            col1: p.col1 as f64,
            col2: p.col2 as f64,
            text: p.text,
        })
        .collect())
}

#[rustfmt::skip]
#[path = "../gen/sheet_chunks_gen.rs"]
#[allow(dead_code, clippy::all)]
mod sheet_chunks_gen;

#[napi(object)]
pub struct SheetChunk {
    /// The A1 range of the chunk: "B3" for one cell, else "A1:C9".
    pub range: String,
    pub row1: f64,
    pub row2: f64,
    pub col1: f64,
    pub col2: f64,
    pub text: String,
}

fn cell_int(func: &str, name: &str, v: f64) -> napi::Result<i64> {
    if !rules::coordinate(integer(v)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            format!("{func}: {name} must be an integer in 1..=1000000000000000"),
        ));
    }
    Ok(v as i64)
}

/// The A1 range text: "B3" for one cell, else "A1:C9".
#[napi(js_name = "cellRange")]
pub fn cell_range(row1: f64, row2: f64, col1: f64, col2: f64) -> napi::Result<String> {
    let f = "cellRange";
    Ok(sheet_chunks_gen::range_of(
        cell_int(f, "row1", row1)?,
        cell_int(f, "row2", row2)?,
        cell_int(f, "col1", col1)?,
        cell_int(f, "col2", col2)?,
    ))
}

/// The chunk grouping of one sheet's row pieces (in order): a piece starts a new chunk when the
/// open chunk is nonempty and either "[시트: {name}]\n" plus the pieces joined with '\n' would pass `max`
/// UTF-16 units or the piece row is more than 50 rows after the last one. Pruv decides the groups, their
/// row and column bounds, the range text and the joined chunk text.
#[napi(js_name = "sheetChunks")]
pub fn sheet_chunks(
    name: String,
    pieces: Vec<RowPiece>,
    max: f64,
) -> napi::Result<Vec<SheetChunk>> {
    let f = "sheetChunks";
    if !rules::positive_limit(integer(max)) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "sheetChunks: max must be an integer in 1..=1099511627776",
        ));
    }
    let header = sheet_chunks_gen::sheet_header(&name);
    let header_len = rules::unit_count(&header) as i64;
    if !rules::buffer_size(header_len) || !rules::text_size(pieces.len() as i64) {
        return Err(napi::Error::new(napi::Status::InvalidArg,
            "sheetChunks: the header must be at most 1099511627776 UTF-16 units and the pieces at most 100000000000"));
    }
    let (mut rows, mut col1s, mut col2s, mut lens) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut texts = Vec::with_capacity(pieces.len());
    for p in pieces {
        rows.push(cell_int(f, "piece.row", p.row)?);
        col1s.push(cell_int(f, "piece.col1", p.col1)?);
        col2s.push(cell_int(f, "piece.col2", p.col2)?);
        lens.push(rules::unit_count(&p.text) as i64);
        texts.push(p.text);
    }
    let r = sheet_chunks_gen::sheet_groups(&rows, &col1s, &col2s, &lens, header_len, max as i64);
    let chunks = sheet_chunks_gen::render_chunks(&header, &texts, &r).ok_or_else(|| {
        napi::Error::new(
            napi::Status::GenericFailure,
            "sheetChunks: malformed pieces",
        )
    })?;
    Ok(chunks
        .into_iter()
        .map(|g| SheetChunk {
            range: g.label,
            row1: g.row1 as f64,
            row2: g.row2 as f64,
            col1: g.col1 as f64,
            col2: g.col2 as f64,
            text: g.text,
        })
        .collect())
}

#[rustfmt::skip]
#[path = "../gen/text_around_gen.rs"]
#[allow(dead_code, clippy::all)]
mod text_around_gen;

/// The Pruv around_plan record for the bytes of a whole file: [0, totalLines] when the
/// first shown line is past the end, else [1, totalLines, shown target, beforeStart, beforeEnd, targetStart,
/// targetEnd, afterStart, afterEnd, newlines before, truncated, target cut] (byte offsets into `data`).
#[napi(js_name = "textAroundPlan")]
pub fn text_around_plan(
    data: napi::bindgen_prelude::Uint8Array,
    line: f64,
    before: f64,
    after: f64,
    max_bytes: f64,
) -> napi::Result<Vec<f64>> {
    let f = "textAroundPlan";
    let line = argument(f, "line", line, rules::coordinate_bounds)?;
    let before = argument(f, "before", before, rules::column_bounds)?;
    let after = argument(f, "after", after, rules::column_bounds)?;
    let max_bytes = argument(f, "maxBytes", max_bytes, rules::buffer_size_bounds)?;
    if !rules::buffer_size(data.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "textAroundPlan: data must be at most 1099511627776 bytes",
        ));
    }
    let r = text_around_gen::around_plan(&data, line, before, after, max_bytes);
    if r.first() == Some(&-2) {
        return Err(napi::Error::new(
            napi::Status::GenericFailure,
            "textAroundPlan: unexpected line offsets",
        ));
    }
    Ok(r.iter().map(|&x| x as f64).collect())
}

#[rustfmt::skip]
#[path = "../gen/parse_html_gen.rs"]
#[allow(dead_code, clippy::all)]
mod parse_html_gen;

/// The Pruv parse_html record list for `html`: per node in document order a text
/// record [0, parent, n, code points] or an element record [1, parent, n, lowercase tag code points, then
/// for href, colspan and rowspan -1 or m followed by the decoded value code points]. parent is the element
/// number (elements count from 0 in creation order) or -1 for the top level.
#[napi(js_name = "parseHtmlRecords")]
pub fn parse_html_records(html: String) -> napi::Result<Vec<f64>> {
    if !rules::record_size(html.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "parseHtmlRecords: html must be at most 274877906944 UTF-8 bytes",
        ));
    }
    let r = parse_html_gen::parse_html(&html);
    if r.len() == 1 && r[0] == -1 {
        return Err(napi::Error::new(
            napi::Status::GenericFailure,
            "parseHtmlRecords: output passes 1099511627776 slots",
        ));
    }
    Ok(r.iter().map(|&x| x as f64).collect())
}

#[rustfmt::skip]
#[path = "../gen/docx_parts_gen.rs"]
#[allow(dead_code, clippy::all)]
mod docx_parts_gen;

/// The Pruv docx_parts record for `html`: [len(rec), the parse_html record list, the <img\b
/// count, then the docx_parts list: nblocks, per block (kind 0 p / 1 h / 2 li / 3 tr, element number, n,
/// text code points), hlen, preview HTML code points].
#[napi(js_name = "docxPartsRecords")]
pub fn docx_parts_records(html: String) -> napi::Result<Vec<f64>> {
    if !rules::record_size(html.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "docxPartsRecords: html must be at most 274877906944 UTF-8 bytes",
        ));
    }
    let rec = parse_html_gen::parse_html(&html);
    if rec.len() == 1 && rec[0] == -1 {
        return Err(napi::Error::new(
            napi::Status::GenericFailure,
            "docxPartsRecords: output passes 1099511627776 slots",
        ));
    }
    let parts = docx_parts_gen::docx_parts(&rec);
    if parts.len() == 1 && parts[0] == -1 {
        return Err(napi::Error::new(
            napi::Status::GenericFailure,
            "docxPartsRecords: record list passes 68719476736 slots",
        ));
    }
    let mut out = Vec::with_capacity(rec.len() + parts.len() + 2);
    out.push(rec.len() as f64);
    out.extend(rec.iter().map(|&x| x as f64));
    out.push(docx_parts_gen::img_count(&html) as f64);
    out.extend(parts.iter().map(|&x| x as f64));
    Ok(out)
}

#[rustfmt::skip]
#[path = "../gen/tokenize_gen.rs"]
#[allow(dead_code, clippy::all)]
mod tokenize_gen;

/// The Pruv token list for `text`: [token count, then per token: n, n code
/// points]. Unicode 17.0 (ICU 78.2) lowercase, letters, numbers and scripts.
#[napi(js_name = "tokenizeRecords")]
pub fn tokenize_records(text: String) -> napi::Result<Vec<f64>> {
    if !rules::record_size(text.len() as i64) {
        return Err(napi::Error::new(
            napi::Status::InvalidArg,
            "tokenizeRecords: text must be at most 274877906944 UTF-8 bytes",
        ));
    }
    let r = tokenize_gen::tokenize(&text);
    if r.len() == 1 && r[0] == -1 {
        return Err(napi::Error::new(
            napi::Status::GenericFailure,
            "tokenizeRecords: output passes 1099511627776 slots",
        ));
    }
    Ok(r.iter().map(|&x| x as f64).collect())
}
