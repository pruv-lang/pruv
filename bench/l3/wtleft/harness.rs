#![allow(dead_code, unused_imports)]
// LMAP-UQ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@/wtleft.rs. A text is `x<hex of UTF-8>` (`x` alone is the empty
// text), an absent option `-`, a flag 0 / 1. Case lines (the answer is on the right):
//   D x<name> x<id>                          dir_name(cut_name(name), id)           -> x<hex>
//   W x<text>                                parse_worktrees                         -> `n:` + `x<path>,<head>,<branch>` joined by `|`
//   N x<raw> ok x<out>                       branch_name_err, check_rejects, name_arg -> E / B / D / A / I:x<hex> / K
//   B x<out> <head> n x<b>,x<d>*             parse_branches                          -> `n:` + `x<name>,cur,<by>,<time>,<subject>` joined by `|`
//   C x<name> inc|- exc|-                    copy_wire + copy_notice                 -> S|N:x<hex>
//   G n                                      group_digits                            -> x<hex>
//   S w d compare                            start_note                              -> C|R:x<hex>
//   X copied existing skipped                include_key + include_note              -> C|E|S|D:x<hex>
//   F x<reason>  /  Q started x<reason>      failed_note / setup_note                -> x<hex>
//   A <title> extras x<ref> x<oid>           notice_key + first_line + base_name     -> `key:<title>:x<base>`
//   K <title> x<ref> x<oid> x<branch>        notice                                  -> x<hex>
//   V port|-                                 env_port                                -> x<hex> or -
//   T x<text> max                            tail_lines                              -> x<hex>
//   P claims live free                       port_pick (csv of ports, free = 0/1 digits, `-` = none) -> port or -
// The host side of Lair (realFolderName, git, the port probes, the settings) is a table or arrives as flags in the case line,
// the same for every lane.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/wtleft.rs"] mod wtleft;
    pub use self::wtleft::*;
}
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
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

fn unhex(w: &str) -> String {
    assert!(w.starts_with('x'), "{w}");
    let h = &w[1..];
    String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
}
fn opt(w: &str) -> Option<String> { if w == "-" { None } else { Some(unhex(w)) } }
fn hex(s: &str) -> String { format!("x{}", s.bytes().map(|b| format!("{b:02x}")).collect::<String>()) }
fn ohex(o: &Option<String>) -> String { o.as_ref().map_or("-".to_string(), |s| hex(s)) }

type Wt = (String, Option<String>, Option<String>);
type Br = (String, bool, Option<String>, Option<String>, Option<String>);

trait Lane {
    type Used;
    fn cut(name: &str) -> String;
    fn dir(name: &str, id: &str) -> String;
    fn wts(out: &str) -> Vec<Wt>;
    fn nerr(raw: &str) -> u8; // 0 none, 1 empty, 2 bad, 3 dash, 4 at
    fn rejects(ok: bool, out: &str, raw: &str) -> bool;
    fn narg(raw: &str) -> String;
    fn used(u: &[(String, String)]) -> Self::Used;
    fn branches(out: &str, head: &Option<String>, used: &Self::Used) -> Vec<Br>;
    fn digits(n: usize) -> String;
    fn cwire(c: Option<(i64, i64)>) -> u8;
    fn cnote(name: &str, c: Option<(i64, i64)>) -> String;
    fn snote(w: usize, d: usize, compare: bool) -> String;
    fn ikey(existing: usize, skipped: usize) -> u8;
    fn inote(copied: usize, existing: usize, skipped: usize) -> String;
    fn fnote(reason: &str) -> String;
    fn qnote(started: bool, reason: &str) -> String;
    fn first(t: &str) -> String;
    fn bname(r: &str, o: &str) -> String;
    fn nkey(t: &Option<String>, extras: usize) -> u8;
    fn notice(b: &str, r: &str, o: &str, t: &Option<String>) -> String;
    fn eport(p: Option<usize>) -> Option<String>;
    fn tail(t: &str, max: usize) -> String;
    fn pick(c: &[usize], u: &[usize], f: &[bool]) -> Option<usize>;
    // perf: the size of the answer, no copy of the result into harness Strings
    fn p_wts(out: &str) -> usize;
    fn p_branches(out: &str, head: &Option<String>, used: &Self::Used) -> usize;
    fn p_notices(branch: &str, r: &str, o: &str, t: &Option<String>, n: usize) -> usize;
    fn p_tail(t: &str, max: usize) -> usize;
}

struct HandLane;
struct SolLane;

macro_rules! std_lane {
    ($lane:ty, $m:ident) => {
        impl Lane for $lane {
            type Used = Vec<$m::Used>;
            fn cut(name: &str) -> String { $m::cut_name(name) }
            fn dir(name: &str, id: &str) -> String { $m::dir_name(name, id) }
            fn wts(out: &str) -> Vec<Wt> { $m::parse_worktrees(out).into_iter().map(|l| (l.path, l.head, l.branch)).collect() }
            fn nerr(raw: &str) -> u8 {
                match $m::branch_name_err(raw) { None => 0, Some($m::NameErr::Empty) => 1, Some($m::NameErr::Bad) => 2, Some($m::NameErr::Dash) => 3, Some($m::NameErr::At) => 4 }
            }
            fn rejects(ok: bool, out: &str, raw: &str) -> bool { $m::check_rejects(ok, out, raw) }
            fn narg(raw: &str) -> String { $m::name_arg(raw) }
            fn used(u: &[(String, String)]) -> Vec<$m::Used> { u.iter().map(|(b, d)| $m::Used { branch: b.clone(), dir: d.clone() }).collect() }
            fn branches(out: &str, head: &Option<String>, used: &Vec<$m::Used>) -> Vec<Br> {
                $m::parse_branches(out, head, used).into_iter().map(|b| (b.name, b.current, b.used_by, b.time, b.subject)).collect()
            }
            fn digits(n: usize) -> String { $m::group_digits(n) }
            fn cwire(c: Option<(i64, i64)>) -> u8 { match $m::copy_wire(c.map(|(i, e)| $m::CopyCounts { included: i, excluded: e })) { $m::CopyWire::Started => 0, $m::CopyWire::StartedCounts => 1 } }
            fn cnote(name: &str, c: Option<(i64, i64)>) -> String { $m::copy_notice(name, c.map(|(i, e)| $m::CopyCounts { included: i, excluded: e })) }
            fn snote(w: usize, d: usize, compare: bool) -> String { $m::start_note(w, d, compare) }
            fn ikey(e: usize, s: usize) -> u8 {
                match $m::include_key(e, s) { $m::IncludeKey::Copied => 0, $m::IncludeKey::CopiedExisting => 1, $m::IncludeKey::CopiedSkipped => 2, $m::IncludeKey::CopiedDetail => 3 }
            }
            fn inote(c: usize, e: usize, s: usize) -> String { $m::include_note(c, e, s) }
            fn fnote(r: &str) -> String { $m::failed_note(r) }
            fn qnote(started: bool, r: &str) -> String { $m::setup_note(started, r) }
            fn first(t: &str) -> String { $m::first_line(t) }
            fn bname(r: &str, o: &str) -> String { $m::base_name(r, o) }
            fn nkey(t: &Option<String>, extras: usize) -> u8 {
                match $m::notice_key(t, extras) {
                    $m::NoticeKey::Started => 0, $m::NoticeKey::StartedWithNotes => 1, $m::NoticeKey::StartedAuto => 2,
                    $m::NoticeKey::StartedAutoWithNotes => 3, $m::NoticeKey::StartedAutoUntitled => 4, $m::NoticeKey::StartedAutoUntitledWithNotes => 5,
                }
            }
            fn notice(b: &str, r: &str, o: &str, t: &Option<String>) -> String { $m::notice(b, r, o, t) }
            fn eport(p: Option<usize>) -> Option<String> { $m::env_port(p) }
            fn tail(t: &str, max: usize) -> String { $m::tail_lines(t, max) }
            fn pick(c: &[usize], u: &[usize], f: &[bool]) -> Option<usize> { $m::port_pick(&c.to_vec(), &u.to_vec(), &f.to_vec()) }
            fn p_wts(out: &str) -> usize { $m::parse_worktrees(out).iter().map(|l| l.path.len() + l.head.as_ref().map_or(0, |s| s.len()) + l.branch.as_ref().map_or(0, |s| s.len())).sum() }
            fn p_branches(out: &str, head: &Option<String>, used: &Vec<$m::Used>) -> usize {
                $m::parse_branches(out, head, used).iter().map(|b| b.name.len() + b.current as usize + b.used_by.as_ref().map_or(0, |s| s.len())
                    + b.time.as_ref().map_or(0, |s| s.len()) + b.subject.as_ref().map_or(0, |s| s.len())).sum()
            }
            fn p_notices(branch: &str, r: &str, o: &str, t: &Option<String>, n: usize) -> usize {
                let c = if n & 1 == 0 { None } else { Some($m::CopyCounts { included: (n % 5000) as i64, excluded: (n % 70) as i64 }) };
                $m::copy_notice("worktree-name", c).len() + $m::notice(branch, r, o, t).len() + $m::start_note(n % 9, n % 4, n & 2 == 0).len() + $m::include_note(n % 40, n % 3, n % 5).len()
            }
            fn p_tail(t: &str, max: usize) -> usize { $m::tail_lines(t, max).len() }
        }
    };
}
std_lane!(HandLane, hand);
#[cfg(not(llvm))]
std_lane!(SolLane, sol);

#[cfg(llvm)]
mod sol_lane {
    use super::*;
    use crate::sol::{self, pruv_elements as pe, pruv_owned::PruvOwned};
    fn own(t: &PruvOwned<u8>) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    fn ostr(s: &str) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
    fn oown(o: &pe::PruvOption<PruvOwned<u8>>) -> Option<String> { match o { pe::PruvOption::Some(s) => Some(own(s)), pe::PruvOption::None => None } }
    fn olen(o: &pe::PruvOption<PruvOwned<u8>>) -> usize { match o { pe::PruvOption::Some(s) => s.len(), pe::PruvOption::None => 0 } }
    fn counts(c: Option<(i64, i64)>) -> Option<sol::CopyCounts> { c.map(|(i, e)| sol::CopyCounts { included: i, excluded: e }) }
    impl Lane for SolLane {
        type Used = PruvOwned<pe::Used>;
        fn cut(name: &str) -> String { own(&sol::cut_name(name)) }
        fn dir(name: &str, id: &str) -> String { own(&sol::dir_name(name, id)) }
        fn wts(out: &str) -> Vec<Wt> { sol::parse_worktrees(out).as_slice().iter().map(|l| (own(&l.path), oown(&l.head), oown(&l.branch))).collect() }
        fn nerr(raw: &str) -> u8 {
            match sol::branch_name_err(raw) { None => 0, Some(sol::NameErr::Empty) => 1, Some(sol::NameErr::Bad) => 2, Some(sol::NameErr::Dash) => 3, Some(sol::NameErr::At) => 4 }
        }
        fn rejects(ok: bool, out: &str, raw: &str) -> bool { sol::check_rejects(ok, out, raw) }
        fn narg(raw: &str) -> String { own(&sol::name_arg(raw)) }
        fn used(u: &[(String, String)]) -> PruvOwned<pe::Used> {
            let mut o = PruvOwned::with_capacity(u.len());
            for (b, d) in u { o.push(pe::Used { branch: ostr(b), dir: ostr(d) }); }
            o
        }
        fn branches(out: &str, head: &Option<String>, used: &PruvOwned<pe::Used>) -> Vec<Br> {
            sol::parse_branches(out, head, used).as_slice().iter().map(|b| (own(&b.name), b.current, oown(&b.used_by), oown(&b.time), oown(&b.subject))).collect()
        }
        fn digits(n: usize) -> String { own(&sol::group_digits(n)) }
        fn cwire(c: Option<(i64, i64)>) -> u8 { match sol::copy_wire(counts(c)) { sol::CopyWire::Started => 0, sol::CopyWire::StartedCounts => 1 } }
        fn cnote(name: &str, c: Option<(i64, i64)>) -> String { own(&sol::copy_notice(name, counts(c))) }
        fn snote(w: usize, d: usize, compare: bool) -> String { own(&sol::start_note(w, d, compare)) }
        fn ikey(e: usize, s: usize) -> u8 {
            match sol::include_key(e, s) { sol::IncludeKey::Copied => 0, sol::IncludeKey::CopiedExisting => 1, sol::IncludeKey::CopiedSkipped => 2, sol::IncludeKey::CopiedDetail => 3 }
        }
        fn inote(c: usize, e: usize, s: usize) -> String { own(&sol::include_note(c, e, s)) }
        fn fnote(r: &str) -> String { own(&sol::failed_note(r)) }
        fn qnote(started: bool, r: &str) -> String { own(&sol::setup_note(started, r)) }
        fn first(t: &str) -> String { own(&sol::first_line(t)) }
        fn bname(r: &str, o: &str) -> String { own(&sol::base_name(r, o)) }
        fn nkey(t: &Option<String>, extras: usize) -> u8 {
            match sol::notice_key(t, extras) {
                sol::NoticeKey::Started => 0, sol::NoticeKey::StartedWithNotes => 1, sol::NoticeKey::StartedAuto => 2,
                sol::NoticeKey::StartedAutoWithNotes => 3, sol::NoticeKey::StartedAutoUntitled => 4, sol::NoticeKey::StartedAutoUntitledWithNotes => 5,
            }
        }
        fn notice(b: &str, r: &str, o: &str, t: &Option<String>) -> String { own(&sol::notice(b, r, o, t)) }
        fn eport(p: Option<usize>) -> Option<String> { sol::env_port(&match p { Some(n) => pe::PruvOption::Some(n), None => pe::PruvOption::None }) }
        fn tail(t: &str, max: usize) -> String { own(&sol::tail_lines(t, max)) }
        fn pick(c: &[usize], u: &[usize], f: &[bool]) -> Option<usize> {
            match sol::port_pick(&PruvOwned::from_slice(c), &PruvOwned::from_slice(u), &PruvOwned::from_slice(f)) { pe::PruvOption::Some(n) => Some(n), pe::PruvOption::None => None }
        }
        fn p_wts(out: &str) -> usize { sol::parse_worktrees(out).as_slice().iter().map(|l| l.path.len() + olen(&l.head) + olen(&l.branch)).sum() }
        fn p_branches(out: &str, head: &Option<String>, used: &PruvOwned<pe::Used>) -> usize {
            sol::parse_branches(out, head, used).as_slice().iter().map(|b| b.name.len() + b.current as usize + olen(&b.used_by) + olen(&b.time) + olen(&b.subject)).sum()
        }
        fn p_notices(branch: &str, r: &str, o: &str, t: &Option<String>, n: usize) -> usize {
            let c = if n & 1 == 0 { None } else { Some((n % 5000) as i64) };
            let c = c.map(|i| (i, (n % 70) as i64));
            sol::copy_notice("worktree-name", counts(c)).len() + sol::notice(branch, r, o, t).len() + sol::start_note(n % 9, n % 4, n & 2 == 0).len() + sol::include_note(n % 40, n % 3, n % 5).len()
        }
        fn p_tail(t: &str, max: usize) -> usize { sol::tail_lines(t, max).len() }
    }
}

// ---- parsing
struct Tok<'a> { w: Vec<&'a str>, i: usize }
impl<'a> Tok<'a> {
    fn new(line: &'a str) -> Tok<'a> { Tok { w: line.split(' ').collect(), i: 1 } }
    fn next(&mut self) -> &'a str { let t = self.w[self.i]; self.i += 1; t }
    fn flag(&mut self) -> bool { self.next() == "1" }
    fn num<T: std::str::FromStr>(&mut self) -> T where T::Err: std::fmt::Debug { self.next().parse().unwrap() }
    fn onum(&mut self) -> Option<i64> { let t = self.next(); if t == "-" { None } else { Some(t.parse().unwrap()) } }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn opt(&mut self) -> Option<String> { opt(self.next()) }
}

fn csv(w: &str) -> Vec<usize> { if w == "-" { Vec::new() } else { w.split(',').map(|x| x.parse().unwrap()).collect() } }

fn case<L: Lane>(line: &str) -> String {
    let mut t = Tok::new(line);
    match line.as_bytes()[0] {
        b'D' => { let (n, id) = (t.text(), t.text()); hex(&L::dir(&L::cut(&n), &id)) }
        b'W' => {
            let x = t.text();
            let rows = L::wts(&x);
            format!("{}:{}", rows.len(), rows.iter().map(|(p, h, b)| format!("{},{},{}", hex(p), ohex(h), ohex(b))).collect::<Vec<_>>().join("|"))
        }
        b'N' => {
            let (raw, ok, out) = (t.text(), t.flag(), t.text());
            match L::nerr(&raw) {
                1 => "E".into(), 2 => "B".into(), 3 => "D".into(), 4 => "A".into(),
                _ => if L::rejects(ok, &out, &raw) { format!("I:{}", hex(&L::narg(&raw))) } else { "K".into() },
            }
        }
        b'B' => {
            let out = t.text();
            let head = t.opt();
            let n: usize = t.num();
            let used: Vec<(String, String)> = (0..n).map(|_| { let p = t.next(); let f: Vec<&str> = p.split(',').collect(); (unhex(f[0]), unhex(f[1])) }).collect();
            let rows = L::branches(&out, &head, &L::used(&used));
            format!("{}:{}", rows.len(), rows.iter().map(|(nm, cur, by, tm, sub)| format!("{},{},{},{},{}", hex(nm), *cur as u8, ohex(by), ohex(tm), ohex(sub))).collect::<Vec<_>>().join("|"))
        }
        b'C' => {
            let name = t.text();
            let (i, e) = (t.onum(), t.onum());
            let c = i.map(|i| (i, e.unwrap()));
            format!("{}:{}", if L::cwire(c) == 1 { "S" } else { "N" }, hex(&L::cnote(&name, c)))
        }
        b'G' => { let n: usize = t.num(); hex(&L::digits(n)) }
        b'S' => { let (w, d, c): (usize, usize, bool) = (t.num(), t.num(), t.flag()); format!("{}:{}", if c { "C" } else { "R" }, hex(&L::snote(w, d, c))) }
        b'X' => {
            let (c, e, s): (usize, usize, usize) = (t.num(), t.num(), t.num());
            format!("{}:{}", ["C", "E", "S", "D"][L::ikey(e, s) as usize], hex(&L::inote(c, e, s)))
        }
        b'F' => { let r = t.text(); hex(&L::fnote(&r)) }
        b'Q' => { let (s, r) = (t.flag(), t.text()); hex(&L::qnote(s, &r)) }
        b'A' => {
            let (title, extras) = (t.opt(), t.num::<usize>());
            let (r, o) = (t.text(), t.text());
            let k = L::nkey(&title, extras);
            let shown = match (&title, k) { (Some(x), 2 | 3) => hex(&L::first(x)), _ => "-".to_string() };
            format!("{k}:{shown}:{}", hex(&L::bname(&r, &o)))
        }
        b'K' => { let title = t.opt(); let (r, o, b) = (t.text(), t.text(), t.text()); hex(&L::notice(&b, &r, &o, &title)) }
        b'V' => { let p = t.onum(); L::eport(p.map(|n| n as usize)).map_or("-".to_string(), |s| hex(&s)) }
        b'T' => { let x = t.text(); let m: usize = t.num(); hex(&L::tail(&x, m)) }
        b'P' => {
            let (c, u) = (csv(t.next()), csv(t.next()));
            let f = t.next();
            let free: Vec<bool> = if f == "-" { Vec::new() } else { f.bytes().map(|b| b == b'1').collect() };
            L::pick(&c, &u, &free).map_or("-".to_string(), |n| n.to_string())
        }
        c => panic!("bad case {}", c as char),
    }
}

// ---- perf (smoke): the branch / worktree list parsers, the log tail, the notice texts, the branch name check
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn round(calls: usize, f: &dyn Fn(usize) -> usize) -> (u128, usize, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let t0 = Instant::now();
    let mut sum = 0usize;
    for k in 0..calls { sum = sum.wrapping_add(black_box(f(k))); }
    (t0.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline, sum)
}

fn cell(name: &str, calls: usize, rounds: usize, hand: &dyn Fn(usize) -> usize, sol: &dyn Fn(usize) -> usize) {
    black_box(round(calls, hand)); black_box(round(calls, sol));
    let (mut th, mut ts) = (Vec::new(), Vec::new());
    let (mut ah, mut as_, mut ph, mut ps, mut ch, mut cs) = (0, 0, 0, 0, 0, 0);
    for _ in 0..rounds {
        let (t, a, p, c) = round(calls, hand); th.push(t); ah = a; ph = p; ch = c;
        let (t, a, p, c) = round(calls, sol); ts.push(t); as_ = a; ps = p; cs = c;
    }
    println!("{{\"cell\":\"{name}\",\"n\":{calls},\"hand_ns\":{},\"pruv_ns\":{},\"hand_allocs\":{ah},\"pruv_allocs\":{as_},\"hand_peak\":{ph},\"pruv_peak\":{ps},\"check\":\"{}\"}}",
        median(th), median(ts), if ch == cs { "same" } else { "DIFFERS" });
}

fn branch_text(n: usize) -> String {
    let mut r = String::new();
    for k in 0..n {
        match k % 5 {
            0 => r.push_str(&format!("refs/heads/feature/work-{k}\t2026-12-0{} 10:20:30 +0900\t고친 내용을 정리했어 {k} 😀\n", k % 9)),
            1 => r.push_str(&format!("refs/heads/lair/read-and-follow-{k}\t2026-11-1{} 09:00:00 +0900\tFix the parser for case {k}\n", k % 9)),
            2 => r.push_str(&format!("refs/heads/main{k}\t\t\n")),
            3 => r.push_str(&format!("refs/remotes/origin/skip-{k}\t2026-10-01\tnot a local branch\n")),
            _ => r.push_str(&format!("refs/heads/fix-{k}\t2026-12-01 00:00:00 +0000\t{}\n", "긴 제목 ".repeat(k % 60))),
        }
    }
    r
}

fn worktree_text(n: usize) -> String {
    let mut r = String::new();
    for k in 0..n {
        r.push_str(&format!("worktree /Users/x/.lair-worktrees/proj-{k}\nHEAD {:040x}\n", k * 7919));
        if k % 7 == 0 { r.push_str("detached\n"); } else { r.push_str(&format!("branch refs/heads/work/branch-{k}\n")); }
        r.push('\n');
    }
    r
}

fn log_text(bytes: usize, line: usize) -> String {
    let mut r = String::new();
    let mut k = 0;
    while r.len() < bytes {
        r.push_str(&format!("[{k}] setup step {} done 완료했어 ", k % 17));
        while r.len() % line != line - 1 { r.push('.'); }
        r.push_str(if k % 3 == 0 { "\r\n" } else { "\n" });
        k += 1;
    }
    r
}

fn perf(rounds: usize) {
    let used: Vec<(String, String)> = (0..12).map(|k| (format!("feature/work-{}", k * 5), format!("proj-{k}"))).collect();
    let head = Some("feature/work-10".to_string());
    // parse_branches: M = 2000 refs x 2000 calls, L = 20000 refs x 200 calls
    for (name, refs, calls) in [("branches_M", 2000usize, 2000usize), ("branches_L", 20000, 200)] {
        let text = branch_text(refs);
        let (uh, us) = (HandLane::used(&used), SolLane::used(&used));
        cell(name, calls, rounds, &|_| HandLane::p_branches(&text, &head, &uh), &|_| SolLane::p_branches(&text, &head, &us));
    }
    // parse_worktrees: M = 200 worktrees x 20000 calls
    let wt = worktree_text(200);
    cell("worktrees_M", 20000, rounds, &|_| HandLane::p_wts(&wt), &|_| SolLane::p_wts(&wt));
    // tail_lines: M = a 128 KB log (about 200 lines) x 2000 calls, keeping the last 50
    let log = log_text(128 * 1024, 640);
    cell("tail_M", 2000, rounds, &|_| HandLane::p_tail(&log, 50), &|_| SolLane::p_tail(&log, 50));
    // the notice texts: M = 200000 calls
    let title = Some("  보낼 글 제목이 조금 긴 편이야 😀 with some English words\n second line".to_string());
    cell("notices_M", 200000, rounds, &|k| HandLane::p_notices("work/branch-1", "main", "0123456789abcdef0123456789abcdef01234567", &title, k),
        &|k| SolLane::p_notices("work/branch-1", "main", "0123456789abcdef0123456789abcdef01234567", &title, k));
    // branch_name_err + check_rejects: M = 200000 calls over a spread of names
    let names: Vec<String> = ["feature/ok", "  padded-name  ", "-dash", "a@{b", "", "가나다/브랜치", "x".repeat(150).as_str(), "x".repeat(250).as_str(), "name with space", "tab\tname"]
        .iter().map(|s| s.to_string()).collect();
    cell("names_M", 200000, rounds, &|k| { let n = &names[k % names.len()]; HandLane::nerr(n) as usize + HandLane::rejects(k & 1 == 0, n, n) as usize },
        &|k| { let n = &names[k % names.len()]; SolLane::nerr(n) as usize + SolLane::rejects(k & 1 == 0, n, n) as usize });
    // port_pick: a busy range (800 claimed groups) x 20000 calls
    let claims: Vec<usize> = (0..800).map(|n| 4100 + n * 10).collect();
    let live: Vec<usize> = (800..820).map(|n| 4100 + n * 10).collect();
    let free: Vec<bool> = (0..1000).map(|n| n % 3 != 1).collect();
    cell("port_M", 20000, rounds, &|_| HandLane::pick(&claims, &live, &free).unwrap_or(0), &|_| SolLane::pick(&claims, &live, &free).unwrap_or(0));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let t = std::fs::read_to_string(&args[2]).unwrap();
            for line in t.lines() { println!("{}\t{}", case::<HandLane>(line), case::<SolLane>(line)); }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
