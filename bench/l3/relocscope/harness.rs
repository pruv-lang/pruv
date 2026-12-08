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
fn opt(p: &mut Words) -> Option<String> {
    let token = word(p);
    token.strip_prefix('x').map(unhex)
}
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn optu(p: &mut Words) -> Option<usize> {
    let token = word(p);
    if token == "-" { None } else { Some(token.parse().unwrap()) }
}
fn lst(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(",") } }
fn hexlist(v: &[String]) -> String { lst(v.iter().map(|t| hex(t)).collect()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement, PruvText}};
    pub fn text(s: String) -> PruvText { PruvOwned::from_str(&s) }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
}
#[cfg(not(llvm))]
use native as abi;

// rs/llvm element enums are #[repr(i64)] without Copy: read the discriminant in place
macro_rules! disc_native { ($x:expr) => { $x as usize }; }
#[cfg(llvm)]
macro_rules! disc_abi { ($x:expr) => { unsafe { *(&$x as *const _ as *const i64) as usize } }; }
#[cfg(not(llvm))]
macro_rules! disc_abi { ($x:expr) => { $x as usize }; }

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            match word(&mut p) {
                "V" => {
                    let (pid, from, given, real, canonical) = (s(&mut p), s(&mut p), s(&mut p), s(&mut p), s(&mut p));
                    let projects = $conv::vec(rows(&mut p, |p| rec::Proj { id: $conv::text(s(p)), path: $conv::text(s(p)) }));
                    run!(n, $api::target_verdict(bb(&pid), bb(&from), bb(&given), bb(&real), bb(&canonical), bb(&projects)), |v| match v {
                        None => "-", Some($api::TargetBad::Linked) => "L", Some($api::TargetBad::Same) => "S",
                        Some($api::TargetBad::OtherProject) => "O", Some($api::TargetBad::Nested) => "N",
                    }.to_string())
                }
                "C" => {
                    let from = s(&mut p);
                    let paths = rows(&mut p, |p| s(p));
                    run!(n, $api::count_within(bb(&from), bb(&paths)), |v| v.to_string())
                }
                "S" => {
                    let (pid, from, to) = (s(&mut p), s(&mut p), s(&mut p));
                    let sessions = $conv::vec(rows(&mut p, |p| rec::Sess {
                        id: $conv::text(s(p)), project_id: $conv::text(s(p)), project_path: $conv::text(s(p)), worktree: $conv::option(optu(p)),
                    }));
                    let roots = $conv::vec(rows(&mut p, |p| rec::WriteRoot { owner: num(p), root: $conv::text(s(p)) }));
                    let worktrees = $conv::vec(rows(&mut p, |p| rec::Wt {
                        id: $conv::text(s(p)), source_root: $conv::text(s(p)), dir: $conv::text(s(p)),
                        prep_root: $conv::option(opt(p).map(|t| $conv::text(t))), managed_dir: $conv::option(opt(p).map(|t| $conv::text(t))),
                        removed: flag(p), kind: if num(p) == 0 { rec::WtKind::Worktree } else { rec::WtKind::Copy },
                    }));
                    let names = session_ids(line);
                    let wnames = wt_ids(line);
                    run!(n, $api::relocate_scope(bb(&pid), bb(&from), bb(&to), bb(&sessions), bb(&roots), bb(&worktrees)), |v| {
                        let pick = |ix: &[usize], names: &Vec<String>| lst(ix.iter().map(|&i| names[i].clone()).collect());
                        format!("{}|{}|{}|{}|{}", pick(v.session_ids.as_slice(), &names), v.rewritten, v.delegations,
                            pick(v.inside.as_slice(), &wnames), pick(v.git_roots.as_slice(), &wnames))
                    })
                }
                "I" => {
                    let (from, to) = (s(&mut p), s(&mut p));
                    let inner = rows(&mut p, |p| s(p));
                    let stored = rows(&mut p, |p| s(p));
                    run!(n, ($api::inside_paths(bb(&from), bb(&to), bb(&inner)), $api::mapped_folders(bb(&from), bb(&to), bb(&stored))),
                        |v| format!("{}|{}", hexlist(&v.0), hexlist(&v.1)))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi);

/// The text ids of an `S` line in row order (the answer prints ids, the entries return row indices).
fn session_ids(line: &str) -> Vec<String> {
    let mut p = line.split_whitespace();
    for _ in 0..4 { p.next(); }
    (0..num(&mut p)).map(|_| { let id = s(&mut p); for _ in 0..3 { p.next(); } id }).collect()
}
fn wt_ids(line: &str) -> Vec<String> {
    let mut p = line.split_whitespace();
    for _ in 0..4 { p.next(); }
    for _ in 0..num(&mut p) { for _ in 0..4 { p.next(); } }
    for _ in 0..num(&mut p) { p.next(); p.next(); }
    (0..num(&mut p)).map(|_| { let id = s(&mut p); for _ in 0..6 { p.next(); } id }).collect()
}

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
