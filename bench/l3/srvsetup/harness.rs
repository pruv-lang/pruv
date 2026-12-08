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
fn optu_unused(p: &mut Words) -> Option<usize> {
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


macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

const VIA: [&str; 3] = ["unset", "cloudflare", "proxy"];

// lane: $api holds the entries and the plain enums (InstBad, Action, HostBad), $record the records and the payload enums
macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            // JSON value token: `o` other, `b0`/`b1` bool, `t<hex>` text, `i<n>` integer
            let jv = |p: &mut Words| {
                let t = word(p);
                match &t[..1] {
                    "o" => rec::JVal::Other,
                    "b" => rec::JVal::Bool(&t[1..] == "1"),
                    "t" => rec::JVal::Text($conv::text(unhex(&t[1..]))),
                    "i" => rec::JVal::Int(t[1..].parse().unwrap()),
                    _ => panic!("jval {t}"),
                }
            };
            let cur = |p: &mut Words| match num(p) {
                0 => rec::Cur::Absent, 1 => rec::Cur::NotLink, 2 => rec::Cur::NoTarget, _ => rec::Cur::Target($conv::text(s(p))),
            };
            let bin = |p: &mut Words| match num(p) {
                0 => rec::Bin::Absent, 1 => rec::Bin::NotLink, _ => rec::Bin::Link($conv::text(s(p))),
            };
            let fields = |v: &rec::Fields| format!("{}|{}|{}|{}|{}|{}|{}|{}", b01(v.enabled), hex(&v.host_name.txt()), b01(v.ts_enabled), v.ts_port,
                b01(v.cf_enabled), v.cf_port, VIA[$disc!(v.via)], b01(v.push_enabled));
            match word(&mut p) {
                "A" => {
                    let flag = match num(&mut p) { 0 => rec::Flag::Absent, 1 => rec::Flag::True, _ => rec::Flag::Text($conv::text(s(&mut p))) };
                    let fallback = s(&mut p);
                    run!(n, $api::absolute_flag(bb(&flag), bb(&fallback)), |v| match v {
                        rec::FlagOut::Given(t) => hex(&t.txt()),
                        rec::FlagOut::Bad => "-".to_string(),
                    })
                }
                "P" => {
                    let xdg = opt(&mut p);
                    let home = s(&mut p);
                    run!(n, $api::default_prefix(bb(&xdg), bb(&home)), |v| hex(&v.txt()))
                }
                "H" => {
                    let home = s(&mut p);
                    run!(n, $api::default_bin_dir(bb(&home)), |v| hex(&v.txt()))
                }
                "N" => {
                    let path_env = s(&mut p);
                    let sep = num(&mut p) as u8;
                    let bin_dir = s(&mut p);
                    run!(n, $api::on_path(bb(&path_env), black_box(sep), bb(&bin_dir)), |v| b01(v).to_string())
                }
                "I" => {
                    let uid_root = flag(&mut p);
                    let prefix_ok = flag(&mut p);
                    let bin_dir_ok = flag(&mut p);
                    let has_info = flag(&mut p);
                    let build = $conv::text(s(&mut p));
                    let release = $conv::text(s(&mut p));
                    let root = $conv::text(s(&mut p));
                    let install_dir = $conv::opt_text(opt(&mut p));
                    let manifest_ok = flag(&mut p);
                    let layout_ok = flag(&mut p);
                    let current = cur(&mut p);
                    let target_on_disk = flag(&mut p);
                    let existing_ok = flag(&mut p);
                    let reused_ok = flag(&mut p);
                    let bin = bin(&mut p);
                    let prefix = $conv::text(s(&mut p));
                    let input = rec::InstIn {
                        uid_root, prefix_ok, bin_dir_ok, has_info, build, release, root, install_dir, manifest_ok, layout_ok, current,
                        target_on_disk, existing_ok, reused_ok, bin, prefix,
                    };
                    run!(n, $api::install_plan(bb(&input)), |v| {
                        let bad = v.bad.map_or("-".to_string(), |b| (b as usize).to_string());
                        format!("{}:{}{}{}:{}", bad, b01(v.copy_tree), b01(v.link_current), b01(v.link_bin), v.action as usize)
                    })
                }
                "T" => {
                    let v = jv(&mut p);
                    let fallback = num(&mut p) as u32;
                    run!(n, $api::valid_port(bb(&v), black_box(fallback)), |v| v.to_string())
                }
                "D" => {
                    let name = s(&mut p);
                    run!(n, $api::default_fields(bb(&name)), |v| fields(&v))
                }
                "F" => {
                    let raw = rec::RawIn {
                        enabled: jv(&mut p), host_name: jv(&mut p), ts_enabled: jv(&mut p), ts_port: jv(&mut p), cf_enabled: jv(&mut p),
                        cf_port: jv(&mut p), cf_via: jv(&mut p), push_enabled: jv(&mut p),
                    };
                    let name = s(&mut p);
                    run!(n, $api::normalize_fields(bb(&raw), bb(&name)), |v| fields(&v))
                }
                "K" => {
                    let arr = flag(&mut p);
                    let rows = $conv::vec(rows(&mut p, |p| rec::JRow { v: jv(p) }));
                    run!(n, $api::kept_addresses(black_box(arr), bb(&rows)), |v| idxs(v.rows.as_slice()))
                }
                "C" => {
                    let id = s(&mut p);
                    let file = opt(&mut p);
                    run!(n, $api::host_id_check(bb(&id), bb(&file)), |v| v.map_or("-".to_string(), |b| (b as usize).to_string()))
                }
                "X" => {
                    let host = s(&mut p);
                    run!(n, $api::default_host_name(bb(&host)), |v| hex(&v.txt()))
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
