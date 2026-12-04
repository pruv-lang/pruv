// LMAP-AH hand Rust: font file bytes from Lair src/logic/font-file.ts at 657ef63e (sniffFont, readFontInfo, sfntTables,
// woff2Layout with readName, macRoman, MAC_ROMAN_HIGH, view, NAME_MAX_BYTES, NAME_DECODE_BUDGET, KNOWN_TAGS).
// Written first; root.pruv follows it function for function (README.md has the table and the known differences).
#![allow(dead_code)]

// FontKind | null as a code: THEME_FONT_EXTENSIONS order ttf, otf, woff2; null is -1.
pub const KIND_NONE: i64 = -1;
pub const KIND_TTF: i64 = 0;
pub const KIND_OTF: i64 = 1;
pub const KIND_WOFF2: i64 = 2;

const NAME_MAX_BYTES: i64 = 512;
const NAME_DECODE_BUDGET: i64 = 64 * 1024;

// view(bytes).getUint16 / getUint32: big-endian reads into i64 (callers keep i + n <= len).
fn be16(b: &[u8], i: i64) -> i64 {
    let i = i as usize;
    ((b[i] as i64) << 8) | b[i + 1] as i64
}

fn be32(b: &[u8], i: i64) -> i64 {
    let i = i as usize;
    ((b[i] as i64) << 24) | ((b[i + 1] as i64) << 16) | ((b[i + 2] as i64) << 8) | b[i + 3] as i64
}

pub fn sniff_font(bytes: &[u8]) -> i64 {
    if bytes.len() < 12 {
        return KIND_NONE;
    }
    let tag = &bytes[0..4];
    if tag == b"wOF2" {
        return KIND_WOFF2;
    }
    if tag == b"OTTO" {
        return KIND_OTF;
    }
    if tag == b"true" || (bytes[0] == 0 && bytes[1] == 1 && bytes[2] == 0 && bytes[3] == 0) {
        return KIND_TTF;
    }
    KIND_NONE
}

// MAC_ROMAN_HIGH: the scalar values for 0x80..0xFF (a local table, as root.pruv: LG-5).
fn mac_roman(raw: &[u8]) -> String {
    let high: [u32; 128] = [
        0xc4, 0xc5, 0xc7, 0xc9, 0xd1, 0xd6, 0xdc, 0xe1, 0xe0, 0xe2, 0xe4, 0xe3, 0xe5, 0xe7, 0xe9, 0xe8,
        0xea, 0xeb, 0xed, 0xec, 0xee, 0xef, 0xf1, 0xf3, 0xf2, 0xf4, 0xf6, 0xf5, 0xfa, 0xf9, 0xfb, 0xfc,
        0x2020, 0xb0, 0xa2, 0xa3, 0xa7, 0x2022, 0xb6, 0xdf, 0xae, 0xa9, 0x2122, 0xb4, 0xa8, 0x2260, 0xc6, 0xd8,
        0x221e, 0xb1, 0x2264, 0x2265, 0xa5, 0xb5, 0x2202, 0x2211, 0x220f, 0x3c0, 0x222b, 0xaa, 0xba, 0x3a9, 0xe6, 0xf8,
        0xbf, 0xa1, 0xac, 0x221a, 0x192, 0x2248, 0x2206, 0xab, 0xbb, 0x2026, 0xa0, 0xc0, 0xc3, 0xd5, 0x152, 0x153,
        0x2013, 0x2014, 0x201c, 0x201d, 0x2018, 0x2019, 0xf7, 0x25ca, 0xff, 0x178, 0x2044, 0x20ac, 0x2039, 0x203a, 0xfb01, 0xfb02,
        0x2021, 0xb7, 0x201a, 0x201e, 0x2030, 0xc2, 0xca, 0xc1, 0xcb, 0xc8, 0xcd, 0xce, 0xcf, 0xcc, 0xd3, 0xd4,
        0xf8ff, 0xd2, 0xda, 0xdb, 0xd9, 0x131, 0x2c6, 0x2dc, 0xaf, 0x2d8, 0x2d9, 0x2da, 0xb8, 0x2dd, 0x2db, 0x2c7,
    ];
    let mut text = String::with_capacity(raw.len());
    for &byte in raw {
        let c = if byte < 0x80 { byte as u32 } else { high[(byte - 0x80) as usize] };
        text.push(char::from_u32(c).unwrap());
    }
    text
}

// String.fromCharCode over UTF-16BE units. A high + low surrogate pair is one scalar (as the JS string holds it);
// a lone surrogate becomes U+FFFD, which is also what the JS string encodes to as UTF-8.
fn utf16be(raw: &[u8]) -> String {
    let mut text = String::with_capacity(raw.len());
    let mut i: usize = 0;
    while i + 1 < raw.len() {
        let u = ((raw[i] as u32) << 8) | raw[i + 1] as u32;
        let mut c = u;
        if (0xD800..=0xDBFF).contains(&u) && i + 3 < raw.len() {
            let w = ((raw[i + 2] as u32) << 8) | raw[i + 3] as u32;
            if (0xDC00..=0xDFFF).contains(&w) {
                c = 0x10000 + ((u - 0xD800) << 10) + (w - 0xDC00);
                i += 2;
            }
        }
        if (0xD800..=0xDFFF).contains(&c) {
            c = 0xFFFD;
        }
        text.push(char::from_u32(c).unwrap());
        i += 2;
    }
    text
}

// String.prototype.trim, ASCII white space only (9..13 and 32): KD-1 in README.md.
fn is_space(c: u8) -> bool {
    c == 32 || (9..=13).contains(&c)
}

fn trim_ascii(t: &str) -> String {
    let b = t.as_bytes();
    let mut a = 0;
    while a < b.len() && is_space(b[a]) {
        a += 1;
    }
    let mut e = b.len();
    while e > a && is_space(b[e - 1]) {
        e -= 1;
    }
    t[a..e].to_string()
}

// readName: best[1] and best[16] are two Option<String> locals with a has flag each (as root.pruv).
fn read_name(table: &[u8]) -> String {
    let n = table.len() as i64;
    if n < 6 {
        return String::new();
    }
    let count = be16(table, 2);
    let strings_at = be16(table, 4);
    let mut best1: Option<String> = None;
    let mut best16: Option<String> = None;
    let mut has1 = false;
    let mut has16 = false;
    let mut budget = NAME_DECODE_BUDGET;
    let mut index: i64 = 0;
    while index < count && 6 + (index + 1) * 12 <= n {
        let at = 6 + index * 12;
        index += 1;
        let platform = be16(table, at);
        let encoding = be16(table, at + 2);
        let name_id = be16(table, at + 6);
        let length = be16(table, at + 8);
        let offset = strings_at + be16(table, at + 10);
        if (name_id != 1 && name_id != 16) || length > NAME_MAX_BYTES || offset + length > n {
            continue;
        }
        budget -= length;
        if budget < 0 {
            break;
        }
        let raw = &table[offset as usize..(offset + length) as usize];
        let mut text = String::new();
        if platform == 0 || (platform == 3 && (encoding == 0 || encoding == 1 || encoding == 10)) {
            text = utf16be(raw);
        } else if platform == 1 && encoding == 0 {
            text = mac_roman(raw);
        } else {
            continue;
        }
        if !text.is_empty() {
            if name_id == 16 {
                if !has16 || platform != 1 {
                    best16 = Some(text);
                    has16 = true;
                }
            } else if !has1 || platform != 1 {
                best1 = Some(text);
                has1 = true;
            }
        }
    }
    match best16 {
        Some(t) => trim_ascii(&t),
        None => match best1 {
            Some(t) => trim_ascii(&t),
            None => String::new(),
        },
    }
}

struct FontInfo {
    family: String,
    weight: i64,
    italic: bool,
}

// readFontInfo(tables): FontTables is two fixed keys, so each table is a has flag and its bytes.
fn read_font_info(has_name: bool, name: &[u8], has_os2: bool, os2: &[u8]) -> FontInfo {
    let mut weight: i64 = 400;
    let mut italic = false;
    if has_os2 && os2.len() >= 64 {
        let klass = be16(os2, 4);
        if (1..=1000).contains(&klass) {
            weight = klass;
        }
        italic = be16(os2, 62) % 2 == 1;
    }
    let family = if has_name { read_name(name) } else { String::new() };
    FontInfo { family, weight, italic }
}

// A record with an owned String field cannot be a Pruv entry result (LMAPAH-G1): one entry per field, as root.pruv.
pub fn font_family(has_name: bool, name: &[u8], has_os2: bool, os2: &[u8]) -> String {
    let info = read_font_info(has_name, name, has_os2, os2);
    info.family
}

pub fn font_weight(has_name: bool, name: &[u8], has_os2: bool, os2: &[u8]) -> i64 {
    let info = read_font_info(has_name, name, has_os2, os2);
    info.weight
}

pub fn font_italic(has_name: bool, name: &[u8], has_os2: bool, os2: &[u8]) -> bool {
    let info = read_font_info(has_name, name, has_os2, os2);
    info.italic
}

// sfntTables: the name and OS/2 sub-arrays as offset/length into bytes (a view result cannot cross an entry: LG-3).
pub struct FontTables {
    pub has_name: bool,
    pub name_at: i64,
    pub name_len: i64,
    pub has_os2: bool,
    pub os2_at: i64,
    pub os2_len: i64,
}

pub fn sfnt_tables(bytes: &[u8]) -> FontTables {
    let mut out = FontTables { has_name: false, name_at: 0, name_len: 0, has_os2: false, os2_at: 0, os2_len: 0 };
    let n = bytes.len() as i64;
    if n < 12 {
        return out;
    }
    let count = be16(bytes, 4);
    let mut index: i64 = 0;
    while index < count && 12 + (index + 1) * 16 <= n {
        let at = 12 + index * 16;
        index += 1;
        let tag = &bytes[at as usize..at as usize + 4];
        let is_name = tag == b"name";
        if !is_name && tag != b"OS/2" {
            continue;
        }
        let offset = be32(bytes, at + 8);
        let length = be32(bytes, at + 12);
        if offset + length <= n {
            if is_name {
                out.has_name = true;
                out.name_at = offset;
                out.name_len = length;
            } else {
                out.has_os2 = true;
                out.os2_at = offset;
                out.os2_len = length;
            }
        }
    }
    out
}

// woff2Layout. Tags pushed: 0 = name, 1 = OS/2.
struct Woff2Table {
    pub tag: i64,
    pub offset: i64,
    pub length: i64,
}

struct Woff2Layout {
    pub data_at: i64,
    pub data_length: i64,
    pub tables: Vec<Woff2Table>,
}

struct Cursor {
    pub at: i64,
}

// The base128 closure mutates `at`: a private function over an inout cursor record.
fn base128(bytes: &[u8], cur: &mut Cursor) -> Option<i64> {
    let mut value: i64 = 0;
    let mut i = 0;
    while i < 5 {
        if cur.at >= bytes.len() as i64 {
            return None;
        }
        let byte = bytes[cur.at as usize] as i64;
        cur.at += 1;
        value = value * 128 + (byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some(value);
        }
        i += 1;
    }
    None
}

// Tag classes the decision needs: 1 glyf or loca, 2 name, 3 OS/2, 0 any other.
// Two forms as root.pruv: a 4-byte window of the input, and a known-tag string.
fn tag_class_at(b: &[u8], at: i64) -> i64 {
    let t = &b[at as usize..at as usize + 4];
    if t == b"glyf" || t == b"loca" {
        1
    } else if t == b"name" {
        2
    } else if t == b"OS/2" {
        3
    } else {
        0
    }
}

fn tag_class_of(t: &str) -> i64 {
    if t == "glyf" || t == "loca" {
        1
    } else if t == "name" {
        2
    } else if t == "OS/2" {
        3
    } else {
        0
    }
}

fn woff2_layout(bytes: &[u8]) -> Option<Woff2Layout> {
    let known_tags: [&str; 63] = [
        "cmap", "head", "hhea", "hmtx", "maxp", "name", "OS/2", "post", "cvt ", "fpgm", "glyf", "loca", "prep", "CFF ",
        "VORG", "EBDT", "EBLC", "gasp", "hdmx", "kern", "LTSH", "PCLT", "VDMX", "vhea", "vmtx", "BASE", "GDEF", "GPOS",
        "GSUB", "EBSC", "JSTF", "MATH", "CBDT", "CBLC", "COLR", "CPAL", "SVG ", "sbix", "acnt", "avar", "bdat", "bloc",
        "bsln", "cvar", "fdsc", "feat", "fmtx", "fvar", "gvar", "hsty", "just", "lcar", "mort", "morx", "opbd", "prop",
        "trak", "Zapf", "Silf", "Glat", "Gloc", "Feat", "Sill",
    ];
    let n = bytes.len() as i64;
    if n < 48 {
        return None;
    }
    let num_tables = be16(bytes, 12);
    let compressed = be32(bytes, 20);
    let mut cur = Cursor { at: 48 };
    let mut offset: i64 = 0;
    let mut tables: Vec<Woff2Table> = Vec::new();
    let mut index: i64 = 0;
    while index < num_tables {
        if cur.at >= n {
            return None;
        }
        let flags = bytes[cur.at as usize] as i64;
        cur.at += 1;
        let known = flags & 0x3f;
        let class;
        if known == 63 {
            if cur.at + 4 > n {
                return None;
            }
            class = tag_class_at(bytes, cur.at);
            cur.at += 4;
        } else {
            class = tag_class_of(known_tags[known as usize]);
        }
        let orig_length = match base128(bytes, &mut cur) {
            Some(v) => v,
            None => return None,
        };
        let version = flags >> 6;
        let mut transformed = version != 0;
        if class == 1 {
            transformed = version == 0;
        }
        let mut length = orig_length;
        if transformed {
            match base128(bytes, &mut cur) {
                Some(v) => length = v,
                None => return None,
            }
        }
        if class >= 2 && !transformed {
            tables.push(Woff2Table { tag: class - 2, offset, length });
        }
        offset += length;
        index += 1;
    }
    Some(Woff2Layout { data_at: cur.at, data_length: compressed, tables })
}

// Option<Woff2Layout> with a Vec cannot cross an entry (LG-11 family): a flag and one entry per field.
pub fn woff2_ok(bytes: &[u8]) -> bool {
    woff2_layout(bytes).is_some()
}

pub fn woff2_data_at(bytes: &[u8]) -> i64 {
    match woff2_layout(bytes) { Some(l) => l.data_at, None => -1 }
}

pub fn woff2_data_length(bytes: &[u8]) -> i64 {
    match woff2_layout(bytes) { Some(l) => l.data_length, None => -1 }
}

pub fn woff2_count(bytes: &[u8]) -> i64 {
    match woff2_layout(bytes) { Some(l) => l.tables.len() as i64, None => -1 }
}

// Field f of table i: 0 tag, 1 offset, 2 length; -1 out of range.
pub fn woff2_table(bytes: &[u8], i: i64, f: i64) -> i64 {
    match woff2_layout(bytes) {
        Some(l) => {
            if i < 0 || i >= l.tables.len() as i64 {
                return -1;
            }
            let t = &l.tables[i as usize];
            if f == 0 { t.tag } else if f == 1 { t.offset } else { t.length }
        }
        None => -1,
    }
}
