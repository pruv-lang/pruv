//! One case of bench/flate in one process. Build with --cfg hand for the hand Rust,
//! --cfg zrs for zlib-rs (through flate2, for information), or neither for pkgs/flate.
//! Arguments: data directory, "inflate" or "deflate", case name, format 0..2.
use std::hint::black_box;
use std::time::Instant;

const PIECE: usize = 16384;
const ROOM: usize = 65536;

#[cfg(not(any(hand, zrs)))]
mod generated;
#[cfg(not(any(hand, zrs)))]
mod imp {
    use crate::generated as flate;
    pub struct Dec(flate::Inflate);
    pub struct Enc(flate::Deflate);
    impl Dec {
        pub fn new(format: u8) -> Dec { Dec(flate::inflate_new(format as i64, 1 << 40)) }
        pub fn reset(&mut self, format: u8) { flate::inflate_reset(&mut self.0, format as i64, 1 << 40) }
        /// (consumed, written, output was full)
        pub fn step(&mut self, input: &[u8], out: &mut [u8]) -> (usize, usize, bool) {
            let status = flate::inflate(&mut self.0, input, out);
            assert!(matches!(status, flate::Status::NeedInput | flate::Status::OutputFull | flate::Status::Done));
            (self.0.io.used as usize, self.0.io.made as usize, status == flate::Status::OutputFull)
        }
    }
    impl Enc {
        pub fn new(format: u8) -> Enc { Enc(flate::deflate_new(format as i64)) }
        pub fn reset(&mut self, format: u8) { flate::deflate_reset(&mut self.0, format as i64) }
        pub fn step(&mut self, input: &[u8], out: &mut [u8], flush: u8) -> (usize, usize, bool) {
            let flush = match flush { 0 => flate::Flush::No, 1 => flate::Flush::Sync, _ => flate::Flush::Finish };
            let status = flate::deflate(&mut self.0, input, out, flush);
            (self.0.io.used as usize, self.0.io.made as usize, status == flate::Status::OutputFull)
        }
    }
}

#[cfg(hand)]
mod hand;
#[cfg(hand)]
mod imp {
    use crate::hand as flate;
    pub struct Dec(flate::Inflate);
    pub struct Enc(flate::Deflate);
    impl Dec {
        pub fn new(format: u8) -> Dec { Dec(flate::Inflate::new(format, 1 << 40)) }
        pub fn reset(&mut self, format: u8) { self.0.reset(format, 1 << 40) }
        pub fn step(&mut self, input: &[u8], out: &mut [u8]) -> (usize, usize, bool) {
            let status = self.0.inflate(input, out);
            assert!(matches!(status, flate::Status::NeedInput | flate::Status::OutputFull | flate::Status::Done));
            (self.0.used, self.0.made, status == flate::Status::OutputFull)
        }
    }
    impl Enc {
        pub fn new(format: u8) -> Enc { Enc(flate::Deflate::new(format)) }
        pub fn reset(&mut self, format: u8) { self.0.reset(format) }
        pub fn step(&mut self, input: &[u8], out: &mut [u8], flush: u8) -> (usize, usize, bool) {
            let flush = match flush { 0 => flate::Flush::No, 1 => flate::Flush::Sync, _ => flate::Flush::Finish };
            let status = self.0.deflate(input, out, flush);
            (self.0.used, self.0.made, status == flate::Status::OutputFull)
        }
    }
}

#[cfg(zrs)]
mod imp {
    use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
    pub struct Dec(Decompress);
    pub struct Enc(Compress);
    fn wrap(format: u8) -> Decompress {
        match format { 0 => Decompress::new(false), 1 => Decompress::new(true), _ => Decompress::new_gzip(15) }
    }
    impl Dec {
        pub fn new(format: u8) -> Dec { Dec(wrap(format)) }
        pub fn reset(&mut self, format: u8) { if format == 2 { self.0 = wrap(2) } else { self.0.reset(format == 1) } }
        pub fn step(&mut self, input: &[u8], out: &mut [u8]) -> (usize, usize, bool) {
            let (i, o) = (self.0.total_in(), self.0.total_out());
            let status = self.0.decompress(input, out, FlushDecompress::None).unwrap();
            let made = (self.0.total_out() - o) as usize;
            ((self.0.total_in() - i) as usize, made, made == out.len() && status != Status::StreamEnd)
        }
    }
    impl Enc {
        pub fn new(format: u8) -> Enc {
            let level = Compression::new(1);
            Enc(match format { 0 => Compress::new(level, false), 1 => Compress::new(level, true), _ => Compress::new_gzip(level, 15) })
        }
        pub fn reset(&mut self, format: u8) { if format == 2 { *self = Enc::new(2) } else { self.0.reset() } }
        pub fn step(&mut self, input: &[u8], out: &mut [u8], flush: u8) -> (usize, usize, bool) {
            let (i, o) = (self.0.total_in(), self.0.total_out());
            let flush = match flush { 0 => FlushCompress::None, 1 => FlushCompress::Sync, _ => FlushCompress::Finish };
            let status = self.0.compress(input, out, flush).unwrap();
            let made = (self.0.total_out() - o) as usize;
            ((self.0.total_in() - i) as usize, made, made == out.len() && status != Status::StreamEnd)
        }
    }
}

/// Decodes `comp` cut at `ends` (message boundaries, or pieces of PIECE bytes).
fn decode(d: &mut imp::Dec, comp: &[u8], ends: &[usize], out: &mut [u8]) -> (usize, u64) {
    let (mut at, mut total, mut mix) = (0, 0, 0u64);
    for &end in ends {
        loop {
            let (used, made, full) = d.step(&comp[at..end], out);
            at += used;
            total += made;
            if made > 0 { mix = mix.wrapping_add(out[made - 1] as u64); }
            black_box(&out[..made]);
            if !full && at == end { break; }
            if !full && used == 0 && made == 0 { break; }
        }
    }
    (total, mix)
}

/// Compresses `plain` cut into `piece` bytes, each flushed with `mid`; the last with `last`.
fn encode(e: &mut imp::Enc, plain: &[u8], piece: usize, mid: u8, last: u8, out: &mut [u8]) -> usize {
    let (mut at, mut total) = (0, 0);
    while at < plain.len() {
        let end = plain.len().min(at + piece);
        let flush = if end == plain.len() { last } else { mid };
        loop {
            let (used, made, full) = e.step(&plain[at..end], out, flush);
            at += used;
            total += made;
            black_box(&out[..made]);
            if !full && at == end { break; }
        }
    }
    total
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (dir, op, case, format) = (&args[1], args[2].as_str(), &args[3], args[4].parse::<u8>().unwrap());
    let read = |name: String| std::fs::read(format!("{dir}/{name}")).unwrap();
    let plain = read(format!("{case}.plain"));
    let messages = case.starts_with("msg");
    let mut out = vec![0u8; ROOM];
    let mut runs = 0u32;
    let mut size = 0;
    let start;
    if op == "inflate" {
        let comp = read(format!("{case}.{format}.comp"));
        let ends: Vec<usize> = if messages {
            read(format!("{case}.{format}.ends")).chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as usize).collect()
        } else {
            (1..=comp.len().div_ceil(PIECE)).map(|i| comp.len().min(i * PIECE)).collect()
        };
        let mut d = imp::Dec::new(format);
        start = Instant::now();
        while runs < 3 || start.elapsed().as_millis() < 250 {
            d.reset(format);
            let (total, mix) = decode(&mut d, &comp, &ends, &mut out);
            assert_eq!(total, plain.len());
            black_box(mix);
            runs += 1;
        }
    } else {
        let mut e = imp::Enc::new(format);
        let (piece, mid, last) = if messages { (1024, 1, 1) } else { (PIECE, 0, 2) };
        start = Instant::now();
        while runs < 3 || start.elapsed().as_millis() < 250 {
            e.reset(format);
            size = encode(&mut e, &plain, piece, mid, last, &mut out);
            runs += 1;
        }
    }
    let ns = start.elapsed().as_nanos() as f64 / runs as f64;
    println!("{ns} {} {size}", plain.len());
}
