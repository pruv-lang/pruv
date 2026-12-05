use std::fmt::Write;

#[derive(Clone, Copy)]
pub struct Tlv {
    pub tag: u8,
    pub start: usize,
    pub end: usize,
    pub next: usize,
}

fn read_tlv_in(buf: &[u8], off: usize, end: usize) -> Result<Tlv, i64> {
    if end - off < 2 { return Err(1); }
    let tag = buf[off];
    let mut length = usize::from(buf[off + 1]);
    let mut pos = off + 2;
    if length & 128 != 0 {
        let n = length & 127;
        if n < 1 || n > 4 || n > end - pos { return Err(1); }
        length = 0;
        let mut i = 0;
        while i < n {
            length = length * 256 + usize::from(buf[pos + i]);
            i += 1;
        }
        pos += n;
    }
    if length > end - pos { return Err(1); }
    Ok(Tlv { tag, start: pos, end: pos + length, next: pos + length })
}

pub fn read_tlv(buf: &[u8], off: usize) -> Result<Tlv, i64> {
    read_tlv_in(buf, off, buf.len())
}

pub fn children(buf: &[u8], start: usize, end: usize) -> Result<Vec<i64>, i64> {
    let mut out = Vec::new();
    let mut off = start;
    while off < end {
        let t = read_tlv_in(buf, off, end)?;
        out.push(i64::from(t.tag));
        out.push(t.start as i64);
        out.push(t.end as i64);
        out.push(t.next as i64);
        off = t.next;
    }
    Ok(out)
}

pub fn expect_tag(present: bool, got: i64, tag: i64) -> i64 {
    if !present || got != tag { return 1; }
    0
}

pub fn oid_string(buf: &[u8], start: usize, end: usize) -> Result<String, i64> {
    if start == end { return Err(1); }
    let first = buf[start];
    let mut out = String::new();
    write!(&mut out, "{}", first / 40).unwrap();
    out.push('.');
    write!(&mut out, "{}", first % 40).unwrap();
    let mut v = 0;
    let mut i = start + 1;
    while i < end {
        let b = buf[i];
        if v > 70368744177663 { return Err(1); }
        v = v * 128 + i64::from(b & 127);
        if b & 128 == 0 {
            out.push('.');
            write!(&mut out, "{}", v).unwrap();
            v = 0;
        }
        i += 1;
    }
    Ok(out)
}

pub fn int_value(buf: &[u8], start: usize, end: usize) -> i64 {
    let mut v = 0;
    let mut i = start;
    while i < end {
        let b = buf[i];
        if v > 35184372088831 { return -1; }
        v = v * 256 + i64::from(b);
        i += 1;
    }
    v
}
