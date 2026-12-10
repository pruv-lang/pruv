// LMAP-VF hand Rust: file head sniffing and the name / memory / rule-chunk rules of Lair src/backend/files.ts
// (dc75b4738). Same structure as ../root.pruv: 4-byte words compared to constants, byte walks with usize positions,
// one owned builder per text result.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Image { Png, Jpeg, Webp, Gif }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media { Image, Audio, Video, Pdf, Document, Nothing }

#[derive(Clone, Debug)]
pub struct Head { pub kind: Option<String>, pub description: Option<String> }

#[derive(Clone, Copy, Debug)]
pub struct Window { pub start: u64, pub length: usize }

#[derive(Clone, Copy, Debug)]
pub struct Cut { pub from: usize, pub to: usize, pub next: u64, pub more: bool }

fn text_limit() -> u64 { 2097152 }

// ---- 4-byte words (Buffer readUInt32BE / readUInt32LE and the latin1 tag compares).
fn be32(b: &[u8], at: usize) -> u32 { u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) }
fn le32(b: &[u8], at: usize) -> u32 { u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) }

// IMAGE_BRANDS (heic heix hevc hevx heim heis mif1 msf1 avif avis).
fn image_brand(w: u32) -> bool {
    w == 0x6865_6963 || w == 0x6865_6978 || w == 0x6865_7663 || w == 0x6865_7678 || w == 0x6865_696d
        || w == 0x6865_6973 || w == 0x6d69_6631 || w == 0x6d73_6631 || w == 0x6176_6966 || w == 0x6176_6973
}
// AUDIO_BRANDS ('M4A ' 'M4B ' 'M4P ' 'F4A ' 'F4B ').
fn audio_brand(w: u32) -> bool {
    w == 0x4d34_4120 || w == 0x4d34_4220 || w == 0x4d34_5020 || w == 0x4634_4120 || w == 0x4634_4220
}
// QUICKTIME_ATOMS (moov mdat wide free skip pnot).
fn quicktime_atom(w: u32) -> bool {
    w == 0x6d6f_6f76 || w == 0x6d64_6174 || w == 0x7769_6465 || w == 0x6672_6565 || w == 0x736b_6970 || w == 0x706e_6f74
}
// MPEG_KBPS rows: MPEG-1 layer I, II, III; MPEG-2 / 2.5 layer I; layer II / III.
fn kbps(row: u8, rate: u8) -> usize {
    const T: [[u16; 15]; 5] = [
        [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448],
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
        [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256],
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
    ];
    T[row as usize][rate as usize] as usize
}
fn sample_hz(sample: u8) -> usize { if sample == 0 { 44100 } else if sample == 1 { 48000 } else { 32000 } }

// ---- imageType (:282)
pub fn image_type(b: &[u8]) -> Option<Image> {
    let n = b.len();
    if n >= 8 && be32(b, 0) == 0x8950_4e47 && be32(b, 4) == 0x0d0a_1a0a { return Some(Image::Png); }
    if n >= 3 && b[0] == 0xff && b[1] == 0xd8 && b[2] == 0xff { return Some(Image::Jpeg); }
    if n >= 12 && be32(b, 0) == 0x5249_4646 && be32(b, 8) == 0x5745_4250 { return Some(Image::Webp); }
    if n >= 6 && be32(b, 0) == 0x4749_4638 && (b[4] == 0x37 || b[4] == 0x39) && b[5] == 0x61 { return Some(Image::Gif); }
    None
}

// ---- mpegFrame (:409): frame length at `at`, 0 when a header field is invalid.
pub fn mpeg_frame(b: &[u8], at: usize) -> usize {
    let n = b.len();
    if n < 4 || at > n - 4 { return 0; }
    let b1 = b[at + 1];
    if b[at] != 0xff || b1 < 0xe0 { return 0; }
    let version = b1 / 8 % 4;
    let layer = b1 / 2 % 4;
    let b2 = b[at + 2];
    let rate = b2 / 16;
    let sample = b2 / 4 % 4;
    if version == 1 || layer == 0 || rate == 0 || rate == 15 || sample == 3 || b[at + 3] % 4 == 2 { return 0; }
    let row = if version == 3 { 3 - layer } else if layer == 3 { 3 } else { 4 };
    let bits = kbps(row, rate) * 1000;
    let base = sample_hz(sample);
    let hz = if version == 3 { base } else if version == 2 { base / 2 } else { base / 4 };
    let padding = (b2 / 2 % 2) as usize;
    if layer == 3 { return (12 * bits / hz + padding) * 4; }
    let per = if layer == 1 && version != 3 { 72 } else { 144 };
    per * bits / hz + padding
}

// Ogg: every stream's first page (BOS) comes first; a video stream (Theora, Dirac) is not audio.
fn ogg_audio(b: &[u8]) -> bool {
    let n = b.len();
    let mut audio = false;
    let mut at = 0usize;
    while n >= 27 && at <= n - 27 && be32(b, at) == 0x4f67_6753 && b[at + 5] % 4 >= 2 {
        let segments = b[at + 26] as usize;
        let body = at + 27 + segments;
        if body > n || n - body < 8 { break; }
        if (be32(b, body + 1) == 0x7468_656f && be32(b, body + 3) == 0x656f_7261) || be32(b, body) == 0x4242_4344 { return false; }
        if (be32(b, body + 1) == 0x766f_7262 && be32(b, body + 3) == 0x7262_6973)
            || (be32(b, body) == 0x4f70_7573 && be32(b, body + 4) == 0x4865_6164)
            || be32(b, body + 1) == 0x464c_4143 { audio = true; }
        let mut length = 0usize;
        let mut i = 0usize;
        while i < segments { length += b[at + 27 + i] as usize; i += 1; }
        let next = body + length;
        if next > n { break; }
        at = next;
    }
    audio
}

// ---- audioHeader (:427)
pub fn audio_header(b: &[u8]) -> bool {
    let n = b.len();
    if n >= 10 && b[0] == 0x49 && b[1] == 0x44 && b[2] == 0x33 && b[3] >= 2 && b[3] <= 4
        && b[6] < 0x80 && b[7] < 0x80 && b[8] < 0x80 && b[9] < 0x80 { return true; }
    if n >= 4 {
        let tag = be32(b, 0);
        if tag == 0x664c_6143 || (n >= 12 && tag == 0x5249_4646 && be32(b, 8) == 0x5741_5645) { return true; }
        if tag == 0x4f67_6753 { return ogg_audio(b); }
    }
    // FF FE (UTF-16 text) overlaps an MPEG layer I header.
    if n < 4 || b[0] != 0xff || b[1] == 0xfe { return false; }
    let frame = mpeg_frame(b, 0);
    if frame > 0 { return frame > n - 4 || mpeg_frame(b, frame) > 0; }
    if n < 7 || b[1] / 16 != 15 || b[1] % 8 / 2 != 0 || b[2] / 4 % 16 > 12 { return false; }
    let adts = (b[3] % 4) as usize * 2048 + b[4] as usize * 8 + (b[5] / 32) as usize;
    if adts < 7 { return false; }
    adts > n - 2 || (b[adts] == 0xff && b[adts + 1] / 16 == 15 && b[adts + 1] % 8 / 2 == 0)
}

// JS WhiteSpace / LineTerminator (trimStart, \s) at byte i of raw bytes: the width of a complete UTF-8 encoding, else 0.
fn head_space(b: &[u8], i: usize) -> usize {
    let a = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle = b[i + 1];
        let c = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}
fn fold(c: u8) -> u8 { if c >= 65 && c <= 90 { c + 32 } else { c } }

// '%PDF-' in the first 1024 bytes.
fn pdf_mark(b: &[u8]) -> bool {
    let end = if b.len() < 1024 { b.len() } else { 1024 };
    let mut i = 0usize;
    while end >= 5 && i <= end - 5 {
        if b[i] == 0x25 && be32(b, i + 1) == 0x5044_462d { return true; }
        i += 1;
    }
    false
}

// SVG: after the leading BOM / JS whitespace the text starts with '<' and holds '<svg' (ASCII case-insensitive).
fn svg_text(b: &[u8]) -> bool {
    let n = b.len();
    let mut i = 0usize;
    while i < n {
        let w = head_space(b, i);
        if w == 0 { break; }
        i += w;
    }
    if i >= n || b[i] != 0x3c { return false; }
    while n >= 4 && i <= n - 4 {
        if b[i] == 0x3c && fold(b[i + 1]) == 0x73 && fold(b[i + 2]) == 0x76 && fold(b[i + 3]) == 0x67 { return true; }
        i += 1;
    }
    false
}

// ISO-BMFF: the major brand (8..12) and the compatible brands from 16 inside the box and the read range.
fn box_media(b: &[u8], head: u32) -> Media {
    if head < 16 { return Media::Nothing; }
    let end = if (head as usize) < b.len() { head as usize } else { b.len() };
    let major = be32(b, 8);
    if image_brand(major) { return Media::Image; }
    let mut at = 16usize;
    while at <= end && end - at >= 4 {
        if image_brand(be32(b, at)) { return Media::Image; }
        at += 4;
    }
    if audio_brand(major) { Media::Audio } else { Media::Video }
}

fn sniff(b: &[u8], total: u64) -> Media {
    if image_type(b).is_some() { return Media::Image; }
    if audio_header(b) { return Media::Audio; }
    let n = b.len();
    // BMP: 'BM' and an info header size of 12..124.
    if n >= 18 && b[0] == 0x42 && b[1] == 0x4d && le32(b, 14) >= 12 && le32(b, 14) <= 124 { return Media::Image; }
    if n >= 4 {
        let head = be32(b, 0);
        // TIFF (II*\0, MM\0*), ICO (00 00 01 00)
        if head == 0x4949_2a00 || head == 0x4d4d_002a || head == 0x0000_0100 { return Media::Image; }
        if n >= 16 && be32(b, 4) == 0x6674_7970 { return box_media(b, head); }
        // Old QuickTime: the first atom size is 0 / 1 or between the atom header and the file size.
        if n >= 8 && quicktime_atom(be32(b, 4)) && (head == 0 || head == 1 || (head >= 8 && head as u64 <= total)) {
            return Media::Video;
        }
        if head == 0x1a45_dfa3 { return Media::Video; }
        if n >= 12 && head == 0x5249_4646 && be32(b, 8) == 0x4156_4920 { return Media::Video; }
    }
    if pdf_mark(b) { return Media::Pdf; }
    if svg_text(b) { return Media::Image; }
    Media::Nothing
}

// ---- thumbnailMedia (:461) + headerMedia (:468); `audio_name` is the host's fileKind(name) === 'audio', `office_name`
// the host's OFFICE_EXTENSIONS.has(extname(name).toLowerCase()). zip_head: zipHead (office-thumbnail.ts:21).
fn zip_head(b: &[u8]) -> bool {
    b.len() >= 4 && b[0] == 80 && b[1] == 75 && b[2] == 3 && b[3] == 4
}
pub fn header_media(b: &[u8], total: u64, audio_name: bool, office_name: bool) -> Media {
    let media = sniff(b, total);
    if media == Media::Nothing && zip_head(b) && office_name { return Media::Document; }
    if media == Media::Video && audio_name { return Media::Audio; }
    media
}

// ---- safeName (:80) on the host's base name, and copyName (:62)
fn forbidden(c: u8) -> bool {
    c < 32 || c == 127 || c == 60 || c == 62 || c == 58 || c == 34 || c == 47 || c == 92 || c == 124 || c == 63 || c == 42
}
fn digit19(c: u8) -> bool { c >= 49 && c <= 57 }
// /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i on b[0..end].
fn reserved(b: &[u8], end: usize) -> bool {
    if end < 3 { return false; }
    let (x, y, z) = (fold(b[0]), fold(b[1]), fold(b[2]));
    let three = (x == 99 && y == 111 && z == 110) || (x == 112 && y == 114 && z == 110)
        || (x == 97 && y == 117 && z == 120) || (x == 110 && y == 117 && z == 108);
    if three && (end == 3 || b[3] == 46) { return true; }
    let four = (x == 99 && y == 111 && z == 109) || (x == 108 && y == 112 && z == 116);
    four && end >= 4 && digit19(b[3]) && (end == 4 || b[4] == 46)
}
fn trailing_end(b: &[u8]) -> usize {
    let mut end = b.len();
    while end > 0 && (b[end - 1] == 46 || b[end - 1] == 32) { end -= 1; }
    end
}

pub fn safe_name(base: &str) -> String {
    let b = base.as_bytes();
    let end = trailing_end(b);
    if end == 0 { return String::from("attachment"); }
    let prefix = if reserved(b, end) { 1 } else { 0 };
    // 180-byte cut at a code point boundary (forbidden bytes are ASCII, so the replacement keeps every length).
    let mut cut = end;
    if prefix + cut > 180 {
        cut = 180 - prefix;
        while !base.is_char_boundary(cut) { cut -= 1; }
    }
    let mut out = String::with_capacity(prefix + cut);
    if prefix == 1 { out.push('_'); }
    let mut start = 0usize;
    let mut i = 0usize;
    while i < cut {
        if forbidden(b[i]) {
            out.push_str(&base[start..i]);
            out.push('_');
            start = i + 1;
        }
        i += 1;
    }
    out.push_str(&base[start..cut]);
    out
}

fn hex_digit(c: u8) -> bool { (c >= 48 && c <= 57) || (fold(c) >= 97 && fold(c) <= 102) }
fn hex_run(b: &[u8], from: usize, to: usize) -> bool {
    let mut i = from;
    while i < to { if !hex_digit(b[i]) { return false; } i += 1; }
    true
}
// COPY_TEMPORARY: /^\.import-<uuid>\.pending$/i, 52 bytes.
fn temporary(b: &[u8]) -> bool {
    b.len() == 52 && b[0] == 46 && fold(b[1]) == 105 && fold(b[2]) == 109 && fold(b[3]) == 112 && fold(b[4]) == 111
        && fold(b[5]) == 114 && fold(b[6]) == 116 && b[7] == 45
        && hex_run(b, 8, 16) && b[16] == 45 && hex_run(b, 17, 21) && b[21] == 45 && hex_run(b, 22, 26) && b[26] == 45
        && hex_run(b, 27, 31) && b[31] == 45 && hex_run(b, 32, 44)
        && b[44] == 46 && fold(b[45]) == 112 && fold(b[46]) == 101 && fold(b[47]) == 110 && fold(b[48]) == 100
        && fold(b[49]) == 105 && fold(b[50]) == 110 && fold(b[51]) == 103
}
// name === safeName(name): nothing replaced, stripped, defaulted, prefixed or cut.
pub fn copy_name(name: &str) -> bool {
    let b = name.as_bytes();
    let n = b.len();
    if n == 0 || n > 180 || trailing_end(b) != n || reserved(b, n) { return false; }
    let mut i = 0usize;
    while i < n { if forbidden(b[i]) { return false; } i += 1; }
    !temporary(b)
}

// ---- memoryFileName (:262)
pub fn memory_file_name(name: &str) -> bool {
    let b = name.as_bytes();
    let n = b.len();
    if n < 3 || b[0] == 46 || b[n - 3] != 46 || fold(b[n - 2]) != 109 || fold(b[n - 1]) != 100 { return false; }
    // UTF-16 length: one unit per char, two for a 4-byte char.
    let mut units = 0usize;
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        if c < 32 || c == 47 || c == 92 { return false; }
        if c < 128 || c >= 192 { units += 1; }
        if c >= 240 { units += 1; }
        i += 1;
    }
    units <= 255
}

// ---- memoryHead (:266)
fn space_width(text: &str, i: usize) -> usize { head_space(text.as_bytes(), i) }
fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    if space_width(text, hi - 1) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3) == 3 { return 3; }
    0
}
// \r, U+2028, U+2029: the line terminators `.` does not match inside a split line.
fn line_end_width(b: &[u8], i: usize) -> usize {
    if b[i] == 13 { return 1; }
    if b.len() - i >= 3 && b[i] == 226 && b[i + 1] == 128 && (b[i + 2] == 168 || b[i + 2] == 169) { return 3; }
    0
}
// `\s*(.+)$` after the key: matches when everything before the last line terminator is whitespace and something
// follows it; the value is then the trimmed rest, quotes stripped, cut to 200 UTF-16 units.
fn clean(text: &str, lo: usize, hi: usize) -> Option<String> {
    let b = text.as_bytes();
    let mut after = lo;
    let mut seen = false;
    let mut i = lo;
    while i < hi {
        let t = line_end_width(b, i);
        if t > 0 {
            if seen { return None; }
            i += t;
            after = i;
        } else {
            let w = space_width(text, i);
            if w == 0 { seen = true; i += 1; } else { i += w; }
        }
    }
    if after >= hi { return None; }
    let mut from = lo;
    while from < hi {
        let w = space_width(text, from);
        if w == 0 { break; }
        from += w;
    }
    let mut to = hi;
    while to > from {
        let w = space_before(text, from, to);
        if w == 0 { break; }
        to -= w;
    }
    if to - from >= 2 && (b[from] == 34 || b[from] == 39) && b[to - 1] == b[from] { from += 1; to -= 1; }
    // slice(0, 200) in UTF-16 units; a cut inside a surrogate pair drops the pair (KD-2).
    let mut units = 0usize;
    let mut end = to;
    let mut j = from;
    while j < to {
        let c = b[j];
        if c < 128 || c >= 192 {
            let u = if c >= 240 { 2 } else { 1 };
            if units + u > 200 { end = j; break; }
            units += u;
        }
        j += 1;
    }
    if end == from { return None; }
    Some(String::from(&text[from..end]))
}
fn dashes(b: &[u8], i: usize) -> bool { b.len() - i >= 3 && b[i] == 45 && b[i + 1] == 45 && b[i + 2] == 45 }
fn starts_key(b: &[u8], i: usize, hi: usize, key: &[u8]) -> bool {
    if hi - i < key.len() { return false; }
    let mut k = 0usize;
    while k < key.len() { if b[i + k] != key[k] { return false; } k += 1; }
    true
}

pub fn memory_head(text: &str) -> Head {
    let b = text.as_bytes();
    let n = b.len();
    let mut at = 0usize;
    if n >= 3 && b[0] == 239 && b[1] == 187 && b[2] == 191 { at = 3; }
    let mut head = Head { kind: None, description: None };
    // ^---\r?\n
    if !dashes(b, at) { return head; }
    at += 3;
    if at < n && b[at] == 13 { at += 1; }
    if at >= n || b[at] != 10 { return head; }
    at += 1;
    // ([\s\S]*?)\r?\n---: the first "\r\n---" or "\n---" from `at`.
    let lo = at;
    let mut end = n;
    let mut k = lo;
    while k < n {
        if b[k] == 13 && n - k >= 2 && b[k + 1] == 10 && dashes(b, k + 2) { end = k; break; }
        if b[k] == 10 && dashes(b, k + 1) { end = k; break; }
        k += 1;
    }
    if end == n { return head; }
    // split(/\r?\n/)
    let mut start = lo;
    let mut i = lo;
    while i <= end {
        if i == end || b[i] == 10 {
            let stop = if i > start && b[i - 1] == 13 && i < end { i - 1 } else { i };
            let stop = if i == end { i } else { stop };
            // ^\s*type:\s*(.+)$
            let mut p = start;
            while p < stop {
                let w = space_width(text, p);
                if w == 0 { break; }
                p += w;
            }
            if head.kind.is_none() && starts_key(b, p, stop, b"type:") { head.kind = clean(text, p + 5, stop); }
            // ^description:\s*(.+)$
            if head.description.is_none() && starts_key(b, start, stop, b"description:") {
                head.description = clean(text, start + 12, stop);
            }
            start = i + 1;
        }
        i += 1;
    }
    head
}

// ---- completeUtf8End (:210)
pub fn complete_utf8_end(b: &[u8], to: usize) -> usize {
    let lo = if to >= 3 { to - 3 } else { 0 };
    let mut i = to;
    while i > lo {
        i -= 1;
        let c = b[i];
        if c < 0x80 { return to; }
        if c >= 0xc0 {
            let w = if c >= 0xf0 { 4 } else if c >= 0xe0 { 3 } else { 2 };
            return if i + w > to { i } else { to };
        }
    }
    to
}

// ---- readRuleChunkAt (:240) arithmetic. The host turns the JS numbers into Option<i64> (None when not finite,
// else floored); None from chunk_window is 'too-large'.
pub fn chunk_window(offset: Option<i64>, max_bytes: Option<i64>, size: u64) -> Option<Window> {
    if size > text_limit() { return None; }
    let mut start = 0u64;
    if let Some(o) = offset { if o > 0 { start = if (o as u64) < size { o as u64 } else { size }; } }
    let mut want = 1u64;
    if let Some(m) = max_bytes { if m > 1 { want = if (m as u64) < text_limit() { m as u64 } else { text_limit() }; } }
    let length = if want < size - start { want } else { size - start };
    Some(Window { start, length: length as usize })
}

// `bytes` is the read window at `start`; None is 'not-text'. Some(cut): the text is bytes[from..to].
pub fn chunk_plan(bytes: &[u8], start: u64, size: u64) -> Option<Cut> {
    let length = bytes.len();
    let mut from = 0usize;
    if start > 0 {
        while from < length && from < 3 && bytes[from] >= 0x80 && bytes[from] < 0xc0 { from += 1; }
    }
    let to = if start + length as u64 >= size { length } else { complete_utf8_end(bytes, length) };
    if start == 0 && to >= 3 && bytes[0] == 239 && bytes[1] == 187 && bytes[2] == 191 { from = 3; }
    let next = start + to as u64;
    let more = next < size;
    if to <= from && more { return None; }
    if to < from || std::str::from_utf8(&bytes[from..to]).is_err() { return None; }
    Some(Cut { from, to, next, more })
}
