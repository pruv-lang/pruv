//! pkgs/jpeg written by hand in safe Rust: the same algorithm and output, with the
//! types a Rust programmer would pick. The baseline of bench/jpeg.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error { Bad, Unsupported, TooLarge }

pub struct Image { pub w: usize, pub h: usize, pub rgb: Vec<u8> }

const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5,
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

// ---------------------------------------------------------------- bits

struct Bits<'a> { data: &'a [u8], pos: usize, hold: u64, n: u32, fake: u64 }

impl<'a> Bits<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self { Bits { data, pos, hold: 0, n: 0, fake: 0 } }

    fn fill(&mut self) {
        while self.n <= 56 {
            let (mut c, mut real) = (0u8, false);
            if let Some(&b) = self.data.get(self.pos) {
                if b != 255 {
                    (c, real) = (b, true);
                    self.pos += 1;
                } else if self.data.get(self.pos + 1) == Some(&0) {
                    (c, real) = (255, true);
                    self.pos += 2;
                }
            }
            self.hold |= (c as u64) << (56 - self.n);
            self.n += 8;
            if !real { self.fake += 8; }
        }
    }

    fn peek(&self, k: u32) -> u32 { (self.hold >> (64 - k)) as u32 }

    fn skip(&mut self, k: u32) {
        self.hold <<= k;
        self.n -= k;
    }

    fn bit(&mut self) -> u32 {
        if self.n < 32 { self.fill(); }
        let v = self.peek(1);
        self.skip(1);
        v
    }

    fn take(&mut self, k: u32) -> u32 {
        if k == 0 { return 0; }
        if self.n < 32 { self.fill(); }
        let v = self.peek(k);
        self.skip(k);
        v
    }

    fn extend(&mut self, k: u32) -> i32 {
        if k == 0 { return 0; }
        let v = self.take(k) as i32;
        if v < 1 << (k - 1) { v - (1 << k) + 1 } else { v }
    }

    fn short(&self) -> bool { (self.n as u64) < self.fake }

    fn restart(&mut self) -> bool {
        if self.n as i64 - self.fake as i64 >= 8 { return false; }
        match self.data.get(self.pos..self.pos + 2) {
            Some(&[255, m]) if (208..=215).contains(&m) => {}
            _ => return false,
        }
        *self = Bits::new(self.data, self.pos + 2);
        true
    }
}

fn next_marker(data: &[u8], from: usize) -> usize {
    let mut p = from;
    while p + 1 < data.len() {
        if data[p] == 255 && data[p + 1] != 0 && data[p + 1] != 255 {
            if (208..=215).contains(&data[p + 1]) { return p + 2; }
            break;
        }
        p += 1;
    }
    p
}

// ---------------------------------------------------------------- Huffman

#[derive(Clone, Copy)]
struct Table { fast: [u16; 512], maxcode: [i32; 17], delta: [i32; 17], values: [u8; 256] }

impl Table {
    const EMPTY: Table = Table { fast: [0; 512], maxcode: [-1; 17], delta: [0; 17], values: [0; 256] };

    fn build(&mut self, data: &[u8]) -> Option<usize> {
        let counts = data.get(..16)?;
        self.fast.fill(0);
        let (mut code, mut k, mut from) = (0u32, 0usize, 16usize);
        for l in 1..17usize {
            let n = counts[l - 1] as usize;
            let symbols = data.get(from..from + n)?;
            if k + n > 256 || code as usize + n > 1 << l || l > 16 { return None; }
            self.delta[l] = k as i32 - code as i32;
            for &symbol in symbols {
                self.values[k] = symbol;
                if l <= 9 {
                    let first = (code << (9 - l)) as usize;
                    let span = 1usize << (9 - l);
                    self.fast[first..first + span].fill((l as u16) << 8 | symbol as u16);
                }
                code += 1;
                k += 1;
            }
            from += n;
            self.maxcode[l] = if n > 0 { code as i32 - 1 } else { -1 };
            code *= 2;
        }
        Some(from)
    }

    #[inline]
    fn symbol(&self, b: &mut Bits) -> Option<u8> {
        if b.n < 32 { b.fill(); }
        let entry = self.fast[b.peek(9) as usize & 511];
        let len = (entry >> 8) as u32;
        if len > 0 {
            b.skip(len);
            return Some(entry as u8);
        }
        let code16 = b.peek(16);
        for l in 10..17u32 {
            let code = (code16 >> (16 - l)) as i32;
            if code <= self.maxcode[l as usize] {
                let value = *self.values.get(usize::try_from(code + self.delta[l as usize]).ok()?)?;
                b.skip(l);
                return Some(value);
            }
        }
        None
    }
}

// ---------------------------------------------------------------- inverse DCT

fn flow(a: [i64; 8]) -> [i64; 8] {
    let [a0, a1, a2, a3, a4, a5, a6, a7] = a;
    let b0 = (a0 + a1 + 1) >> 1;
    let b1 = (a0 - a1 + 1) >> 1;
    let b4 = (a4 + a6 + 1) >> 1;
    let b6 = (a4 - a6 + 1) >> 1;
    let b7 = (a7 + a5 + 1) >> 1;
    let b5 = (a7 - a5 + 1) >> 1;
    let c0 = (b0 + a3 + 1) >> 1;
    let c3 = (b0 - a3 + 1) >> 1;
    let c1 = (b1 + a2 + 1) >> 1;
    let c2 = (b1 - a2 + 1) >> 1;
    let c7 = (b4 * 2276 + b7 * 3406 + 2048) >> 12;
    let c4 = (b4 * 3406 - b7 * 2276 + 2048) >> 12;
    let c6 = (b5 * 799 + b6 * 4017 + 2048) >> 12;
    let c5 = (b5 * 4017 - b6 * 799 + 2048) >> 12;
    [c0 + c7, c1 + c6, c2 + c5, c3 + c4, c3 - c4, c2 - c5, c1 - c6, c0 - c7]
}

fn sample(p: i64) -> u8 { (128 + ((p + 8) >> 4)).clamp(0, 255) as u8 }

fn idct(block: &[i64; 64], tmp: &mut [i64; 64], plane: &mut [u8], off: usize, stride: usize) {
    for (row, out) in block.chunks_exact(8).zip(tmp.chunks_exact_mut(8)) {
        let [p0, p1, p2, p3, p4, p5, p6, p7]: [i64; 8] = row.try_into().unwrap();
        if p1 | p2 | p3 | p4 | p5 | p6 | p7 == 0 {
            out.fill((5793 * p0 + 512) >> 10);
        } else {
            out.copy_from_slice(&flow([
                (5793 * p0 + 128) >> 8,
                (5793 * p4 + 128) >> 8,
                (p2 * 1567 - p6 * 3784 + 128) >> 8,
                (p2 * 3784 + p6 * 1567 + 128) >> 8,
                (2896 * (p1 - p7) + 128) >> 8,
                p3 * 16,
                p5 * 16,
                (2896 * (p1 + p7) + 128) >> 8,
            ]));
        }
    }
    let plane = &mut plane[off..off + 7 * stride + 8];
    for i in 0..8 {
        let p: [i64; 8] = std::array::from_fn(|k| tmp[i + 8 * k]);
        let [p0, p1, p2, p3, p4, p5, p6, p7] = p;
        if p1 | p2 | p3 | p4 | p5 | p6 | p7 == 0 {
            let s = sample((5793 * p0 + 8192) >> 14);
            for k in 0..8 { plane[i + k * stride] = s; }
        } else {
            let o = flow([
                (5793 * p0 + 2048) >> 12,
                (5793 * p4 + 2048) >> 12,
                (p2 * 1567 - p6 * 3784 + 2048) >> 12,
                (p2 * 3784 + p6 * 1567 + 2048) >> 12,
                (2896 * (p1 - p7) + 2048) >> 12,
                p3,
                p5,
                (2896 * (p1 + p7) + 2048) >> 12,
            ]);
            for k in 0..8 { plane[i + k * stride] = sample(o[k]); }
        }
    }
}

// ---------------------------------------------------------------- decoder

#[derive(Clone, Copy, PartialEq)]
enum Mode { Sequential, DcFirst, DcRefine, AcFirst, AcRefine }

struct Comp {
    id: u8, h: usize, v: usize, tq: usize, across: usize, own_x: usize, own_y: usize,
    pred: i16, dc: usize, ac: usize, scanned: bool, plane: Vec<u8>, coef: Vec<i16>,
}

struct Jpeg {
    w: usize, h: usize, progressive: bool, max_h: usize, max_v: usize, mcus_x: usize, mcus_y: usize,
    adobe: Option<u16>, restart: usize, scans: u32, eobrun: u32, mode: Mode, count: usize,
    first: usize, last: usize, low: u32, order: [usize; 4], quant: [[u16; 64]; 4], quant_set: [bool; 4],
    huff: [Table; 8], huff_set: [bool; 8], block: [i64; 64], tmp: [i64; 64],
}

fn sequential_block(
    b: &mut Bits, dc: &Table, ac: &Table, pred: i16, block: &mut [i64; 64], quant: &[u16; 64],
) -> Option<i16> {
    block.fill(0);
    let t = dc.symbol(b)?;
    if t > 15 { return None; }
    let next = (pred as i32 + b.extend(t as u32)) as i16;
    block[0] = next as i64 * quant[0] as i64;
    let mut k = 1usize;
    while k < 64 {
        let rs = ac.symbol(b)?;
        let (size, run) = ((rs & 15) as u32, (rs >> 4) as usize);
        if size == 0 {
            if run < 15 { break; }
            k += 16;
            continue;
        }
        k += run;
        let v = b.extend(size);
        if k < 64 {
            let z = ZIGZAG[k] as usize & 63;
            block[z] = v as i64 * quant[z] as i64;
        }
        k += 1;
    }
    Some(next)
}

fn ac_first(
    b: &mut Bits, table: &Table, eobrun: u32, first: usize, last: usize, low: u32, coef: &mut [i16; 64],
) -> Option<u32> {
    if eobrun > 0 { return Some(eobrun - 1); }
    let mut k = first;
    while k <= last {
        let rs = table.symbol(b)?;
        let (size, run) = ((rs & 15) as u32, (rs >> 4) as u32);
        if size == 0 {
            if run < 15 {
                let extra = b.take(run);
                return Some(extra + (1 << run) - 1);
            }
            k += 16;
            continue;
        }
        k += run as usize;
        let v = b.extend(size);
        if k < 64 { coef[ZIGZAG[k] as usize & 63] = (v << low) as i16; }
        k += 1;
    }
    Some(0)
}

fn correct(b: &mut Bits, value: &mut i16, step: i16) {
    if b.bit() == 1 {
        *value = if *value < 0 { value.wrapping_sub(step) } else { value.wrapping_add(step) };
    }
}

fn ac_refine(
    b: &mut Bits, table: &Table, eobrun: u32, first: usize, last: usize, low: u32, coef: &mut [i16; 64],
) -> Option<u32> {
    let step = 1i16 << low;
    let mut run_left = eobrun;
    let mut k = first;
    if run_left == 0 {
        while k <= last {
            let rs = table.symbol(b)?;
            let size = rs & 15;
            let mut run = rs >> 4;
            let mut fresh = 0i16;
            if size != 0 {
                if size != 1 { return None; }
                fresh = if b.bit() == 1 { step } else { -step };
            } else if run < 15 {
                run_left = b.take(run as u32) + (1 << run);
                break;
            }
            while k <= last {
                let value = &mut coef[ZIGZAG[k] as usize & 63];
                if *value != 0 {
                    correct(b, value, step);
                } else {
                    if run == 0 { break; }
                    run -= 1;
                }
                k += 1;
            }
            if fresh != 0 && k <= last { coef[ZIGZAG[k] as usize & 63] = fresh; }
            k += 1;
        }
    }
    if run_left > 0 {
        while k <= last {
            let value = &mut coef[ZIGZAG[k] as usize & 63];
            if *value != 0 { correct(b, value, step); }
            k += 1;
        }
        run_left -= 1;
    }
    Some(run_left)
}

fn block(c: &mut Comp, b: &mut Bits, s: &mut Jpeg, x: usize, y: usize) -> Option<()> {
    if x >= c.across { return None; }
    if s.mode == Mode::Sequential {
        c.pred = sequential_block(b, &s.huff[c.dc], &s.huff[4 + c.ac], c.pred, &mut s.block, &s.quant[c.tq])?;
        if x < c.own_x && y < c.own_y {
            let stride = c.across * 8;
            idct(&s.block, &mut s.tmp, &mut c.plane, y * 8 * stride + x * 8, stride);
        }
        return Some(());
    }
    let at = (y * c.across + x) * 64;
    let coef: &mut [i16; 64] = c.coef.get_mut(at..at + 64)?.try_into().ok()?;
    match s.mode {
        Mode::DcFirst => {
            let t = s.huff[c.dc].symbol(b)?;
            if t > 15 { return None; }
            let diff = b.extend(t as u32);
            c.pred = (c.pred as i32).wrapping_add(diff << s.low) as i16;
            coef[0] = c.pred;
        }
        Mode::DcRefine => {
            if b.bit() == 1 { coef[0] |= 1 << s.low; }
        }
        Mode::AcFirst => {
            s.eobrun = ac_first(b, &s.huff[4 + c.ac], s.eobrun, s.first, s.last, s.low, coef)?;
        }
        _ => {
            s.eobrun = ac_refine(b, &s.huff[4 + c.ac], s.eobrun, s.first, s.last, s.low, coef)?;
        }
    }
    Some(())
}

fn unit(c: &mut Comp, b: &mut Bits, s: &mut Jpeg, x: usize, y: usize) -> Option<()> {
    if s.count == 1 { return block(c, b, s, x, y); }
    let (ch, cv) = (c.h, c.v);
    for by in 0..cv {
        for bx in 0..ch {
            block(c, b, s, x * ch + bx, y * cv + by)?;
        }
    }
    Some(())
}

fn scan(s: &mut Jpeg, comps: &mut [Comp], data: &[u8], start: usize) -> Option<usize> {
    let (mut across, mut down) = (s.mcus_x, s.mcus_y);
    if s.count == 1 {
        let c = &comps[s.order[0]];
        (across, down) = (c.own_x, c.own_y);
    }
    if across < 1 || down < 1 { return None; }
    for c in comps.iter_mut() { c.pred = 0; }
    s.eobrun = 0;
    let mut b = Bits::new(data, start);
    let mut left = s.restart;
    for y in 0..down {
        for x in 0..across {
            if s.restart > 0 {
                if left == 0 {
                    if !b.restart() { return None; }
                    for c in comps.iter_mut() { c.pred = 0; }
                    s.eobrun = 0;
                    left = s.restart;
                }
                left -= 1;
            }
            for n in 0..s.count {
                unit(&mut comps[s.order[n]], &mut b, s, x, y)?;
            }
            if b.short() { return None; }
        }
    }
    Some(next_marker(data, b.pos))
}

fn be16(d: &[u8], at: usize) -> usize { u16::from_be_bytes([d[at], d[at + 1]]) as usize }

fn quant_tables(s: &mut Jpeg, mut segment: &[u8]) -> Option<()> {
    while let Some((&spec, rest)) = segment.split_first() {
        let (wide, id) = ((spec >> 4) as usize, (spec & 15) as usize);
        if wide > 1 || id > 3 { return None; }
        let values = rest.get(..64 * (wide + 1))?;
        for k in 0..64 {
            let q = if wide == 1 { be16(values, 2 * k) as u16 } else { values[k] as u16 };
            s.quant[id][ZIGZAG[k] as usize] = q;
        }
        s.quant_set[id] = true;
        segment = &rest[64 * (wide + 1)..];
    }
    Some(())
}

fn huffman_tables(s: &mut Jpeg, mut segment: &[u8]) -> Option<()> {
    while let Some((&spec, rest)) = segment.split_first() {
        let (class, id) = ((spec >> 4) as usize, (spec & 15) as usize);
        if class > 1 || id > 3 { return None; }
        let which = class * 4 + id;
        let used = s.huff[which].build(rest)?;
        s.huff_set[which] = true;
        segment = &rest[used..];
    }
    Some(())
}

fn frame(s: &mut Jpeg, comps: &mut Vec<Comp>, d: &[u8], max_pixels: usize, progressive: bool) -> Result<(), Error> {
    if d.len() < 6 { return Err(Error::Bad); }
    if d[0] != 8 { return Err(Error::Unsupported); }
    let (h, w, n) = (be16(d, 1), be16(d, 3), d[5] as usize);
    if w == 0 { return Err(Error::Bad); }
    if h == 0 { return Err(Error::Unsupported); }
    if w * h > max_pixels { return Err(Error::TooLarge); }
    if n != 1 && n != 3 && n != 4 { return Err(Error::Unsupported); }
    let specs = d.get(6..6 + 3 * n).ok_or(Error::Bad)?;
    let (mut max_h, mut max_v) = (1, 1);
    for (i, spec) in specs.chunks_exact(3).enumerate() {
        let (ch, cv) = ((spec[1] >> 4) as usize, (spec[1] & 15) as usize);
        if !(1..=4).contains(&ch) || !(1..=4).contains(&cv) || spec[2] > 3 { return Err(Error::Bad); }
        if specs.chunks_exact(3).take(i).any(|other| other[0] == spec[0]) { return Err(Error::Bad); }
        max_h = max_h.max(ch);
        max_v = max_v.max(cv);
    }
    let mcus_x = (w + 8 * max_h - 1) / (8 * max_h);
    let mcus_y = (h + 8 * max_v - 1) / (8 * max_v);
    if mcus_x > 8192 || mcus_y > 8192 { return Err(Error::TooLarge); }
    for spec in specs.chunks_exact(3) {
        let (ch, cv) = ((spec[1] >> 4) as usize, (spec[1] & 15) as usize);
        let (across, down) = (mcus_x * ch, mcus_y * cv);
        let size = across * 8 * down * 8;
        comps.push(Comp {
            id: spec[0], h: ch, v: cv, tq: spec[2] as usize, across,
            own_x: ((w * ch + max_h - 1) / max_h + 7) / 8, own_y: ((h * cv + max_v - 1) / max_v + 7) / 8,
            pred: 0, dc: 0, ac: 0, scanned: false, plane: vec![0; size],
            coef: vec![0; if progressive { size } else { 0 }],
        });
    }
    (s.w, s.h, s.progressive, s.max_h, s.max_v, s.mcus_x, s.mcus_y) = (w, h, progressive, max_h, max_v, mcus_x, mcus_y);
    Ok(())
}

fn scan_header(s: &mut Jpeg, comps: &mut [Comp], d: &[u8]) -> Option<()> {
    let n = *d.first()? as usize;
    if n < 1 || n > 4 || n > comps.len() || d.len() != 4 + 2 * n { return None; }
    let (first, last) = (d[1 + 2 * n] as usize, d[2 + 2 * n] as usize);
    let (high, low) = ((d[3 + 2 * n] >> 4) as u32, (d[3 + 2 * n] & 15) as u32);
    let mut mode = Mode::Sequential;
    if s.progressive {
        if first > last || last > 63 || (first == 0 && last != 0) || (first != 0 && n != 1) { return None; }
        if low > 13 || (high != 0 && high != low + 1) { return None; }
        (s.first, s.last, s.low) = (first, last, low);
        mode = match (first == 0, high == 0) {
            (true, true) => Mode::DcFirst,
            (true, false) => Mode::DcRefine,
            (false, true) => Mode::AcFirst,
            (false, false) => Mode::AcRefine,
        };
    }
    s.mode = mode;
    let mut units = 0;
    for k in 0..n {
        let id = d[1 + 2 * k];
        let (dc, ac) = ((d[2 + 2 * k] >> 4) as usize, (d[2 + 2 * k] & 15) as usize);
        if dc > 3 || ac > 3 { return None; }
        if matches!(mode, Mode::Sequential | Mode::DcFirst) && !s.huff_set[dc] { return None; }
        if matches!(mode, Mode::Sequential | Mode::AcFirst | Mode::AcRefine) && !s.huff_set[4 + ac] { return None; }
        let found = comps.iter().rposition(|c| c.id == id)?;
        if s.order[..k].contains(&found) { return None; }
        s.order[k] = found;
        let c = &mut comps[found];
        (c.dc, c.ac) = (dc, ac);
        if mode == Mode::Sequential && (c.scanned || !s.quant_set[c.tq]) { return None; }
        c.scanned = true;
        units += c.h * c.v;
    }
    if n > 1 && units > 10 { return None; }
    s.count = n;
    Some(())
}

fn render(c: &mut Comp, s: &mut Jpeg) -> Option<()> {
    if !s.quant_set[c.tq] { return None; }
    let quant = &s.quant[c.tq];
    let stride = c.across * 8;
    for y in 0..c.own_y {
        for x in 0..c.own_x {
            let at = (y * c.across + x) * 64;
            let coef = c.coef.get(at..at + 64)?;
            for ((out, &v), &q) in s.block.iter_mut().zip(coef).zip(quant) {
                *out = v as i64 * q as i64;
            }
            idct(&s.block, &mut s.tmp, &mut c.plane, y * 8 * stride + x * 8, stride);
        }
    }
    Some(())
}

fn finish(s: &mut Jpeg, comps: &mut [Comp]) -> Option<()> {
    if comps.is_empty() { return None; }
    for c in comps {
        if !c.scanned { return None; }
        if s.progressive { render(c, s)?; }
    }
    Some(())
}

fn parse(data: &[u8], max_pixels: usize, s: &mut Jpeg, comps: &mut Vec<Comp>) -> Result<(), Error> {
    let size = data.len();
    if size < 4 || data[0] != 255 || data[1] != 216 { return Err(Error::Bad); }
    let mut pos = 2;
    let mut framed = false;
    let mut recovered = false;
    while pos + 1 < size {
        let mut code = data[pos];
        if code == 255 {
            code = data[pos + 1];
            if code == 255 {
                pos += 1;
                continue;
            }
            pos += 2;
        } else if data[pos - 1] == 255 && (192..=254).contains(&code) {
            pos += 1;
        } else if code == 0 && !recovered && pos + 4 <= size && matches!(data[pos + 1], 224 | 225) {
            let after = pos + 2 + be16(data, pos + 2);
            if after < pos + 4 || data.get(after) != Some(&255) { return Err(Error::Bad); }
            pos = after;
            recovered = true;
            continue;
        } else {
            return Err(Error::Bad);
        }
        if code == 0 { continue; }
        if code == 217 { return finish(s, comps).ok_or(Error::Bad); }
        let sof = matches!(code, 192..=194);
        if (195..=207).contains(&code) && code != 196 { return Err(Error::Unsupported); }
        let known = sof || matches!(code, 196 | 218..=221 | 224..=239 | 254);
        if !known || pos + 2 > size { return Err(Error::Bad); }
        let length = be16(data, pos);
        if length < 2 || pos + length > size { return Err(Error::Bad); }
        let segment = &data[pos + 2..pos + length];
        let end = pos + length;
        pos = end;
        match code {
            192..=194 => {
                if framed { return Err(Error::Unsupported); }
                frame(s, comps, segment, max_pixels, code == 194)?;
                framed = true;
            }
            196 => huffman_tables(s, segment).ok_or(Error::Bad)?,
            219 => quant_tables(s, segment).ok_or(Error::Bad)?,
            221 => {
                if segment.len() < 2 { return Err(Error::Bad); }
                s.restart = be16(segment, 0);
            }
            238 => {
                if segment.len() >= 6 && segment.starts_with(b"Adobe\0") {
                    s.adobe = Some(segment.get(11).map_or(256, |&t| t as u16));
                }
            }
            218 => {
                if s.scans >= 100 { return Err(Error::Unsupported); }
                s.scans += 1;
                scan_header(s, comps, segment).ok_or(Error::Bad)?;
                pos = scan(s, comps, data, end).ok_or(Error::Bad)?;
            }
            _ => {}
        }
    }
    Err(Error::Bad)
}

// ---------------------------------------------------------------- colour

fn stretch(plane: &[u8], h: usize, max_h: usize, out: &mut [u8]) -> Option<()> {
    let w = out.len();
    if h == max_h {
        out.copy_from_slice(plane.get(..w)?);
    } else if 2 * h == max_h {
        let half = plane.get(..(w + 1) / 2)?;
        for (x, o) in out.iter_mut().enumerate() { *o = half[x / 2]; }
    } else {
        for (x, o) in out.iter_mut().enumerate() { *o = *plane.get(x * h / max_h)?; }
    }
    Some(())
}

fn line(c: &Comp, y: usize, max_h: usize, max_v: usize, out: &mut [u8]) -> Option<()> {
    stretch(c.plane.get(y * c.v / max_v * c.across * 8..)?, c.h, max_h, out)
}

fn clamp(v: i32) -> u8 { v.clamp(0, 255) as u8 }
fn red(y: u8, cr: u8) -> u8 { clamp(y as i32 + ((5880414 * (cr as i32 - 128)) >> 22)) }
fn green(y: u8, cb: u8, cr: u8) -> u8 {
    clamp(y as i32 + ((-1443412 * (cb as i32 - 128) - 2995305 * (cr as i32 - 128)) >> 22))
}
fn blue(y: u8, cb: u8) -> u8 { clamp(y as i32 + ((7432307 * (cb as i32 - 128)) >> 22)) }
fn under(ink: u8, black: u8) -> u8 { (ink as u32 * black as u32 / 255) as u8 }

fn paint(s: &Jpeg, comps: &[Comp], rgb: &mut [u8], w: usize) -> Option<()> {
    let n = comps.len();
    if n != 1 && n != 3 && n != 4 { return None; }
    let (mut a, mut b, mut c, mut d) = (vec![0; w], vec![0; w], vec![0; w], vec![0; w]);
    for (y, row) in rgb.chunks_exact_mut(3 * w).enumerate() {
        line(&comps[0], y, s.max_h, s.max_v, &mut a)?;
        let pixels = row.chunks_exact_mut(3);
        if n == 1 {
            for (p, &v) in pixels.zip(&a) { p.fill(v); }
            continue;
        }
        line(&comps[1], y, s.max_h, s.max_v, &mut b)?;
        line(&comps[2], y, s.max_h, s.max_v, &mut c)?;
        let three = pixels.zip(&a).zip(&b).zip(&c);
        if n == 3 {
            if s.adobe == Some(0) {
                for (((p, &r), &g), &bl) in three { p.copy_from_slice(&[r, g, bl]); }
            } else {
                for (((p, &y), &cb), &cr) in three {
                    p.copy_from_slice(&[red(y, cr), green(y, cb, cr), blue(y, cb)]);
                }
            }
        } else {
            line(&comps[3], y, s.max_h, s.max_v, &mut d)?;
            if matches!(s.adobe, Some(0 | 256)) {
                for ((((p, &c), &m), &y), &k) in three.zip(&d) {
                    p.copy_from_slice(&[under(c, k), under(m, k), under(y, k)]);
                }
            } else {
                for ((((p, &y), &cb), &cr), &k) in three.zip(&d) {
                    p.copy_from_slice(&[
                        under(255 - red(y, cr), k),
                        under(255 - green(y, cb, cr), k),
                        under(255 - blue(y, cb), k),
                    ]);
                }
            }
        }
    }
    Some(())
}

pub fn decode(data: &[u8], max_pixels: usize) -> Result<Image, Error> {
    let mut s = Box::new(Jpeg {
        w: 0, h: 0, progressive: false, max_h: 1, max_v: 1, mcus_x: 0, mcus_y: 0, adobe: None, restart: 0,
        scans: 0, eobrun: 0, mode: Mode::Sequential, count: 0, first: 0, last: 0, low: 0, order: [0; 4],
        quant: [[0; 64]; 4], quant_set: [false; 4], huff: [Table::EMPTY; 8], huff_set: [false; 8],
        block: [0; 64], tmp: [0; 64],
    });
    let mut comps = Vec::new();
    parse(data, max_pixels, &mut s, &mut comps)?;
    let (w, h) = (s.w, s.h);
    if w < 1 || h < 1 { return Err(Error::Bad); }
    if w * h > max_pixels { return Err(Error::TooLarge); }
    if comps.len() == 4 && s.adobe.is_none() { return Err(Error::Unsupported); }
    let mut rgb = vec![0; 3 * w * h];
    paint(&s, &comps, &mut rgb, w).ok_or(Error::Bad)?;
    Ok(Image { w, h, rgb })
}

// ---------------------------------------------------------------- encoder

const BASE_QUANT: [u8; 128] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55,
    14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62,
    18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92,
    49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99,
    24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];
const AAN: [f64; 8] = [1.0, 1.387039845, 1.306562965, 1.175875602, 1.0, 0.785694958, 0.541196100, 0.275899379];
const COUNTS: [[u8; 16]; 4] = [
    [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125],
    [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
    [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119],
];
const DC_VALUES: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const AC_LUMA: [u8; 162] = [
    1, 2, 3, 0, 4, 17, 5, 18, 33, 49, 65, 6, 19, 81, 97, 7, 34, 113, 20, 50, 129, 145, 161, 8,
    35, 66, 177, 193, 21, 82, 209, 240, 36, 51, 98, 114, 130, 9, 10, 22, 23, 24, 25, 26, 37, 38, 39, 40,
    41, 42, 52, 53, 54, 55, 56, 57, 58, 67, 68, 69, 70, 71, 72, 73, 74, 83, 84, 85, 86, 87, 88, 89,
    90, 99, 100, 101, 102, 103, 104, 105, 106, 115, 116, 117, 118, 119, 120, 121, 122, 131, 132, 133, 134, 135, 136, 137,
    138, 146, 147, 148, 149, 150, 151, 152, 153, 154, 162, 163, 164, 165, 166, 167, 168, 169, 170, 178, 179, 180, 181, 182,
    183, 184, 185, 186, 194, 195, 196, 197, 198, 199, 200, 201, 202, 210, 211, 212, 213, 214, 215, 216, 217, 218, 225, 226,
    227, 228, 229, 230, 231, 232, 233, 234, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250,
];
const AC_CHROMA: [u8; 162] = [
    0, 1, 2, 3, 17, 4, 5, 33, 49, 6, 18, 65, 81, 7, 97, 113, 19, 34, 50, 129, 8, 20, 66, 145,
    161, 177, 193, 9, 35, 51, 82, 240, 21, 98, 114, 209, 10, 22, 36, 52, 225, 37, 241, 23, 24, 25, 26, 38,
    39, 40, 41, 42, 53, 54, 55, 56, 57, 58, 67, 68, 69, 70, 71, 72, 73, 74, 83, 84, 85, 86, 87, 88,
    89, 90, 99, 100, 101, 102, 103, 104, 105, 106, 115, 116, 117, 118, 119, 120, 121, 122, 130, 131, 132, 133, 134, 135,
    136, 137, 138, 146, 147, 148, 149, 150, 151, 152, 153, 154, 162, 163, 164, 165, 166, 167, 168, 169, 170, 178, 179, 180,
    181, 182, 183, 184, 185, 186, 194, 195, 196, 197, 198, 199, 200, 201, 202, 210, 211, 212, 213, 214, 215, 216, 217, 218,
    226, 227, 228, 229, 230, 231, 232, 233, 234, 242, 243, 244, 245, 246, 247, 248, 249, 250,
];

#[derive(Clone, Copy)]
struct Code { code: u16, size: u8 }

struct Tables { quant: [[u8; 64]; 2], divide: [[f64; 64]; 2], codes: [[Code; 256]; 4] }

struct Writer { out: Vec<u8>, hold: u32, n: u32 }

impl Writer {
    #[inline]
    fn put(&mut self, code: u32, size: u32) {
        if size == 0 { return; }
        self.hold = (self.hold << size) | (code & ((1 << size) - 1));
        self.n += size;
        while self.n >= 8 {
            let byte = (self.hold >> (self.n - 8)) as u8;
            self.out.push(byte);
            if byte == 255 { self.out.push(0); }
            self.n -= 8;
        }
    }

    fn emit(&mut self, table: &[Code; 256], symbol: usize, extra: i32, count: u32) {
        let c = table[symbol];
        self.put(c.code as u32, c.size as u32);
        self.put(extra as u32, count);
    }
}

fn tables(quality: u32) -> Box<Tables> {
    let factor = if quality < 50 { 5000 / quality } else { 200 - 2 * quality };
    let mut t = Box::new(Tables {
        quant: [[0; 64]; 2], divide: [[0.0; 64]; 2], codes: [[Code { code: 0, size: 0 }; 256]; 4],
    });
    for set in 0..2 {
        for i in 0..64 {
            let q = ((BASE_QUANT[set * 64 + i] as u32 * factor + 50) / 100).clamp(1, 255) as u8;
            t.quant[set][i] = q;
            t.divide[set][i] = 1.0 / (q as f64 * AAN[i / 8] * AAN[i % 8] * 8.0);
        }
    }
    let symbols: [&[u8]; 4] = [&DC_VALUES, &AC_LUMA, &DC_VALUES, &AC_CHROMA];
    for (which, table) in t.codes.iter_mut().enumerate() {
        let (mut next, mut rest) = (0u32, symbols[which]);
        for (l, &n) in COUNTS[which].iter().enumerate() {
            let (now, later) = rest.split_at(n as usize);
            for &s in now {
                table[s as usize] = Code { code: next as u16, size: l as u8 + 1 };
                next += 1;
            }
            rest = later;
            next *= 2;
        }
    }
    t
}

fn dct(data: &mut [f64; 64], i: usize, step: usize) {
    let [a, b, c, d, e, f, g, h]: [f64; 8] = std::array::from_fn(|k| data[i + k * step]);
    let s = a + h;
    let t = b + g;
    let u = c + f;
    let v = d + e;
    let p = a - h;
    let q = b - g;
    let r = c - f;
    let l = d - e;
    let aa = s + v;
    let bb = t + u;
    let cc = t - u;
    let dd = s - v;
    let z = (cc + dd) * 0.707106781;
    let x = l + r;
    let y = r + q;
    let w = q + p;
    let z5 = (x - w) * 0.382683433;
    let z2 = 0.5411961 * x + z5;
    let z4 = 1.306562965 * w + z5;
    let z3 = y * 0.707106781;
    let out = [aa + bb, p + z3 + z4, dd + z, p - z3 - z2, aa - bb, p - z3 + z2, dd - z, p + z3 - z4];
    for k in 0..8 { data[i + k * step] = out[k]; }
}

fn round(v: f64) -> i32 {
    let r = if v > 0.0 { (v + 0.5) as i32 } else { (v - 0.5) as i32 };
    r.clamp(-2047, 2047)
}

fn value_bits(v: i32) -> (u32, i32) {
    let size = 32 - v.unsigned_abs().min(2047).leading_zeros();
    (size, if v < 0 { v - 1 } else { v })
}

fn encode_block(data: &mut [f64; 64], t: &Tables, set: usize, dc: i32, w: &mut Writer) -> i32 {
    for j in 0..8 { dct(data, j * 8, 1); }
    for i in 0..8 { dct(data, i, 8); }
    let mut coded = [0i32; 64];
    for (out, &at) in coded.iter_mut().zip(&ZIGZAG) {
        let at = at as usize & 63;
        *out = round(data[at] * t.divide[set][at]);
    }
    let (size, extra) = value_bits(coded[0] - dc);
    w.emit(&t.codes[2 * set], size as usize, extra, size);
    let ac = &t.codes[2 * set + 1];
    let end = coded.iter().rposition(|&v| v != 0).unwrap_or(0);
    let mut run = 0;
    for &v in coded.iter().take(end + 1).skip(1) {
        if v == 0 {
            run += 1;
            continue;
        }
        while run >= 16 {
            w.emit(ac, 240, 0, 0);
            run -= 16;
        }
        let (n, low) = value_bits(v);
        w.emit(ac, run * 16 + n as usize, low, n);
        run = 0;
    }
    if end != 63 { w.emit(ac, 0, 0, 0); }
    coded[0]
}

fn headers(out: &mut Vec<u8>, t: &Tables, w: usize, h: usize) {
    out.extend_from_slice(&[255, 216, 255, 224, 0, 16, 74, 70, 73, 70, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0]);
    out.extend_from_slice(&[255, 219, 0, 132]);
    for (set, quant) in t.quant.iter().enumerate() {
        out.push(set as u8);
        out.extend(ZIGZAG.iter().map(|&at| quant[at as usize]));
    }
    let (w, h) = ((w as u16).to_be_bytes(), (h as u16).to_be_bytes());
    out.extend_from_slice(&[255, 192, 0, 17, 8, h[0], h[1], w[0], w[1], 3, 1, 17, 0, 2, 17, 1, 3, 17, 1]);
    out.extend_from_slice(&[255, 196, 1, 162]);
    let symbols: [&[u8]; 4] = [&DC_VALUES, &AC_LUMA, &DC_VALUES, &AC_CHROMA];
    for (which, class) in [0u8, 16, 1, 17].into_iter().enumerate() {
        out.push(class);
        out.extend_from_slice(&COUNTS[which]);
        out.extend_from_slice(symbols[which]);
    }
    out.extend_from_slice(&[255, 218, 0, 12, 3, 1, 0, 2, 17, 3, 17, 0, 63, 0]);
}

pub fn encode(pixels: &[u8], channels: usize, w: usize, h: usize, quality: u32) -> Vec<u8> {
    let t = tables(quality);
    let mut wr = Writer { out: Vec::new(), hold: 0, n: 0 };
    headers(&mut wr.out, &t, w, h);
    let (mut luma, mut blue, mut red) = ([0f64; 64], [0f64; 64], [0f64; 64]);
    let (mut dc_luma, mut dc_blue, mut dc_red) = (0, 0, 0);
    for y0 in (0..h).step_by(8) {
        for x0 in (0..w).step_by(8) {
            for row in 0..8 {
                let line = (y0 + row).min(h - 1) * w * channels;
                for col in 0..8 {
                    let at = line + (x0 + col).min(w - 1) * channels;
                    let [r, g, b] = match pixels.get(at..at + 3) {
                        Some(p) => [p[0] as i32, p[1] as i32, p[2] as i32],
                        None => [0; 3],
                    };
                    let k = row * 8 + col;
                    luma[k] = (((19595 * r + 38470 * g + 7471 * b + 32768) >> 16) - 128) as f64;
                    blue[k] = (((-11059 * r - 21709 * g + 32768 * b + 8421375) >> 16) - 128) as f64;
                    red[k] = (((32768 * r - 27439 * g - 5329 * b + 8421375) >> 16) - 128) as f64;
                }
            }
            dc_luma = encode_block(&mut luma, &t, 0, dc_luma, &mut wr);
            dc_blue = encode_block(&mut blue, &t, 1, dc_blue, &mut wr);
            dc_red = encode_block(&mut red, &t, 1, dc_red, &mut wr);
        }
    }
    let pad = 8 - wr.n;
    wr.put((1 << pad) - 1, pad);
    wr.out.extend_from_slice(&[255, 217]);
    wr.out
}
