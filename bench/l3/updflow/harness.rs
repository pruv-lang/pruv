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
fn show_index(v: Option<usize>) -> String { v.map(|i| i.to_string()).unwrap_or_else(|| "-".into()) }
fn indices(v: &[usize]) -> String { v.iter().map(usize::to_string).collect::<Vec<_>>().join(",") }
fn opt_hex(s: Option<String>) -> String { s.as_deref().map(hex).unwrap_or_else(|| "-".into()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn text_of(s: &String) -> String { s.clone() }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
    pub fn output(s: String) -> String { s }
    pub fn index(s: &Option<usize>) -> Option<usize> { *s }
    pub fn index_out(s: Option<usize>) -> Option<usize> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
    pub fn text_of(s: &PruvOwned<u8>) -> String { String::from_utf8(s.as_slice().to_vec()).unwrap() }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
    pub fn index(s: &PruvOption<usize>) -> &PruvOption<usize> { s }
    pub fn index_out(s: PruvOption<usize>) -> Option<usize> {
        match s { PruvOption::None => None, PruvOption::Some(v) => Some(v) }
    }
}
#[cfg(not(llvm))]
use native as abi;


macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

fn lines(p: &mut Words) -> Vec<String> { rows(p, |p| s(p)) }

macro_rules! lane {
    ($name:ident, $api:ident, $rec:path, $conv:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $rec as rec;
            let mut p = line.split_whitespace();
            macro_rules! jval {
                ($p:expr) => {{
                    let raw = word($p);
                    match &raw[..1] {
                        "A" => rec::JVal::Absent, "N" => rec::JVal::Null, "O" => rec::JVal::NumOther,
                        "T" => rec::JVal::BoolT, "F" => rec::JVal::BoolF, "B" => rec::JVal::Obj, "R" => rec::JVal::Other,
                        "X" => rec::JVal::Text($conv::text(unhex(&raw[1..]))),
                        _ => rec::JVal::Num(raw[1..].parse().unwrap()),
                    }
                }};
            }
            match word(&mut p) {
                "list" => {
                    let ls = lines(&mut p);
                    run!(n, $api::listing_specials(black_box(&ls)), |v| v.as_slice().iter().map(|r| {
                        let k = match r.kind { rec::Special::Unparsed => 'U', rec::Special::NotPlain => 'N', rec::Special::ModeBits => 'M', rec::Special::HardLink => 'H' };
                        format!("{}:{k}", r.line)
                    }).collect::<Vec<_>>().join(","))
                }
                "root" => {
                    let names = lines(&mut p);
                    run!(n, $api::root_name(black_box(&names)), |v| match v {
                        None => "-".to_string(),
                        Some(r) => format!("{}:{}", r.release, match r.plat { $api::Plat::LinuxX64 => 'L', $api::Plat::LinuxArm64 => 'A', $api::Plat::DarwinArm64 => 'D' }),
                    })
                }
                "folder" => {
                    let b = s(&mut p);
                    run!(n, $api::folder_part(black_box(&b)), |v| (v as u8).to_string())
                }
                "machine" => {
                    let a = s(&mut p);
                    let b = s(&mut p);
                    run!(n, $api::stage_machine(black_box(&a), black_box(&b)), |v| (v as u8).to_string())
                }
                "stage" => {
                    let platform = s(&mut p);
                    let release = rel(&mut p);
                    let build = s(&mut p);
                    let version = s(&mut p);
                    let store = rel(&mut p);
                    let root_release = rel(&mut p);
                    let root_plat = s(&mut p);
                    let has_asset = flag(&mut p);
                    let asset_build = s(&mut p);
                    let has_feed = flag(&mut p);
                    let feed_release = rel(&mut p);
                    let feed_version = s(&mut p);
                    let feed_store = rel(&mut p);
                    let info = rec::Info { platform: $conv::text(platform), release, build: $conv::text(build), version: $conv::text(version), store_version: store };
                    let expect = rec::Expect { has_asset, asset_build: $conv::text(asset_build), has_feed, release: feed_release, version: $conv::text(feed_version), store_version: feed_store };
                    run!(n, $api::stage_check(black_box(&info), root_release, black_box(&root_plat), black_box(&expect)), |v| match v {
                        None => "-", Some($api::StageBad::NameMismatch) => "N", Some($api::StageBad::BuildName) => "B",
                        Some($api::StageBad::AssetBuild) => "A", Some($api::StageBad::FeedMismatch) => "F",
                    }.to_string())
                }
                "health" => {
                    let running = flag(&mut p);
                    let boot = jval!(&mut p);
                    let ready = flag(&mut p);
                    let build = jval!(&mut p);
                    let release = jval!(&mut p);
                    let remote = jval!(&mut p);
                    let web = flag(&mut p);
                    let want_build = s(&mut p);
                    let want_release = rel(&mut p);
                    let not_boot = opt(&mut p);
                    let remote_on = flag(&mut p);
                    let status = rec::Status { running, boot_nonce: boot, backend_ready: ready, build, release, remote_state: remote, web_ready: web };
                    let want = rec::Want { build: $conv::text(want_build), release: want_release, not_boot: $conv::option(not_boot.map($conv::text)), remote_on };
                    run!(n, $api::health(black_box(&status), black_box(&want)), |v| [v.not_running, v.same_boot, v.backend, v.version, v.remote, v.web]
                         .iter().map(|b| if *b { '1' } else { '0' }).collect::<String>())
                }
                "prune" => {
                    let versions = s(&mut p);
                    let names = $conv::vec(rows(&mut p, |p| { let name = s(p); rec::VName { name: $conv::text(name), dir: flag(p) } }));
                    let keep = lines(&mut p);
                    let ps = lines(&mut p);
                    run!(n, $api::prune_rows(black_box(&names), black_box(&keep), black_box(&ps), black_box(&versions)), |v| v.as_slice().iter().map(|r| {
                        format!("{}:{}", r.idx, match r.act { rec::PruneAct::Keep => 'K', rec::PruneAct::Remove => 'R' })
                    }).collect::<Vec<_>>().join(","))
                }
                "rollback" => {
                    let format = rel(&mut p);
                    let from = rel(&mut p);
                    let via = flag(&mut p);
                    run!(n, $api::rollback_pick(black_box(format), black_box(from), black_box(via)), |v| match v {
                        $api::RollbackPick::TooNew => "T", $api::RollbackPick::Settle => "S", $api::RollbackPick::StartService => "V",
                    }.to_string())
                }
                "wait" => {
                    let minutes: f64 = word(&mut p).parse().unwrap();
                    run!(n, $api::wait_bad(black_box(minutes)), |v| (v as u8).to_string())
                }
                "apply" => {
                    let to_store = rel(&mut p);
                    let cur_store = rel(&mut p);
                    let to_release = rel(&mut p);
                    let cur_release = rel(&mut p);
                    let force = flag(&mut p);
                    let failed = flag(&mut p);
                    let to_folder = s(&mut p);
                    let from_folder = s(&mut p);
                    run!(n, $api::apply_check(black_box(to_store), black_box(cur_store), black_box(to_release), black_box(cur_release), force, failed, black_box(&to_folder), black_box(&from_folder)), |v| match v {
                        None => "-", Some($api::ApplyBad::StoreLower) => "S", Some($api::ApplyBad::NotNewer) => "N",
                        Some($api::ApplyBad::Failed) => "F", Some($api::ApplyBad::SameFolder) => "M",
                    }.to_string())
                }
                "recover" => {
                    let jr = match num(&mut p) { 0 => $api::Jr::Absent, 1 => $api::Jr::Settled, _ => $api::Jr::Open };
                    let same = flag(&mut p);
                    let phase = match num(&mut p) {
                        0 => $api::Phase::Prepared, 1 => $api::Phase::Draining, 2 => $api::Phase::BackedUp, 3 => $api::Phase::Switched,
                        4 => $api::Phase::Restarting, 5 => $api::Phase::Healthy, 6 => $api::Phase::RolledBack, 7 => $api::Phase::Stuck,
                        _ => $api::Phase::Aborted,
                    };
                    let switched = flag(&mut p);
                    let format = match word(&mut p) { "-" => None, t => Some(t.parse::<i64>().unwrap()) };
                    let from = rel(&mut p);
                    let state = match num(&mut p) { 0 => $api::HState::Running, 1 => $api::HState::Stopped, _ => $api::HState::Unknown };
                    let matches = flag(&mut p);
                    let systemd = flag(&mut p);
                    run!(n, $api::recover_pick(jr, same, phase, switched, format, from, state, matches, systemd), |v| match v {
                        $api::RecoverPick::NoJournal => "N", $api::RecoverPick::SettledJournal => "S", $api::RecoverPick::DataDirMismatch => "D",
                        $api::RecoverPick::StuckRollback => "R", $api::RecoverPick::StuckStay => "Y", $api::RecoverPick::Abort => "A",
                        $api::RecoverPick::StateUnknown => "U", $api::RecoverPick::CheckHealth => "H", $api::RecoverPick::Unwind => "W",
                        $api::RecoverPick::RollbackStopped => "P", $api::RecoverPick::SettleSwitched => "C",
                    }.to_string())
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
fn rel(p: &mut Words) -> i64 { word(p).parse().unwrap() }
lane!(hand_case, hand, crate::hand, native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi);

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
