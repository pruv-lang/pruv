pub enum WebReach { Tailnet, Outside, OutsidePrivate, Closed }
pub enum Left { Expired, Days(i64), Hours(i64), Minutes(i64) }
pub enum FirstLine { Empty, Whole(String), Clipped(String) }

pub fn share_allowed(temporary: bool, web: bool, input_open: bool, remote: bool, host_admin: bool) -> bool {
    if temporary { return false; }
    if web { return input_open; }
    !remote || (host_admin && input_open)
}

fn octet(part: &str) -> Option<u8> {
    if part.is_empty() { return None; }
    let mut value = 0u16;
    for byte in part.bytes() {
        if !byte.is_ascii_digit() { return None; }
        value = value * 10 + u16::from(byte - b'0');
        if value > 255 { return None; }
    }
    Some(value as u8)
}

pub fn private_host(host: &str) -> bool {
    if matches!(host, "localhost" | "::1") || host.ends_with(".localhost") || host.ends_with(".local") {
        return true;
    }
    let mut parts = host.split('.');
    let Some(a) = parts.next().and_then(octet) else { return false };
    let Some(b) = parts.next().and_then(octet) else { return false };
    if parts.next().and_then(octet).is_none() || parts.next().and_then(octet).is_none() || parts.next().is_some() {
        return false;
    }
    a == 127 || a == 10 || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168) || (a == 169 && b == 254)
}

pub fn host_name(raw: &str) -> String {
    let host = raw.strip_prefix('[').unwrap_or(raw);
    host.strip_suffix(']').unwrap_or(host).to_ascii_lowercase()
}

pub fn web_reach(parsed: bool, https: bool, host: &str) -> WebReach {
    if !parsed { return WebReach::Closed; }
    if https && host.ends_with(".ts.net") { return WebReach::Tailnet; }
    if https && !private_host(host) { return WebReach::Outside; }
    WebReach::OutsidePrivate
}

pub fn remaining(left_ms: i64) -> Left {
    if left_ms <= 0 { return Left::Expired; }
    let hours = left_ms / 3_600_000;
    if hours >= 48 { return Left::Days(1 + (left_ms - 1) / 86_400_000); }
    if hours >= 1 { return Left::Hours(hours); }
    Left::Minutes(1 + (left_ms - 1) / 60_000)
}

fn space(byte: u8) -> bool { matches!(byte, 9..=13 | 32) }

pub fn first_line(text: &str, max: usize) -> FirstLine {
    let text = text.trim_start_matches(|c: char| c.is_ascii() && space(c as u8));
    if text.is_empty() { return FirstLine::Empty; }
    let line = text.split('\n').next().unwrap()
        .trim_end_matches(|c: char| c.is_ascii() && space(c as u8));
    let mut units = 0;
    for (byte, c) in line.char_indices() {
        units += c.len_utf16();
        if units > max {
            let mut clipped = String::with_capacity(byte + '…'.len_utf8());
            clipped.push_str(&line[..byte]);
            clipped.push('…');
            return FirstLine::Clipped(clipped);
        }
    }
    FirstLine::Whole(line.to_owned())
}

pub fn ext_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap();
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext.to_ascii_lowercase(),
        _ => String::new(),
    }
}

const IMAGES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp"];
const BINARY: &[&str] = &[
    "pdf", "zip", "gz", "tgz", "tar", "7z", "rar", "exe", "dll", "so", "dylib", "bin",
    "dmg", "iso", "class", "jar", "o", "a", "wasm", "sqlite", "db", "doc", "docx", "xls",
    "xlsx", "ppt", "pptx", "hwp", "mp3", "mp4", "mov", "avi", "mkv", "wav", "flac", "ogg",
    "woff", "woff2", "ttf", "otf", "ico", "bmp", "tif", "tiff", "heic", "psd", "svg",
];

pub fn refused(path: &str) -> bool {
    let ext = ext_of(path);
    !IMAGES.contains(&ext.as_str()) && BINARY.contains(&ext.as_str())
}
