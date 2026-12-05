pub struct Cookie {
    pub found: bool,
    pub start: usize,
    pub end: usize,
}

struct Field {
    ok: bool,
    start: usize,
    end: usize,
    next: usize,
}

pub struct Packet {
    pub need_more: bool,
    pub total: i64,
    pub action: i64,
}

fn be16(buf: &[u8], at: usize) -> usize {
    return usize::from(buf[at]) * 256 + usize::from(buf[at + 1]);
}

fn le16(buf: &[u8], at: usize) -> i64 {
    return i64::from(buf[at]) + 256 * i64::from(buf[at + 1]);
}

fn le32(buf: &[u8], at: usize) -> i64 {
    return le16(buf, at) + 65536 * le16(buf, at + 2);
}

pub fn pad(n: i64) -> i64 {
    return (n + 3) / 4 * 4;
}

pub fn to_keysym(cp: i64) -> i64 {
    if cp == 10 || cp == 13 { return 65293; }
    if cp == 9 { return 65289; }
    if cp < 32 || cp == 127 { return -1; }
    if (cp >= 32 && cp <= 126) || (cp >= 160 && cp <= 255) { return cp; }
    return 16777216 + cp;
}

pub fn keysyms(text: &str) -> Vec<i64> {
    let mut out = Vec::new();
    for ch in text.chars() {
        let key = to_keysym(ch as i64);
        if key != -1 {
            out.push(key);
        }
    }
    return out;
}

fn field(file: &[u8], pos: usize) -> Field {
    if file.len() - pos < 2 {
        return Field { ok: false, start: 0, end: 0, next: pos };
    }
    let size = be16(file, pos);
    let start = pos + 2;
    if file.len() - start < size {
        return Field { ok: false, start: 0, end: 0, next: pos };
    }
    let end = start + size;
    return Field { ok: true, start: start, end: end, next: end };
}

fn equals(file: &[u8], start: usize, end: usize, text: &str) -> bool {
    let bytes = text.as_bytes();
    if end - start != bytes.len() { return false; }
    let mut i = 0;
    while i < bytes.len() {
        if file[start + i] != bytes[i] { return false; }
        i = i + 1;
    }
    return true;
}

pub fn find_cookie(file: &[u8], display: &str, host: &str) -> Cookie {
    let mut pos = 0;
    while file.len() - pos >= 2 {
        let family = be16(file, pos);
        pos = pos + 2;
        let address = field(file, pos);
        if !address.ok { break; }
        let number = field(file, address.next);
        if !number.ok { break; }
        let name = field(file, number.next);
        if !name.ok { break; }
        let data = field(file, name.next);
        if !data.ok { break; }
        pos = data.next;
        if !equals(file, name.start, name.end, "MIT-MAGIC-COOKIE-1") { continue; }
        if number.start != number.end && !equals(file, number.start, number.end, display) { continue; }
        if family == 65535 || (family == 256 && equals(file, address.start, address.end, host)) {
            return Cookie { found: true, start: data.start, end: data.end };
        }
    }
    return Cookie { found: false, start: 0, end: 0 };
}

pub fn next_packet(buf: &[u8], ready: bool, want: i64) -> Packet {
    let n = buf.len() as i64;
    if !ready {
        if n < 8 { return Packet { need_more: true, total: 0, action: 0 }; }
        let total = 8 + 4 * le16(buf, 6);
        if n < total { return Packet { need_more: true, total: 0, action: 0 }; }
        let action = if want != -1 && le16(buf, 2) != want { 4 } else { 1 };
        return Packet { need_more: false, total: total, action: action };
    }
    if n < 32 { return Packet { need_more: true, total: 0, action: 0 }; }
    let kind = buf[0];
    let total = if kind == 1 { 32 + 4 * le32(buf, 4) } else { 32 };
    if n < total { return Packet { need_more: true, total: 0, action: 0 }; }
    let action = if kind == 0 { 2 }
        else if kind == 1 && (want == -1 || le16(buf, 2) == want) { 3 }
        else { 4 };
    return Packet { need_more: false, total: total, action: action };
}

pub fn remap_request(code: i64, keysym: i64, out: &mut [u8]) {
    let a = (keysym % 256) as u8;
    let b = (keysym / 256 % 256) as u8;
    let c = (keysym / 65536 % 256) as u8;
    let d = (keysym / 16777216 % 256) as u8;
    out[0] = 100;
    out[1] = 1;
    out[2] = 4;
    out[3] = 0;
    out[4] = code as u8;
    out[5] = 2;
    out[6] = 0;
    out[7] = 0;
    out[8] = a;
    out[9] = b;
    out[10] = c;
    out[11] = d;
    out[12] = a;
    out[13] = b;
    out[14] = c;
    out[15] = d;
}

pub fn first_column(map: &[u8], min_key: i64, max_key: i64, per_key: i64, code: i64) -> i64 {
    if code < min_key || code > max_key { return -1; }
    let at = 32 + 4 * ((code - min_key) * per_key);
    return le32(map, at as usize);
}

pub fn free_rows(map: &[u8], min_key: i64, max_key: i64, per_key: i64) -> Vec<i64> {
    let mut out = Vec::new();
    let mut code = max_key;
    while code >= min_key {
        let mut empty = true;
        let mut i = 0;
        while i < per_key {
            let at = 32 + 4 * ((code - min_key) * per_key + i);
            if le32(map, at as usize) != 0 {
                empty = false;
                break;
            }
            i = i + 1;
        }
        if empty { out.push(code); }
        code = code - 1;
    }
    return out;
}
