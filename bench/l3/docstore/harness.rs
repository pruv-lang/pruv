#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn bb<T: ?Sized>(x: &T) -> &T { black_box(x) }

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

mod native {
    pub fn text(s: String) -> String { s }
    pub fn texts(s: Vec<String>) -> Vec<String> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::pruv_owned::{PruvOwned, PruvElement};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
    pub fn texts(s: Vec<String>) -> PruvOwned<PruvOwned<u8>> {
        let mut out = PruvOwned::with_capacity(s.len());
        for t in s { out.push(PruvOwned::from_str(&t)); }
        out
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
}
#[cfg(not(llvm))]
use native as abi;


trait Txt { fn txt(&self) -> String; }
impl Txt for String { fn txt(&self) -> String { self.clone() } }
#[cfg(llvm)]
impl Txt for crate::sol::pruv_owned::PruvOwned<u8> {
    fn txt(&self) -> String { String::from_utf8_lossy(self.as_slice()).into_owned() }
}
fn texts<T: Txt>(v: &[T]) -> Vec<String> { v.iter().map(|t| t.txt()).collect() }

// rs/llvm element enums are #[repr(i64)] without Copy: read the discriminant in place
macro_rules! disc_native { ($x:expr) => { $x as usize }; }
#[cfg(llvm)]
macro_rules! disc_abi { ($x:expr) => { unsafe { *(&$x as *const _ as *const i64) as usize } }; }
#[cfg(not(llvm))]
macro_rules! disc_abi { ($x:expr) => { $x as usize }; }


fn idxs(v: &[usize]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") } }
fn b01(b: bool) -> &'static str { if b { "1" } else { "0" } }


fn numi(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn numu(p: &mut Words) -> u64 { word(p).parse().unwrap() }
fn bits(p: &mut Words) -> f64 { f64::from_bits(u64::from_str_radix(word(p), 16).unwrap()) }
fn list(v: &[String]) -> String { if v.is_empty() { "_".into() } else { v.join(",") } }
const KIND: [&str; 4] = ["p", "l", "b", "i"];

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! drafts {
    ($d:expr, $disc:ident) => {{
        let rows: Vec<String> = $d.as_slice().iter().map(|d| format!("{}:{}:{}:{}", KIND[$disc!(d.kind)], d.from, d.to, hex(&d.text.txt()))).collect();
        if rows.is_empty() { "_".to_string() } else { rows.join(";") }
    }};
}

// the query cell: hits, then the scores (rs/rust only: f64 record entries have no C ABI, LG-26; the rs/llvm lane prints `-`)
macro_rules! q_native {
    ($n:expr, $api:ident, $rec:path, $avg:expr, $idx:expr, $query:expr, $idfs:expr) => {{
        use $rec as rec2;
        run!($n, {
            let hits = $api::query_hits(bb(&$idx.terms), bb(&$query));
            let idf: Vec<rec2::IdfHit> = hits.iter().zip($idfs.iter()).map(|(h, f)| rec2::IdfHit { slot: h.slot, idf: *f }).collect();
            let sc = $api::score_index($avg, bb(&$idx.lens), bb(&$idx.terms), bb(&idf));
            let dfs: Vec<String> = hits.iter().map(|h| h.df.to_string()).collect();
            let scored: Vec<String> = sc.iter().map(|s| format!("{}={:016x}", s.cell, s.score.to_bits())).collect();
            (dfs, hits.len() == $idfs.len(), scored)
        }, |v| format!("{}|{}", list(&v.0), if v.1 { list(&v.2) } else { "MISMATCH".to_string() }))
    }};
}
macro_rules! q_none {
    ($n:expr, $api:ident, $rec:path, $avg:expr, $idx:expr, $query:expr, $idfs:expr) => {{
        run!($n, {
            let hits = $api::query_hits(bb(&$idx.terms), bb(&$query));
            hits.as_slice().iter().map(|h| h.df.to_string()).collect::<Vec<String>>()
        }, |v| format!("{}|-", list(&v)))
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident, $q:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            match word(&mut p) {
                "R" => {
                    let chunks = $conv::vec(rows(&mut p, |p| rec::ChunkIn { text: $conv::text(s(p)), has_ocr: flag(p) }));
                    run!(n, $api::chunk_rows(bb(&chunks)), |v| {
                        let r: Vec<String> = v.as_slice().iter().map(|r| format!("{},{},{},{},{}", r.n, r.chars, r.o, r.b, b01(r.ocr))).collect();
                        if r.is_empty() { "_".to_string() } else { r.join(";") }
                    })
                }
                "P" => {
                    let (from, to) = (num(&mut p), num(&mut p));
                    let table = $conv::vec(rows(&mut p, |p| rec::ChunkRow { n: num(p), chars: num(p), o: num(p), b: num(p), ocr: flag(p) }));
                    run!(n, $api::read_span(bb(&table), black_box(from), black_box(to)), |v| {
                        format!("{}:{}:{}:{}", v.first, v.start, v.end, idxs(v.rows.as_slice()))
                    })
                }
                "E" => {
                    let sep = num(&mut p) as u8;
                    let path = s(&mut p);
                    let roots = rows(&mut p, |p| s(p));
                    run!(n, $api::root_ended(bb(&path), bb(&roots), black_box(sep)), |v| b01(v).to_string())
                }
                "D" => {
                    let sep = num(&mut p) as u8;
                    let root = s(&mut p);
                    let tables = rows(&mut p, |p| s(p));
                    let indexes = rows(&mut p, |p| s(p));
                    run!(n, ($api::drop_caches(bb(&tables), bb(&root), black_box(sep)), $api::drop_caches(bb(&indexes), bb(&root), black_box(sep))), |v| {
                        format!("{}|{}", idxs(v.0.as_slice()), idxs(v.1.as_slice()))
                    })
                }
                "V" => {
                    let now = numi(&mut p);
                    let limit = numu(&mut p);
                    let entries = $conv::vec(rows(&mut p, |p| rec::Entry { name: $conv::text(s(p)), is_dir: flag(p), mtime: numi(p), has_meta: flag(p), bytes: numu(p) }));
                    let pinned = rows(&mut p, |p| s(p));
                    let keep = s(&mut p);
                    run!(n, $api::evict_plan(bb(&entries), black_box(now), black_box(limit), bb(&pinned), bb(&keep)), |v| {
                        let stale: Vec<usize> = v.acts.as_slice().iter().enumerate().filter(|(_, a)| $disc!(a.act) == 1).map(|(i, _)| i).collect();
                        format!("{}|{}", idxs(&stale), idxs(v.remove.as_slice()))
                    })
                }
                "G" => {
                    let kind = if num(&mut p) == 0 { $api::LocKind::Lines } else { $api::LocKind::Block };
                    let max = num(&mut p);
                    let items = $conv::vec(rows(&mut p, |p| rec::Item { n: num(p), text: $conv::text(s(p)) }));
                    run!(n, $api::group_numbered(bb(&items), black_box(max), kind), |v| drafts!(v, $disc))
                }
                "C" => {
                    let (page, max) = (num(&mut p), num(&mut p));
                    let text = s(&mut p);
                    run!(n, $api::chunk_page(black_box(page), bb(&text), black_box(max)), |v| drafts!(v, $disc))
                }
                "J" => {
                    let max = num(&mut p);
                    let text = s(&mut p);
                    run!(n, $api::chunk_image(bb(&text), black_box(max)), |v| drafts!(v, $disc))
                }
                "B" => {
                    let docs = $conv::vec(rows(&mut p, |p| rec::Doc { tokens: $conv::texts(rows(p, |p| s(p))) }));
                    run!(n, $api::build_index(bb(&docs)), |v| {
                        let terms: Vec<String> = v.terms.as_slice().iter().map(|t| {
                            let posts: Vec<String> = t.list.as_slice().iter().map(|q| format!("{}.{}", q.cell, q.tf)).collect();
                            format!("{}={}", hex(&t.token.txt()), posts.join(","))
                        }).collect();
                        format!("{}|{}|{:016x}|{}|{}", v.count, v.total, $api::average(v.total, v.count).to_bits(), idxs(v.lens.as_slice()), if terms.is_empty() { "_".to_string() } else { terms.join(";") })
                    })
                }
                "Q" => {
                    let docs = $conv::vec(rows(&mut p, |p| rec::Doc { tokens: $conv::texts(rows(p, |p| s(p))) }));
                    let query = rows(&mut p, |p| s(p));
                    let idfs: Vec<f64> = rows(&mut p, |p| bits(p));
                    let _ = &idfs;
                    let idx = $api::build_index(&docs);
                    let avg = $api::average(idx.total, idx.count);
                    $q!(n, $api, $record, avg, idx, query, idfs)
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native, disc_native, q_native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi, disc_abi, q_native);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi, disc_abi, q_none);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let f = if args[1] == "hand" { hand_case } else { sol_case };
        let (answer, time, allocs, peak) = f(&line, n);
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
