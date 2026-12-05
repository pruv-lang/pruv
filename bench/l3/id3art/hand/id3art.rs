#[derive(Clone, Copy)]
pub struct BoxRange {
    pub start: i64,
    pub end: i64,
}

#[derive(Clone, Copy)]
pub struct Picture {
    pub status: i64,
    pub kind: i64,
    pub start: i64,
    pub len: i64,
}

pub fn art_limit() -> usize { return 8388608; }
pub fn tag_limit() -> usize { return 16777216; }

fn be24(data: &[u8], at: usize) -> usize {
    return ((data[at] as usize) << 16) + ((data[at + 1] as usize) << 8) + data[at + 2] as usize;
}

fn be32(data: &[u8], at: usize) -> usize {
    return ((data[at] as usize) << 24) + be24(data, at + 1);
}

fn byte_at(data: &[u8], at: usize) -> u8 {
    if at < data.len() { return data[at]; }
    return 0;
}

pub fn syncsafe(data: &[u8], at: usize) -> usize {
    return (((byte_at(data, at) & 127) as usize) << 21)
        + (((byte_at(data, at + 1) & 127) as usize) << 14)
        + (((byte_at(data, at + 2) & 127) as usize) << 7)
        + (byte_at(data, at + 3) & 127) as usize;
}

fn append_resync(bytes: &[u8], out: &mut Vec<u8>) {
    let mut at: usize = 0;
    while at < bytes.len() {
        let byte: u8 = bytes[at];
        out.push(byte);
        at = at + 1;
        if byte == 255 && at < bytes.len() && bytes[at] == 0 { at = at + 1; }
    }
}

pub fn resync(bytes: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.reserve_exact(bytes.len());
    append_resync(bytes, &mut out);
    return out;
}

fn zero_at(frame: &[u8], mut at: usize) -> i64 {
    while at < frame.len() {
        if frame[at] == 0 { return at as i64; }
        at = at + 1;
    }
    return -1;
}

pub fn picture_frame(frame: &[u8], version: u8) -> Picture {
    let none: Picture = Picture { status: 0, kind: 0, start: 0, len: 0 };
    let mut at: usize = 1;
    if version == 2 {
        at = at + 3;
    } else {
        let end: i64 = zero_at(frame, at);
        if end < 0 { return none; }
        at = end as usize + 1;
    }
    if at >= frame.len() { return none; }
    let kind: u8 = frame[at];
    at = at + 1;
    if frame[0] == 1 || frame[0] == 2 {
        while at + 1 < frame.len() && (frame[at] != 0 || frame[at + 1] != 0) { at = at + 2; }
        at = at + 2;
    } else {
        let end: i64 = zero_at(frame, at);
        if end < 0 { return none; }
        at = end as usize + 1;
    }
    if at >= frame.len() { return none; }
    return Picture { status: 1, kind: kind as i64, start: at as i64, len: (frame.len() - at) as i64 };
}

fn id_byte(byte: u8) -> bool {
    return (65 <= byte && byte <= 90) || (48 <= byte && byte <= 57);
}

fn walk_id3(body: &[u8], version: u8, flags: u8, source: i64, base: usize, mut arena: Vec<u8>) -> (Vec<i64>, Vec<u8>) {
    let mut rows: Vec<i64> = Vec::new();
    let mut at: usize = 0;
    if flags & 64 != 0 && version > 2 {
        if version == 4 {
            at = syncsafe(body, 0);
        } else {
            if body.len() < 4 {
                rows.push(1);
                return (rows, arena);
            }
            at = be32(body, 0) + 4;
        }
    }
    rows.push(0);
    let mut head: usize = 10;
    if version == 2 { head = 6; }
    while at + head <= body.len() {
        if !id_byte(body[at]) || !id_byte(body[at + 1]) || !id_byte(body[at + 2])
            || (version != 2 && !id_byte(body[at + 3])) { break; }
        let mut size: usize = 0;
        let mut format: u8 = 0;
        let mut is_picture: bool = false;
        if version == 2 {
            size = be24(body, at + 3);
            is_picture = body[at] == 80 && body[at + 1] == 73 && body[at + 2] == 67;
        } else {
            if version == 4 { size = syncsafe(body, at + 4); }
            else { size = be32(body, at + 4); }
            format = body[at + 9];
            is_picture = body[at] == 65 && body[at + 1] == 80 && body[at + 2] == 73 && body[at + 3] == 67;
        }
        let mut start: usize = at + head;
        if size > body.len() - start { break; }
        at = start + size;
        if !is_picture { continue; }
        let mut from: i64 = source;
        let mut origin: usize = base;
        let mut picture: Picture = Picture { status: 0, kind: 0, start: 0, len: 0 };
        if version == 4 {
            if format & 12 != 0 { continue; }
            if format & 64 != 0 && start < at { start = start + 1; }
            if format & 1 != 0 {
                if at - start < 4 { start = at; }
                else { start = start + 4; }
            }
        } else if version == 3 {
            if format & 192 != 0 { continue; }
            if format & 32 != 0 && start < at { start = start + 1; }
        }
        if version == 4 && (format & 2 != 0 || flags & 128 != 0) {
            from = 1;
            origin = arena.len();
            append_resync(&body[start..at], &mut arena);
            if arena.len() - origin <= 4 { continue; }
            picture = picture_frame(&arena[origin..arena.len()], version);
        } else {
            if at - start <= 4 { continue; }
            origin = origin + start;
            picture = picture_frame(&body[start..at], version);
        }
        if picture.status == 1 {
            rows.push(picture.kind);
            rows.push(from);
            rows.push(origin as i64 + picture.start);
            rows.push(picture.len);
        }
    }
    return (rows, arena);
}

pub fn id3_pictures(tag: &[u8]) -> (Vec<i64>, Vec<u8>) {
    let version: u8 = byte_at(tag, 3);
    let flags: u8 = byte_at(tag, 5);
    let mut start: usize = 10;
    if tag.len() < start { start = tag.len(); }
    let body: &[u8] = &tag[start..tag.len()];
    if flags & 128 != 0 && version < 4 {
        let arena: Vec<u8> = resync(body);
        let empty: Vec<u8> = Vec::new();
        let (rows, rest): (Vec<i64>, Vec<u8>) = walk_id3(&arena, version, flags, 1, 0, empty);
        return (rows, arena);
    }
    let empty: Vec<u8> = Vec::new();
    return walk_id3(body, version, flags, 0, start, empty);
}

fn image_kind(data: &[u8], start: i64, size: i64) -> i64 {
    if start < 0 || size < 8 { return 0; }
    let at: usize = start as usize;
    let length: usize = size as usize;
    if at > data.len() || length > art_limit() || length > data.len() - at { return 0; }
    if data[at] == 255 && data[at + 1] == 216 && data[at + 2] == 255 { return 1; }
    if be32(data, at) == 2303741511 && be32(data, at + 4) == 218765834 { return 2; }
    return 0;
}

pub fn best_picture(rows: &[i64], data: &[u8], arena: &[u8]) -> i64 {
    let mut pass: usize = 0;
    while pass < 2 {
        let mut at: usize = 0;
        while at + 4 <= rows.len() {
            if (rows[at] == 3) == (pass == 0) {
                let source: i64 = rows[at + 1];
                let start: i64 = rows[at + 2];
                let size: i64 = rows[at + 3];
                let mut kind: i64 = 0;
                if source == 0 { kind = image_kind(data, start, size); }
                if source == 1 { kind = image_kind(arena, start, size); }
                if kind != 0 { return at as i64 + kind; }
            }
            at = at + 4;
        }
        pass = pass + 1;
    }
    return -1;
}

pub fn next_box(data: &[u8], mut at: usize, end: usize, kind: usize) -> BoxRange {
    let none: BoxRange = BoxRange { start: -1, end: -1 };
    while at <= end && end - at >= 8 {
        if at > data.len() || data.len() - at < 8 { return none; }
        let mut size: usize = be32(data, at);
        let mut header: usize = 8;
        if size == 1 {
            if data.len() - at < 16 { return none; }
            let high: usize = be32(data, at + 8);
            if high > 2097151 { return none; }
            size = (high << 32) + be32(data, at + 12);
            header = 16;
        } else if size == 0 {
            size = end - at;
        }
        if size < header || size > end - at { return none; }
        if be32(data, at + 4) == kind {
            return BoxRange { start: (at + header) as i64, end: (at + size) as i64 };
        }
        at = at + size;
    }
    return none;
}

pub fn covr_pictures(items: &[u8]) -> Vec<i64> {
    let mut rows: Vec<i64> = Vec::new();
    let mut at: usize = 0;
    while at + 16 <= items.len() {
        let length: usize = be32(items, at);
        if length < 16 || length > items.len() - at { break; }
        if be32(items, at + 4) == 1684108385 {
            rows.push(3);
            rows.push(0);
            rows.push((at + 16) as i64);
            rows.push((length - 16) as i64);
        }
        at = at + length;
    }
    return rows;
}

pub fn flac_picture(block: &[u8]) -> Picture {
    let none: Picture = Picture { status: 0, kind: 0, start: 0, len: 0 };
    let mut offset: usize = 4;
    if offset + 4 <= block.len() { offset = offset + 4 + be32(block, offset); }
    if offset + 4 <= block.len() { offset = offset + 4 + be32(block, offset) + 16; }
    if offset + 4 <= block.len() {
        let size: usize = be32(block, offset);
        if size <= block.len() - offset - 4 {
            return Picture { status: 1, kind: be32(block, 0) as i64, start: (offset + 4) as i64, len: size as i64 };
        }
    }
    return none;
}

pub fn is_id3(head: &[u8]) -> bool {
    return head.len() == 10 && head[0] == 73 && head[1] == 68 && head[2] == 51 && head[3] >= 2 && head[3] <= 4;
}

pub fn tag_length(head: &[u8]) -> usize {
    return 10 + syncsafe(head, 6);
}

pub fn tag_allowed(length: usize) -> bool {
    return length <= tag_limit();
}

pub fn tag_after(head: &[u8], length: usize) -> usize {
    if byte_at(head, 3) == 4 && byte_at(head, 5) & 16 != 0 { return length + 10; }
    return length;
}

pub fn is_flac(probe: &[u8]) -> bool {
    return probe.len() == 4 && be32(probe, 0) == 1716281667;
}

pub fn is_mp4(head: &[u8], after: usize) -> bool {
    return after == 0 && head.len() >= 8 && be32(head, 4) == 1718909296;
}
