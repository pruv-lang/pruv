// LMAP-CP hand Rust: Lair f5eacd9d src/documents/versions.ts `PARTS` (l6-13), `EXTRACTOR_REVISION` (l16),
// `EXTRACTOR_VERSION` (l18-22), the text `extractVersionOf` hashes (l30-31) and `VERSION_PATTERN` (l33), written first.
// `sha256` (l24) stays on the host. The `DOC_LIMITS` values (types.ts) are params. One builder per text, no array join.
// The fns are in the same order as root.pruv.
#![allow(dead_code)]

const EXTRACTOR_REVISION: i64 = 2;

// ---------------------------------------------------------------- PARTS (l6-13)
pub fn parts_pdfjs() -> String {
    return String::from("6.3.289");
}

pub fn parts_tesseract() -> String {
    return String::from("7.0.0");
}

pub fn parts_lang_data() -> String {
    return String::from("kor+eng 4.0.0_best_int");
}

pub fn parts_mammoth() -> String {
    return String::from("1.13.0");
}

pub fn parts_read_excel_file() -> String {
    return String::from("9.3.10");
}

pub fn parts_papaparse() -> String {
    return String::from("5.7.0");
}

// ---------------------------------------------------------------- EXTRACTOR_REVISION (l16)
pub fn extractor_revision() -> i64 {
    return EXTRACTOR_REVISION;
}

// ---------------------------------------------------------------- EXTRACTOR_VERSION (l18-22)
// appends `rev2;pdfjs..;tesseract..;<langData>;mammoth..;rxl..;papaparse..;chunk<n>;scan<n>` to `s`
fn push_extractor_version(out: String, chunk_chars: i64, ocr_pages: i64) -> String {
    use std::fmt::Write;
    let mut s = out;
    s.push_str("rev");
    write!(s, "{}", EXTRACTOR_REVISION).unwrap();
    s.push_str(";pdfjs");
    s.push_str("6.3.289");
    s.push_str(";tesseract");
    s.push_str("7.0.0");
    s.push_str(";");
    s.push_str("kor+eng 4.0.0_best_int");
    s.push_str(";mammoth");
    s.push_str("1.13.0");
    s.push_str(";rxl");
    s.push_str("9.3.10");
    s.push_str(";papaparse");
    s.push_str("5.7.0");
    s.push_str(";chunk");
    write!(s, "{}", chunk_chars).unwrap();
    s.push_str(";scan");
    write!(s, "{}", ocr_pages).unwrap();
    return s;
}

pub fn extractor_version(chunk_chars: i64, ocr_pages: i64) -> String {
    let s = String::with_capacity(160);
    return push_extractor_version(s, chunk_chars, ocr_pages);
}

// ---------------------------------------------------------------- extractVersionOf input (l30-31)
// `${sourceVersion}\n${kind}\n${variant}\n${EXTRACTOR_VERSION}`, the text the host hashes with sha256
pub fn extract_version_input(source_version: &str, kind: &str, variant: &str, chunk_chars: i64, ocr_pages: i64) -> String {
    let mut s = String::with_capacity(source_version.len() + kind.len() + variant.len() + 163);
    s.push_str(source_version);
    s.push_str("\n");
    s.push_str(kind);
    s.push_str("\n");
    s.push_str(variant);
    s.push_str("\n");
    return push_extractor_version(s, chunk_chars, ocr_pages);
}

// ---------------------------------------------------------------- VERSION_PATTERN (l33)
// /^[0-9a-f]{64}$/.test(s)
pub fn extract_version_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 64 {
        return false;
    }
    let mut i = 0;
    while i < 64 {
        let c = b[i];
        if !((c >= 48 && c <= 57) || (c >= 97 && c <= 102)) {
            return false;
        }
        i += 1;
    }
    return true;
}
