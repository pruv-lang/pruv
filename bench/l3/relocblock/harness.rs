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
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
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

const CODES: [&str; 15] = ["no-workspace", "restart-pending", "running", "terminal", "delegation", "apply", "restore", "worktree-busy",
    "schedule-precheck", "pr-create", "foreign-owner", "coedit-unsaved", "old-alive-worktrees", "source-read", "github-read"];
const RECOVER: [&str; 5] = ["finished", "rollback", "rollback-rename", "locate", "keep"];
const STAGES: [&str; 6] = ["started", "renamed", "archive", "linking", "links", "db"];
const ARCH: [&str; 3] = ["skip", "occupied", "rename"];

fn db_hand(o: &Option<String>) -> Option<&str> { o.as_deref() }
fn db_sol(o: &Option<String>) -> &Option<String> { o }

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident, $db:path) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            let busy = |p: &mut Words| match word(p) {
                "t" => Some(rec::Busy::Terminal), "d" => Some(rec::Busy::Delegation), "a" => Some(rec::Busy::Apply),
                "r" => Some(rec::Busy::Restore), _ => None,
            };
            let wts = |p: &mut Words| rows(p, |p| rec::WtB {
                dir: $conv::text(s(p)), source_root: $conv::text(s(p)),
                stage: match word(p) { "c" => rec::Stage::Creating, "p" => rec::Stage::Preparing, "m" => rec::Stage::Merging,
                    "r" => rec::Stage::Ready, _ => rec::Stage::Removed },
                kind: if num(p) == 0 { rec::WtKind::Worktree } else { rec::WtKind::Copy }, held: flag(p), inside: flag(p),
            });
            let jv = |p: &mut Words| -> rec::JVal {
                let t = word(p);
                match t.as_bytes()[0] {
                    b'A' => rec::JVal::Absent, b'N' => rec::JVal::Null, b'T' => rec::JVal::Text($conv::text(unhex(&t[1..]))),
                    b'I' => rec::JVal::Num(t[1..].parse().unwrap()), b'O' => rec::JVal::NumOther, b't' => rec::JVal::BoolT,
                    b'f' => rec::JVal::BoolF, b'o' => rec::JVal::Obj, b'a' => rec::JVal::Arr, _ => rec::JVal::Other,
                }
            };
            let stage = |p: &mut Words| match num(p) {
                0 => $api::JobStage::Started, 1 => $api::JobStage::Renamed, 2 => $api::JobStage::Archive,
                3 => $api::JobStage::Linking, 4 => $api::JobStage::Links, _ => $api::JobStage::Db,
            };
            match word(&mut p) {
                "P" => {
                    let (from, to) = (s(&mut p), s(&mut p));
                    let roots = rows(&mut p, |p| s(p));
                    let worktrees = $conv::vec(wts(&mut p));
                    let tops = rows(&mut p, |p| s(p));
                    run!(n, $api::pr_folders(bb(&from), bb(&to), bb(&roots), bb(&worktrees), bb(&tops)), |v| hexlist(&v))
                }
                "B" => {
                    let scope = rec::ScopeIn {
                        from: $conv::text(s(&mut p)), to: $conv::text(s(&mut p)), old_exists: flag(&mut p), rename: flag(&mut p),
                        no_workspace: flag(&mut p), restart_pending: flag(&mut p), source_read: flag(&mut p), coedit: flag(&mut p),
                        held_from: flag(&mut p), held_to: flag(&mut p), precheck_from: flag(&mut p), precheck_to: flag(&mut p),
                    };
                    let scope_sessions = rows(&mut p, |p| s(p));
                    let sessions = $conv::vec(rows(&mut p, |p| rec::SessB {
                        id: $conv::text(s(p)), project_path: $conv::text(s(p)), running: flag(p), busy: $conv::option(busy(p)), foreign: flag(p),
                    }));
                    let worktrees = $conv::vec(wts(&mut p));
                    let wt_sessions = $conv::vec(rows(&mut p, |p| rec::WtSess { owner: num(p), session: $conv::text(s(p)) }));
                    let git_roots = rows(&mut p, |p| s(p));
                    let git_tops = rows(&mut p, |p| s(p));
                    let pr = $conv::vec(rows(&mut p, |p| rec::PrFlag { creating: flag(p), github: flag(p) }));
                    run!(n, $api::relocate_blocks(bb(&scope), bb(&scope_sessions), bb(&sessions), bb(&worktrees), bb(&wt_sessions),
                        bb(&git_roots), bb(&git_tops), bb(&pr)), |v| {
                        v.as_slice().iter().map(|b| {
                            let ids = texts(b.sessions.as_slice());
                            format!("{}:{}:{}", CODES[$disc!(b.code)], hexlist(&ids), b.path.opt_txt().map_or("-".to_string(), |t| hex(&t)))
                        }).collect::<Vec<_>>().join(";")
                    })
                }
                "U" => {
                    let roots = rows(&mut p, |p| s(p));
                    let outs = $conv::vec(rows(&mut p, |p| rec::GitOut { ok: flag(p), out: $conv::text(s(p)) }));
                    let known = rows(&mut p, |p| s(p));
                    run!(n, $api::unmanaged(bb(&roots), bb(&outs), bb(&known)), |v| {
                        let found: Vec<String> = v.found.as_slice().iter().map(|f| format!("{}|{}", hex(&roots[f.root]), hex(&f.path.txt()))).collect();
                        let unknown: Vec<String> = v.unknown.as_slice().iter().map(|&i| hex(&roots[i])).collect();
                        format!("F:{};U:{}", lst(found), lst(unknown))
                    })
                }
                "T" => {
                    let ok = flag(&mut p);
                    let out = s(&mut p);
                    run!(n, $api::top_level(ok, bb(&out)), |v| v.map_or("-".to_string(), |t| hex(&t)))
                }
                "J" => {
                    let (from, to) = (s(&mut p), s(&mut p));
                    let ids = rows(&mut p, |p| s(p));
                    let counts = $api::Counts {
                        sessions: num(&mut p), session_folders: num(&mut p), worktrees: num(&mut p), schedules: num(&mut p),
                        sources: num(&mut p), browser_keys: num(&mut p), checkpoints: num(&mut p), delegations: num(&mut p),
                        github_prs: num(&mut p), rule_targets: num(&mut p), extra_folders: num(&mut p),
                    };
                    let found = $conv::vec(rows(&mut p, |p| rec::PlanFound { root: $conv::text(s(p)), path: $conv::text(s(p)) }));
                    let unknown = rows(&mut p, |p| s(p));
                    let has_rename = flag(&mut p);
                    let (from_name, to_name) = (s(&mut p), s(&mut p));
                    run!(n, $api::plan_text(bb(&from), bb(&to), bb(&ids), black_box(counts), bb(&found), bb(&unknown), has_rename, bb(&from_name), bb(&to_name)),
                        |v| hex(&v.txt()))
                }
                "R" => {
                    let job = rec::JobIn {
                        obj: flag(&mut p), version: jv(&mut p), project_id: jv(&mut p), from: jv(&mut p), to: jv(&mut p), plan_id: jv(&mut p),
                        stage: jv(&mut p), at: jv(&mut p), archives_arr: flag(&mut p), rename: jv(&mut p),
                    };
                    let archives = $conv::vec(rows(&mut p, |p| rec::ArchIn { obj: flag(p), from: jv(p), to: jv(p), done: jv(p) }));
                    run!(n, $api::read_shape(bb(&job), bb(&archives)), |v| match v { None => "-".to_string(), Some(st) => STAGES[st as usize].to_string() })
                }
                "A" => {
                    let db = opt(&mut p);
                    let to = s(&mut p);
                    run!(n, $api::recovery_action($db(bb(&db)), bb(&to)), |v| RECOVER[v as usize].to_string())
                }
                "N" => {
                    let st = stage(&mut p);
                    let db = opt(&mut p);
                    let to = s(&mut p);
                    let (from_exists, to_exists) = (flag(&mut p), flag(&mut p));
                    run!(n, $api::rename_recovery(st, $db(bb(&db)), bb(&to), from_exists, to_exists), |v| RECOVER[v as usize].to_string())
                }
                "S" => {
                    let (to_exists, from_exists) = (flag(&mut p), flag(&mut p));
                    run!(n, $api::archive_step(black_box(to_exists), black_box(from_exists)), |v| ARCH[v as usize].to_string())
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native, disc_native, db_hand);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi, disc_abi, db_sol);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi, disc_abi, db_sol);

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
