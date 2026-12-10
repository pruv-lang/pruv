#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{Image, Media};

// hand and rs/rust return String from safe_name; rs/llvm returns PruvText. Every other entry has the same Rust
// signature on all lanes (Head binds as plain Option<String> fields on rs/llvm too).
#[cfg(not(lane_llvm))]
mod ty {
    pub type Text = String;
    pub fn text_str(p: &Text) -> &str { p }
}
#[cfg(lane_llvm)]
mod ty {
    pub type Text = super::sol::pruv_owned::PruvText;
    pub fn text_str(p: &Text) -> &str { p.as_str() }
}
use ty::*;

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> u64 { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() { "0" => false, "1" => true, other => panic!("invalid flag {other}") }
    }
    fn bytes(&mut self) -> Vec<u8> {
        let word = self.token();
        if word == "-" { return Vec::new(); }
        assert_eq!(word.len() % 2, 0);
        (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()
    }
    fn text(&mut self) -> String { String::from_utf8(self.bytes()).unwrap() }
    fn opt_int(&mut self) -> Option<i64> {
        let word = self.token();
        if word == "~" { None } else { Some(word.parse().unwrap()) }
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: &Option<String>) -> String { match text { Some(s) => hex(s.as_bytes()), None => "~".to_string() } }

fn media_name(m: Media) -> &'static str {
    match m { Media::Image => "image", Media::Audio => "audio", Media::Video => "video", Media::Pdf => "pdf", Media::Document => "document", Media::Nothing => "null" }
}

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let out = match op.as_str() {
        "I" => match sol::image_type(&t_.bytes()) {
            Some(Image::Png) => "image/png", Some(Image::Jpeg) => "image/jpeg", Some(Image::Webp) => "image/webp",
            Some(Image::Gif) => "image/gif", None => "-",
        }.to_string(),
        "F" => {
            let b = t_.bytes();
            sol::mpeg_frame(&b, t_.number() as usize).to_string()
        }
        "A" => (sol::audio_header(&t_.bytes()) as u8).to_string(),
        "H" => {
            let b = t_.bytes();
            let total = t_.number();
            let audio = t_.flag();
            media_name(sol::header_media(&b, total, audio, t_.flag())).to_string()
        }
        "N" => hex(text_str(&sol::safe_name(&t_.text())).as_bytes()),
        "C" => (sol::copy_name(&t_.text()) as u8).to_string(),
        "M" => (sol::memory_file_name(&t_.text()) as u8).to_string(),
        "D" => {
            let head = sol::memory_head(&t_.text());
            format!("{}|{}", opt_hex(&head.kind), opt_hex(&head.description))
        }
        "U" => {
            let b = t_.bytes();
            sol::complete_utf8_end(&b, t_.number() as usize).to_string()
        }
        "R" => {
            let file = t_.bytes();
            let size = t_.number();
            let (offset, max) = (t_.opt_int(), t_.opt_int());
            match sol::chunk_window(offset, max, size) {
                None => "too-large".to_string(),
                Some(w) => {
                    let start = w.start as usize;
                    let window = &file[start..start + w.length];
                    match sol::chunk_plan(window, w.start, size) {
                        None => "not-text".to_string(),
                        Some(cut) => format!("{}|{}|{}", hex(&window[cut.from..cut.to]), cut.next, cut.more as u8),
                    }
                }
            }
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t_.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); self.0 >> 33 }
    fn byte(&mut self) -> u8 { self.next() as u8 }
}

// A 64-byte head of kind k (k % 12): the mixed head population of header_media M and audio_header M.
fn small_head(r: &mut Lcg, k: usize) -> Vec<u8> {
    let mut h: Vec<u8> = (0..64).map(|_| r.byte()).collect();
    let put = |h: &mut Vec<u8>, at: usize, s: &[u8]| h[at..at + s.len()].copy_from_slice(s);
    match k % 13 {
        0 => put(&mut h, 0, &[137, 80, 78, 71, 13, 10, 26, 10]),
        1 => put(&mut h, 0, b"GIF89a"),
        2 => { put(&mut h, 0, &[0, 0, 0, 40]); put(&mut h, 4, b"ftypisom"); put(&mut h, 16, b"mp41avc1iso2heic"); }
        3 => { put(&mut h, 0, &[0, 0, 0, 0]); put(&mut h, 4, b"moov"); }
        4 => put(&mut h, 0, &[0x1a, 0x45, 0xdf, 0xa3]),
        5 => { put(&mut h, 0, b"RIFF"); put(&mut h, 8, b"AVI "); }
        6 => { // MPEG-1 layer III 128 kbps 44.1 kHz: frame 417 bytes, past the head (counts as a pair).
            put(&mut h, 0, &[0xff, 0xfb, 0x90, 0x00]);
        }
        7 => { // Ogg BOS page with a Vorbis packet.
            put(&mut h, 0, b"OggS\x00\x02"); h[26] = 1; h[27] = 30; put(&mut h, 28, b"\x01vorbis");
        }
        8 => { for c in h.iter_mut() { *c = b'a' + *c % 26; } put(&mut h, 40, b"%PDF-"); }
        9 => { for c in h.iter_mut() { *c = b'a' + *c % 26; } put(&mut h, 0, b"  <?xml?>"); put(&mut h, 50, b"<SVG"); }
        10 => { for c in h.iter_mut() { *c = b' ' + *c % 90; } }
        11 => { put(&mut h, 0, b"BM"); put(&mut h, 14, &[40, 0, 0, 0]); }
        _ => put(&mut h, 0, b"PK\x03\x04"),
    }
    h
}

fn audio_head(r: &mut Lcg, k: usize) -> Vec<u8> {
    let mut h: Vec<u8> = (0..64).map(|_| r.byte()).collect();
    match k % 4 {
        0 => { // two Ogg BOS pages: Opus then Vorbis.
            h[..6].copy_from_slice(b"OggS\x00\x02"); h[26] = 1; h[27] = 9; h[28..36].copy_from_slice(b"OpusHead");
            h[37..43].copy_from_slice(b"OggS\x00\x02"); h[63] = 0;
        }
        1 => { // MPEG-2 layer III 32 kbps 22.05 kHz: 104-byte frames... second frame header past 64 bytes.
            h[..4].copy_from_slice(&[0xff, 0xf3, 0x40, 0x00]);
        }
        2 => { // MPEG-2.5 layer III 8 kbps 8 kHz: frame 144 * 8000 / 8000 = 144 -> past the head; use 11.025 kHz pair.
            h[..4].copy_from_slice(&[0xff, 0xe3, 0x10, 0x00]);
        }
        _ => { // ADTS frame of 20 bytes followed by a second sync word.
            h[..7].copy_from_slice(&[0xff, 0xf1, 0x50, 0x80, 0x02, 0x9f, 0xfc]);
            h[20] = 0xff; h[21] = 0xf1;
        }
    }
    h
}

fn name_of(r: &mut Lcg, k: usize) -> String {
    let mut s = String::new();
    if k % 4 == 3 {
        while s.len() < 240 { s.push(['가', '나', '한', '글'][(r.next() % 4) as usize]); }
        s.push_str(".png");
        return s;
    }
    while s.len() < 60 {
        let c = r.next() % 40;
        s.push(match c { 0 => ':', 1 => '한', 2 => ' ', 3 => '?', _ => (b'a' + (c % 26) as u8) as char });
    }
    s.push_str(if k % 4 == 1 { ".. " } else { ".txt" });
    s
}

fn memory_text(r: &mut Lcg, k: usize) -> String {
    let mut s = String::with_capacity(2100);
    s.push_str(if k % 3 == 0 { "\u{feff}---\r\n" } else { "---\n" });
    s.push_str("name: memory-file\n");
    s.push_str(&format!("description: \"{} 기억 설명 {}\"\n", "x".repeat(40 + k % 50), k));
    s.push_str("metadata:\n  type: feedback\n");
    while s.len() < 1900 {
        write!(s, "  key{}: value {} 한글 텍스트\n", r.next() % 1000, r.next() % 100000).unwrap();
    }
    s.push_str("---\nbody\n");
    s
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    let mut r = Lcg(7);
    let heads: Vec<Vec<u8>> = (0..1024).map(|k| small_head(&mut r, k)).collect();
    cell("header_media M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let h = &heads[i % 1024];
            sum += black_box(sol::header_media(black_box(h), 1 << 20, i % 7 == 0, i % 4 == 0)) as usize;
        }
        sum
    });
    // L: 64 KB heads that reach the PDF and SVG scans (text, '<' first, '<svg' late or missing).
    let big: Vec<Vec<u8>> = (0..16usize).map(|k| {
        let mut h: Vec<u8> = (0..65536).map(|i| b"abc def <x> \n"[(i * 7 + k) % 13]).collect();
        h[0] = b' '; h[1] = b'<';
        if k % 2 == 0 { h[65530..65534].copy_from_slice(b"<sVg"); }
        h
    }).collect();
    cell("header_media L", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize { sum += black_box(sol::header_media(black_box(&big[i % 16]), 65536, false, false)) as usize; }
        sum
    });
    let audio: Vec<Vec<u8>> = (0..1024).map(|k| audio_head(&mut r, k)).collect();
    cell("audio_header M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(sol::audio_header(black_box(&audio[i % 1024]))) as usize; }
        sum
    });
    let names: Vec<String> = (0..1024).map(|k| name_of(&mut r, k)).collect();
    cell("safe_name M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += text_str(&black_box(sol::safe_name(black_box(&names[i % 1024])))).len(); }
        sum
    });
    let texts: Vec<String> = (0..64).map(|k| memory_text(&mut r, k)).collect();
    cell("memory_head M", rounds, || {
        let mut sum = 0usize;
        for i in 0..200_000usize {
            let head = black_box(sol::memory_head(black_box(&texts[i % 64])));
            sum += head.kind.map_or(0, |s| s.len()) + head.description.map_or(0, |s| s.len());
        }
        sum
    });
    // chunk_plan M: window + cut + UTF-8 check of 256-byte windows over a 64 KB rule file.
    let mut file = String::with_capacity(70000);
    while file.len() < 65536 { write!(file, "- 규칙 {} : keep answers short 😀\n", r.next() % 1000).unwrap(); }
    let file = file.into_bytes();
    let size = file.len() as u64;
    cell("chunk_plan M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let w = sol::chunk_window(Some(((i * 131) % 65000) as i64), Some(256), size).unwrap();
            let start = w.start as usize;
            match black_box(sol::chunk_plan(black_box(&file[start..start + w.length]), w.start, size)) {
                Some(cut) => sum += cut.to - cut.from,
                None => sum += 1,
            }
        }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
