//! pkgs/ws written by hand in safe Rust: the same checks, buffers and allocation sites, and the loops of
//! bench.pruv. The baseline of bench/ws. Its deflate is bench/flate/hand.rs. The handshake and the send policy
//! are not measured.
use crate::flate::{Deflate, Flush, Inflate, Status};

const TEXT: u8 = 1;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const MAX_LIMIT: usize = 1 << 30;
const THRESHOLD: usize = 1024;

#[derive(Clone, Copy)]
pub struct Rules { max: usize, deflate: bool, masked: bool }

pub enum Frame {
    More,
    Bad(u16),
    Part(usize),
    Data(u8, usize, usize, usize),
    Joined(u8, usize),
    Control(u8, usize, usize, usize),
}

pub struct Message { op: u8, packed: bool, wire: usize, made: usize, closed: bool, data: Vec<u8>, z: Option<Inflate> }

impl Message {
    pub fn new(deflate: bool) -> Message {
        Message {
            op: 0, packed: false, wire: 0, made: 0, closed: false, data: Vec::new(),
            z: deflate.then(|| Inflate::new(0, 0)),
        }
    }
}

struct Head { fin: bool, rsv1: bool, op: u8, lo: usize, n: usize }

/// `Err(None)` while bytes are missing.
fn read_head(buf: &[u8], at: usize, r: Rules, open: u8, wire: usize) -> Result<Head, Option<u16>> {
    if buf.len() - at < 2 { return Err(None); }
    let (b0, b1) = (buf[at], buf[at + 1]);
    let fin = b0 >= 128;
    let rsv1 = b0 & 64 != 0;
    let op = b0 & 15;
    if b0 & 48 != 0 { return Err(Some(1002)); }
    if (b1 >= 128) != r.masked { return Err(Some(1002)); }
    let mut n = (b1 & 127) as u64;
    if op >= 8 {
        if op > 10 || !fin || rsv1 || n > 125 { return Err(Some(1002)); }
    } else {
        if op > 2 || (op == 0) != (open != 0) { return Err(Some(1002)); }
        if rsv1 && (op == 0 || !r.deflate) { return Err(Some(1002)); }
    }
    let mut p = at + 2;
    if n == 126 {
        if buf.len() - p < 2 { return Err(None); }
        n = u16::from_be_bytes(buf[p..p + 2].try_into().unwrap()) as u64;
        p += 2;
    } else if n == 127 {
        if buf.len() - p < 8 { return Err(None); }
        n = u64::from_be_bytes(buf[p..p + 8].try_into().unwrap());
        if n > i64::MAX as u64 { return Err(Some(1002)); }
        p += 8;
    }
    if n > r.max as u64 { return Err(Some(1009)); }
    let n = n as usize;
    if op == 0 && wire > r.max - n { return Err(Some(1009)); }
    if r.masked {
        if buf.len() - p < 4 { return Err(None); }
        p += 4;
    }
    Ok(Head { fin, rsv1, op, lo: p, n })
}

fn apply_mask(buf: &mut [u8], key: [u8; 4]) {
    let k32 = u32::from_le_bytes(key) as u64;
    let k64 = k32 | k32 << 32;
    let mut words = buf.chunks_exact_mut(8);
    for w in &mut words {
        let x = u64::from_le_bytes((&*w).try_into().unwrap()) ^ k64;
        w.copy_from_slice(&x.to_le_bytes());
    }
    for (i, b) in words.into_remainder().iter_mut().enumerate() { *b ^= key[i % 4]; }
}

fn close_code_ok(code: u16) -> bool {
    (1000..=1003).contains(&code) || (1007..=1014).contains(&code) || (3000..=4999).contains(&code)
}

fn check_close(payload: &[u8]) -> Result<(), u16> {
    if payload.is_empty() { return Ok(()); }
    if payload.len() < 2 { return Err(1002); }
    if !close_code_ok(u16::from_be_bytes([payload[0], payload[1]])) { return Err(1002); }
    if std::str::from_utf8(&payload[2..]).is_err() { return Err(1007); }
    Ok(())
}

fn inflate_into(data: &mut Vec<u8>, made: usize, z: &mut Inflate, piece: &[u8], max: usize) -> Result<usize, u16> {
    z.set_budget(z.total().saturating_add(max - made));
    let (mut at, mut end) = (0, made);
    loop {
        let status = z.inflate(&piece[at..], &mut data[end..]);
        at += z.used;
        end += z.made;
        match status {
            Status::NeedInput => return Ok(end),
            Status::OutputFull => {
                let want = (2 * data.len()).max(data.len() + 4096).min(max);
                data.resize(want, 0);
            }
            Status::OverBudget => return Err(1009),
            // the streams measured here have no block marked final
            _ => return Err(1007),
        }
    }
}

/// The new message length; `data` is cut to the message only at the last fragment.
fn inflate_fragment(data: &mut Vec<u8>, made: usize, z: &mut Inflate, piece: &[u8], fin: bool, max: usize)
    -> Result<usize, u16> {
    let mut end = inflate_into(data, made, z, piece, max);
    if let (Ok(e), true) = (end, fin) {
        end = inflate_into(data, e, z, &[0, 0, 255, 255], max);
        if end.is_ok() && !z.between_blocks() { end = Err(1007); }
    }
    match end {
        Ok(e) => { if fin { data.truncate(e); } Ok(e) }
        Err(code) => { z.reset(0, 0); Err(code) }
    }
}

fn take_fragment(m: &mut Message, piece: &[u8], fin: bool, max: usize) -> Result<(), u16> {
    if m.made > max { return Err(1009); }
    if m.data.len() > max { m.data.truncate(max); }
    m.wire += piece.len();
    match &mut m.z {
        Some(z) if m.packed => m.made = inflate_fragment(&mut m.data, m.made, z, piece, fin, max)?,
        _ => {
            m.data.extend_from_slice(piece);
            m.made = m.data.len();
        }
    }
    Ok(())
}

pub fn next_frame(buf: &mut [u8], at: usize, r: Rules, m: &mut Message) -> Frame {
    if m.closed {
        return if at == buf.len() { Frame::More } else { Frame::Bad(1002) };
    }
    let h = match read_head(buf, at, r, m.op, m.wire) {
        Ok(h) => h,
        Err(None) => return Frame::More,
        Err(Some(code)) => return Frame::Bad(code),
    };
    if buf.len() - h.lo < h.n { return Frame::More; }
    let (lo, hi) = (h.lo, h.lo + h.n);
    let used = hi - at;
    if r.masked {
        let key = buf[lo - 4..lo].try_into().unwrap();
        apply_mask(&mut buf[lo..hi], key);
    }
    if h.op >= 8 {
        if h.op == CLOSE {
            if let Err(code) = check_close(&buf[lo..hi]) { return Frame::Bad(code); }
            m.closed = true;
        }
        return Frame::Control(h.op, lo, hi, used);
    }
    if h.op != 0 {
        if h.fin && !h.rsv1 {
            if h.op == TEXT && std::str::from_utf8(&buf[lo..hi]).is_err() { return Frame::Bad(1007); }
            return Frame::Data(h.op, lo, hi, used);
        }
        if m.data.len() > 1 << 20 { m.data = Vec::new(); } else { m.data.clear(); }
        m.op = h.op;
        m.packed = h.rsv1;
        m.wire = 0;
        m.made = 0;
    }
    if let Err(code) = take_fragment(m, &buf[lo..hi], h.fin, r.max) { return Frame::Bad(code); }
    if !h.fin { return Frame::Part(used); }
    let op = m.op;
    m.op = 0;
    if op == TEXT && std::str::from_utf8(&m.data).is_err() { return Frame::Bad(1007); }
    Frame::Joined(op, used)
}

fn header_len(n: usize, masked: bool) -> usize {
    let h = if n > 65535 { 10 } else if n >= 126 { 4 } else { 2 };
    if masked { h + 4 } else { h }
}

fn push_start(out: &mut Vec<u8>, op: u8, fin: bool, rsv1: bool, n: usize, mask_bit: u8) {
    let b0 = op | if fin { 128 } else { 0 } | if rsv1 { 64 } else { 0 };
    if n < 126 {
        out.extend_from_slice(&[b0, mask_bit | n as u8]);
    } else if n <= 65535 {
        out.extend_from_slice(&[b0, mask_bit | 126, (n / 256) as u8, n as u8]);
    } else {
        out.extend_from_slice(&[b0, mask_bit | 127, 0, 0, 0, 0]);
        out.extend_from_slice(&(n as u32).to_be_bytes());
    }
}

pub fn write_frame(out: &mut Vec<u8>, op: u8, fin: bool, rsv1: bool, payload: &[u8]) {
    assert!(payload.len() <= MAX_LIMIT);
    push_start(out, op, fin, rsv1, payload.len(), 0);
    out.extend_from_slice(payload);
}

pub fn write_masked_frame(out: &mut Vec<u8>, op: u8, fin: bool, rsv1: bool, payload: &[u8], key: u32) {
    assert!(payload.len() <= MAX_LIMIT);
    push_start(out, op, fin, rsv1, payload.len(), 128);
    out.extend_from_slice(&key.to_be_bytes());
    let lo = out.len();
    out.extend_from_slice(payload);
    apply_mask(&mut out[lo..], key.to_be_bytes());
}

pub struct SendQueue { bytes: Vec<u8>, head: usize, cap: usize, z: Option<Deflate>, reset_each: bool, closed: bool }

impl SendQueue {
    pub fn new(cap: usize, deflate: bool, reset_each: bool) -> SendQueue {
        SendQueue { bytes: Vec::new(), head: 0, cap, z: deflate.then(|| Deflate::new(0)), reset_each, closed: false }
    }

    pub fn queued(&self) -> usize { self.bytes.len() - self.head }

    pub fn sent(&mut self, n: usize) {
        self.head += n;
        let left = self.bytes.len() - self.head;
        if left == 0 {
            self.bytes.clear();
            self.head = 0;
        } else if self.head >= 65536 && self.head >= left {
            self.bytes.copy_within(self.head.., 0);
            self.bytes.truncate(left);
            self.head = 0;
        }
    }

    pub fn queue_frame(&mut self, op: u8, payload: &[u8]) -> bool {
        if self.closed || self.bytes.len() > MAX_LIMIT { return false; }
        let room = self.cap - self.queued();
        if (op == TEXT || op == BINARY) && payload.len() >= THRESHOLD {
            if let Some(z) = &mut self.z {
                let got = queue_packed(&mut self.bytes, z, op, payload, room);
                if self.reset_each { z.reset(0); }
                if let Some(queued) = got { return queued; }
            }
        }
        if header_len(payload.len(), false) + payload.len() > room { return false; }
        write_frame(&mut self.bytes, op, true, false, payload);
        true
    }
}

/// `None`: send it plain.
fn queue_packed(bytes: &mut Vec<u8>, z: &mut Deflate, op: u8, payload: &[u8], room: usize) -> Option<bool> {
    let mut out = vec![0; payload.len() + 5];
    let status = z.deflate(payload, &mut out, Flush::Sync);
    let n = match z.made.checked_sub(4) {
        Some(n) if status == Status::NeedInput && n <= payload.len() => n,
        _ => { z.reset(0); return None; }
    };
    if header_len(n, false) + n > room {
        z.reset(0);
        return Some(false);
    }
    write_frame(bytes, op, true, true, &out[..n]);
    Some(true)
}

pub fn drain(buf: &mut [u8], deflate: bool, masked: bool) -> i64 {
    let rules = Rules { max: 8 << 20, deflate, masked };
    let mut m = Message::new(deflate);
    let (mut at, mut sum) = (0, 0i64);
    while at < buf.len() {
        match next_frame(buf, at, rules, &mut m) {
            Frame::More | Frame::Bad(_) => return -1,
            Frame::Part(used) => at += used,
            Frame::Data(_, lo, hi, used) => { sum += (hi - lo) as i64; at += used; }
            Frame::Joined(_, used) => { sum += m.data.len() as i64; at += used; }
            Frame::Control(_, _, _, used) => at += used,
        }
    }
    sum
}

pub fn write_all(plain: &[u8], piece: i64, key: i64) -> i64 {
    let mut out = Vec::new();
    let mut sum = 0i64;
    for p in plain.chunks(piece as usize) {
        out.clear();
        write_masked_frame(&mut out, BINARY, true, false, p, key as u32);
        sum += out.len() as i64;
    }
    sum
}

pub fn queue_all(plain: &[u8], piece: i64, deflate: bool) -> i64 {
    let mut q = SendQueue::new(8 << 20, deflate, false);
    let mut sum = 0i64;
    for p in plain.chunks(piece as usize) {
        if !q.queue_frame(BINARY, p) { return -1; }
        let waiting = q.queued();
        sum += waiting as i64;
        q.sent(waiting);
    }
    sum
}
