pub enum FontKind {
    Ttf,
    Otf,
    Woff2,
    Unknown,
}

pub fn sniff_font(bytes: &[u8]) -> FontKind {
    if bytes.len() < 12 {
        return FontKind::Unknown;
    }
    match &bytes[..4] {
        b"wOF2" => FontKind::Woff2,
        b"OTTO" => FontKind::Otf,
        b"true" | b"\0\x01\0\0" => FontKind::Ttf,
        _ => FontKind::Unknown,
    }
}

// Correspond to the two widths of load_be.
fn be16(b: &[u8], at: i64) -> i64 {
    let i = at as usize;
    u16::from_be_bytes(b[i..i + 2].try_into().unwrap()) as i64
}
fn be32(b: &[u8], at: i64) -> i64 {
    let i = at as usize;
    u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as i64
}

struct FontTables<'a> {
    name: &'a [u8],
    os2: &'a [u8],
    has_name: bool,
    has_os2: bool,
}

fn sfnt_tables(bytes: &[u8]) -> FontTables<'_> {
    let mut out = FontTables {
        name: &bytes[..0],
        os2: &bytes[..0],
        has_name: false,
        has_os2: false,
    };
    if bytes.len() < 12 {
        return out;
    }
    let count = be16(bytes, 4);
    for index in 0..count {
        let at = 12 + index * 16;
        if at + 16 > bytes.len() as i64 {
            break;
        }
        let tag = &bytes[at as usize..at as usize + 4];
        if tag != b"name" && tag != b"OS/2" {
            continue;
        }
        let offset = be32(bytes, at + 8);
        let end = offset + be32(bytes, at + 12);
        if end > bytes.len() as i64 {
            continue;
        }
        let table = &bytes[offset as usize..end as usize];
        if tag == b"name" {
            out.name = table;
            out.has_name = true;
        } else {
            out.os2 = table;
            out.has_os2 = true;
        }
    }
    out
}

pub fn table_view(bytes: &[u8], name: bool) -> Option<&[u8]> {
    let t = sfnt_tables(bytes);
    if name {
        t.has_name.then_some(t.name)
    } else {
        t.has_os2.then_some(t.os2)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    Name,
    Os2,
    Outline,
    Other,
}
pub struct Woff2Table {
    pub tag: Tag,
    pub offset: i64,
    pub length: i64,
}
pub struct Woff2Layout {
    pub data_at: i64,
    pub data_length: i64,
    pub tables: Vec<Woff2Table>,
}
struct Cursor {
    at: i64,
}

fn base128(bytes: &[u8], cur: &mut Cursor) -> Option<i64> {
    let mut value = 0i64;
    let mut i = 0i64;
    while i < 5 {
        let byte = *bytes.get(cur.at as usize)? as i64;
        cur.at += 1;
        value = value * 128 + (byte & 127);
        if byte & 128 == 0 {
            return Some(value);
        }
        i += 1;
    }
    None
}

fn known_tag(index: i64) -> Tag {
    match index {
        5 => Tag::Name,
        6 => Tag::Os2,
        10 | 11 => Tag::Outline,
        _ => Tag::Other,
    }
}
fn custom_tag(b: &[u8], at: i64) -> Tag {
    match &b[at as usize..at as usize + 4] {
        b"name" => Tag::Name,
        b"OS/2" => Tag::Os2,
        b"glyf" | b"loca" => Tag::Outline,
        _ => Tag::Other,
    }
}

pub fn woff2_layout(bytes: &[u8]) -> Option<Woff2Layout> {
    let n = bytes.len() as i64;
    if n < 48 {
        return None;
    }
    let num_tables = be16(bytes, 12);
    let compressed = be32(bytes, 20);
    let mut cur = Cursor { at: 48 };
    let mut offset = 0i64;
    let mut tables = Vec::new();
    let mut index = 0i64;
    while index < num_tables {
        let flags = *bytes.get(cur.at as usize)? as i64;
        cur.at += 1;
        let known = flags & 63;
        let tag = if known == 63 {
            if cur.at + 4 > n {
                return None;
            }
            let t = custom_tag(bytes, cur.at);
            cur.at += 4;
            t
        } else {
            known_tag(known)
        };
        let mut length = base128(bytes, &mut cur)?;
        let version = flags >> 6;
        let transformed = if tag == Tag::Outline {
            version == 0
        } else {
            version != 0
        };
        if transformed {
            length = base128(bytes, &mut cur)?;
        }
        if matches!(tag, Tag::Name | Tag::Os2) && !transformed {
            tables.push(Woff2Table {
                tag,
                offset,
                length,
            });
        }
        offset += length;
        index += 1;
    }
    Some(Woff2Layout {
        data_at: cur.at,
        data_length: compressed,
        tables,
    })
}

pub struct Unit {
    pub offset: i64,
    pub code: i64,
}
pub struct Family {
    pub text: String,
    pub units: Vec<Unit>,
}
pub struct FontInfo {
    pub family: Family,
    pub weight: i64,
    pub italic: bool,
}

fn space(c: i64) -> bool {
    matches!(c, 9..=13 | 32 | 160 | 5760 | 8192..=8202 | 8232 | 8233 | 8239 | 8287 | 12288 | 65279)
}
fn mac_roman(raw: &[u8]) -> Family {
    let high: [i64; 128] = [
        0xc4, 0xc5, 0xc7, 0xc9, 0xd1, 0xd6, 0xdc, 0xe1, 0xe0, 0xe2, 0xe4, 0xe3, 0xe5, 0xe7, 0xe9,
        0xe8, 0xea, 0xeb, 0xed, 0xec, 0xee, 0xef, 0xf1, 0xf3, 0xf2, 0xf4, 0xf6, 0xf5, 0xfa, 0xf9,
        0xfb, 0xfc, 0x2020, 0xb0, 0xa2, 0xa3, 0xa7, 0x2022, 0xb6, 0xdf, 0xae, 0xa9, 0x2122, 0xb4,
        0xa8, 0x2260, 0xc6, 0xd8, 0x221e, 0xb1, 0x2264, 0x2265, 0xa5, 0xb5, 0x2202, 0x2211, 0x220f,
        0x3c0, 0x222b, 0xaa, 0xba, 0x3a9, 0xe6, 0xf8, 0xbf, 0xa1, 0xac, 0x221a, 0x192, 0x2248,
        0x2206, 0xab, 0xbb, 0x2026, 0xa0, 0xc0, 0xc3, 0xd5, 0x152, 0x153, 0x2013, 0x2014, 0x201c,
        0x201d, 0x2018, 0x2019, 0xf7, 0x25ca, 0xff, 0x178, 0x2044, 0x20ac, 0x2039, 0x203a, 0xfb01,
        0xfb02, 0x2021, 0xb7, 0x201a, 0x201e, 0x2030, 0xc2, 0xca, 0xc1, 0xcb, 0xc8, 0xcd, 0xce,
        0xcf, 0xcc, 0xd3, 0xd4, 0xf8ff, 0xd2, 0xda, 0xdb, 0xd9, 0x131, 0x2c6, 0x2dc, 0xaf, 0x2d8,
        0x2d9, 0x2da, 0xb8, 0x2dd, 0x2db, 0x2c7,
    ];
    let mut start = 0i64;
    let mut end = raw.len() as i64;
    let padding = |b: u8| b == 202 || (b < 128 && space(b as i64));
    while start < end && padding(raw[start as usize]) {
        start += 1;
    }
    while end > start && padding(raw[(end - 1) as usize]) {
        end -= 1;
    }
    let mut text = String::with_capacity((end - start) as usize);
    for i in start..end {
        let byte = raw[i as usize] as i64;
        let c = if byte < 128 {
            byte
        } else {
            high[(byte - 128) as usize]
        };
        text.push(char::from_u32(c as u32).unwrap());
    }
    Family {
        text,
        units: Vec::new(),
    }
}

fn utf16be(raw: &[u8]) -> Family {
    let mut i = 0i64;
    let mut end = (raw.len() - raw.len() % 2) as i64;
    while i + 1 < end && space(be16(raw, i)) {
        i += 2;
    }
    while end >= i + 2 && space(be16(raw, end - 2)) {
        end -= 2;
    }
    let mut text = String::with_capacity((end - i) as usize);
    let mut units = Vec::new();
    while i + 1 < end {
        let u = be16(raw, i);
        let mut c = u;
        if (0xd800..=0xdbff).contains(&u) && i + 3 < end {
            let w = be16(raw, i + 2);
            if (0xdc00..=0xdfff).contains(&w) {
                c = 0x10000 + (u - 0xd800) * 1024 + (w - 0xdc00);
                i += 2;
            }
        }
        if (0xd800..=0xdfff).contains(&c) {
            units.push(Unit {
                offset: text.len() as i64,
                code: c,
            });
            c = 0xfffd;
        }
        text.push(char::from_u32(c as u32).unwrap());
        i += 2;
    }
    Family { text, units }
}

struct Candidate<'a> {
    raw: &'a [u8],
    rank: i64,
}

fn read_name(table: &[u8]) -> Family {
    if table.len() < 6 {
        return Family {
            text: String::new(),
            units: Vec::new(),
        };
    }
    let count = be16(table, 2);
    let strings_at = be16(table, 4);
    let mut best = Candidate {
        raw: &table[..0],
        rank: 0,
    };
    let mut budget = 65536i64;
    for index in 0..count {
        let at = 6 + index * 12;
        if at + 12 > table.len() as i64 {
            break;
        }
        let platform = be16(table, at);
        let encoding = be16(table, at + 2);
        let id = be16(table, at + 6);
        let size = be16(table, at + 8);
        let off = strings_at + be16(table, at + 10);
        if !matches!(id, 1 | 16) || size > 512 || off + size > table.len() as i64 {
            continue;
        }
        if size > budget {
            break;
        }
        budget -= size;
        let mac = platform == 1 && encoding == 0;
        let unicode = platform == 0 || (platform == 3 && matches!(encoding, 0 | 1 | 10));
        if (!mac && !unicode) || size == 0 || (unicode && size < 2) {
            continue;
        }
        let rank = 1 + 2 * i64::from(id == 16) + i64::from(unicode);
        if rank > best.rank || (unicode && rank == best.rank) {
            best = Candidate {
                raw: &table[off as usize..(off + size) as usize],
                rank,
            };
        }
    }
    if matches!(best.rank, 1 | 3) {
        mac_roman(best.raw)
    } else {
        utf16be(best.raw)
    }
}

fn read_font_info(t: &FontTables<'_>) -> FontInfo {
    let mut weight = 400;
    let mut italic = false;
    if t.os2.len() >= 64 {
        let klass = be16(t.os2, 4);
        if (1..=1000).contains(&klass) {
            weight = klass;
        }
        italic = be16(t.os2, 62) % 2 == 1;
    }
    FontInfo {
        family: read_name(t.name),
        weight,
        italic,
    }
}
pub fn sfnt_info(bytes: &[u8]) -> FontInfo {
    let t = sfnt_tables(bytes);
    read_font_info(&t)
}
pub fn table_info(name: &[u8], os2: &[u8]) -> FontInfo {
    let t = FontTables {
        name,
        os2,
        has_name: true,
        has_os2: true,
    };
    read_font_info(&t)
}
