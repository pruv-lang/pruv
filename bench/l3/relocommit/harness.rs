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
    pub fn opt_text(s: Option<String>) -> Option<String> { s }
    pub fn texts(s: Vec<String>) -> Vec<String> { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
    pub fn opt_text(s: Option<String>) -> PruvOption<PruvOwned<u8>> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(PruvOwned::from_str(&v)) }
    }
    pub fn texts(s: Vec<String>) -> PruvOwned<PruvOwned<u8>> {
        let mut out = PruvOwned::with_capacity(s.len());
        for t in s { out.push(PruvOwned::from_str(&t)); }
        out
    }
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


trait Txt { fn txt(&self) -> String; }
impl Txt for String { fn txt(&self) -> String { self.clone() } }
#[cfg(llvm)]
impl Txt for crate::sol::pruv_owned::PruvOwned<u8> {
    fn txt(&self) -> String { String::from_utf8_lossy(self.as_slice()).into_owned() }
}
trait OptTxt { fn opt_txt(&self) -> Option<String>; }
impl OptTxt for Option<String> { fn opt_txt(&self) -> Option<String> { self.clone() } }
#[cfg(llvm)]
impl OptTxt for crate::sol::pruv_elements::PruvOption<crate::sol::pruv_owned::PruvOwned<u8>> {
    fn opt_txt(&self) -> Option<String> {
        match self { crate::sol::pruv_elements::PruvOption::None => None, crate::sol::pruv_elements::PruvOption::Some(v) => Some(v.txt()) }
    }
}
fn texts<T: Txt>(v: &[T]) -> Vec<String> { v.iter().map(|t| t.txt()).collect() }

// rs/llvm element enums are #[repr(i64)] without Copy: read the discriminant in place
macro_rules! disc_native { ($x:expr) => { $x as usize }; }
#[cfg(llvm)]
macro_rules! disc_abi { ($x:expr) => { unsafe { *(&$x as *const _ as *const i64) as usize } }; }
#[cfg(not(llvm))]
macro_rules! disc_abi { ($x:expr) => { $x as usize }; }


fn idxs(v: &[usize]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",") } }
fn optx(o: Option<String>) -> String { o.map_or("-".to_string(), |t| hex(&t)) }
fn b01(b: bool) -> &'static str { if b { "1" } else { "0" } }
// the archive picks: None is a conflict (the wire keeps `<conflict>:<kept idx>`)
fn picked(v: &Option<Vec<usize>>) -> String { match v { None => "1:_".into(), Some(k) => format!("0:{}", idxs(k)) } }

const ABANDON: [&str; 5] = ["locate-kept", "locate-needed", "rethrow-clean", "rollback-kept", "rename-rollback-failed"];
const THROWN: [&str; 4] = ["original", "repair-kept", "rollback-failed", "rollback-failed-repair-kept"];
const NOTICE: [&str; 7] = ["recovered", "recovered-renamed", "rollback-incomplete", "recover-locate", "recover-kept", "recover-rolled-back", "rolled-back"];

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            let wt = |p: &mut Words| rec::WtRec {
                source_root: $conv::text(s(p)), dir: $conv::text(s(p)), prep_root: $conv::opt_text(opt(p)), managed_dir: $conv::opt_text(opt(p)),
                removed: flag(p), kind: if num(p) == 0 { rec::WtKind::Worktree } else { rec::WtKind::Copy },
                session_ids: $conv::texts(rows(p, |p| s(p))), manifest_file: $conv::opt_text(opt(p)), backup_dir: $conv::opt_text(opt(p)),
                log_file: $conv::opt_text(opt(p)),
            };
            let mv = |p: &mut Words| rec::Move { from_dir: $conv::text(s(p)), to_dir: $conv::text(s(p)), on_disk: flag(p), conflict: flag(p) };
            let stage = |p: &mut Words| match num(p) {
                0 => $api::JobStage::Started, 1 => $api::JobStage::Renamed, 2 => $api::JobStage::Archive,
                3 => $api::JobStage::Linking, 4 => $api::JobStage::Links, _ => $api::JobStage::Db,
            };
            let action = |p: &mut Words| match num(p) {
                0 => $api::Recover::Finished, 1 => $api::Recover::Rollback, 2 => $api::Recover::RollbackRename,
                3 => $api::Recover::Locate, _ => $api::Recover::Keep,
            };
            match word(&mut p) {
                "I" => {
                    let (from, to) = (s(&mut p), s(&mut p));
                    let records = $conv::vec(rows(&mut p, |p| wt(p)));
                    run!(n, $api::inside_records(bb(&from), bb(&to), bb(&records)), |v| {
                        format!("{}|{}", idxs(v.records.as_slice()), hexlist(&texts(v.hold.as_slice())))
                    })
                }
                "W" => {
                    let (from, to) = (s(&mut p), s(&mut p));
                    let records = $conv::vec(rows(&mut p, |p| wt(p)));
                    let picked = $conv::vec(rows(&mut p, |p| num(p)));
                    run!(n, $api::map_worktrees(bb(&from), bb(&to), bb(&records), bb(&picked)), |v| {
                        v.as_slice().iter().map(|m| {
                            [hex(&m.source_root.txt()), hex(&m.dir.txt()), optx(m.prep_root.opt_txt()), optx(m.managed_dir.opt_txt()),
                                optx(m.manifest_file.opt_txt()), optx(m.backup_dir.opt_txt()), optx(m.log_file.opt_txt())].join("|")
                        }).collect::<Vec<_>>().join(";")
                    })
                }
                "C" => {
                    let (from, to) = (s(&mut p), s(&mut p));
                    let keys = rows(&mut p, |p| s(p));
                    run!(n, $api::settings_conflict(bb(&from), bb(&to), bb(&keys)), |v| b01(v).to_string())
                }
                "F" => {
                    let moves = $conv::vec(rows(&mut p, |p| mv(p)));
                    run!(n, $api::first_archives(bb(&moves)), |v| picked(&v))
                }
                "M" => {
                    let job_from = rows(&mut p, |p| s(p));
                    let again = $conv::vec(rows(&mut p, |p| mv(p)));
                    run!(n, $api::merge_archives(bb(&job_from), bb(&again)), |v| picked(&v))
                }
                "G" => {
                    let (from, to) = (s(&mut p), s(&mut p));
                    let records = $conv::vec(rows(&mut p, |p| wt(p)));
                    let picked = $conv::vec(rows(&mut p, |p| num(p)));
                    let unmanaged = $conv::vec(rows(&mut p, |p| rec::Unman { root: $conv::text(s(p)), path: $conv::text(s(p)) }));
                    run!(n, $api::repair_groups(bb(&from), bb(&to), bb(&records), bb(&picked), bb(&unmanaged)), |v| {
                        let repos: Vec<String> = v.repos.as_slice().iter().map(|r| {
                            format!("{}={}", hex(&r.source_root.txt()), hexlist(&texts(r.worktree_dirs.as_slice())))
                        }).collect();
                        format!("{}:{}", b01(v.repair_ran), lst(repos))
                    })
                }
                "O" => {
                    let out = s(&mut p);
                    run!(n, $api::repair_out(bb(&out)), |v| hex(&v.txt()))
                }
                "S" => {
                    let plan_ids = rows(&mut p, |p| s(p));
                    let records = $conv::vec(rows(&mut p, |p| wt(p)));
                    let picked = $conv::vec(rows(&mut p, |p| num(p)));
                    run!(n, $api::session_union(bb(&plan_ids), bb(&records), bb(&picked)), |v| hexlist(&texts(&v)))
                }
                "D" => {
                    let from = s(&mut p);
                    let folders = $conv::vec(rows(&mut p, |p| rec::FolderRow { path: $conv::opt_text(opt(p)) }));
                    run!(n, $api::folders_within(bb(&from), bb(&folders)), |v| idxs(v.as_slice()))
                }
                "K" => {
                    let (from, to) = (s(&mut p), s(&mut p));
                    let keys = rows(&mut p, |p| s(p));
                    run!(n, $api::rule_targets(bb(&from), bb(&to), bb(&keys)), |v| {
                        format!("{}:{}:{}", b01(v.changed), hexlist(&texts(v.keys.as_slice())), idxs(v.sources.as_slice()))
                    })
                }
                "V" => {
                    let st = stage(&mut p);
                    let (to_present, from_present) = (flag(&mut p), flag(&mut p));
                    run!(n, $api::needs_reverse(st, black_box(to_present), black_box(from_present)), |v| b01(v).to_string())
                }
                "Y" => {
                    let st = stage(&mut p);
                    let failures = num(&mut p);
                    let (to_present, from_present, reversed_ok) = (flag(&mut p), flag(&mut p), flag(&mut p));
                    run!(n, $api::abandon_rename(st, black_box(failures), black_box(to_present), black_box(from_present), black_box(reversed_ok)),
                        |v| ABANDON[v as usize].to_string())
                }
                "Z" => {
                    let failures = num(&mut p);
                    let repair_kept = flag(&mut p);
                    run!(n, $api::abandon_plain(black_box(failures), black_box(repair_kept)), |v| {
                        format!("{}:{}", b01(v.remove_job), THROWN[$disc!(v.thrown)])
                    })
                }
                "E" => {
                    let rename = flag(&mut p);
                    let a = action(&mut p);
                    run!(n, $api::recover_steps(black_box(rename), a), |v| format!("{}{}", b01(v.reverse_rename), b01(v.rollback)))
                }
                "Q" => {
                    let rename = flag(&mut p);
                    let a = action(&mut p);
                    let failures = num(&mut p);
                    let reversed_ok = flag(&mut p);
                    run!(n, $api::recover_notice(black_box(rename), a, black_box(failures), black_box(reversed_ok)), |v| {
                        format!("{}:{}", NOTICE[$disc!(v.notice)], b01(v.remove_job))
                    })
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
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
