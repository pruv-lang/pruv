// LMAP-YE hand Rust: the embedded Office thumbnail reader of Lair src/backend/office-thumbnail.ts (dc75b4738). File
// reads, inflateRaw and the try / catch are host work. Same structure as ../root.pruv.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thumb { Jpeg, Png }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method { Stored, Deflate, Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span { pub offset: u64, pub size: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry { pub method: Method, pub compressed: u64, pub plain: u64, pub offset: u64 }

fn max_thumbnail() -> u64 { 2097152 }

// ---- little-endian fields (Buffer readUInt16LE / readUInt32LE).
fn le16(b: &[u8], at: usize) -> u16 { u16::from_le_bytes([b[at], b[at + 1]]) }
fn le32(b: &[u8], at: usize) -> u32 { u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) }

// ---- officeThumbnail (:46-48): the size gate (Number.isSafeInteger) and the tail window.
pub fn tail_span(size: u64) -> Option<Span> {
    if size > 9007199254740991 || size < 22 { return None; }
    let mut length = size;
    if length > 65557 { length = 65557; }
    Some(Span { offset: size - length, size: length })
}

// ---- EOCD scan (:51-58): backwards, the comment length must end exactly at the tail end.
pub fn find_eocd(tail: &[u8]) -> Option<usize> {
    let n = tail.len();
    if n < 22 { return None; }
    let mut i = n - 22;
    loop {
        if le32(tail, i) == 0x0605_4b50 && 22 + le16(tail, i + 20) as usize == n - i { return Some(i); }
        if i == 0 { return None; }
        i -= 1;
    }
}

// ---- central directory bounds (:59-63): no zip64 marks, 46 <= size <= 1 MiB, inside the file.
pub fn directory_span(tail: &[u8], eocd: usize, size: u64) -> Option<Span> {
    let n = tail.len();
    if eocd > n || n - eocd < 22 { return None; }
    let length = le32(tail, eocd + 12);
    let offset = le32(tail, eocd + 16);
    if le16(tail, eocd + 10) == 0xffff || length == 0xffff_ffff || offset == 0xffff_ffff { return None; }
    if length < 46 || length > 1048576 || offset as u64 + length as u64 > size { return None; }
    Some(Span { offset: offset as u64, size: length as u64 })
}

// ---- NAMES (:18) compared as bytes.
fn name_is(d: &[u8], at: usize, n: usize, want: Thumb) -> bool {
    match want {
        Thumb::Jpeg => n == 23 && d[at..at + 23] == *b"docProps/thumbnail.jpeg",
        Thumb::Png => n == 22 && d[at..at + 22] == *b"docProps/thumbnail.png",
    }
}

fn method_of(m: u16) -> Method {
    if m == 0 { return Method::Stored; }
    if m == 8 { return Method::Deflate; }
    Method::Other
}

// ---- directory walk (:67-79) + found.find (:82): the first unencrypted entry of that name before the walk stops.
pub fn find_entry(directory: &[u8], want: Thumb) -> Option<Entry> {
    let d = directory.len();
    let mut at = 0;
    loop {
        if d - at < 46 { return None; }
        if le32(directory, at) != 0x0201_4b50 { return None; }
        let name_length = le16(directory, at + 28) as usize;
        let next = at + 46 + name_length + le16(directory, at + 30) as usize + le16(directory, at + 32) as usize;
        if next > d { return None; }
        if name_is(directory, at + 46, name_length, want) && le16(directory, at + 8) & 1 == 0 {
            return Some(Entry {
                method: method_of(le16(directory, at + 10)),
                compressed: le32(directory, at + 20) as u64,
                plain: le32(directory, at + 24) as u64,
                offset: le32(directory, at + 42) as u64,
            });
        }
        at = next;
    }
}

// ---- entry checks (:84-86).
pub fn entry_ok(e: Entry, size: u64) -> bool {
    if e.method == Method::Other { return false; }
    if e.compressed < 1 || e.compressed > max_thumbnail() || e.plain < 1 || e.plain > max_thumbnail() { return false; }
    if e.method == Method::Stored && e.compressed != e.plain { return false; }
    e.offset <= size && size - e.offset >= 30
}

// ---- local header (:88-90): signature, then the data must end inside the file.
pub fn data_start(local: &[u8], e: Entry, size: u64) -> Option<u64> {
    if local.len() < 30 { return None; }
    if le32(local, 0) != 0x0403_4b50 { return None; }
    let start = e.offset + 30 + le16(local, 26) as u64 + le16(local, 28) as u64;
    if start + e.compressed > size { return None; }
    Some(start)
}

// ---- matchesName (:38-41).
fn matches_name(want: Thumb, b: &[u8]) -> bool {
    let n = b.len();
    match want {
        Thumb::Png => {
            n >= 8 && b[0] == 137 && b[1] == 80 && b[2] == 78 && b[3] == 71 && b[4] == 13 && b[5] == 10 && b[6] == 26
                && b[7] == 10
        }
        Thumb::Jpeg => n >= 3 && b[0] == 255 && b[1] == 216 && b[2] == 255,
    }
}

// ---- final check (:95).
pub fn thumb_ok(want: Thumb, e: Entry, plain: &[u8]) -> bool {
    plain.len() as u64 == e.plain && matches_name(want, plain)
}
