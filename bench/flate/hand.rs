//! pkgs/flate written by hand in safe Rust: the same algorithm, types and buffer sizes.
//! The baseline of bench/flate.

const LIMIT: usize = 98304;
const CAP: usize = 98576;
const WIN: usize = 65536;
const WIN_CAP: usize = 65544;
const AHEAD: usize = 262;
const PEND: usize = 16384;
const PEND_CAP: usize = 16448;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Status { NeedInput, OutputFull, Done, BadData, OverBudget, BadChecksum, BadLength }

#[derive(PartialEq, Clone, Copy)]
pub enum Flush { No, Sync, Finish }

#[inline]
fn load4(a: &[u8], i: usize) -> u32 { u32::from_le_bytes(a[i..i + 4].try_into().unwrap()) }
#[inline]
fn load8(a: &[u8], i: usize) -> u64 { u64::from_le_bytes(a[i..i + 8].try_into().unwrap()) }

pub fn adler32(start: u32, data: &[u8]) -> u32 {
    if data.is_empty() { return start; }
    let (mut a, mut b) = (start & 65535, start >> 16);
    for run in data.chunks(5552) {
        let mut eights = run.chunks_exact(8);
        for c in &mut eights {
            for &x in c {
                a += x as u32;
                b += a;
            }
        }
        for &x in eights.remainder() {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

pub fn crc_table() -> Box<[[u32; 256]; 8]> {
    let mut t = Box::new([[0u32; 256]; 8]);
    for n in 0..256 {
        let mut c = n as u32;
        for _ in 0..8 { c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 }; }
        t[0][n] = c;
    }
    for k in 1..8 {
        for n in 0..256 {
            let prev = t[k - 1][n];
            t[k][n] = t[0][(prev & 255) as usize] ^ (prev >> 8);
        }
    }
    t
}

pub fn crc32(t: &[[u32; 256]; 8], start: u32, data: &[u8]) -> u32 {
    if data.is_empty() { return start; }
    let mut c = !start;
    let mut eights = data.chunks_exact(8);
    for chunk in &mut eights {
        let w = u64::from_le_bytes(chunk.try_into().unwrap());
        let x = c ^ w as u32;
        let y = (w >> 32) as u32;
        c = t[7][(x & 255) as usize] ^ t[6][(x >> 8 & 255) as usize] ^ t[5][(x >> 16 & 255) as usize]
            ^ t[4][(x >> 24) as usize] ^ t[3][(y & 255) as usize] ^ t[2][(y >> 8 & 255) as usize]
            ^ t[1][(y >> 16 & 255) as usize] ^ t[0][(y >> 24) as usize];
    }
    for &byte in eights.remainder() { c = t[0][((c ^ byte as u32) & 255) as usize] ^ (c >> 8); }
    !c
}

// ---------------------------------------------------------------- inflate

#[derive(Clone, Copy)]
pub struct Bits { hold: u64, n: u32, used: usize }

fn need(b: &mut Bits, input: &[u8], want: u32) -> bool {
    while b.n < want {
        if b.used >= input.len() { return false; }
        b.hold |= (input[b.used] as u64) << b.n;
        b.used += 1;
        b.n += 8;
    }
    true
}

#[inline]
fn drop_bits(b: &mut Bits, k: u32) {
    b.hold >>= k;
    b.n -= k;
}

fn mask(k: u32) -> u64 { (1u64 << k) - 1 }

fn reverse(code: u32, n: u32) -> u32 {
    let (mut r, mut x) = (0, code);
    for _ in 0..n {
        r = (r * 2 + (x & 1)) & 1023;
        x >>= 1;
    }
    r
}

struct Table { fast: Box<[u16; 1024]>, count: [u16; 16], sorted: Vec<u16> }

impl Table {
    fn new(symbols: usize) -> Table { Table { fast: Box::new([0; 1024]), count: [0; 16], sorted: vec![0; symbols] } }

    fn build(&mut self, lens: &[u8]) -> i32 {
        let n = lens.len();
        let mut c = [0u32; 16];
        for &l in lens { c[(l & 15) as usize] += 1; }
        let (mut left, mut longest, mut total) = (1i32, 0, 0u32);
        let mut at = [0u32; 16];
        for l in 1..16 {
            left = left * 2 - c[l] as i32;
            if left < 0 { return -1; }
            at[l] = total;
            total += c[l];
            if c[l] > 0 { longest = l; }
        }
        for k in 0..16 { self.count[k] = c[k] as u16; }
        for (i, &l) in lens[..n].iter().enumerate() {
            let l = (l & 15) as usize;
            if l > 0 {
                let p = at[l] as usize;
                if p < self.sorted.len() { self.sorted[p] = i as u16; }
                at[l] += 1;
            }
        }
        self.fast.fill(0);
        let (mut code, mut next, mut step) = (0u32, 0usize, 2usize);
        for l in 1..11 {
            for _ in 0..c[l] {
                let r = reverse(code, l as u32) as usize;
                let sym = if next < self.sorted.len() { self.sorted[next] as u32 } else { 0 };
                let entry = sym * 16 + l as u32;
                let mut j = r;
                while j < 1024 {
                    if entry <= 65535 { self.fast[j] = entry as u16; }
                    j += step;
                }
                code = (code + 1) & 65535;
                next += 1;
            }
            code = (code * 2) & 65535;
            step *= 2;
        }
        if left == 0 { 0 } else if longest <= 1 { 1 } else { 2 }
    }

    #[inline]
    fn lookup(&self, hold: u64, n: u32) -> Result<u32, bool> {
        let e = self.fast[(hold & 1023) as usize] as u32;
        let used = e % 16;
        if used != 0 { return if used <= n { Ok(e) } else { Err(true) }; }
        let (mut code, mut first, mut index, mut h) = (0i32, 0i32, 0i32, hold);
        for l in 1..16 {
            if l > n { return Err(true); }
            code += (h & 1) as i32;
            h >>= 1;
            let c = self.count[l as usize] as i32;
            if code - c < first {
                let k = (index + code - first) as usize;
                if k >= self.sorted.len() { return Err(false); }
                return Ok(self.sorted[k] as u32 * 16 + l);
            }
            index += c;
            first = (first + c) * 2;
            code *= 2;
            if code > 131072 || first > 131072 { return Err(false); }
        }
        Err(false)
    }
}

const LENGTH_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const DIST_BASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];

fn length_extra(sym: u32) -> u32 { if sym < 265 || sym == 285 { 0 } else { (sym - 261) / 4 } }
fn length_of(sym: u32, bits: u64) -> usize { LENGTH_BASE[(sym - 257) as usize] as usize + (bits & mask(length_extra(sym))) as usize }
fn distance_extra(sym: u32) -> u32 { if sym < 4 { 0 } else { sym / 2 - 1 } }
fn distance_of(sym: u32, bits: u64) -> usize { (DIST_BASE[sym as usize] as usize + (bits & mask(distance_extra(sym))) as usize).min(32768) }

fn copy_match(win: &mut [u8], at: usize, dist: usize, n: usize) {
    let mut k = 0;
    if dist >= 8 {
        while k < n {
            let v = load8(win, at - dist + k);
            win[at + k..at + k + 8].copy_from_slice(&v.to_le_bytes());
            k += 8;
        }
    } else if dist == 1 {
        let v = u64::from(win[at - 1]).wrapping_mul(0x0101_0101_0101_0101);
        while k < n {
            win[at + k..at + k + 8].copy_from_slice(&v.to_le_bytes());
            k += 8;
        }
    } else {
        while k < n {
            win[at + k] = win[at + k - dist];
            k += 1;
        }
    }
}

enum Stop { EndOfBlock, Input, Window, Bad, Budget }

fn block(b: &mut Bits, input: &[u8], lit: &Table, dst: &Table, win: &mut [u8], w: &mut usize, stop: usize) -> Stop {
    while *w < LIMIT {
        if b.used + 8 <= input.len() {
            let k = (63 - b.n) >> 3;
            b.hold |= load8(input, b.used) << b.n;
            b.used += k as usize;
            b.n += k * 8;
        } else {
            need(b, input, 56);
        }
        let e = match lit.lookup(b.hold, b.n) {
            Ok(e) => e,
            Err(more) => return if more { Stop::Input } else { Stop::Bad },
        };
        let (l, sym) = (e % 16, e / 16);
        if sym < 256 {
            if *w >= stop { return Stop::Budget; }
            win[*w] = sym as u8;
            *w += 1;
            drop_bits(b, l);
        } else if sym == 256 {
            drop_bits(b, l);
            return Stop::EndOfBlock;
        } else {
            if sym > 285 { return Stop::Bad; }
            let mut h = b.hold >> l;
            let mut have = b.n - l;
            let ex = length_extra(sym);
            if ex > have { return Stop::Input; }
            let n = length_of(sym, h);
            h >>= ex;
            have -= ex;
            let d = match dst.lookup(h, have) {
                Ok(d) => d,
                Err(more) => return if more { Stop::Input } else { Stop::Bad },
            };
            let (dl, dsym) = (d % 16, d / 16);
            if dsym > 29 { return Stop::Bad; }
            h >>= dl;
            have -= dl;
            let dex = distance_extra(dsym);
            if dex > have { return Stop::Input; }
            let dist = distance_of(dsym, h);
            if dist > *w || n > 258 { return Stop::Bad; }
            if n > stop - *w { return Stop::Budget; }
            b.hold = h >> dex;
            b.n = have - dex;
            copy_match(win, *w, dist, n);
            *w += n;
        }
    }
    Stop::Window
}

#[derive(PartialEq, PartialOrd, Clone, Copy)]
enum Mode { Head, XLen, Extra, Name, Comment, HCrc, Block, StoredLen, Stored, Table, ClLens, Lens, Sym, Trailer, TrailerLen, Done, BadData, Over, BadCheck, BadLen }

enum Step { Went, Starved, Stuck }

pub struct Inflate {
    format: u8,
    budget: usize,
    total: usize,
    pub used: usize,
    pub made: usize,
    rpos: usize,
    check: u32,
    want: u32,
    want_len: u32,
    mode: Mode,
    last: bool,
    left: usize,
    have: usize,
    flags: u8,
    hcrc: u32,
    nlit: usize,
    ndist: usize,
    ncode: usize,
    fixed: bool,
    wpos: usize,
    b: Bits,
    lit: Table,
    dst: Table,
    lens: Box<[u8; 320]>,
    win: Vec<u8>,
    table: Box<[[u32; 256]; 8]>,
}

impl Inflate {
    pub fn new(format: u8, budget: usize) -> Inflate {
        let mut s = Inflate {
            format, budget, total: 0, used: 0, made: 0, rpos: 0, check: 0, want: 0, want_len: 0, mode: Mode::Head, last: false,
            left: 0, have: 0, flags: 0, hcrc: 0, nlit: 0, ndist: 0, ncode: 0, fixed: false, wpos: 0,
            b: Bits { hold: 0, n: 0, used: 0 }, lit: Table::new(288), dst: Table::new(32), lens: Box::new([0; 320]),
            win: vec![0; CAP], table: crc_table(),
        };
        s.reset(format, budget);
        s
    }

    pub fn reset(&mut self, format: u8, budget: usize) {
        self.format = format;
        self.budget = budget;
        self.total = 0;
        self.used = 0;
        self.made = 0;
        self.rpos = 0;
        self.want = 0;
        self.want_len = 0;
        self.check = if format == 1 { 1 } else { 0 };
        self.mode = if format == 0 { Mode::Block } else { Mode::Head };
        self.b = Bits { hold: 0, n: 0, used: 0 };
        self.last = false;
        self.left = 0;
        self.have = 0;
        self.flags = 0;
        self.hcrc = 0;
        self.wpos = 0;
    }

    pub fn inflate(&mut self, input: &[u8], out: &mut [u8]) -> Status {
        self.b.used = 0;
        self.made = 0;
        let why = self.pump(input, out);
        let made = &out[..self.made];
        if self.format == 1 {
            self.check = adler32(self.check, made);
        } else if self.format == 2 {
            self.check = crc32(&self.table, self.check, made);
        }
        if why == 0 { self.trailer(input); }
        let status = if why == 1 {
            Status::OutputFull
        } else {
            match self.mode {
                Mode::Done => Status::Done,
                Mode::BadData => Status::BadData,
                Mode::Over => Status::OverBudget,
                Mode::BadCheck => Status::BadChecksum,
                Mode::BadLen => Status::BadLength,
                _ => Status::NeedInput,
            }
        };
        if status != Status::NeedInput {
            let back = (self.b.n as usize / 8).min(self.b.used);
            self.b.used -= back;
            self.b.n -= back as u32 * 8;
        }
        if self.b.n < 63 { self.b.hold &= (1u64 << self.b.n) - 1; }
        self.used = self.b.used;
        status
    }

    fn pump(&mut self, input: &[u8], out: &mut [u8]) -> u8 {
        let mut starved = false;
        loop {
            let k = (self.wpos - self.rpos).min(out.len() - self.made);
            out[self.made..self.made + k].copy_from_slice(&self.win[self.rpos..self.rpos + k]);
            self.rpos += k;
            self.made += k;
            self.total += k;
            if self.rpos < self.wpos { return 1; }
            if self.wpos >= LIMIT {
                let from = self.wpos - 32768;
                self.win.copy_within(from..from + 32768, 0);
                self.wpos = 32768;
                self.rpos = 32768;
            }
            if self.mode >= Mode::Trailer { return 0; }
            if starved { return 2; }
            let room = self.budget - self.total;
            if let Step::Starved = self.step(input, room) { starved = true; }
        }
    }

    fn step(&mut self, input: &[u8], room: usize) -> Step {
        match self.mode {
            Mode::Head | Mode::XLen | Mode::Extra | Mode::Name | Mode::Comment | Mode::HCrc => self.header(input),
            Mode::Block => self.block_start(input),
            Mode::StoredLen | Mode::Stored => self.stored(input, room),
            Mode::Table | Mode::ClLens => self.lengths(input),
            Mode::Lens => self.code_lengths(input),
            _ => {
                let stop = self.wpos + room.min(CAP);
                match block(&mut self.b, input, &self.lit, &self.dst, &mut self.win, &mut self.wpos, stop) {
                    Stop::EndOfBlock => self.end_block(),
                    Stop::Bad => { self.mode = Mode::BadData; return Step::Stuck; }
                    Stop::Budget => { self.mode = Mode::Over; return Step::Stuck; }
                    Stop::Input => return Step::Starved,
                    Stop::Window => {}
                }
                Step::Went
            }
        }
    }

    fn next_field(flags: u8, after: Mode) -> Mode {
        if after < Mode::XLen && flags & 4 != 0 { return Mode::XLen; }
        if after < Mode::Name && flags & 8 != 0 { return Mode::Name; }
        if after < Mode::Comment && flags & 16 != 0 { return Mode::Comment; }
        if after < Mode::HCrc && flags & 2 != 0 { return Mode::HCrc; }
        Mode::Block
    }

    fn bad(&mut self) -> Step {
        self.mode = Mode::BadData;
        Step::Stuck
    }

    fn header(&mut self, input: &[u8]) -> Step {
        if self.b.used >= input.len() { return Step::Starved; }
        let at = self.b.used;
        let v = input[at] as usize;
        self.b.used = at + 1;
        if self.mode != Mode::HCrc { self.hcrc = crc32(&self.table, self.hcrc, &input[at..at + 1]); }
        match self.mode {
            Mode::Head if self.format == 1 => {
                if self.have == 0 {
                    if v % 16 != 8 || v / 16 > 7 { return self.bad(); }
                    self.left = v;
                    self.have = 1;
                } else {
                    if (self.left * 256 + v) % 31 != 0 || v & 32 != 0 { return self.bad(); }
                    self.left = 0;
                    self.have = 0;
                    self.mode = Mode::Block;
                }
            }
            Mode::Head => {
                let k = self.have;
                if (k == 0 && v != 31) || (k == 1 && v != 139) || (k == 2 && v != 8) || (k == 3 && v & 224 != 0) { return self.bad(); }
                if k == 3 { self.flags = v as u8; }
                if k >= 9 {
                    self.have = 0;
                    self.mode = Self::next_field(self.flags, Mode::Head);
                } else {
                    self.have = k + 1;
                }
            }
            Mode::XLen => {
                if self.have == 0 {
                    self.left = v;
                    self.have = 1;
                } else {
                    self.left = (self.left & 255) + v * 256;
                    self.have = 0;
                    self.mode = if self.left == 0 { Self::next_field(self.flags, Mode::Extra) } else { Mode::Extra };
                }
            }
            Mode::Extra => {
                self.left = self.left.saturating_sub(1);
                if self.left == 0 { self.mode = Self::next_field(self.flags, Mode::Extra); }
            }
            Mode::Name => if v == 0 { self.mode = Self::next_field(self.flags, Mode::Name); },
            Mode::Comment => if v == 0 { self.mode = Self::next_field(self.flags, Mode::Comment); },
            _ => {
                if self.have == 0 {
                    self.left = v;
                    self.have = 1;
                } else {
                    if self.left + v * 256 != self.hcrc as usize % 65536 { return self.bad(); }
                    self.left = 0;
                    self.have = 0;
                    self.mode = Mode::Block;
                }
            }
        }
        Step::Went
    }

    fn end_block(&mut self) {
        if self.last {
            let pad = self.b.n % 8;
            drop_bits(&mut self.b, pad);
            self.mode = Mode::Trailer;
        } else {
            self.mode = Mode::Block;
        }
    }

    fn fixed_tables(&mut self) {
        for (i, v) in self.lens.iter_mut().enumerate() {
            *v = match i { 0..=143 => 8, 144..=255 => 9, 256..=279 => 7, 280..=287 => 8, _ => 5 };
        }
        self.lit.build(&self.lens[0..288]);
        self.dst.build(&self.lens[288..320]);
    }

    fn block_start(&mut self, input: &[u8]) -> Step {
        if !need(&mut self.b, input, 3) { return Step::Starved; }
        self.last = self.b.hold & 1 != 0;
        let kind = self.b.hold >> 1 & 3;
        drop_bits(&mut self.b, 3);
        match kind {
            0 => {
                let pad = self.b.n % 8;
                drop_bits(&mut self.b, pad);
                self.mode = Mode::StoredLen;
            }
            1 => {
                if !self.fixed {
                    self.fixed_tables();
                    self.fixed = true;
                }
                self.mode = Mode::Sym;
            }
            2 => self.mode = Mode::Table,
            _ => return self.bad(),
        }
        Step::Went
    }

    fn stored(&mut self, input: &[u8], room: usize) -> Step {
        if self.mode == Mode::StoredLen {
            if !need(&mut self.b, input, 32) { return Step::Starved; }
            let n = self.b.hold & 65535;
            let inverse = self.b.hold >> 16 & 65535;
            drop_bits(&mut self.b, 32);
            if n ^ inverse != 65535 { return self.bad(); }
            self.left = n as usize;
            if n == 0 { self.end_block(); } else { self.mode = Mode::Stored; }
            return Step::Went;
        }
        if self.left > 0 && room == 0 {
            self.mode = Mode::Over;
            return Step::Stuck;
        }
        let start = self.wpos;
        let stop = start + room.min(LIMIT - start);
        while self.b.n >= 8 && self.left > 0 && self.wpos < stop {
            self.win[self.wpos] = self.b.hold as u8;
            drop_bits(&mut self.b, 8);
            self.wpos += 1;
            self.left -= 1;
        }
        if self.b.n < 8 {
            self.b.hold = 0;
            self.b.n = 0;
            let k = self.left.min(input.len() - self.b.used).min(stop - self.wpos);
            self.win[self.wpos..self.wpos + k].copy_from_slice(&input[self.b.used..self.b.used + k]);
            self.wpos += k;
            self.left -= k;
            self.b.used += k;
        }
        if self.left == 0 { self.end_block(); }
        if self.wpos > start || self.mode != Mode::Stored { Step::Went } else { Step::Starved }
    }

    fn lengths(&mut self, input: &[u8]) -> Step {
        if self.mode == Mode::Table {
            if !need(&mut self.b, input, 14) { return Step::Starved; }
            let nlit = (self.b.hold & 31) as usize + 257;
            let ndist = (self.b.hold >> 5 & 31) as usize + 1;
            let ncode = (self.b.hold >> 10 & 15) as usize + 4;
            drop_bits(&mut self.b, 14);
            if nlit > 286 || ndist > 30 { return self.bad(); }
            self.nlit = nlit;
            self.ndist = ndist;
            self.ncode = ncode;
            self.fixed = false;
            self.lens.fill(0);
            self.have = 0;
            self.mode = Mode::ClLens;
            return Step::Went;
        }
        const ORDER: [u8; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
        while self.have < self.ncode {
            if !need(&mut self.b, input, 3) { return Step::Starved; }
            self.lens[ORDER[self.have] as usize] = (self.b.hold & 7) as u8;
            drop_bits(&mut self.b, 3);
            self.have += 1;
        }
        if self.dst.build(&self.lens[0..19]) != 0 { return self.bad(); }
        self.have = 0;
        self.mode = Mode::Lens;
        Step::Went
    }

    fn code_lengths(&mut self, input: &[u8]) -> Step {
        let count = self.nlit + self.ndist;
        while self.have < count {
            need(&mut self.b, input, 56);
            let e = match self.dst.lookup(self.b.hold, self.b.n) {
                Ok(e) => e,
                Err(more) => return if more { Step::Starved } else { self.bad() },
            };
            let (l, sym) = (e % 16, e / 16);
            if sym < 16 {
                self.lens[self.have] = sym as u8;
                drop_bits(&mut self.b, l);
                self.have += 1;
            } else {
                let (extra, base) = match sym { 17 => (3, 3), 18 => (7, 11), _ => (2, 3) };
                if sym > 18 || (sym == 16 && self.have == 0) { return self.bad(); }
                if l + extra > self.b.n { return Step::Starved; }
                let rep = base + (self.b.hold >> l & mask(extra)) as usize;
                if rep > count - self.have { return self.bad(); }
                let v = if sym == 16 { self.lens[self.have - 1] } else { 0 };
                drop_bits(&mut self.b, l + extra);
                self.lens[self.have..self.have + rep].fill(v);
                self.have += rep;
            }
        }
        if self.lens[256] == 0 { return self.bad(); }
        let a = self.lit.build(&self.lens[..self.nlit]);
        let b = self.dst.build(&self.lens[self.nlit..self.nlit + self.ndist]);
        if !(0..=1).contains(&a) || !(0..=1).contains(&b) { return self.bad(); }
        self.mode = Mode::Sym;
        Step::Went
    }

    fn word(&mut self, input: &[u8]) -> Option<u32> {
        if !need(&mut self.b, input, 32) { return None; }
        let v = self.b.hold as u32;
        drop_bits(&mut self.b, 32);
        Some(v)
    }

    fn trailer(&mut self, input: &[u8]) {
        if self.mode == Mode::Trailer {
            if self.format == 0 {
                self.mode = Mode::Done;
                return;
            }
            let Some(v) = self.word(input) else { return };
            self.want = if self.format == 1 { v.swap_bytes() } else { v };
            self.mode = if self.check != self.want {
                Mode::BadCheck
            } else if self.format == 1 {
                Mode::Done
            } else {
                Mode::TrailerLen
            };
        }
        if self.mode == Mode::TrailerLen {
            let Some(v) = self.word(input) else { return };
            self.want_len = v;
            self.mode = if self.total as u32 != v { Mode::BadLen } else { Mode::Done };
        }
    }
}

// ---------------------------------------------------------------- deflate

struct Sink { hold: u64, n: u32, len: usize }

#[inline]
fn put(k: &mut Sink, pend: &mut [u8], v: u64, n: u32) {
    k.hold |= v << k.n;
    k.n += n;
    if k.n >= 32 {
        pend[k.len..k.len + 4].copy_from_slice(&(k.hold as u32).to_le_bytes());
        k.len += 4;
        k.hold >>= 32;
        k.n -= 32;
    }
}

fn align(k: &mut Sink, pend: &mut [u8]) {
    while k.n > 0 {
        pend[k.len] = k.hold as u8;
        k.len += 1;
        k.hold >>= 8;
        k.n = k.n.saturating_sub(8);
    }
    k.hold = 0;
}

struct Codes {
    codes: [u16; 288],
    bits: [u8; 288],
    len_code: [u16; 256],
    len_bits: [u8; 256],
    dist_rev: [u8; 512],
    dist_extra: [u8; 512],
}

fn codes() -> Box<Codes> {
    let mut t = Box::new(Codes { codes: [0; 288], bits: [0; 288], len_code: [0; 256], len_bits: [0; 256], dist_rev: [0; 512], dist_extra: [0; 512] });
    for v in 0..288u32 {
        let (code, n) = match v { 0..=143 => (48 + v, 8), 144..=255 => (256 + v, 9), 256..=279 => (v - 256, 7), _ => (v - 88, 8) };
        t.codes[v as usize] = reverse(code, n) as u16;
        t.bits[v as usize] = n as u8;
    }
    for sym in 257..286u32 {
        let (base, extra, n) = (length_of(sym, 0), length_extra(sym), t.bits[sym as usize] as u32);
        for j in 0..1usize << extra {
            let at = base + j - 3;
            if at < 256 {
                t.len_code[at] = (t.codes[sym as usize] as usize | j << n) as u16;
                t.len_bits[at] = (n + extra) as u8;
            }
        }
    }
    for code in 0..30u32 {
        let (lo, extra) = (distance_of(code, 0) - 1, distance_extra(code));
        for d in lo..lo + (1 << extra) {
            let at = if d >= 256 { 256 + d / 128 } else { d };
            if at < 512 {
                t.dist_rev[at] = reverse(code, 5) as u8;
                t.dist_extra[at] = extra as u8;
            }
        }
    }
    t
}

fn match_length(win: &[u8], a: usize, b: usize, max: usize) -> usize {
    let mut n = 4;
    while n + 8 <= max {
        let x = load8(win, a + n) ^ load8(win, b + n);
        if x != 0 { return n + (x.trailing_zeros() / 8) as usize; }
        n += 8;
    }
    while n < max && win[a + n] == win[b + n] { n += 1; }
    n
}

#[allow(clippy::too_many_arguments)]
fn compress(win: &[u8], head: &mut [u16; 32768], t: &Codes, pend: &mut [u8], k: &mut Sink, pos: &mut usize, end: usize, ahead: usize) {
    while end - *pos >= ahead && k.len < PEND {
        let p = *pos;
        if end - p >= 4 {
            let v = load4(win, p);
            let h = (u64::from(v).wrapping_mul(2654435761) >> 17) as usize & 32767;
            let c = head[h] as usize;
            head[h] = p as u16;
            if c < p && p - c <= 32768 && load4(win, c) == v {
                let n = match_length(win, c, p, (end - p).min(258));
                let d = p - c - 1;
                let at = if d >= 256 { 256 + (d >> 7) } else { d };
                put(k, pend, t.len_code[n - 3] as u64, t.len_bits[n - 3] as u32 & 31);
                let extra = t.dist_extra[at] as u32 & 15;
                let tail = d as u64 & ((1 << extra) - 1);
                put(k, pend, t.dist_rev[at] as u64 | tail << 5, 5 + extra);
                *pos = p + n;
                continue;
            }
        }
        let byte = win[p] as usize;
        put(k, pend, t.codes[byte] as u64, t.bits[byte] as u32 & 15);
        *pos = p + 1;
    }
}

pub struct Deflate {
    format: u8,
    pub used: usize,
    pub made: usize,
    sent: usize,
    check: u32,
    total: u32,
    state: u8,
    open: bool,
    dirty: bool,
    k: Sink,
    pos: usize,
    end: usize,
    win: Vec<u8>,
    head: Box<[u16; 32768]>,
    pend: Vec<u8>,
    t: Box<Codes>,
    table: Box<[[u32; 256]; 8]>,
}

impl Deflate {
    pub fn new(format: u8) -> Deflate {
        let mut s = Deflate {
            format, used: 0, made: 0, sent: 0, check: 0, total: 0, state: 0, open: false, dirty: true,
            k: Sink { hold: 0, n: 0, len: 0 }, pos: 0, end: 0, win: vec![0; WIN_CAP],
            head: vec![0u16; 32768].into_boxed_slice().try_into().unwrap(), pend: vec![0; PEND_CAP], t: codes(), table: crc_table(),
        };
        s.check = if format == 1 { 1 } else { 0 };
        s
    }

    pub fn reset(&mut self, format: u8) {
        self.format = format;
        self.used = 0;
        self.made = 0;
        self.sent = 0;
        self.check = if format == 1 { 1 } else { 0 };
        self.total = 0;
        self.state = 0;
        self.open = false;
        self.dirty = true;
        self.k = Sink { hold: 0, n: 0, len: 0 };
        self.pos = 0;
        self.end = 0;
        self.head.fill(0);
    }

    fn drain(&mut self, out: &mut [u8]) {
        let k = (self.k.len - self.sent).min(out.len() - self.made);
        out[self.made..self.made + k].copy_from_slice(&self.pend[self.sent..self.sent + k]);
        self.sent += k;
        self.made += k;
    }

    fn pump(&mut self, input: &[u8], out: &mut [u8], flushing: bool) -> u8 {
        loop {
            self.drain(out);
            if self.sent < self.k.len { return 1; }
            self.sent = 0;
            self.k.len = 0;
            if self.state == 2 { return 2; }
            if self.end == WIN && self.end - self.pos < AHEAD {
                self.win.copy_within(32768..self.end, 0);
                for h in self.head.iter_mut() { *h = h.saturating_sub(32768); }
                self.pos -= 32768;
                self.end -= 32768;
            }
            let take = (input.len() - self.used).min(WIN - self.end);
            self.win[self.end..self.end + take].copy_from_slice(&input[self.used..self.used + take]);
            self.end += take;
            self.used += take;
            if take > 0 { self.dirty = true; }
            let ahead = if flushing && self.used == input.len() { 1 } else { AHEAD };
            if !self.open && self.end - self.pos >= ahead {
                put(&mut self.k, &mut self.pend, 2, 3);
                self.open = true;
            }
            let before = self.pos;
            compress(&self.win, &mut self.head, &self.t, &mut self.pend, &mut self.k, &mut self.pos, self.end, ahead);
            if take == 0 && self.pos == before { return 2; }
        }
    }

    pub fn deflate(&mut self, input: &[u8], out: &mut [u8], flush: Flush) -> Status {
        self.used = 0;
        self.made = 0;
        if self.state == 0 {
            if self.format == 1 {
                self.pend[..2].copy_from_slice(&[120, 1]);
                self.k.len = 2;
            } else if self.format == 2 {
                self.pend[..10].copy_from_slice(&[31, 139, 8, 0, 0, 0, 0, 0, 4, 255]);
                self.k.len = 10;
            }
            self.state = 1;
        }
        let why = self.pump(input, out, flush != Flush::No);
        let taken = &input[..self.used];
        if self.format == 1 {
            self.check = adler32(self.check, taken);
        } else if self.format == 2 {
            self.check = crc32(&self.table, self.check, taken);
        }
        self.total = self.total.wrapping_add(self.used as u32);
        if why == 1 { return Status::OutputFull; }
        if flush == Flush::Finish && self.state != 2 {
            if self.open { put(&mut self.k, &mut self.pend, 0, 7); }
            put(&mut self.k, &mut self.pend, 3, 3);
            put(&mut self.k, &mut self.pend, 0, 7);
            align(&mut self.k, &mut self.pend);
            let at = self.k.len;
            if self.format == 1 {
                self.pend[at..at + 4].copy_from_slice(&self.check.to_be_bytes());
                self.k.len += 4;
            } else if self.format == 2 {
                self.pend[at..at + 4].copy_from_slice(&self.check.to_le_bytes());
                self.pend[at + 4..at + 8].copy_from_slice(&self.total.to_le_bytes());
                self.k.len += 8;
            }
            self.open = false;
            self.state = 2;
        } else if flush == Flush::Sync && self.state == 1 && self.dirty {
            if self.open { put(&mut self.k, &mut self.pend, 0, 7); }
            put(&mut self.k, &mut self.pend, 0, 3);
            align(&mut self.k, &mut self.pend);
            let at = self.k.len;
            self.pend[at..at + 4].copy_from_slice(&[0, 0, 255, 255]);
            self.k.len += 4;
            self.open = false;
            self.dirty = false;
        }
        self.drain(out);
        if self.sent < self.k.len { return Status::OutputFull; }
        if self.state == 2 { Status::Done } else { Status::NeedInput }
    }
}
