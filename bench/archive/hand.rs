//! The same job as tests/archive/probe.pruv over pkgs/archive, in hand Rust: the same
//! checks, the same buffers, the same output. DEFLATE and CRC-32 come from bench/flate/hand.rs.
use crate::flate;

const END: u64 = 0x0605_4b50;
const END64: u64 = 0x0606_4b50;
const LOCATOR: u64 = 0x0706_4b50;
const CENTRAL: u64 = 0x0201_4b50;
const LOCAL: u64 = 0x0403_4b50;

const DAMAGED: i64 = -1;
const UNSUPPORTED: i64 = -2;
const ENCRYPTED: i64 = -3;
const MULTIDISK: i64 = -4;
const OUTSIDE: i64 = -5;
const UNSAFE: i64 = -6;
const LIMIT: i64 = -7;
const BAD_DATA: i64 = -8;
const BAD_SIZE: i64 = -9;
const BAD_SUM: i64 = -10;
const NO_ROOM: i64 = -11;
const CUT: i64 = -12;

fn le(data: &[u8], at: usize, width: usize) -> u64 {
    let mut b = [0u8; 8];
    b[..width].copy_from_slice(&data[at..at + width]);
    u64::from_le_bytes(b)
}

fn le16(data: &[u8], at: usize) -> u64 {
    u16::from_le_bytes(data[at..at + 2].try_into().unwrap()) as u64
}

fn le32(data: &[u8], at: usize) -> u64 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as u64
}

fn safe(name: &[u8]) -> bool {
    if name.is_empty() || name[0] == b'/' || name.len() >= 2 && name[1] == b':' && name[0].is_ascii_alphabetic() {
        return false;
    }
    if name.iter().any(|&c| c < 32 || c == 127 || c == b'\\') {
        return false;
    }
    let trimmed = name.strip_suffix(b"/").unwrap_or(name);
    trimmed.split(|&c| c == b'/').all(|p| !p.is_empty() && p != b"." && p != b"..")
}

// ---- ZIP

#[derive(Clone, Copy)]
struct Dir {
    count: u64,
    start: u64,
    size: u64,
}

fn find_end(tail: &[u8]) -> Option<usize> {
    let n = tail.len();
    let top = n.checked_sub(22)?;
    (n.saturating_sub(65557)..=top).rev().find(|&at| le32(tail, at) == END && at + 22 + le16(tail, at + 20) as usize <= n)
}

fn find_dir(data: &[u8]) -> Result<Dir, i64> {
    let tail = &data[data.len().saturating_sub(65577)..];
    let at = find_end(tail).ok_or(DAMAGED)?;
    let disk = le16(tail, at + 4);
    let cd_disk = le16(tail, at + 6);
    let here = le16(tail, at + 8);
    let count = le16(tail, at + 10);
    let size = le32(tail, at + 12);
    let start = le32(tail, at + 16);
    let pos = (data.len() - tail.len() + at) as u64;
    let located = at >= 20 && le32(tail, at - 20) == LOCATOR;
    let full = size == 0xffff_ffff || start == 0xffff_ffff || disk == 0xffff || cd_disk == 0xffff;
    if full || count == 0xffff && located {
        if !located {
            return Err(DAMAGED);
        }
        if le32(tail, at - 16) != 0 || le32(tail, at - 4) > 1 {
            return Err(MULTIDISK);
        }
        let record = le(tail, at - 12, 8);
        if pos < 76 || record > pos - 76 {
            return Err(DAMAGED);
        }
        return find_dir64(&data[record as usize..record as usize + 56], record);
    }
    if disk != 0 || cd_disk != 0 || here != count {
        return Err(MULTIDISK);
    }
    if size > pos || start > pos - size {
        return Err(OUTSIDE);
    }
    if count > size / 46 {
        return Err(DAMAGED);
    }
    Ok(Dir { count, start, size })
}

fn find_dir64(record: &[u8], at: u64) -> Result<Dir, i64> {
    if record.len() < 56 || le32(record, 0) != END64 {
        return Err(DAMAGED);
    }
    let here = le(record, 24, 8);
    let count = le(record, 32, 8);
    let size = le(record, 40, 8);
    let start = le(record, 48, 8);
    if le32(record, 16) != 0 || le32(record, 20) != 0 || here != count {
        return Err(MULTIDISK);
    }
    if size > at || start > at - size {
        return Err(OUTSIDE);
    }
    if count > size / 46 {
        return Err(DAMAGED);
    }
    Ok(Dir { count, start, size })
}

#[derive(Clone, Copy)]
struct Entry<'a> {
    method: u64,
    time: u32,
    date: u32,
    crc: u32,
    packed: u64,
    size: u64,
    offset: u64,
    name: &'a [u8],
    dir: bool,
}

struct Walk<'a> {
    cd: &'a [u8],
    at: usize,
    left: u64,
    start: u64,
}

impl<'a> Walk<'a> {
    fn next(&mut self) -> Result<Option<Entry<'a>>, i64> {
        let cd = self.cd;
        if self.left == 0 {
            return if self.at == cd.len() { Ok(None) } else { Err(DAMAGED) };
        }
        let at = self.at;
        if cd.len() < 46 || at > cd.len() - 46 || le32(cd, at) != CENTRAL {
            return Err(DAMAGED);
        }
        let flags = le16(cd, at + 8);
        let method = le16(cd, at + 10);
        let time = le16(cd, at + 12) as u32;
        let date = le16(cd, at + 14) as u32;
        let crc = le32(cd, at + 16) as u32;
        let packed = le32(cd, at + 20);
        let size = le32(cd, at + 24);
        let name_len = le16(cd, at + 28) as usize;
        let extra_len = le16(cd, at + 30) as usize;
        let comment_len = le16(cd, at + 32) as usize;
        let disk = le16(cd, at + 34);
        let offset = le32(cd, at + 42);
        let name_at = at + 46;
        let rest = name_len + extra_len + comment_len;
        if rest > cd.len() - name_at {
            return Err(DAMAGED);
        }
        if flags & 65 != 0 {
            return Err(ENCRYPTED);
        }
        let extra = name_at + name_len;
        let wide = wide(&cd[extra..extra + extra_len], size, packed, offset, disk).ok_or(DAMAGED)?;
        if wide.disk != 0 {
            return Err(MULTIDISK);
        }
        if name_len == 0 {
            return Err(UNSAFE);
        }
        let name = &cd[name_at..extra];
        let dir = name[name_len - 1] == b'/';
        if !dir && method != 0 && method != 8 {
            return Err(UNSUPPORTED);
        }
        if !dir && method == 0 && wide.packed != wide.size {
            return Err(DAMAGED);
        }
        let head = 30 + name_len as u64;
        if wide.packed > self.start || head > self.start - wide.packed || wide.offset > self.start - wide.packed - head {
            return Err(OUTSIDE);
        }
        if !safe(name) {
            return Err(UNSAFE);
        }
        self.at = name_at + rest;
        self.left -= 1;
        Ok(Some(Entry { method, time, date, crc, packed: wide.packed, size: wide.size, offset: wide.offset, name, dir }))
    }
}

struct Wide {
    size: u64,
    packed: u64,
    offset: u64,
    disk: u64,
}

fn wide(extra: &[u8], size: u64, packed: u64, offset: u64, disk: u64) -> Option<Wide> {
    let mut w = Wide { size, packed, offset, disk };
    if size != 0xffff_ffff && packed != 0xffff_ffff && offset != 0xffff_ffff && disk != 0xffff {
        return Some(w);
    }
    let mut p = 0;
    while p + 4 <= extra.len() {
        let id = le16(extra, p);
        let n = le16(extra, p + 2) as usize;
        if n > extra.len() - p - 4 {
            break;
        }
        if id == 1 {
            let mut field = &extra[p + 4..p + 4 + n];
            let mut take = |width: usize| -> Option<u64> {
                let v = le(field.get(..width)?, 0, width);
                field = &field[width..];
                // Eight bytes with the top bit set are no size.
                (v <= i64::MAX as u64).then_some(v)
            };
            if size == 0xffff_ffff {
                w.size = take(8)?;
            }
            if packed == 0xffff_ffff {
                w.packed = take(8)?;
            }
            if offset == 0xffff_ffff {
                w.offset = take(8)?;
            }
            if disk == 0xffff {
                w.disk = take(4)?;
            }
            return Some(w);
        }
        p += 4 + n;
    }
    None
}

fn data_start(head: &[u8], e: &Entry, end: u64) -> Option<u64> {
    if head.len() < 30 || le32(head, 0) != LOCAL || head.len() - 30 < e.name.len() {
        return None;
    }
    let flags = le16(head, 6);
    let method = le16(head, 8);
    let name_len = le16(head, 26) as usize;
    let extra_len = le16(head, 28);
    if flags & 65 != 0 || method != e.method || name_len != e.name.len() || head[30..30 + name_len] != *e.name {
        return None;
    }
    let start = e.offset + 30 + name_len as u64;
    (extra_len <= end - e.packed - start).then_some(start + extra_len)
}

struct Body {
    z: flate::Inflate,
    table: Box<[[u32; 256]; 8]>,
    stored: bool,
    left: u64,
    size: u64,
    total: u64,
    crc: u32,
    want: u32,
    used: usize,
    made: usize,
}

enum Read {
    NeedInput,
    OutputFull,
    Done,
    BadData,
    BadSize,
    BadChecksum,
}

impl Body {
    fn new() -> Body {
        Body {
            z: flate::Inflate::new(0, 0), table: flate::crc_table(), stored: true, left: 0, size: 0, total: 0, crc: 0,
            want: 0, used: 0, made: 0,
        }
    }

    fn start(&mut self, e: &Entry, room: &mut u64) -> bool {
        if e.dir || e.size > *room || e.method != 0 && e.method != 8 || e.method == 0 && e.packed != e.size {
            return false;
        }
        *room -= e.size;
        self.stored = e.method == 0;
        self.left = e.packed;
        self.size = e.size;
        self.total = 0;
        self.crc = 0;
        self.want = e.crc;
        self.used = 0;
        self.made = 0;
        self.z.reset(0, e.size as usize);
        true
    }

    fn read(&mut self, input: &[u8], out: &mut [u8]) -> Read {
        let n = input.len().min(self.left as usize);
        let mut status = flate::Status::NeedInput;
        if self.stored {
            let made = n.min(out.len());
            out[..made].copy_from_slice(&input[..made]);
            self.used = made;
            self.made = made;
        } else {
            status = self.z.inflate(&input[..n], out);
            self.used = self.z.used;
            self.made = self.z.made;
        }
        let made = self.made;
        self.left -= self.used as u64;
        self.total += made as u64;
        self.crc = flate::crc32(&self.table, self.crc, &out[..made]);
        if self.stored {
            if self.left > 0 {
                return if made < n { Read::OutputFull } else { Read::NeedInput };
            }
        } else {
            match status {
                flate::Status::OutputFull => return Read::OutputFull,
                flate::Status::OverBudget => return Read::BadSize,
                flate::Status::NeedInput => return if self.left == 0 { Read::BadData } else { Read::NeedInput },
                flate::Status::Done => {}
                flate::Status::BadData | flate::Status::BadChecksum | flate::Status::BadLength => return Read::BadData,
            }
            if self.left != 0 {
                return Read::BadData;
            }
            if self.total != self.size {
                return Read::BadSize;
            }
        }
        if self.crc != self.want {
            return Read::BadChecksum;
        }
        Read::Done
    }
}

// ---- the output

struct Sink<'a> {
    out: &'a mut [u8],
    at: usize,
}

impl Sink<'_> {
    fn put(&mut self, src: &[u8]) -> Result<(), i64> {
        let end = self.at.checked_add(src.len()).filter(|&e| e <= self.out.len()).ok_or(NO_ROOM)?;
        self.out[self.at..end].copy_from_slice(src);
        self.at = end;
        Ok(())
    }

    fn link(&mut self, name: &[u8], target: &[u8]) -> Result<(), i64> {
        self.put(&(name.len() as u32).to_le_bytes())?;
        self.put(name)?;
        self.put(&[2])?;
        self.put(&(target.len() as u64).to_le_bytes())?;
        self.put(&0u32.to_le_bytes())?;
        self.put(target)
    }

    fn head(&mut self, name: &[u8], folder: bool, size: u64, mode: u32) -> Result<(), i64> {
        self.put(&(name.len() as u32).to_le_bytes())?;
        self.put(name)?;
        self.put(&[folder as u8])?;
        self.put(&size.to_le_bytes())?;
        self.put(&mode.to_le_bytes())
    }
}

fn zip(sink: &mut Sink, data: &[u8], budget: u64, piece: usize) -> Result<(), i64> {
    let dir = find_dir(data)?;
    if dir.start > data.len() as u64 - dir.size || dir.count > dir.size {
        return Err(DAMAGED);
    }
    let cd = &data[dir.start as usize..(dir.start + dir.size) as usize];
    let mut walk = Walk { cd, at: 0, left: dir.count, start: dir.start };
    let mut body = Body::new();
    let mut buf = vec![0u8; piece];
    let mut room = budget;
    while let Some(e) = walk.next()? {
        sink.head(e.name, e.dir, e.size, e.time | e.date << 16)?;
        if e.dir {
            continue;
        }
        let head_end = (e.offset as usize + 30 + e.name.len()).min(data.len());
        let from = data_start(&data[e.offset as usize..head_end], &e, dir.start).ok_or(DAMAGED)? as usize;
        if !body.start(&e, &mut room) {
            return Err(LIMIT);
        }
        let stop = from + e.packed as usize;
        if stop > data.len() {
            return Err(OUTSIDE);
        }
        let mut p = from;
        let mut done = false;
        for _ in 0..e.packed + e.size + 16 {
            let status = body.read(&data[p..stop.min(p + piece)], &mut buf);
            p += body.used;
            sink.put(&buf[..body.made])?;
            match status {
                Read::NeedInput | Read::OutputFull => {}
                Read::Done => {
                    done = true;
                    break;
                }
                Read::BadData => return Err(BAD_DATA),
                Read::BadSize => return Err(BAD_SIZE),
                Read::BadChecksum => return Err(BAD_SUM),
            }
        }
        if !done {
            return Err(CUT);
        }
    }
    Ok(())
}

pub fn zip_dump(out: &mut [u8], data: &[u8], budget: i64, piece: i64) -> i64 {
    let mut sink = Sink { out, at: 0 };
    match zip(&mut sink, data, budget as u64, piece as usize) {
        Ok(()) => sink.at as i64,
        Err(code) => code,
    }
}

// ---- tar

enum Event {
    More,
    Entry,
    Data(usize, usize),
    Refused(i64),
}

struct Tar {
    left: u64,
    room: u64,
    body: u64,
    pad: usize,
    long_left: usize,
    long_len: Option<usize>,
    have: usize,
    zeros: u32,
    failed: bool,
    size: u64,
    mode: u32,
    dir: bool,
    link: bool,
    target_len: usize,
    link_most: usize,
    link_held: usize,
    links: std::collections::HashSet<Vec<u8>>,
    target: Box<[u8; 100]>,
    name_len: usize,
    used: usize,
    head: Box<[u8; 512]>,
    name: Box<[u8; 4096]>,
}

fn octal(field: &[u8]) -> Option<u64> {
    let mut value = 0u64;
    let (mut seen, mut done) = (false, false);
    for &c in field {
        if (b'0'..=b'7').contains(&c) {
            if done || value > 0x1_ffff_ffff {
                return None;
            }
            seen = true;
            value = value * 8 + (c - b'0') as u64;
        } else {
            if c != b' ' && c != 0 {
                return None;
            }
            done |= seen || c == 0;
        }
    }
    seen.then_some(value)
}

fn checksum(head: &[u8; 512]) -> u64 {
    let sum = |b: &[u8]| b.iter().map(|&c| c as u64).sum::<u64>();
    sum(&head[..148]) + 8 * 32 + sum(&head[156..])
}

fn blank(data: &[u8]) -> bool {
    data.iter().all(|&c| c == 0)
}

fn magic(head: &[u8; 512]) -> u32 {
    match &head[257..265] {
        b"ustar\x0000" => 1,
        b"ustar  \0" => 2,
        _ => 0,
    }
}

fn text(field: &[u8], name: &mut [u8], to: usize) -> usize {
    let n = field.iter().position(|&c| c == 0).unwrap_or(field.len());
    name[to..to + n].copy_from_slice(&field[..n]);
    to + n
}

impl Tar {
    /// Whether name[..n] is a link or lies under one. Once the lookups have read more
    /// than a walk over the links would cost, the links are walked instead. Names are
    /// bytes here; tar.pruv also refuses one that is not UTF-8 (its set keys are text).
    fn through(&self, n: usize) -> bool {
        if self.links.is_empty() {
            return false;
        }
        let name = &self.name[..n];
        let walked = || {
            self.links.iter().any(|l| name.starts_with(l) && (l.len() == name.len() || name[l.len()] == b'/'))
        };
        let worth = 4096 + 2 * self.links.len();
        let mut read = 0;
        for (k, &c) in name.iter().enumerate().skip(1) {
            if c == b'/' {
                if read > worth {
                    return walked();
                }
                read += k;
                if self.links.contains(&name[..k]) {
                    return true;
                }
            }
        }
        if read > worth {
            return walked();
        }
        self.links.contains(name)
    }

    fn new(entries: u64, budget: u64, links: usize) -> Tar {
        Tar {
            left: entries, room: budget, body: 0, pad: 0, long_left: 0, long_len: None, have: 0, zeros: 0, failed: false,
            size: 0, mode: 0, dir: false, link: false, target_len: 0, link_most: links, link_held: 0,
            links: Default::default(), target: Box::new([0; 100]), name_len: 0, used: 0, head: Box::new([0; 512]), name: Box::new([0; 4096]),
        }
    }

    fn header(&mut self) -> Result<bool, i64> {
        let pending = self.long_len;
        let zero = blank(&self.head[..]);
        if zero && pending.is_none() {
            self.zeros = (self.zeros + 1).min(2);
            return Ok(false);
        }
        if self.zeros != 0 || zero {
            return Err(DAMAGED);
        }
        if self.head[148] >= 128 {
            return Err(UNSUPPORTED);
        }
        if octal(&self.head[148..156]) != Some(checksum(&self.head)) {
            return Err(DAMAGED);
        }
        let kind = magic(&self.head);
        if kind == 0 || self.head[124] >= 128 {
            return Err(UNSUPPORTED);
        }
        let size = octal(&self.head[124..136]).ok_or(DAMAGED)?;
        let flag = self.head[156];
        let pad = ((512 - size % 512) % 512) as usize;
        if flag == b'L' {
            if pending.is_some() {
                return Err(DAMAGED);
            }
            if size == 0 || size > 4096 {
                return Err(LIMIT);
            }
            self.long_left = size as usize;
            self.long_len = Some(0);
            self.pad = pad;
            return Ok(false);
        }
        let link = flag == b'2' && self.link_most > 0;
        if flag != 0 && flag != b'0' && flag != b'5' && !link {
            return Err(UNSUPPORTED);
        }
        if self.left == 0 {
            return Err(LIMIT);
        }
        let folder = flag == b'5';
        let n = match pending {
            Some(mut n) => {
                while n > 0 && self.name[n - 1] == 0 {
                    n -= 1;
                }
                n
            }
            None => {
                let mut n = 0;
                if kind == 1 && self.head[345] != 0 {
                    n = text(&self.head[345..500], &mut self.name[..], 0);
                    self.name[n] = b'/';
                    n += 1;
                }
                text(&self.head[..100], &mut self.name[..], n)
            }
        };
        self.name_len = n;
        if !folder && n > 0 && self.name[n - 1] == b'/' {
            return Err(UNSUPPORTED);
        }
        if (folder || link) && size != 0 {
            return Err(DAMAGED);
        }
        if !safe(&self.name[..n]) || self.through(n) {
            return Err(UNSAFE);
        }
        let mut to = 0;
        if link {
            to = text(&self.head[157..257], &mut self.target[..], 0);
            if !safe(&self.target[..to]) || self.target[..to].contains(&b':') {
                return Err(UNSAFE);
            }
        }
        if size > self.room {
            return Err(LIMIT);
        }
        let mut mode = 0;
        if !folder && !link {
            if self.head[100] >= 128 {
                return Err(UNSUPPORTED);
            }
            mode = (octal(&self.head[100..108]).ok_or(DAMAGED)? & 0o777) as u32;
        }
        if link {
            if self.links.len() >= self.link_most || n > 1048576 - self.link_held {
                return Err(LIMIT);
            }
            self.links.insert(self.name[..n].to_vec());
            self.link_held += n;
        }
        self.link = link;
        self.target_len = to;
        self.left -= 1;
        self.room -= size;
        self.size = size;
        self.mode = mode;
        self.dir = folder;
        self.body = size;
        self.pad = pad;
        self.long_len = None;
        Ok(true)
    }

    fn next(&mut self, chunk: &[u8]) -> Event {
        self.used = 0;
        if self.failed {
            return Event::Refused(DAMAGED);
        }
        let mut pos = 0;
        while pos < chunk.len() {
            let avail = chunk.len() - pos;
            if self.zeros == 2 {
                if !blank(&chunk[pos..]) {
                    self.failed = true;
                    self.used = pos;
                    return Event::Refused(DAMAGED);
                }
                pos = chunk.len();
            } else if self.body > 0 {
                let n = (self.body.min(avail as u64)) as usize;
                let from = pos;
                pos += n;
                self.body -= n as u64;
                self.used = pos;
                return Event::Data(from, pos);
            } else if self.long_left > 0 {
                let n = self.long_left.min(avail);
                let len = self.long_len.unwrap_or(0);
                self.name[len..len + n].copy_from_slice(&chunk[pos..pos + n]);
                pos += n;
                self.long_len = Some(len + n);
                self.long_left -= n;
            } else if self.pad > 0 {
                let n = self.pad.min(avail);
                pos += n;
                self.pad -= n;
            } else {
                let n = (512 - self.have).min(avail);
                self.head[self.have..self.have + n].copy_from_slice(&chunk[pos..pos + n]);
                pos += n;
                if self.have + n < 512 {
                    self.have += n;
                } else {
                    self.have = 0;
                    let h = self.header();
                    self.used = pos;
                    match h {
                        Ok(true) => return Event::Entry,
                        Ok(false) => {}
                        Err(code) => {
                            self.failed = true;
                            return Event::Refused(code);
                        }
                    }
                }
            }
        }
        self.used = pos;
        Event::More
    }

    fn finished(&self) -> bool {
        self.zeros == 2 && self.body == 0 && !self.failed
    }
}

fn tar(sink: &mut Sink, data: &[u8], budget: u64, piece: usize, links: usize) -> Result<(), i64> {
    let mut s = Tar::new(1_000_000, budget, links);
    let mut pos = 0;
    for _ in 0..2 * data.len() + 2 {
        if pos == data.len() {
            break;
        }
        let chunk = &data[pos..data.len().min(pos + piece - pos % piece)];
        match s.next(chunk) {
            Event::More => {}
            Event::Entry if s.link => {
                sink.link(&s.name[..s.name_len], &s.target[..s.target_len])?;
            }
            Event::Entry => sink.head(&s.name[..s.name_len], s.dir, s.size, s.mode)?,
            Event::Data(from, to) => sink.put(&chunk[from..to])?,
            Event::Refused(code) => return Err(code),
        }
        pos += s.used;
    }
    if pos != data.len() || !s.finished() {
        return Err(CUT);
    }
    Ok(())
}

pub fn tar_dump(out: &mut [u8], data: &[u8], budget: i64, piece: i64) -> i64 {
    tar_read(out, data, budget, piece, 0)
}

pub fn link_dump(out: &mut [u8], data: &[u8], budget: i64, piece: i64) -> i64 {
    tar_read(out, data, budget, piece, 1000)
}

fn tar_read(out: &mut [u8], data: &[u8], budget: i64, piece: i64, links: usize) -> i64 {
    let mut sink = Sink { out, at: 0 };
    match tar(&mut sink, data, budget as u64, piece as usize, links) {
        Ok(()) => sink.at as i64,
        Err(code) => code,
    }
}
