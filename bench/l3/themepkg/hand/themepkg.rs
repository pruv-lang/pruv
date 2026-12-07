use std::collections::HashSet;

// theme-catalog.ts:130,158,183,198,200,373; icon-names.ts:3.
const MAX_ENTRIES: usize = 1 + BG_AREAS + FONT_LIST_MAX * 2 + 1 + ICON_NAMES + SIGNATURES;
const BG_AREAS: usize = 4;
const FONT_LIST_MAX: usize = 4;
const ICON_NAMES: usize = 153;
const SIGNATURES: usize = 8;
pub const INPUT: usize = 160 * 1024 * 1024;
const UNPACKED: usize = 200 * 1024 * 1024;
const MANIFEST: &str = "lairtheme.json";
const LOCAL: u32 = 0x04034b50;
const CENTRAL: u32 = 0x02014b50;
const END: u32 = 0x06054b50;
const UTF8: u16 = 0x800;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role { Manifest, Image, Font, FontNotice, Icons, IconNotice, Signature }
#[derive(Debug, Clone, Copy)]
pub enum Failure { BadZip, TooLarge, BadPath }
#[derive(Debug, Clone, Copy)]
pub enum Verdict { Fine, Newer, Old, Bad }
#[derive(Debug, Clone, Copy)]
pub enum Method { Stored, Deflate }
pub enum NoticeKind { Font, Icon }

fn hex(b: u8) -> bool { b.is_ascii_digit() || (b'a'..=b'f').contains(&b) }
fn first(b: u8) -> bool { b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') }
fn components(path: &str, directory: bool) -> bool {
    let mut start = true;
    for b in path.bytes() {
        if start {
            if !first(b) { return false; }
            start = false;
        } else if b == b'/' {
            start = true;
        } else if !first(b) && b != b'.' {
            return false;
        }
    }
    !path.is_empty() && start == directory
}

pub fn package_role(path: &str) -> Option<Role> {
    use Role::*;
    if path == MANIFEST { return Some(Manifest); }
    if !path.bytes().all(|b| (32..=126).contains(&b)) { return None; }
    if let Some(rest) = path.strip_prefix("signatures/") {
        return components(rest, false).then_some(Signature);
    }
    let (stem, ext) = path.split_once('.')?;
    if let Some(id) = stem.strip_prefix("theme/images/") {
        return ((1..=64).contains(&id.len()) &&
            id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') &&
            matches!(ext, "jpg" | "png")).then_some(Image);
    }
    for (prefix, min, max, extension, role) in [
        ("theme/fonts/", 16, 16, "ttf", Font),
        ("theme/fonts/", 16, 16, "otf", Font),
        ("theme/fonts/", 16, 16, "woff2", Font),
        ("theme/fonts/", 16, 16, "license.txt", FontNotice),
        ("theme/icons/", 16, 16, "json", Icons),
        ("theme/icons-notices/", 16, 64, "txt", IconNotice),
    ] {
        if let Some(id) = stem.strip_prefix(prefix) {
            if (min..=max).contains(&id.len()) && id.bytes().all(hex) && ext == extension {
                return Some(role);
            }
        }
    }
    None
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = (crc >> 1) ^ if crc & 1 != 0 { 0xedb88320 } else { 0 };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};
pub fn crc32(bytes: &[u8], previous: u32) -> u32 {
    let mut crc = !previous;
    for &b in bytes { crc = (crc >> 8) ^ CRC_TABLE[((crc ^ u32::from(b)) & 255) as usize]; }
    !crc
}

pub struct ZipEntry {
    pub path: String, pub role: Role, pub method: Method, pub offset: u32,
    pub compressed: u32, pub bytes: u32, pub crc: u32,
}
#[derive(Clone)]
pub struct ZipSource { pub path: String, pub bytes: u32, pub crc: u32 }
pub struct ZipParts { pub local: Vec<Vec<u8>>, pub tail: Vec<u8> }

fn le16(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(data[at..at + 2].try_into().unwrap())
}
fn le32(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}
fn valid_extra(data: &[u8]) -> bool {
    let mut at = 0;
    while at < data.len() {
        if data.len() - at < 4 || le16(data, at) == 1 { return false; }
        at += 4 + usize::from(le16(data, at + 2));
    }
    at == data.len()
}

struct ZipRange {
    start: usize,
    end: usize,
}

fn zip_ranges(mut ranges: Vec<ZipRange>) -> Vec<ZipRange> {
    ranges.sort_by_key(|range| range.start);
    ranges
}

pub fn read_zip(data: &[u8]) -> Result<Vec<ZipEntry>, Failure> {
    use Failure::*;
    let size = data.len();
    if size > INPUT { return Err(TooLarge); }
    if size < 22 { return Err(BadZip); }
    let end = (size.saturating_sub(65557)..=size - 22).rev()
        .find(|&at| le32(data, at) == END && at + 22 + usize::from(le16(data, at + 20)) == size)
        .ok_or(BadZip)?;
    let count = usize::from(le16(data, end + 10));
    let central_size = le32(data, end + 12);
    let central_at = le32(data, end + 16);
    let start = central_at as usize;
    if le16(data, end + 4) != 0 || le16(data, end + 6) != 0 ||
        count != usize::from(le16(data, end + 8)) || count == 65535 ||
        central_at == u32::MAX || central_size == u32::MAX ||
        start.checked_add(central_size as usize) != Some(end) { return Err(BadZip); }
    if count > MAX_ENTRIES { return Err(TooLarge); }
    let mut entries = Vec::new();
    let mut names = HashSet::new();
    let mut ranges = Vec::new();
    let mut unpacked = 0;
    let mut signatures = 0;
    let mut at = start;
    for _ in 0..count {
        if at + 46 > end { return Err(BadZip); }
        let central = &data[at..at + 46];
        if le32(central, 0) != CENTRAL || le16(central, 34) != 0 ||
            (le32(central, 38) >> 16) & 0xf000 == 0xa000 { return Err(BadZip); }
        let flags = le16(central, 8);
        let method = le16(central, 10);
        let crc = le32(central, 16);
        let packed = le32(central, 20);
        let bytes = le32(central, 24);
        let name_len = usize::from(le16(central, 28));
        let extra_len = usize::from(le16(central, 30));
        let from = le32(central, 42) as usize;
        let fields = at + 46;
        at = fields + name_len + extra_len + usize::from(le16(central, 32));
        if !matches!(flags, 0 | UTF8) || !matches!(method, 0 | 8) ||
            (method == 0 && packed != bytes) || packed == u32::MAX || bytes == u32::MAX ||
            at > end || from > start || start - from < 30 { return Err(BadZip); }
        let name_end = fields + name_len;
        let name = &data[fields..name_end];
        if !valid_extra(&data[name_end..name_end + extra_len]) { return Err(BadZip); }
        let path = std::str::from_utf8(name).map_err(|_| BadZip)?;
        if !names.insert(path.to_ascii_lowercase()) { return Err(BadPath); }
        let local = &data[from..from + 30];
        if le32(local, 0) != LOCAL || le16(local, 6) != flags || le16(local, 8) != method ||
            le32(local, 14) != crc || le32(local, 18) != packed || le32(local, 22) != bytes ||
            usize::from(le16(local, 26)) != name_len { return Err(BadZip); }
        let name_at = from + 30;
        let offset = name_at + name_len + usize::from(le16(local, 28));
        if offset > start || packed as usize > start - offset { return Err(BadZip); }
        if name != &data[name_at..name_at + name_len] || !valid_extra(&data[name_at + name_len..offset]) {
            return Err(BadZip);
        }
        ranges.push(ZipRange { start: from, end: offset + packed as usize });
        if bytes as usize > UNPACKED - unpacked { return Err(TooLarge); }
        unpacked += bytes as usize;
        if bytes == 0 && components(path, true) { continue; }
        let role = package_role(path).ok_or(BadPath)?;
        if role == Role::Signature {
            signatures += 1;
            if signatures > SIGNATURES { return Err(TooLarge); }
        }
        entries.push(ZipEntry { path: path.to_owned(), role,
            method: if method == 0 { Method::Stored } else { Method::Deflate },
            offset: offset as u32, compressed: packed, bytes, crc });
    }
    let ranges = zip_ranges(ranges);
    if at != end || ranges.windows(2).any(|pair| pair[1].start < pair[0].end) { return Err(BadZip); }
    Ok(entries)
}

fn put16(data: &mut [u8], at: usize, value: u16) { data[at..at + 2].copy_from_slice(&value.to_le_bytes()); }
fn put32(data: &mut [u8], at: usize, value: u32) { data[at..at + 4].copy_from_slice(&value.to_le_bytes()); }

pub fn local_header(path: &str, bytes: u32, crc: u32) -> Vec<u8> {
    let mut head = vec![0; 30 + path.len()];
    put32(&mut head, 0, LOCAL);
    put16(&mut head, 4, 20);
    put16(&mut head, 6, UTF8);
    put16(&mut head, 12, 33);
    put32(&mut head, 14, crc);
    put32(&mut head, 18, bytes);
    put32(&mut head, 22, bytes);
    put16(&mut head, 26, path.len() as u16);
    head[30..].copy_from_slice(path.as_bytes());
    head
}

pub fn build_zip(items: &[ZipSource]) -> Result<ZipParts, Failure> {
    use Failure::*;
    if items.len() > MAX_ENTRIES { return Err(TooLarge); }
    let mut names = HashSet::new();
    let mut payload = 0usize;
    let mut central = 0;
    let mut signatures = 0;
    for item in items {
        let role = package_role(&item.path).ok_or(BadPath)?;
        if item.path.len() > 65535 || !names.insert(item.path.to_ascii_lowercase()) { return Err(BadPath); }
        if item.bytes as usize > INPUT { return Err(TooLarge); }
        if role == Role::Signature {
            signatures += 1;
            if signatures > SIGNATURES { return Err(TooLarge); }
        }
        payload = payload.saturating_add(30 + item.path.len() + item.bytes as usize);
        central += 46 + item.path.len();
    }
    if payload.saturating_add(central + 22) > INPUT { return Err(TooLarge); }
    let mut local = Vec::new();
    let mut tail = vec![0; central + 22];
    let mut at = 0;
    let mut offset = 0;
    for item in items {
        let name = item.path.as_bytes();
        local.push(local_header(&item.path, item.bytes, item.crc));
        put32(&mut tail, at, CENTRAL);
        put16(&mut tail, at + 4, 20);
        put16(&mut tail, at + 6, 20);
        put16(&mut tail, at + 8, UTF8);
        put16(&mut tail, at + 14, 33);
        put32(&mut tail, at + 16, item.crc);
        put32(&mut tail, at + 20, item.bytes);
        put32(&mut tail, at + 24, item.bytes);
        put16(&mut tail, at + 28, name.len() as u16);
        put32(&mut tail, at + 42, offset);
        tail[at + 46..at + 46 + name.len()].copy_from_slice(name);
        at += 46 + name.len();
        offset += 30 + name.len() as u32 + item.bytes;
    }
    put32(&mut tail, at, END);
    put16(&mut tail, at + 8, items.len() as u16);
    put16(&mut tail, at + 10, items.len() as u16);
    put32(&mut tail, at + 12, central as u32);
    put32(&mut tail, at + 16, offset);
    Ok(ZipParts { local, tail })
}

pub struct FileRow { pub path: String, pub bytes: i64, pub sha256: String }
pub fn check_files(rows: &[FileRow]) -> Verdict {
    if rows.len() >= MAX_ENTRIES { return Verdict::Bad; }
    let mut names = HashSet::new();
    for row in rows {
        if row.path == MANIFEST || package_role(&row.path).is_none() ||
            !names.insert(row.path.to_ascii_lowercase()) || !(0..=9007199254740991).contains(&row.bytes) ||
            row.sha256.len() != 64 || !row.sha256.bytes().all(hex) { return Verdict::Bad; }
    }
    Verdict::Fine
}
pub fn version_verdict(package: i64, theme: i64) -> Verdict {
    const PACKAGE_VERSION: i64 = 1;
    const THEME_VERSION: i64 = 1;
    for (value, version) in [(package, PACKAGE_VERSION), (theme, THEME_VERSION)] {
        if value <= 0 { return Verdict::Bad; }
        if value > version { return Verdict::Newer; }
        if value < version { return Verdict::Old; }
    }
    Verdict::Fine
}
pub fn notice_path(kind: NoticeKind, id: &str) -> String {
    match kind {
        NoticeKind::Font => format!("theme/fonts/{id}.license.txt"),
        NoticeKind::Icon => format!("theme/icons-notices/{id}"),
    }
}

