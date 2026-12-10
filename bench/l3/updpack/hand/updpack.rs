// LMAP-ACG hand Rust: src/desktop/update/download.ts (`archiveExtension`, `rangeMatches`, `downloadAsset` prechecks)
// and src/desktop/update/apply.ts (`linuxJob`) at Lair dc75b4738. root.pruv follows it fn by fn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArchiveExt {
    TarGz,
    Zip,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartAction {
    Keep,
    Delete,
}

struct Decimal {
    end: usize,
    value: usize,
}

fn ascii_lower(byte: u8) -> u8 {
    if b'A' <= byte && byte <= b'Z' {
        return byte + 32;
    }
    byte
}

pub fn archive_ext(path: &str) -> ArchiveExt {
    let bytes = path.as_bytes();
    let n = bytes.len();
    if n < 7 {
        return ArchiveExt::Zip;
    }
    if bytes[n - 7] == b'.'
        && ascii_lower(bytes[n - 6]) == b't'
        && ascii_lower(bytes[n - 5]) == b'a'
        && ascii_lower(bytes[n - 4]) == b'r'
        && bytes[n - 3] == b'.'
        && ascii_lower(bytes[n - 2]) == b'g'
        && ascii_lower(bytes[n - 1]) == b'z'
    {
        return ArchiveExt::TarGz;
    }
    ArchiveExt::Zip
}

fn ascii_space(byte: u8) -> bool {
    byte == b' ' || (9 <= byte && byte <= 13)
}

fn skip_space(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < bytes.len() && ascii_space(bytes[i]) {
        i += 1;
    }
    i
}

fn ascii_digit(byte: u8) -> bool {
    b'0' <= byte && byte <= b'9'
}

fn read_decimal(bytes: &[u8], start: usize) -> Decimal {
    let mut i = start;
    let mut value: usize = 0;
    while i < bytes.len() && ascii_digit(bytes[i]) {
        if value < 10000000000000000 {
            let digit = bytes[i] - b'0';
            value = value * 10 + usize::from(digit);
        } else {
            value = 100000000000000000;
        }
        i += 1;
    }
    Decimal { end: i, value }
}

pub fn range_ok(header: &str, offset: usize, total: usize) -> bool {
    let bytes = header.as_bytes();
    let n = bytes.len();
    let first = skip_space(bytes, 0);
    if n - first < 11
        || bytes[first] != b'b'
        || bytes[first + 1] != b'y'
        || bytes[first + 2] != b't'
        || bytes[first + 3] != b'e'
        || bytes[first + 4] != b's'
        || bytes[first + 5] != b' '
    {
        return false;
    }
    let start_field = read_decimal(bytes, first + 6);
    let dash = start_field.end;
    if dash == first + 6 || dash == n || bytes[dash] != b'-' || start_field.value != offset {
        return false;
    }
    let end_field = read_decimal(bytes, dash + 1);
    let slash = end_field.end;
    if slash == dash + 1 || slash == n || bytes[slash] != b'/' {
        return false;
    }
    let total_field = read_decimal(bytes, slash + 1);
    let end = total_field.end;
    end > slash + 1 && total_field.value == total && skip_space(bytes, end) == n
}

pub fn part_action(name: &str, sha: &str) -> PartAction {
    let bytes = name.as_bytes();
    let hash = sha.as_bytes();
    let n = bytes.len();
    if n < 5
        || bytes[n - 5] != b'.'
        || bytes[n - 4] != b'p'
        || bytes[n - 3] != b'a'
        || bytes[n - 2] != b'r'
        || bytes[n - 1] != b't'
    {
        return PartAction::Keep;
    }
    if n - 5 != hash.len() {
        return PartAction::Delete;
    }
    let mut i = 0;
    while i < hash.len() {
        if bytes[i] != hash[i] {
            return PartAction::Delete;
        }
        i += 1;
    }
    PartAction::Keep
}

pub fn part_reset(part_size: usize, asset_size: usize) -> bool {
    part_size > asset_size
}

// None = enough space; Some(mib) = the MiB the error names (full asset size times three, rounded up)
pub fn space_short_mib(free: usize, size: usize, offset: usize) -> Option<usize> {
    if free >= (size - offset) * 3 {
        return None;
    }
    Some((size * 3 + 1048575) / 1048576)
}

pub fn linux_job(platform: &str) -> bool {
    let bytes = platform.as_bytes();
    bytes.len() >= 6
        && bytes[0] == b'l'
        && bytes[1] == b'i'
        && bytes[2] == b'n'
        && bytes[3] == b'u'
        && bytes[4] == b'x'
        && bytes[5] == b'-'
}
