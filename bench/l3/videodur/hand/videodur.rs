#[derive(Clone, Copy)]
pub struct BoxHead {
    pub status: i64,
    pub kind: i64,
    pub size: i64,
    pub header: i64,
}

#[derive(Clone, Copy)]
pub struct Step {
    pub action: i64,
    pub position: i64,
    pub extra: i64,
}

fn boxes_max() -> i64 { return 64; }
fn moov_max() -> i64 { return 536870912; }
fn header_bytes() -> i64 { return 16; }
fn mvhd_bytes() -> i64 { return 32; }
fn max_safe() -> i64 { return 9007199254740991; }

pub fn min(a: i64, b: i64) -> i64 {
    if a < b { return a; }
    return b;
}

fn separator(byte: i64, windows: bool) -> bool {
    return byte == 47 || (windows && byte == 92);
}

fn lower(byte: i64) -> i64 {
    if 65 <= byte && byte <= 90 { return byte + 32; }
    return byte;
}

pub fn video_name(path: &str, windows: bool) -> bool {
    let mut start: usize = 0;
    let mut end: usize = path.len();
    if windows && end >= 2 && path.as_bytes()[1] == 58 {
        let drive: i64 = lower(path.as_bytes()[0] as i64);
        if 97 <= drive && drive <= 122 { start = 2; }
    }
    while end > start && separator(path.as_bytes()[end - 1] as i64, windows) {
        end = end - 1;
    }
    if end - start < 5 { return false; }
    let dot: usize = end - 4;
    if path.as_bytes()[dot] != 46 || separator(path.as_bytes()[dot - 1] as i64, windows) {
        return false;
    }
    let a: i64 = lower(path.as_bytes()[dot + 1] as i64);
    let b: i64 = lower(path.as_bytes()[dot + 2] as i64);
    let c: i64 = lower(path.as_bytes()[dot + 3] as i64);
    return a == 109 && ((b == 112 && c == 52) || (b == 111 && c == 118) || (b == 52 && c == 118));
}

fn be32(bytes: &[u8], at: usize) -> i64 {
    return bytes[at] as i64 * 16777216 + bytes[at + 1] as i64 * 65536
        + bytes[at + 2] as i64 * 256 + bytes[at + 3] as i64;
}

pub fn head_len(position: i64, end: i64) -> i64 {
    if position > end || position + 8 > end { return -1; }
    return min(header_bytes(), end - position);
}

pub fn box_head(head: &[u8], position: i64, end: i64) -> BoxHead {
    let none: BoxHead = BoxHead { status: 0, kind: 0, size: 0, header: 0 };
    if position > end || position + 8 > end || head.len() < 8 { return none; }
    let mut size: i64 = be32(head, 0);
    let mut header: i64 = 8;
    if size == 1 {
        if head.len() < 16 { return none; }
        let high: i64 = be32(head, 8);
        if high > 2097151 { return none; }
        size = high * 4294967296 + be32(head, 12);
        header = header_bytes();
    } else if size == 0 {
        size = end - position;
    }
    if size < header || size > end - position { return none; }
    let tag: i64 = be32(head, 4);
    let mut kind: i64 = 0;
    if tag == 1836019574 { kind = 1; }
    if tag == 1836476516 { kind = 2; }
    return BoxHead { status: 1, kind: kind, size: size, header: header };
}

pub fn duration_ms(body: &[u8]) -> i64 {
    if body.len() == 0 { return -1; }
    let version: i64 = body[0] as i64;
    let mut timescale: i64 = 0;
    let mut duration: i64 = 0;
    if version == 0 {
        if body.len() < 20 { return -1; }
        timescale = be32(body, 12);
        duration = be32(body, 16);
        if duration == 4294967295 { return -1; }
    } else if version == 1 {
        if body.len() < 32 { return -1; }
        timescale = be32(body, 20);
        let high: i64 = be32(body, 24);
        if high > 2097151 { return -1; }
        duration = high * 4294967296 + be32(body, 28);
    } else {
        return -1;
    }
    if timescale <= 0 { return -1; }
    let scaled: i64 = duration * 1000;
    let mut ms: i64 = scaled / timescale;
    if (scaled % timescale) * 2 >= timescale { ms = ms + 1; }
    if ms == 0 || ms > max_safe() { return -1; }
    return ms;
}

pub fn read_gate(path: &str, windows: bool, size: i64) -> bool {
    return video_name(path, windows) && 16 <= size && size <= max_safe();
}

// Actions are STOP (0), NEXT (1), ENTER (2), and BODY (3).
pub fn top_step(position: i64, file_size: i64, count: i64, status: i64, kind: i64, size: i64, header: i64) -> Step {
    let stop: Step = Step { action: 0, position: 0, extra: 0 };
    if status != 1 { return stop; }
    let end: i64 = position + size;
    if kind == 1 {
        let child: i64 = position + header;
        if size > moov_max() || child >= end { return stop; }
        return Step { action: 2, position: child, extra: end };
    }
    if count + 1 < boxes_max() && end < file_size {
        return Step { action: 1, position: end, extra: 0 };
    }
    return stop;
}

pub fn child_step(child: i64, end: i64, count: i64, status: i64, kind: i64, size: i64, header: i64) -> Step {
    let stop: Step = Step { action: 0, position: 0, extra: 0 };
    if status != 1 { return stop; }
    if kind == 2 {
        return Step { action: 3, position: child + header, extra: min(mvhd_bytes(), size - header) };
    }
    let next: i64 = child + size;
    if count + 1 < boxes_max() && next < end {
        return Step { action: 1, position: next, extra: 0 };
    }
    return stop;
}
