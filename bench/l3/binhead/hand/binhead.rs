// Byte weights are written explicitly in both ports.
fn le16(bytes: &[u8], at: usize) -> i64 {
    return i64::from(bytes[at]) + i64::from(bytes[at + 1]) * 256;
}

fn le32(bytes: &[u8], at: usize) -> i64 {
    return i64::from(bytes[at]) + i64::from(bytes[at + 1]) * 256 + i64::from(bytes[at + 2]) * 65536 + i64::from(bytes[at + 3]) * 16777216;
}

fn le53(bytes: &[u8], at: usize) -> i64 {
    return i64::from(bytes[at]) + i64::from(bytes[at + 1]) * 256 + i64::from(bytes[at + 2]) * 65536 + i64::from(bytes[at + 3]) * 16777216 + i64::from(bytes[at + 4]) * 4294967296 + i64::from(bytes[at + 5]) * 1099511627776 + i64::from(bytes[at + 6]) * 281474976710656;
}

fn be16(bytes: &[u8], at: usize) -> i64 {
    return i64::from(bytes[at]) * 256 + i64::from(bytes[at + 1]);
}

fn be32(bytes: &[u8], at: usize) -> i64 {
    return i64::from(bytes[at]) * 16777216 + i64::from(bytes[at + 1]) * 65536 + i64::from(bytes[at + 2]) * 256 + i64::from(bytes[at + 3]);
}

pub struct Zip64 {
    pub status: i64,
    pub has_size: bool,
    pub size: i64,
    pub has_csize: bool,
    pub csize: i64,
    pub has_offset: bool,
    pub offset: i64,
    pub has_disk: bool,
    pub disk: i64,
}

fn zip_result(status: i64) -> Zip64 {
    return Zip64 {
        status: status,
        has_size: false, size: 0,
        has_csize: false, csize: 0,
        has_offset: false, offset: 0,
        has_disk: false, disk: 0,
    };
}

pub fn zip64_extra(bytes: &[u8], want_size: bool, want_csize: bool, want_offset: bool, want_disk: bool) -> Zip64 {
    let n: usize = bytes.len();
    let wanted: bool = want_size || want_csize || want_offset || want_disk;
    let mut p: usize = 0;
    while n - p >= 4 {
        let id: i64 = le16(bytes, p);
        let length: usize = le16(bytes, p + 2) as usize;
        let start: usize = p + 4;
        if length > n - start { return zip_result(1); }
        let end: usize = start + length;
        if id == 1 {
            let mut q: usize = start;
            let mut out: Zip64 = zip_result(0);
            if want_size {
                if end - q < 8 { return zip_result(2); }
                if bytes[q + 7] != 0 || bytes[q + 6] > 31 { return zip_result(4); }
                out.has_size = true;
                out.size = le53(bytes, q);
                q = q + 8;
            }
            if want_csize {
                if end - q < 8 { return zip_result(2); }
                if bytes[q + 7] != 0 || bytes[q + 6] > 31 { return zip_result(4); }
                out.has_csize = true;
                out.csize = le53(bytes, q);
                q = q + 8;
            }
            if want_offset {
                if end - q < 8 { return zip_result(2); }
                if bytes[q + 7] != 0 || bytes[q + 6] > 31 { return zip_result(4); }
                out.has_offset = true;
                out.offset = le53(bytes, q);
                q = q + 8;
            }
            if want_disk {
                if end - q < 4 { return zip_result(2); }
                out.has_disk = true;
                out.disk = le32(bytes, q);
            }
            return out;
        }
        p = end;
    }
    if wanted { return zip_result(3); }
    return zip_result(0);
}

pub struct ImageSize {
    pub found: bool,
    pub width: i64,
    pub height: i64,
}

fn no_size() -> ImageSize {
    return ImageSize { found: false, width: 0, height: 0 };
}

pub fn read_size(head: &[u8]) -> ImageSize {
    let n: usize = head.len();
    if n >= 24 && be32(head, 0) == 2303741511 && be32(head, 4) == 218765834 &&
        head[12] == 73 && head[13] == 72 && head[14] == 68 && head[15] == 82 {
        return ImageSize { found: true, width: be32(head, 16), height: be32(head, 20) };
    }
    if n < 4 || head[0] != 255 || head[1] != 216 { return no_size(); }
    let mut at: usize = 2;
    while at + 4 <= n {
        if head[at] != 255 { return no_size(); }
        let marker: u8 = head[at + 1];
        if marker == 255 { at = at + 1; continue; }
        if marker == 1 || (208 <= marker && marker <= 216) { at = at + 2; continue; }
        if marker == 217 || marker == 218 { return no_size(); }
        let length: usize = be16(head, at + 2) as usize;
        if length < 2 { return no_size(); }
        if 192 <= marker && marker <= 207 && marker != 196 && marker != 200 && marker != 204 {
            if at + 9 > n { return no_size(); }
            return ImageSize { found: true, width: be16(head, at + 7), height: be16(head, at + 5) };
        }
        at = at + 2 + length;
    }
    return no_size();
}
