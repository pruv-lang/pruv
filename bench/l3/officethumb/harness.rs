#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{Method, Thumb};

fn unhex(word: &str) -> Vec<u8> {
    if word == "-" { return Vec::new(); }
    assert_eq!(word.len() % 2, 0);
    (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()
}
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes { write!(out, "{b:02x}").unwrap(); }
    out
}

// The host side of officeThumbnail in Lair's order: every read and inflate is recorded in `trace`.
struct Host<'a> { file: &'a [u8], inflated: Vec<(u64, u64, &'a str)>, trace: Vec<String> }

impl Host<'_> {
    // readAt (:26-35): exactly `length` bytes or None.
    fn read(&mut self, position: u64, length: u64) -> Option<Vec<u8>> {
        self.trace.push(format!("r:{position}:{length}"));
        let end = position.checked_add(length)?;
        if end > self.file.len() as u64 { return None; }
        Some(self.file[position as usize..end as usize].to_vec())
    }

    fn thumbnail(&mut self, size: u64) -> Option<Vec<u8>> {
        let window = sol::tail_span(size)?;
        let tail = self.read(window.offset, window.size)?;
        let eocd = sol::find_eocd(&tail)?;
        let span = sol::directory_span(&tail, eocd, size)?;
        let directory = self.read(span.offset, span.size)?;
        for want in [Thumb::Jpeg, Thumb::Png] {
            let Some(entry) = sol::find_entry(&directory, want) else { continue };
            if !sol::entry_ok(entry, size) { continue; }
            let Some(local) = self.read(entry.offset, 30) else { continue };
            let Some(start) = sol::data_start(&local, entry, size) else { continue };
            let Some(data) = self.read(start, entry.compressed) else { continue };
            let plain = if entry.method == Method::Stored {
                data
            } else {
                let length = data.len() as u64;
                self.trace.push(format!("i:{start}:{length}"));
                match self.inflated.iter().find(|row| row.0 == start && row.1 == length) {
                    Some(&(_, _, "E")) => continue,
                    Some(row) => unhex(row.2),
                    None => { self.trace.push("missing-inflate".to_string()); continue }
                }
            };
            if sol::thumb_ok(want, entry, &plain) { return Some(plain); }
        }
        None
    }
}

// line: size filehex inflate-log
fn case(line: &str) -> String {
    let mut words = line.split_whitespace();
    let size: u64 = words.next().unwrap().parse().unwrap();
    let file = unhex(words.next().unwrap());
    let log = words.next().unwrap();
    assert!(words.next().is_none());
    let inflated = if log == "-" { Vec::new() } else {
        log.split(';').map(|row| {
            let mut f = row.split(',');
            (f.next().unwrap().parse().unwrap(), f.next().unwrap().parse().unwrap(), f.next().unwrap())
        }).collect()
    };
    let mut host = Host { file: &file, inflated, trace: Vec::new() };
    let out = host.thumbnail(size).map_or("-".to_string(), |b| hex(&b));
    let trace = if host.trace.is_empty() { "-".to_string() } else { host.trace.join(";") };
    format!("{out}\t{trace}")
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

fn central(out: &mut Vec<u8>, name: &[u8], offset: u32) {
    let at = out.len();
    out.resize(at + 46, 0);
    out[at..at + 4].copy_from_slice(&[0x50, 0x4b, 1, 2]);
    out[at + 10] = 8;
    out[at + 20..at + 24].copy_from_slice(&1000u32.to_le_bytes());
    out[at + 24..at + 28].copy_from_slice(&2000u32.to_le_bytes());
    out[at + 28..at + 30].copy_from_slice(&(name.len() as u16).to_le_bytes());
    out[at + 42..at + 46].copy_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(name);
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    let mut r = Lcg(7);
    // find_eocd L: 65557-byte tails without a record, the whole backwards scan.
    let tails: Vec<Vec<u8>> = (0..16).map(|_| (0..65557).map(|_| r.byte() | 0x80).collect()).collect();
    cell("find_eocd L", rounds, || {
        let mut sum = 0usize;
        for i in 0..1000usize { sum += black_box(sol::find_eocd(black_box(&tails[i % 16]))).map_or(1, |at| at + 2); }
        sum
    });
    // find_entry M: about 1 MiB of directory, 10000 entries, the thumbnail last.
    let mut directory = Vec::with_capacity(1 << 20);
    for k in 0..9999u32 { central(&mut directory, format!("word/media/image{k:05}-{:030}.png", r.next()).as_bytes(), k); }
    central(&mut directory, b"docProps/thumbnail.jpeg", 77);
    assert!(directory.len() <= 1 << 20);
    cell("find_entry M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..200usize {
            sum += black_box(sol::find_entry(black_box(&directory), Thumb::Jpeg)).map_or(0, |e| e.offset as usize);
        }
        sum
    });
    // span_start tiny: the end record's directory bounds and one local header.
    let mut tail = vec![0u8; 22];
    tail[..4].copy_from_slice(&[0x50, 0x4b, 5, 6]);
    tail[10] = 3;
    tail[12..16].copy_from_slice(&200u32.to_le_bytes());
    tail[16..20].copy_from_slice(&5000u32.to_le_bytes());
    let mut local = vec![0u8; 30];
    local[..4].copy_from_slice(&[0x50, 0x4b, 3, 4]);
    local[26] = 23;
    let entry = sol::find_entry(&directory, Thumb::Jpeg).unwrap();
    cell("span_start tiny", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000u64 {
            sum += black_box(sol::directory_span(black_box(&tail), 0, 6000 + i % 7)).map_or(0, |s| s.size as usize);
            sum += black_box(sol::data_start(black_box(&local), black_box(entry), 6000 + i % 7)).map_or(1, |s| s as usize);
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
