// LMAP-BP hand Rust: tar header and entry names from Lair src/desktop/update/untar.ts and unpack.ts at 62c32494.
// root.pruv has the same fns in the same order (README.md "Structure").
//
// Codes (the TS throws become i64 codes; the i18n text stays on the host):
//   header_verdict: 0 zero block, 1 end (second zero block), 2 `L` long-name header, 3 directory entry, 4 file entry;
//   errors -1 unsupported, -2 unreadable, -3 too large, -4 entry kind bad, -5 top folder,
//   -11..-14 package unsafe with bad_entry_name reason 1..4.
//   bad_entry_name: 0 none, 1 odd char, 2 absolute, 3 parent, 4 odd part.
#![allow(dead_code)]

// ---------------------------------------------------------------- BLOCK, MAX_BYTES, MAX_ENTRIES, MAX_LONG_NAME
pub fn block_size() -> i64 {
    512
}

pub fn max_bytes() -> i64 {
    8589934592
}

pub fn max_entries() -> i64 {
    200000
}

pub fn max_long_name() -> i64 {
    4096
}

// ---------------------------------------------------------------- text
// the field up to its first NUL, latin1: byte b is U+00bb, returned as UTF-8
pub fn field_text(block: &[u8], start: i64, length: i64) -> String {
    let field = &block[start as usize..(start + length) as usize];
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    let mut out = String::with_capacity(2 * end);
    for &b in &field[..end] {
        out.push(b as char);
    }
    out
}

// ---------------------------------------------------------------- octal
// value >= 0, or -1 unsupported (base-256), -2 unreadable
pub fn octal(block: &[u8], start: i64, length: i64) -> i64 {
    let s = start as usize;
    if block[s] & 0x80 != 0 {
        return -1;
    }
    let mut lo = s;
    let mut hi = s + length as usize;
    while lo < hi && block[lo] == 32 {
        lo += 1;
    }
    while hi > lo && (block[hi - 1] == 0 || block[hi - 1] == 32) {
        hi -= 1;
    }
    if lo == hi {
        return -2;
    }
    let mut v: i64 = 0;
    let mut k = lo;
    while k < hi {
        let d = block[k];
        if !(48..=55).contains(&d) {
            return -2;
        }
        v = v * 8 + (d as i64 - 48);
        k += 1;
    }
    v
}

// ---------------------------------------------------------------- checksumOk
// 1 ok, 0 mismatch, or the octal error of the checksum field
pub fn checksum_ok(block: &[u8]) -> i64 {
    let mut sum: i64 = 0;
    let mut i = 0;
    while i < 512 {
        sum += if (148..156).contains(&i) { 0x20 } else { block[i] as i64 };
        i += 1;
    }
    let stored = octal(block, 148, 8);
    if stored < 0 {
        return stored;
    }
    (stored == sum) as i64
}

// ---------------------------------------------------------------- header (extractTarGz, about line 96)
fn is_zero_block(block: &[u8]) -> bool {
    let mut i = 0;
    while i < 512 {
        if block[i] != 0 {
            return false;
        }
        i += 1;
    }
    true
}

// magic 257..265: 1 posix `ustar\0` `00`, 2 gnu `ustar  \0`, 0 other
fn magic_kind(block: &[u8]) -> i64 {
    let m = &block[257..265];
    if m == b"ustar\x0000" {
        return 1;
    }
    if m == b"ustar  \x00" {
        return 2;
    }
    0
}

// name = longName ?? (prefix ? `${prefix}/${short}` : short), latin1 as UTF-8
fn entry_name(block: &[u8], posix: bool, long_has: bool, long_name: &str) -> String {
    if long_has {
        return long_name.to_string();
    }
    let short = field_text(block, 0, 100);
    if posix && block[345] != 0 {
        let mut name = field_text(block, 345, 155);
        name.push('/');
        name.push_str(&short);
        return name;
    }
    short
}

pub fn header_verdict(block: &[u8], zeros: i64, long_has: bool, long_name: &str, entries: i64, top_has: bool, top: &str) -> i64 {
    if is_zero_block(block) {
        if long_has {
            return -2;
        }
        if zeros + 1 == 2 {
            return 1;
        }
        return 0;
    }
    if zeros > 0 {
        return -2;
    }
    let sum = checksum_ok(block);
    if sum < 0 {
        return sum;
    }
    if sum == 0 {
        return -2;
    }
    let magic = magic_kind(block);
    if magic == 0 {
        return -1;
    }
    let flag = block[156];
    let size = octal(block, 124, 12);
    if size < 0 {
        return size;
    }
    if flag == 76 {
        if long_has {
            return -2;
        }
        if size == 0 || size > max_long_name() {
            return -3;
        }
        return 2;
    }
    let name = entry_name(block, magic == 1, long_has, long_name);
    if flag != 48 && flag != 0 && flag != 53 {
        return -4;
    }
    if entries + 1 > max_entries() {
        return -3;
    }
    let problem = bad_entry_name(&name);
    if problem != 0 {
        return -10 - problem;
    }
    let is_dir = flag == 53;
    let n = name.as_bytes();
    let slash_end = n[n.len() - 1] == b'/';
    if !is_dir && slash_end {
        return -4;
    }
    if is_dir && size != 0 {
        return -2;
    }
    let clean = &n[..n.len() - slash_end as usize];
    let mut first = 0;
    while first < clean.len() && clean[first] != b'/' {
        first += 1;
    }
    if (top_has && &clean[..first] != top.as_bytes()) || (!is_dir && first == clean.len()) {
        return -5;
    }
    if is_dir {
        return 3;
    }
    4
}

// the clean name (one trailing '/' cut) of a directory or file entry
pub fn header_name(block: &[u8], long_has: bool, long_name: &str) -> String {
    let mut name = entry_name(block, magic_kind(block) == 1, long_has, long_name);
    if name.ends_with('/') {
        name.pop();
    }
    name
}

pub fn header_size(block: &[u8]) -> i64 {
    octal(block, 124, 12)
}

pub fn body_pad(size: i64) -> i64 {
    (512 - size % 512) % 512
}

// parts[0] of a clean name (the top folder)
pub fn top_part(name: &str) -> String {
    let n = name.as_bytes();
    let mut first = 0;
    while first < n.len() && n[first] != b'/' {
        first += 1;
    }
    name[..first].to_string()
}

// total += size; total > MAX_BYTES -> too large (-3)
pub fn add_total(total: i64, size: i64) -> i64 {
    if total + size > max_bytes() {
        return -3;
    }
    total + size
}

// (octal(block, 100, 8) & 0o111) !== 0 ? 0o755 : 0o644, or the octal error
pub fn header_mode(block: &[u8]) -> i64 {
    let mode = octal(block, 100, 8);
    if mode < 0 {
        return mode;
    }
    if mode & 0o111 != 0 {
        return 0o755;
    }
    0o644
}

// ---------------------------------------------------------------- finishBody (about line 157)
// the long name body with its trailing NULs cut, latin1 as UTF-8
pub fn long_name_text(bytes: &[u8]) -> String {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == 0 {
        end -= 1;
    }
    let mut out = String::with_capacity(2 * end);
    for &b in &bytes[..end] {
        out.push(b as char);
    }
    out
}

// ---------------------------------------------------------------- unpack.ts: hasNonAscii, badEntryName
pub fn has_non_ascii(text: &str) -> bool {
    text.bytes().any(|b| !(0x20..=0x7e).contains(&b))
}

pub fn bad_entry_name(name: &str) -> i64 {
    let n = name.as_bytes();
    let mut i = 0;
    while i < n.len() {
        if n[i] == 0 || n[i] == b'\\' {
            return 1;
        }
        i += 1;
    }
    if has_non_ascii(name) {
        return 1;
    }
    if (!n.is_empty() && n[0] == b'/') || (n.len() >= 2 && n[0].is_ascii_alphabetic() && n[1] == b':') {
        return 2;
    }
    let end = n.len() - (!n.is_empty() && n[n.len() - 1] == b'/') as usize;
    let mut parent = false;
    let mut odd = false;
    let mut a = 0;
    loop {
        let mut b = a;
        while b < end && n[b] != b'/' {
            b += 1;
        }
        let part = &n[a..b];
        if part == b".." {
            parent = true;
        }
        if part.is_empty() || part == b"." {
            odd = true;
        }
        if b == end {
            break;
        }
        a = b + 1;
    }
    if parent {
        return 3;
    }
    if odd {
        return 4;
    }
    0
}

// ---------------------------------------------------------------- partsOf, frameworksRoot
pub fn parts_of(name: &str) -> Vec<String> {
    let n = name.as_bytes();
    let end = n.len() - (!n.is_empty() && n[n.len() - 1] == b'/') as usize;
    let mut out: Vec<String> = Vec::new();
    let mut a = 0;
    loop {
        let mut b = a;
        while b < end && n[b] != b'/' {
            b += 1;
        }
        out.push(name[a..b].to_string());
        if b == end {
            break;
        }
        a = b + 1;
    }
    out
}

// p.length > 4 && p.endsWith('.app')
fn app_name(p: &str) -> bool {
    p.len() > 4 && p.ends_with(".app")
}

// the index i + 3 where <x>.app/Contents/Frameworks ends, or -1
fn frameworks_end(parts: &Vec<String>) -> i64 {
    let mut i = 0;
    while i + 3 < parts.len() {
        if app_name(&parts[i]) && parts[i + 1] == "Contents" && parts[i + 2] == "Frameworks" {
            return i as i64 + 3;
        }
        i += 1;
    }
    -1
}

pub fn frameworks_root_has(parts: &Vec<String>) -> bool {
    frameworks_end(parts) >= 0
}

// a copy of one part
fn copied(t: &str) -> String {
    t.to_string()
}

// parts.slice(0, i + 3), or empty when there is none
pub fn frameworks_root(parts: &Vec<String>) -> Vec<String> {
    let end = frameworks_end(parts);
    let mut out: Vec<String> = Vec::new();
    if end < 0 {
        return out;
    }
    out.reserve(end as usize);
    let mut k = 0;
    while k < end as usize {
        out.push(copied(&parts[k]));
        k += 1;
    }
    out
}
