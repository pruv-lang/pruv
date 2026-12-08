#![allow(dead_code, unused_imports)]
// LMAP-UM harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@/{form,runrec}.rs. Case lines (texts are `x<hex of UTF-8>`,
// options `-`, lists `n item*`, a cross line is one token `session,turn,kind,title,more,temp,paths` with `;` between paths):
//   H plat x<key a> x<key b>                     hold_above               -> T / F
//   M d c cs                                     mark_delivered           -> N / F / C
//   K d                                          mark_child_delivered     -> T / F
//   A d c cs ao                                  attempt_extra            -> N / C / A
//   T kept                                       attempts_dropped         -> <n>
//   Z <list> <list>                              same_ids                 -> T / F
//   R ok has_text x<text> <list> x<text> <list>  receipt_matches          -> T / F (ok 0: the host's JSON.parse failed, F)
//   I x<text>                                    identifier_ok            -> T / F
//   Q x<id> nt (x<turn> hm mlen)* nf x<part>*    received_request         -> M / P<k> / T<t>
//   J 9 flags                                    judge_send               -> R / S / O / P
//   U x<keep> n (x<id> x<delivered> dropped)*    prune_child_results      -> S / K<kept positions>
//   C <crosses> <crosses>                        merge_cross_edits        -> tokens joined by `|`
//   X ...                                        noteCrossEdits flow      -> main list, then one `#<list>` per peer turn
//   N w x<path>                                  path_shaped / has_extension / is_network -> three T/F
//   P x<reply> / Y x<reply>                      link_paths / plain_paths -> <n>:<hex>,<hex>
//   V found ext / E found                        keep_found / decoded_verdict -> T / F, S / U / F
//   G x<raw>                                     hangul_stripped          -> N / S<hex>
//   W w x<work> x<reply> <stat table> <decode table>   mentionedFiles flow -> <n>:<hex>,<hex>
// The host side of Lair (statSync, percentDecodedPath, samePath, JSON.parse, store callbacks, structuredClone) is a table
// or a fake in this file, the same for every lane.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/form.rs"] pub mod form;
    #[path = "@HAND@/runrec.rs"] mod runrec;
    pub use self::runrec::*;
}
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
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
fn hex(s: &str) -> String { s.bytes().map(|b| format!("{b:02x}")).collect() }
fn tf(b: bool) -> String { (if b { "T" } else { "F" }).into() }

// ---- native (harness) types, one surface over hand Rust and both Pruv back ends
#[derive(Clone, Debug, PartialEq)]
struct NCross { session: String, turn: Option<String>, kind: u8, title: String, paths: Vec<String>, more: Option<usize>, temporary: bool }

fn cross_token(c: &NCross) -> String {
    let paths = if c.paths.is_empty() { "-".to_string() } else { c.paths.iter().map(|p| format!("x{}", hex(p))).collect::<Vec<_>>().join(";") };
    format!("x{},{},{},x{},{},{},{}", hex(&c.session), c.turn.as_ref().map_or("-".to_string(), |t| format!("x{}", hex(t))), c.kind,
        hex(&c.title), c.more.map_or("-".to_string(), |m| m.to_string()), c.temporary as u8, paths)
}
fn parse_cross(t: &str) -> NCross {
    let f: Vec<&str> = t.split(',').collect();
    NCross { session: unhex(f[0]), turn: opt(f[1]), kind: f[2].parse().unwrap(), title: unhex(f[3]),
        more: if f[4] == "-" { None } else { Some(f[4].parse().unwrap()) }, temporary: f[5] == "1",
        paths: if f[6] == "-" { Vec::new() } else { f[6].split(';').map(unhex).collect() } }
}
fn cross_list(l: &[NCross]) -> String { l.iter().map(cross_token).collect::<Vec<_>>().join("|") }

trait Lane {
    type B;
    type U;
    type CL;
    fn bools(v: &[bool]) -> Self::B;
    fn usizes(v: &[usize]) -> Self::U;
    fn crosses(v: &[NCross]) -> Self::CL;
    fn native(c: &Self::CL) -> Vec<NCross>;
    fn hold(h: &str, o: &str, p: i64) -> bool;
    fn mark(d: bool, c: bool, s: bool) -> u8; // 0 nothing, 1 first, 2 correction
    fn child(d: bool) -> bool;
    fn extra(d: bool, c: bool, s: bool, a: bool) -> u8; // 0 none, 1 correction, 2 apply
    fn dropped(k: usize) -> usize;
    fn ident(s: &str) -> bool;
    fn same_ids(a: &Vec<String>, b: &Vec<String>) -> bool;
    fn receipt(t: &Option<String>, ids: &Vec<String>, st: &str, sids: &Vec<String>) -> bool;
    fn received(ids: &Vec<String>, hm: &Self::B, mids: &Vec<String>, ml: &Self::U, id: &str) -> (u8, usize); // 0 missing, 1 part, 2 turn
    fn judge(f: [bool; 9]) -> u8; // 0 run, 1 same, 2 other, 3 prepared
    fn prune(ids: &Vec<String>, del: &Vec<String>, dr: &Self::B, keep: &str) -> Option<Vec<usize>>;
    fn merge(m: Self::CL, l: &Self::CL) -> Self::CL;
    fn lines(slot: &str, plat: i64, cn: bool, nf: bool, un: bool, mine: &Vec<String>, sess: &Vec<String>, hold: &Vec<String>, req: &Self::B,
             term: &Self::B, key: &Vec<String>, temp: &Self::B, ptemp: &Self::B, title: &Vec<String>, pok: &Self::B, theirs: &Vec<String>,
             tlen: &Self::U) -> Self::CL;
    fn shaped(p: &str, w: bool) -> bool;
    fn ext(p: &str) -> bool;
    fn network(p: &str) -> bool;
    fn keep(found: u8, ext: bool) -> bool; // found: 0 folder, 1 file, 2 missing, 3 unknown
    fn decoded(found: u8) -> u8; // 0 skip, 1 use, 2 fallback
    fn links(r: &str) -> Vec<String>;
    fn plains(r: &str) -> Vec<String>;
    fn hangul(r: &str) -> Option<String>;
}

struct HandLane;
struct SolLane;

macro_rules! std_lane {
    ($lane:ty, $m:ident) => {
        impl Lane for $lane {
            type B = Vec<bool>;
            type U = Vec<usize>;
            type CL = Vec<$m::Cross>;
            fn bools(v: &[bool]) -> Vec<bool> { v.to_vec() }
            fn usizes(v: &[usize]) -> Vec<usize> { v.to_vec() }
            fn crosses(v: &[NCross]) -> Vec<$m::Cross> {
                v.iter().map(|c| $m::Cross { session: c.session.clone(), turn: c.turn.clone(), kind: kind_of_u8!($m, c.kind), title: c.title.clone(),
                    paths: c.paths.clone(), more: c.more, temporary: c.temporary }).collect()
            }
            fn native(c: &Vec<$m::Cross>) -> Vec<NCross> {
                c.iter().map(|x| NCross { session: x.session.clone(), turn: x.turn.clone(), kind: x.kind as u8, title: x.title.clone(),
                    paths: x.paths.clone(), more: x.more, temporary: x.temporary }).collect()
            }
            fn hold(h: &str, o: &str, p: i64) -> bool { $m::hold_above(h, o, p) }
            fn mark(d: bool, c: bool, s: bool) -> u8 { $m::mark_delivered(d, c, s) as u8 }
            fn child(d: bool) -> bool { $m::mark_child_delivered(d) }
            fn extra(d: bool, c: bool, s: bool, a: bool) -> u8 {
                match $m::attempt_extra(d, c, s, a) { None => 0, Some($m::Extra::Correction) => 1, Some($m::Extra::Apply) => 2 }
            }
            fn dropped(k: usize) -> usize { $m::attempts_dropped(k) }
            fn ident(s: &str) -> bool { $m::identifier_ok(s) }
            fn same_ids(a: &Vec<String>, b: &Vec<String>) -> bool { $m::same_ids(a, b) }
            fn receipt(t: &Option<String>, ids: &Vec<String>, st: &str, sids: &Vec<String>) -> bool { $m::receipt_matches(t, ids, st, sids) }
            fn received(ids: &Vec<String>, hm: &Vec<bool>, mids: &Vec<String>, ml: &Vec<usize>, id: &str) -> (u8, usize) {
                match $m::received_request(ids, hm, mids, ml, id) { $m::Recv::Missing => (0, 0), $m::Recv::Part(k) => (1, k), $m::Recv::Turn(t) => (2, t) }
            }
            fn judge(f: [bool; 9]) -> u8 {
                match $m::judge_send($m::SendFacts { stored_live: f[0], stored_same: f[1], state_live: f[2], prepared_given: f[3], prepared_same: f[4],
                    prior_found: f[5], prior_same: f[6], queued_found: f[7], queued_same: f[8] }) {
                    $m::Verdict::Run => 0, $m::Verdict::Same => 1, $m::Verdict::OtherContent => 2, $m::Verdict::PreparedMismatch => 3 }
            }
            fn prune(ids: &Vec<String>, del: &Vec<String>, dr: &Vec<bool>, keep: &str) -> Option<Vec<usize>> { $m::prune_child_results(ids, del, dr, keep) }
            fn merge(m: Vec<$m::Cross>, l: &Vec<$m::Cross>) -> Vec<$m::Cross> { $m::merge_cross_edits(m, l) }
            fn lines(slot: &str, plat: i64, cn: bool, nf: bool, un: bool, mine: &Vec<String>, sess: &Vec<String>, hold: &Vec<String>, req: &Vec<bool>,
                     term: &Vec<bool>, key: &Vec<String>, temp: &Vec<bool>, ptemp: &Vec<bool>, title: &Vec<String>, pok: &Vec<bool>,
                     theirs: &Vec<String>, tlen: &Vec<usize>) -> Vec<$m::Cross> {
                $m::cross_lines(slot, plat, cn, nf, un, mine, sess, hold, req, term, key, temp, ptemp, title, pok, theirs, tlen)
            }
            fn shaped(p: &str, w: bool) -> bool { $m::path_shaped(p, w) }
            fn ext(p: &str) -> bool { $m::has_extension(p) }
            fn network(p: &str) -> bool { $m::is_network(p) }
            fn keep(found: u8, ext: bool) -> bool { $m::keep_found(stat_of_u8!($m, found), ext) }
            fn decoded(found: u8) -> u8 { $m::decoded_verdict(stat_of_u8!($m, found)) as u8 }
            fn links(r: &str) -> Vec<String> { $m::link_paths(r) }
            fn plains(r: &str) -> Vec<String> { $m::plain_paths(r) }
            fn hangul(r: &str) -> Option<String> { $m::hangul_stripped(r) }
        }
    };
}
macro_rules! kind_of_u8 {
    ($m:ident, $k:expr) => { match $k { 0 => $m::CrossKind::Both, 1 => $m::CrossKind::Unsure, 2 => $m::CrossKind::Command, 3 => $m::CrossKind::Terminal, _ => $m::CrossKind::Temporary } };
}
macro_rules! stat_of_u8 {
    ($m:ident, $k:expr) => { match $k { 0 => $m::Stat::Folder, 1 => $m::Stat::File, 2 => $m::Stat::Missing, _ => $m::Stat::Unknown } };
}
std_lane!(HandLane, hand);
#[cfg(not(llvm))]
std_lane!(SolLane, sol);

#[cfg(llvm)]
mod sol_lane {
    use super::*;
    use crate::sol::{self, pruv_elements as pe, pruv_owned::PruvOwned};
    mod pe_element { pub trait Elem: crate::sol::pruv_owned::PruvElement {} impl<T: crate::sol::pruv_owned::PruvElement> Elem for T {} }
    fn owned<T: pe_element::Elem>(v: Vec<T>) -> PruvOwned<T> { let mut o = PruvOwned::with_capacity(v.len()); for x in v { o.push(x); } o }
    fn own(t: &PruvOwned<u8>) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    fn ostr(s: &str) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
    fn ck(k: &pe::CrossKind) -> u8 { match k { pe::CrossKind::Both => 0, pe::CrossKind::Unsure => 1, pe::CrossKind::Command => 2, pe::CrossKind::Terminal => 3, pe::CrossKind::Temporary => 4 } }
    fn cross_of(c: &NCross) -> pe::Cross {
        pe::Cross {
            session: ostr(&c.session),
            turn: match &c.turn { Some(t) => pe::PruvOption::Some(ostr(t)), None => pe::PruvOption::None },
            kind: match c.kind { 0 => pe::CrossKind::Both, 1 => pe::CrossKind::Unsure, 2 => pe::CrossKind::Command, 3 => pe::CrossKind::Terminal, _ => pe::CrossKind::Temporary },
            title: ostr(&c.title),
            paths: owned(c.paths.iter().map(|p| ostr(p)).collect()),
            more: match c.more { Some(n) => pe::PruvOption::Some(n), None => pe::PruvOption::None },
            temporary: c.temporary,
        }
    }
    impl Lane for SolLane {
        type B = PruvOwned<bool>;
        type U = PruvOwned<usize>;
        type CL = PruvOwned<pe::Cross>;
        fn bools(v: &[bool]) -> PruvOwned<bool> { PruvOwned::from_slice(v) }
        fn usizes(v: &[usize]) -> PruvOwned<usize> { PruvOwned::from_slice(v) }
        fn crosses(v: &[NCross]) -> PruvOwned<pe::Cross> { owned(v.iter().map(cross_of).collect()) }
        fn native(c: &PruvOwned<pe::Cross>) -> Vec<NCross> {
            c.as_slice().iter().map(|x| NCross {
                session: own(&x.session),
                turn: match &x.turn { pe::PruvOption::Some(t) => Some(own(t)), pe::PruvOption::None => None },
                kind: ck(&x.kind), title: own(&x.title),
                paths: x.paths.as_slice().iter().map(own).collect(),
                more: match &x.more { pe::PruvOption::Some(n) => Some(*n), pe::PruvOption::None => None },
                temporary: x.temporary,
            }).collect()
        }
        fn hold(h: &str, o: &str, p: i64) -> bool { sol::hold_above(h, o, p) }
        fn mark(d: bool, c: bool, s: bool) -> u8 { sol::mark_delivered(d, c, s) as u8 }
        fn child(d: bool) -> bool { sol::mark_child_delivered(d) }
        fn extra(d: bool, c: bool, s: bool, a: bool) -> u8 {
            match sol::attempt_extra(d, c, s, a) { None => 0, Some(sol::Extra::Correction) => 1, Some(sol::Extra::Apply) => 2 }
        }
        fn dropped(k: usize) -> usize { sol::attempts_dropped(k) }
        fn ident(s: &str) -> bool { sol::identifier_ok(s) }
        fn same_ids(a: &Vec<String>, b: &Vec<String>) -> bool { sol::same_ids(a, b) }
        fn receipt(t: &Option<String>, ids: &Vec<String>, st: &str, sids: &Vec<String>) -> bool { sol::receipt_matches(t, ids, st, sids) }
        fn received(ids: &Vec<String>, hm: &PruvOwned<bool>, mids: &Vec<String>, ml: &PruvOwned<usize>, id: &str) -> (u8, usize) {
            match sol::received_request(ids, hm, mids, ml, id) { sol::Recv::Missing => (0, 0), sol::Recv::Part(k) => (1, k), sol::Recv::Turn(t) => (2, t) }
        }
        fn judge(f: [bool; 9]) -> u8 {
            match sol::judge_send(sol::SendFacts { stored_live: f[0], stored_same: f[1], state_live: f[2], prepared_given: f[3], prepared_same: f[4],
                prior_found: f[5], prior_same: f[6], queued_found: f[7], queued_same: f[8] }) {
                sol::Verdict::Run => 0, sol::Verdict::Same => 1, sol::Verdict::OtherContent => 2, sol::Verdict::PreparedMismatch => 3 }
        }
        fn prune(ids: &Vec<String>, del: &Vec<String>, dr: &PruvOwned<bool>, keep: &str) -> Option<Vec<usize>> { sol::prune_child_results(ids, del, dr, keep) }
        fn merge(m: PruvOwned<pe::Cross>, l: &PruvOwned<pe::Cross>) -> PruvOwned<pe::Cross> { sol::merge_cross_edits(m, l) }
        fn lines(slot: &str, plat: i64, cn: bool, nf: bool, un: bool, mine: &Vec<String>, sess: &Vec<String>, hold: &Vec<String>, req: &PruvOwned<bool>,
                 term: &PruvOwned<bool>, key: &Vec<String>, temp: &PruvOwned<bool>, ptemp: &PruvOwned<bool>, title: &Vec<String>, pok: &PruvOwned<bool>,
                 theirs: &Vec<String>, tlen: &PruvOwned<usize>) -> PruvOwned<pe::Cross> {
            sol::cross_lines(slot, plat, cn, nf, un, mine, sess, hold, req, term, key, temp, ptemp, title, pok, theirs, tlen)
        }
        fn shaped(p: &str, w: bool) -> bool { sol::path_shaped(p, w) }
        fn ext(p: &str) -> bool { sol::has_extension(p) }
        fn network(p: &str) -> bool { sol::is_network(p) }
        fn keep(found: u8, ext: bool) -> bool { sol::keep_found(stat_of_u8!(sol, found), ext) }
        fn decoded(found: u8) -> u8 { sol::decoded_verdict(stat_of_u8!(sol, found)) as u8 }
        fn links(r: &str) -> Vec<String> { sol::link_paths(r) }
        fn plains(r: &str) -> Vec<String> { sol::plain_paths(r) }
        fn hangul(r: &str) -> Option<String> { sol::hangul_stripped(r) }
    }
}

// ---- parsing
struct Tok<'a> { w: Vec<&'a str>, i: usize }
impl<'a> Tok<'a> {
    fn new(line: &'a str) -> Tok<'a> { Tok { w: line.split(' ').collect(), i: 1 } }
    fn next(&mut self) -> &'a str { let t = self.w[self.i]; self.i += 1; t }
    fn flag(&mut self) -> bool { self.next() == "1" }
    fn num<T: std::str::FromStr>(&mut self) -> T where T::Err: std::fmt::Debug { self.next().parse().unwrap() }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn texts(&mut self) -> Vec<String> { let n: usize = self.num(); (0..n).map(|_| self.text()).collect() }
    fn crosses(&mut self) -> Vec<NCross> { let n: usize = self.num(); (0..n).map(|_| parse_cross(self.next())).collect() }
    fn flags(&mut self) -> Vec<bool> { let n: usize = self.num(); (0..n).map(|_| self.flag()).collect() }
}

fn list_answer(l: &[String]) -> String { format!("{}:{}", l.len(), l.iter().map(|p| hex(p)).collect::<Vec<_>>().join(",")) }

// ---- the noteCrossEdits flow: cross_lines, then the host's merges (the main turn, one back line per peer turn)
fn cross_flow<L: Lane>(t: &mut Tok) -> String {
    let slot = t.text();
    let plat: i64 = t.num();
    let (changed_no, no_files, uncertain) = (t.flag(), t.flag(), t.flag());
    let (session_id, back_title) = (t.text(), t.text());
    let back_temp = t.flag();
    let turn_id = t.text();
    let mine = t.texts();
    let initial = t.crosses();
    let n: usize = t.num();
    let (mut sess, mut hold, mut req, mut term, mut key, mut temp, mut ptemp, mut title, mut pok) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut theirs, mut tlen, mut apply, mut inits) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..n {
        sess.push(t.text());
        hold.push(t.text());
        let kind: u8 = t.num();
        req.push(kind == 0);
        term.push(kind == 2);
        key.push(t.text());
        temp.push(t.flag());
        ptemp.push(t.flag());
        title.push(t.text());
        pok.push(t.flag());
        apply.push(t.flag());
        let th = t.texts();
        tlen.push(th.len());
        theirs.extend(th);
        inits.push(t.crosses());
    }
    let out = L::native(&L::lines(&slot, plat, changed_no, no_files, uncertain, &mine, &sess, &hold, &L::bools(&req), &L::bools(&term), &key,
        &L::bools(&temp), &L::bools(&ptemp), &title, &L::bools(&pok), &theirs, &L::usizes(&tlen)));
    let main = L::native(&L::merge(L::crosses(&initial), &L::crosses(&out)));
    let mut ans = cross_list(&main);
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for i in 0..n {
        if !seen.insert(format!("{}:{}", sess[i], hold[i])) { continue; }
        if !pok[i] { continue; }
        let both = out.iter().find(|c| c.kind == 0 && c.session == sess[i] && c.turn.as_deref() == Some(hold[i].as_str()));
        let mut list = inits[i].clone();
        if let Some(b) = both {
            if apply[i] {
                let back = NCross { session: session_id.clone(), turn: Some(turn_id.clone()), kind: 0, title: back_title.clone(), paths: b.paths.clone(),
                    more: b.more, temporary: back_temp };
                list = L::native(&L::merge(L::crosses(&list), &L::crosses(&[back])));
            }
        }
        ans.push('#');
        ans.push_str(&cross_list(&list));
    }
    ans
}

// ---- the mentionedFiles flow over the ported pieces; statSync / percentDecodedPath / samePath are tables here
fn mention<L: Lane>(windows: bool, work: &str, reply: &str, stat: &HashMap<String, u8>, dec: &HashMap<String, String>) -> Vec<String> {
    let verdict = |p: &str| -> u8 { *stat.get(p).unwrap_or(&2) };
    let is_file = |p: &str| -> bool { verdict(p) == 1 };
    let mut files: Vec<String> = Vec::new();
    for path in L::links(reply) {
        if files.len() >= 100 { break; }
        if !L::shaped(&path, windows) || (!work.is_empty() && path == work) { continue; }
        let found = verdict(&path);
        if found == 2 && !L::network(&path) {
            if let Some(d) = dec.get(&path) {
                if L::shaped(d, windows) && !L::network(d) && !(!work.is_empty() && d == work) {
                    let df = verdict(d);
                    let v = L::decoded(df);
                    if v == 0 { continue; }
                    if v == 1 {
                        if !files.contains(d) { files.push(d.clone()); }
                        continue;
                    }
                }
            }
        }
        if !L::keep(found, L::ext(&path)) { continue; }
        if !files.contains(&path) { files.push(path); }
    }
    let mut seen: std::collections::HashSet<String> = files.iter().cloned().collect();
    for raw in L::plains(reply) {
        if files.len() >= 100 { break; }
        let mut candidates = vec![raw.clone()];
        if let Some(s) = L::hangul(&raw) { candidates.push(s); }
        let path = candidates.into_iter().find(|c| L::shaped(c, windows) && is_file(c));
        if let Some(p) = path {
            if !seen.contains(&p) { seen.insert(p.clone()); files.push(p); }
        }
    }
    files
}

fn case<L: Lane>(line: &str) -> String {
    let mut t = Tok::new(line);
    match line.split(' ').next().unwrap() {
        "H" => { let p: i64 = t.num(); let (a, b) = (t.text(), t.text()); tf(L::hold(&a, &b, p)) }
        "M" => { let (d, c, s) = (t.flag(), t.flag(), t.flag()); ["N", "F", "C"][L::mark(d, c, s) as usize].into() }
        "K" => tf(L::child(t.flag())),
        "A" => { let (d, c, s, a) = (t.flag(), t.flag(), t.flag(), t.flag()); ["N", "C", "A"][L::extra(d, c, s, a) as usize].into() }
        "T" => L::dropped(t.num()).to_string(),
        "Z" => { let (a, b) = (t.texts(), t.texts()); tf(L::same_ids(&a, &b)) }
        "R" => {
            let ok = t.flag();
            let has = t.flag();
            let text = t.text();
            let ids = t.texts();
            let (st, sids) = (t.text(), t.texts());
            if !ok { "F".into() } else { tf(L::receipt(&if has { Some(text) } else { None }, &ids, &st, &sids)) }
        }
        "I" => tf(L::ident(&t.text())),
        "Q" => {
            let id = t.text();
            let n: usize = t.num();
            let (mut tids, mut hm, mut ml) = (Vec::new(), Vec::new(), Vec::new());
            for _ in 0..n { tids.push(t.text()); hm.push(t.flag()); ml.push(t.num::<usize>()); }
            let mids = t.texts();
            match L::received(&tids, &L::bools(&hm), &mids, &L::usizes(&ml), &id) { (0, _) => "M".into(), (1, k) => format!("P{k}"), (_, k) => format!("T{k}") }
        }
        "J" => { let f: Vec<bool> = (0..9).map(|_| t.flag()).collect(); ["R", "S", "O", "P"][L::judge(f.try_into().unwrap()) as usize].into() }
        "U" => {
            let keep = t.text();
            let n: usize = t.num();
            let (mut ids, mut del, mut dr) = (Vec::new(), Vec::new(), Vec::new());
            for _ in 0..n { ids.push(t.text()); del.push(t.text()); dr.push(t.flag()); }
            match L::prune(&ids, &del, &L::bools(&dr), &keep) {
                None => "S".into(),
                Some(k) => format!("K{}", k.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")),
            }
        }
        "C" => { let (m, l) = (t.crosses(), t.crosses()); cross_list(&L::native(&L::merge(L::crosses(&m), &L::crosses(&l)))) }
        "X" => cross_flow::<L>(&mut t),
        "N" => { let w = t.flag(); let p = t.text(); format!("{}{}{}", tf(L::shaped(&p, w)), tf(L::ext(&p)), tf(L::network(&p))) }
        "P" => list_answer(&L::links(&t.text())),
        "Y" => list_answer(&L::plains(&t.text())),
        "V" => { let k: u8 = t.num(); let e = t.flag(); tf(L::keep(k, e)) }
        "E" => ["S", "U", "F"][L::decoded(t.num()) as usize].into(),
        "G" => match L::hangul(&t.text()) { None => "N".into(), Some(s) => format!("S{}", hex(&s)) },
        "W" => {
            let w = t.flag();
            let (work, reply) = (t.text(), t.text());
            let n: usize = t.num();
            let mut stat = HashMap::new();
            for _ in 0..n { let p = t.text(); stat.insert(p, match t.next() { "D" => 0u8, "F" => 1, "M" => 2, _ => 3 }); }
            let n: usize = t.num();
            let mut dec = HashMap::new();
            for _ in 0..n { let p = t.text(); if let Some(d) = opt(t.next()) { dec.insert(p, d); } }
            list_answer(&mention::<L>(w, &work, &reply, &stat, &dec))
        }
        k => panic!("case kind {k}"),
    }
}

// ---- perf (smoke)
fn pick(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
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

// the reply of the mention cells: one path per chunk (backtick, link, plain in turn) in prose with Korean text
fn reply_of(paths: usize) -> String {
    let mut r = String::new();
    for k in 0..paths {
        match k % 3 {
            0 => r.push_str(&format!("고친 파일은 `/src/module{k}/part{}.rs:{}` 이고 이어서 확인했어. ", k % 17, 10 + k % 90)),
            1 => r.push_str(&format!("자세한 건 [문서](/docs/guide{k}.md#intro) 와 같은 말이야, 그대로 두면 돼. ")),
            _ => r.push_str(&format!("그리고 /var/log/app{k}.log 도 같이 봤고, 결과는 좋았어요. ")),
        }
    }
    r
}

fn p_mention<L: Lane>(reply: &str) -> usize {
    let (l, p) = (L::links(reply), L::plains(reply));
    l.iter().chain(p.iter()).filter(|x| L::shaped(x, false)).map(|x| x.len()).sum::<usize>() + l.len() + p.len()
}

fn cross_of(k: usize, kind: u8) -> NCross {
    NCross { session: format!("session-{}", k % 25), turn: Some(format!("turn-{}", k % 25)), kind, title: format!("대화 {k}"),
        paths: (0..(k % 7)).map(|j| format!("/work/project/src/file{j}.rs")).collect(), more: if k % 7 > 5 { Some(k % 7 - 5) } else { None }, temporary: false }
}

fn perf(rounds: usize) {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    // mention_candidates: M = a 20 KB reply with 200 paths x 2000, L = a 200 KB reply with 2000 paths x 200
    for (name, paths, calls) in [("mention_M", 200usize, 2000usize), ("mention_L", 2000, 200)] {
        let reply = reply_of(paths);
        cell(name, calls, rounds, &|_| p_mention::<HandLane>(&reply), &|_| p_mention::<SolLane>(&reply));
    }
    // merge_cross_edits M: 50 lines (every key twice) into an empty list, 20000 calls; the input lists are built per call
    let lines: Vec<NCross> = (0..50).map(|k| cross_of(k / 2, [0u8, 2, 3, 4][(k / 2) % 4])).collect();
    let (hl, sl) = (HandLane::crosses(&lines), SolLane::crosses(&lines));
    cell("merge_M", 20000, rounds, &|_| HandLane::merge(HandLane::crosses(&[]), &hl).len(), &|_| SolLane::native(&SolLane::merge(SolLane::crosses(&[]), &sl)).len());
    // prune_child_results: M = 2000 results x 2000 calls, L = 20000 results x 200 (60% finished, ids unique)
    for (name, n, calls) in [("prune_M", 2000usize, 2000usize), ("prune_L", 20000, 200)] {
        let ids: Vec<String> = (0..n).map(|k| format!("result-{k:08}-0000-0000-0000-000000000000")).collect();
        let del: Vec<String> = (0..n).map(|k| if k % 10 < 6 { format!("turn-{}", k % 40) } else { String::new() }).collect();
        let dr: Vec<bool> = (0..n).map(|k| k % 10 == 7).collect();
        let (hb, sb) = (HandLane::bools(&dr), SolLane::bools(&dr));
        cell(name, calls, rounds, &|_| HandLane::prune(&ids, &del, &hb, "turn-3").map_or(0, |v| v.len()), &|_| SolLane::prune(&ids, &del, &sb, "turn-3").map_or(0, |v| v.len()));
    }
    // cross_lines M: 40 concurrent items, 30 own paths, 2000 calls
    let n = 40;
    let sess: Vec<String> = (0..n).map(|k| format!("session-{}", k % 30)).collect();
    let hold: Vec<String> = (0..n).map(|k| format!("hold-{k}")).collect();
    let key: Vec<String> = (0..n).map(|k| if k % 9 == 4 { "/Users/x/other".to_string() } else { "/Users/x/proj".to_string() }).collect();
    let title: Vec<String> = (0..n).map(|k| format!("대화 {k}")).collect();
    let req: Vec<bool> = (0..n).map(|k| k % 3 != 1).collect();
    let term: Vec<bool> = (0..n).map(|k| k % 3 == 2).collect();
    let temp: Vec<bool> = (0..n).map(|k| k % 11 == 5).collect();
    let none: Vec<bool> = vec![false; n];
    let pok: Vec<bool> = (0..n).map(|k| req[k] && k % 2 == 0).collect();
    let mine: Vec<String> = (0..30).map(|k| format!("/Users/x/proj/src/file{k}.rs")).collect();
    let mut theirs = Vec::new();
    let tlen: Vec<usize> = (0..n).map(|k| if pok[k] { let c = 3 + k % 6; for j in 0..c { theirs.push(format!("/Users/x/proj/src/file{}.rs", (j * 4 + k) % 50)); } c } else { 0 }).collect();
    let (hq, hm, hn, ht, hu) = (HandLane::bools(&req), HandLane::bools(&term), HandLane::bools(&none), HandLane::bools(&temp), HandLane::usizes(&tlen));
    let (sq, sm, sn, st, su) = (SolLane::bools(&req), SolLane::bools(&term), SolLane::bools(&none), SolLane::bools(&temp), SolLane::usizes(&tlen));
    let (hp, sp) = (HandLane::bools(&pok), SolLane::bools(&pok));
    cell("cross_lines_M", 2000, rounds,
        &|_| HandLane::lines("/Users/x/proj", 1, false, false, true, &mine, &sess, &hold, &hq, &hm, &key, &ht, &hn, &title, &hp, &theirs, &hu).len(),
        &|_| SolLane::lines("/Users/x/proj", 1, false, false, true, &mine, &sess, &hold, &sq, &sm, &key, &st, &sn, &title, &sp, &theirs, &su).as_slice().len());
    // tiny cells: one scalar decision per call
    let facts = |k: usize| -> [bool; 9] { let b = pick(&mut (0x1234 + k as u64 * 7919), 512); std::array::from_fn(|i| b >> i & 1 == 1) };
    let table: Vec<[bool; 9]> = (0..1000).map(facts).collect();
    cell("judge_send_tiny", 200000, rounds, &|k| HandLane::judge(table[k % 1000]) as usize, &|k| SolLane::judge(table[k % 1000]) as usize);
    cell("mark_delivered_tiny", 200000, rounds, &|k| HandLane::mark(k & 1 == 1, k & 2 == 2, k & 4 == 4) as usize + HandLane::child(k & 1 == 1) as usize,
        &|k| SolLane::mark(k & 1 == 1, k & 2 == 2, k & 4 == 4) as usize + SolLane::child(k & 1 == 1) as usize);
    let (ka, kb) = ("/users/x/workspace/projects".to_string(), "/users/x/workspace/projects/pruv/bench".to_string());
    cell("hold_above_tiny", 200000, rounds, &|_| HandLane::hold(&ka, &kb, 2) as usize + HandLane::hold(&kb, &ka, 2) as usize,
        &|_| SolLane::hold(&ka, &kb, 2) as usize + SolLane::hold(&kb, &ka, 2) as usize);
    let (ids, sids): (Vec<String>, Vec<String>) = ((0..4).map(|k| format!("0123456{k}-89ab-cdef-0123-456789abcdef")).collect(), (0..4).map(|k| format!("0123456{k}-89ab-cdef-0123-456789abcdef")).collect());
    let text = Some("보낼 글 ".repeat(20));
    let st_ = "보낼 글 ".repeat(20);
    cell("receipt_tiny", 200000, rounds, &|_| HandLane::receipt(&text, &ids, &st_, &sids) as usize, &|_| SolLane::receipt(&text, &ids, &st_, &sids) as usize);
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
