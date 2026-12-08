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

fn b01(b: bool) -> &'static str { if b { "1" } else { "0" } }
fn numi(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn numu(p: &mut Words) -> u64 { word(p).parse().unwrap() }
fn list(v: &[String]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|t| hex(t)).collect::<Vec<_>>().join(",") } }

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

const LOSE: [&str; 5] = ["lose.unmerged", "lose.nested", "lose.ignored", "lose.untracked", "lose.tracked"];
const PROBLEM: [&str; 8] = ["problem.branch", "problem.detached", "problem.merging", "problem.dirty", "problem.overwrite", "problem.overwriteMore", "problem.unresolved", "mergeBlockedNothing"];
const GATE: [&str; 5] = ["ok", "err.noBase", "err.baseGone", "err.dirMissing", "err.headUnreadable"];

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            match word(&mut p) {
                "T" => {
                    let timed = flag(&mut p);
                    let (err, out) = (s(&mut p), s(&mut p));
                    run!(n, $api::git_reason(black_box(timed), bb(&err), bb(&out)), |v| hex(&v.txt()))
                }
                "S" => {
                    let out = s(&mut p);
                    run!(n, $api::status_entries(bb(&out)), |v| {
                        let r: Vec<String> = v.as_slice().iter().map(|e| format!("{}:{}", hex(&e.code.txt()), hex(&e.path.txt()))).collect();
                        if r.is_empty() { "_".to_string() } else { r.join(";") }
                    })
                }
                "U" => {
                    let merging = flag(&mut p);
                    let out = s(&mut p);
                    run!(n, { let e = $api::status_entries(bb(&out)); $api::unresolved(black_box(merging), bb(&e)) }, |v| b01(v).to_string())
                }
                "Z" => {
                    let out = s(&mut p);
                    run!(n, $api::split_z(bb(&out)), |v| list(&texts(v.as_slice())))
                }
                "Y" => {
                    let out = s(&mut p);
                    run!(n, $api::status_summary(bb(&out)), |v| list(&texts(v.as_slice())))
                }
                "L" => {
                    let inc = flag(&mut p);
                    let (names, dirty) = (s(&mut p), s(&mut p));
                    run!(n, $api::planned_paths(bb(&names), bb(&dirty), black_box(inc)), |v| list(&texts(v.as_slice())))
                }
                "O" => {
                    let outs = rows(&mut p, |p| s(p));
                    run!(n, $api::overwrite_risks(bb(&outs)), |v| list(&texts(v.as_slice())))
                }
                "A" => {
                    let code = numi(&mut p);
                    let out = s(&mut p);
                    run!(n, $api::ahead_behind(black_box(code), bb(&out)), |v| if v.ok { format!("1:{}:{}", v.ahead, v.behind) } else { "0:0:0".to_string() })
                }
                "R" => {
                    let merges = $conv::vec(rows(&mut p, |p| rec::Remote { has: flag(p), is_head: flag(p), anc: flag(p), count_ok: flag(p), count: numu(p), rev_anc: flag(p) }));
                    run!(n, $api::remote_lost(bb(&merges)), |v| if v.found { format!("1:{}:{}", v.count, v.at) } else { "0:0:0".to_string() })
                }
                "D" => {
                    let (has, base, eq) = (flag(&mut p), flag(&mut p), flag(&mut p));
                    let hits = $conv::vec(rows(&mut p, |p| rec::RemoteHit { has: flag(p), anc: flag(p) }));
                    run!(n, $api::auto_deletable(black_box(has), black_box(base), black_box(eq), bb(&hits)), |v| b01(v).to_string())
                }
                "N" => {
                    let (unmerged, cap) = (numu(&mut p), num(&mut p));
                    let entries = $conv::vec(rows(&mut p, |p| rec::CleanEntry { code: $conv::text(s(p)), path: $conv::text(s(p)), nested_git: flag(p), same: flag(p) }));
                    let links = rows(&mut p, |p| s(p));
                    run!(n, $api::clean_counts(bb(&entries), bb(&links), black_box(unmerged), black_box(cap)), |v| {
                        let names: Vec<String> = v.names.as_slice().iter().map(|r| format!("{}:{}", LOSE[$disc!(r.kind)], hex(&r.path.txt()))).collect();
                        format!("{}|{}|{}|{}|{}|{}|{}", v.unmerged, v.tracked, v.untracked, v.ignored, v.nested, v.lose, if names.is_empty() { "_".to_string() } else { names.join(";") })
                    })
                }
                "M" => {
                    let base = s(&mut p);
                    let (base_exists, dir_exists, head_ok, has_src) = (flag(&mut p), flag(&mut p), flag(&mut p), flag(&mut p));
                    let src = s(&mut p);
                    let (merging, dirty) = (flag(&mut p), flag(&mut p));
                    let risks = rows(&mut p, |p| s(p));
                    let (conflicted, lines, landed, ahead, subject_ok) = (flag(&mut p), num(&mut p), flag(&mut p), numu(&mut p), flag(&mut p));
                    let (subject, branch) = (s(&mut p), s(&mut p));
                    run!(n, {
                        let gate = $api::preview_gate(bb(&base), black_box(base_exists), black_box(dir_exists), black_box(head_ok));
                        let g = disc_gate!($api, gate);
                        if g != 0 { (g, None) } else { (0, Some($api::merge_problems(bb(&base), black_box(has_src), bb(&src), black_box(merging), black_box(dirty), bb(&risks), black_box(conflicted), black_box(lines), black_box(landed), black_box(ahead), black_box(subject_ok), bb(&subject), bb(&branch)))) }
                    }, |v| match v.1 {
                        None => format!("{}||", GATE[v.0]),
                        Some(ref m) => {
                            let probs: Vec<String> = m.problems.as_slice().iter().map(|r| {
                                let k = $disc!(r.problem);
                                if k == 4 || k == 5 { format!("{}:{}:{}", PROBLEM[k], hex(&r.files.txt()), r.more) } else { PROBLEM[k].to_string() }
                            }).collect();
                            format!("ok|{}|{}", if probs.is_empty() { "_".to_string() } else { probs.join(";") }, hex(&m.message.txt()))
                        }
                    })
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
#[cfg(not(llvm))]
macro_rules! disc_gate { ($api:ident, $g:expr) => { $g as usize }; }
#[cfg(llvm)]
macro_rules! disc_gate { ($api:ident, $g:expr) => { $g as usize }; }
lane!(hand_case, hand, crate::hand, native, disc_native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi, disc_abi);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi, disc_abi);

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
