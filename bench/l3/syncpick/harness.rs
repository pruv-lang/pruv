#![allow(dead_code, unused_imports)]
// LMAP-UT harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@/syncpick.rs. A text is `x<hex of UTF-8>` (`x` alone is the empty
// text), an absent option `-`, a flag 0 / 1, a version vector `dev=n,dev=n` (`_` empty). Case lines (the answer is on the right):
//   C l r row sess ok busy lpresent ldel lhash lupd me rdel rupd ihash    consider  -> `step:vv:loser` (step I S D A J R L)
//   I kind ikind id iid devok ivv evv ihash ehash shape                  item_ok   -> 0 / 1
//   N hasw loser winner tomb                                             needs_copy -> - / D / E   (turns `id,prompt,reply` joined by `|`)
//   Y title owner                                                        copy_title + title_key -> x<hex>:N|U
//   M key id keys                                                        setting_key_ok -> 0 / 1
//   Z skipped deferred reconciling                                       reconcile_done -> 0 / 1
//   L lang / K own acc thr restarts docs / B own oroot nroot oat nat so cp / F text known /
//   E me origin pp existing prior pk ap sb / A has kmode rkind kname sname rsha ksha / S conflict existing seentext updated
//                                                                        the hydrateSession picks (see judge.mjs)
// The host side of Lair (the item files, the hashes, the stores) is a table or arrives as flags in the case line, the same for every lane.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/syncpick.rs"] mod syncpick;
    pub use self::syncpick::*;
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

type Vv = Vec<(String, u64)>;
type Turn = (String, Option<String>, Option<String>);
fn vvs(v: &Vv) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|(k, n)| format!("{k}={n}")).collect::<Vec<_>>().join(",") } }
fn parse_vv(w: &str) -> Vv { if w == "_" { Vec::new() } else { w.split(',').map(|p| { let (k, n) = p.split_once('=').unwrap(); (k.to_string(), n.parse().unwrap()) }).collect() } }
fn parse_turns(w: &str) -> Vec<Turn> {
    if w == "-" { return Vec::new(); }
    w.split('|').map(|t| { let f: Vec<&str> = t.split(',').collect(); (unhex(f[0]), opt(f[1]), opt(f[2])) }).collect()
}
fn parse_keys(w: &str) -> Vec<String> { if w == "-" { Vec::new() } else { w.split(',').map(unhex).collect() } }

// the answer of a consider call: the loser's version vector counts only where Lair makes a copy
fn consider_text(step: char, vv: &Vv, loser: &Vv, sess: bool, ldel: bool, rdel: bool) -> String {
    let has_loser = sess && ((step == 'R' && !ldel) || (step == 'L' && !rdel));
    format!("{step}:{}:{}", vvs(vv), if has_loser { vvs(loser) } else { "_".into() })
}

trait Lane {
    type V;
    type T;
    type Loc;
    fn vv(v: &Vv) -> Self::V;
    fn turns(t: &[Turn]) -> Self::T;
    fn loc(present: bool, deleted: bool, hash: &Option<String>, updated: &Option<String>) -> Self::Loc;
    fn consider(l: &Self::V, r: &Self::V, row: &Option<String>, sess: bool, ok: bool, busy: bool, local: &Self::Loc, me: &str, rdel: bool, rupd: &str, ihash: &str)
        -> (char, Vv, Vv);
    fn item_ok(kind: &str, ikind: &str, id: &str, iid: &str, devok: bool, ivv: &Self::V, evv: &Self::V, ihash: &str, ehash: &str, shape_ok: bool) -> bool;
    fn needs(loser: &Self::T, hasw: bool, winner: &Self::T, tomb: &[String]) -> u8; // 0 none, 1 diverged, 2 deleted elsewhere
    fn ctitle(title: &str, owner: &Option<String>) -> String;
    fn tkey(owner: &Option<String>) -> bool; // named
    fn setting(key: &str, id: &str, keys: &[String]) -> bool;
    fn recon(s: usize, d: usize, r: bool) -> bool;
    fn kinstr(lang: &Option<String>) -> bool;
    fn ckeep(own: bool, acc: bool, thr: bool, restarts: bool, docs: bool) -> (bool, bool, bool);
    fn bkeep(oroot: &Option<String>, nroot: &Option<String>, oat: &Option<String>, nat: &Option<String>, so: bool, cp: bool) -> (bool, bool);
    fn dropf(is_text: bool, known: bool) -> bool;
    fn ppath(me: bool, origin: &Option<String>, current: &Option<String>, existing: bool) -> Option<String>;
    fn usepp(is_text: bool, absolute: bool) -> bool;
    fn akept(has: bool, kmode: &str, rkind: &str, kname: &str, sname: &str, rsha: &Option<String>, ksha: &Option<String>) -> bool;
    fn execf(pk: &Option<String>, dir: &str, ap: &Option<String>, sb: &Option<String>) -> (String, String, String);
    fn seen(conflict: bool, existing: bool, seen_text: bool, updated: &str) -> Option<String>;
}

struct HandLane;
struct SolLane;

macro_rules! std_lane {
    ($lane:ty, $m:ident) => {
        impl Lane for $lane {
            type V = Vec<$m::Ver>;
            type T = Vec<$m::TurnText>;
            type Loc = $m::Local;
            fn vv(v: &Vv) -> Vec<$m::Ver> { v.iter().map(|(k, n)| $m::Ver { device: k.clone(), n: *n }).collect() }
            fn turns(t: &[Turn]) -> Vec<$m::TurnText> { t.iter().map(|(i, p, r)| $m::TurnText { id: i.clone(), prompt: p.clone(), reply: r.clone() }).collect() }
            fn loc(present: bool, deleted: bool, hash: &Option<String>, updated: &Option<String>) -> $m::Local {
                $m::Local { present, deleted, hash: hash.clone(), updated: updated.clone() }
            }
            fn consider(l: &Vec<$m::Ver>, r: &Vec<$m::Ver>, row: &Option<String>, sess: bool, ok: bool, busy: bool, local: &$m::Local, me: &str, rdel: bool, rupd: &str, ihash: &str)
                -> (char, Vv, Vv) {
                let p = $m::consider(l, r, row, sess, ok, busy, local, me, rdel, rupd, ihash);
                let step = match p.step { $m::Step::Ignore => 'I', $m::Step::Skipped => 'S', $m::Step::Deferred => 'D', $m::Step::ApplyRemote => 'A', $m::Step::Join => 'J',
                    $m::Step::RemoteWins => 'R', $m::Step::LocalWins => 'L' };
                (step, p.vv.iter().map(|v| (v.device.clone(), v.n)).collect(), p.loser_vv.iter().map(|v| (v.device.clone(), v.n)).collect())
            }
            fn item_ok(kind: &str, ikind: &str, id: &str, iid: &str, devok: bool, ivv: &Vec<$m::Ver>, evv: &Vec<$m::Ver>, ihash: &str, ehash: &str, shape_ok: bool) -> bool {
                $m::item_ok(kind, ikind, id, iid, devok, ivv, evv, ihash, ehash, shape_ok)
            }
            fn needs(loser: &Vec<$m::TurnText>, hasw: bool, winner: &Vec<$m::TurnText>, tomb: &[String]) -> u8 {
                match $m::needs_copy(loser, hasw, winner, &tomb.to_vec()) { None => 0, Some($m::CopyWhy::Diverged) => 1, Some($m::CopyWhy::DeletedElsewhere) => 2 }
            }
            fn ctitle(title: &str, owner: &Option<String>) -> String { $m::copy_title(title, owner) }
            fn tkey(owner: &Option<String>) -> bool { matches!($m::title_key(owner), $m::TitleKey::Named) }
            fn setting(key: &str, id: &str, keys: &[String]) -> bool { $m::setting_key_ok(key, id, &keys.to_vec()) }
            fn recon(s: usize, d: usize, r: bool) -> bool { $m::reconcile_done(s, d, r) }
            fn kinstr(lang: &Option<String>) -> bool { $m::keep_instruction(lang) }
            fn ckeep(own: bool, acc: bool, thr: bool, restarts: bool, docs: bool) -> (bool, bool, bool) {
                let k = $m::compaction_keep(own, acc, thr, restarts, docs); (k.account, k.thread_id, k.documents)
            }
            fn bkeep(oroot: &Option<String>, nroot: &Option<String>, oat: &Option<String>, nat: &Option<String>, so: bool, cp: bool) -> (bool, bool) {
                let k = $m::branch_keep(oroot, nroot, oat, nat, so, cp); (k.start_op, k.compare)
            }
            fn dropf(is_text: bool, known: bool) -> bool { $m::drop_folder(is_text, known) }
            fn ppath(me: bool, origin: &Option<String>, current: &Option<String>, existing: bool) -> Option<String> { $m::project_path(me, origin, current, existing) }
            fn usepp(is_text: bool, absolute: bool) -> bool { $m::use_project_path(is_text, absolute) }
            fn akept(has: bool, kmode: &str, rkind: &str, kname: &str, sname: &str, rsha: &Option<String>, ksha: &Option<String>) -> bool {
                $m::attachment_kept(has, kmode, rkind, kname, sname, rsha, ksha)
            }
            fn execf(pk: &Option<String>, dir: &str, ap: &Option<String>, sb: &Option<String>) -> (String, String, String) {
                let e = $m::exec_fields(pk, dir, ap, sb); (e.project_path, e.approval_policy, e.sandbox)
            }
            fn seen(conflict: bool, existing: bool, seen_text: bool, updated: &str) -> Option<String> { $m::seen_at(conflict, existing, seen_text, updated) }
        }
    };
}
std_lane!(HandLane, hand);
#[cfg(not(llvm))]
std_lane!(SolLane, sol);

#[cfg(llvm)]
mod sol_lane {
    use super::*;
    use crate::sol::{self, pruv_elements as pe, pruv_owned::{PruvOwned, PruvText}};
    fn own(t: &PruvText) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    fn ostr(s: &str) -> PruvText { PruvOwned::from_str(&s) }
    fn oopt(o: &Option<String>) -> pe::PruvOption<PruvText> { match o { Some(s) => pe::PruvOption::Some(ostr(s)), None => pe::PruvOption::None } }
    fn ovv(v: &PruvOwned<pe::Ver>) -> Vv { v.as_slice().iter().map(|x| (own(&x.device), x.n)).collect() }
    impl Lane for SolLane {
        type V = PruvOwned<pe::Ver>;
        type T = PruvOwned<pe::TurnText>;
        type Loc = pe::Local;
        fn vv(v: &Vv) -> PruvOwned<pe::Ver> {
            let mut o = PruvOwned::with_capacity(v.len());
            for (k, n) in v { o.push(pe::Ver { device: ostr(k), n: *n }); }
            o
        }
        fn turns(t: &[Turn]) -> PruvOwned<pe::TurnText> {
            let mut o = PruvOwned::with_capacity(t.len());
            for (i, p, r) in t { o.push(pe::TurnText { id: ostr(i), prompt: oopt(p), reply: oopt(r) }); }
            o
        }
        fn loc(present: bool, deleted: bool, hash: &Option<String>, updated: &Option<String>) -> pe::Local { pe::Local { present, deleted, hash: oopt(hash), updated: oopt(updated) } }
        fn consider(l: &PruvOwned<pe::Ver>, r: &PruvOwned<pe::Ver>, row: &Option<String>, sess: bool, ok: bool, busy: bool, local: &pe::Local, me: &str, rdel: bool, rupd: &str, ihash: &str)
            -> (char, Vv, Vv) {
            let p = sol::consider(l, r, row, sess, ok, busy, local, me, rdel, rupd, ihash);
            let step = match p.step { pe::Step::Ignore => 'I', pe::Step::Skipped => 'S', pe::Step::Deferred => 'D', pe::Step::ApplyRemote => 'A', pe::Step::Join => 'J',
                pe::Step::RemoteWins => 'R', pe::Step::LocalWins => 'L' };
            (step, ovv(&p.vv), ovv(&p.loser_vv))
        }
        fn item_ok(kind: &str, ikind: &str, id: &str, iid: &str, devok: bool, ivv: &PruvOwned<pe::Ver>, evv: &PruvOwned<pe::Ver>, ihash: &str, ehash: &str, shape_ok: bool) -> bool {
            sol::item_ok(kind, ikind, id, iid, devok, ivv, evv, ihash, ehash, shape_ok)
        }
        fn needs(loser: &PruvOwned<pe::TurnText>, hasw: bool, winner: &PruvOwned<pe::TurnText>, tomb: &[String]) -> u8 {
            match sol::needs_copy(loser, hasw, winner, tomb) { None => 0, Some(sol::CopyWhy::Diverged) => 1, Some(sol::CopyWhy::DeletedElsewhere) => 2 }
        }
        fn ctitle(title: &str, owner: &Option<String>) -> String { own(&sol::copy_title(title, owner)) }
        fn tkey(owner: &Option<String>) -> bool { matches!(sol::title_key(owner), sol::TitleKey::Named) }
        fn setting(key: &str, id: &str, keys: &[String]) -> bool { sol::setting_key_ok(key, id, keys) }
        fn recon(s: usize, d: usize, r: bool) -> bool { sol::reconcile_done(s, d, r) }
        fn kinstr(lang: &Option<String>) -> bool { sol::keep_instruction(lang) }
        fn ckeep(own: bool, acc: bool, thr: bool, restarts: bool, docs: bool) -> (bool, bool, bool) {
            let k = sol::compaction_keep(own, acc, thr, restarts, docs); (k.account, k.thread_id, k.documents)
        }
        fn bkeep(oroot: &Option<String>, nroot: &Option<String>, oat: &Option<String>, nat: &Option<String>, so: bool, cp: bool) -> (bool, bool) {
            let k = sol::branch_keep(oroot, nroot, oat, nat, so, cp); (k.start_op, k.compare)
        }
        fn dropf(is_text: bool, known: bool) -> bool { sol::drop_folder(is_text, known) }
        fn ppath(me: bool, origin: &Option<String>, current: &Option<String>, existing: bool) -> Option<String> { sol::project_path(me, origin, current, existing) }
        fn usepp(is_text: bool, absolute: bool) -> bool { sol::use_project_path(is_text, absolute) }
        fn akept(has: bool, kmode: &str, rkind: &str, kname: &str, sname: &str, rsha: &Option<String>, ksha: &Option<String>) -> bool {
            sol::attachment_kept(has, kmode, rkind, kname, sname, rsha, ksha)
        }
        fn execf(pk: &Option<String>, dir: &str, ap: &Option<String>, sb: &Option<String>) -> (String, String, String) {
            let e = sol::exec_fields(pk, dir, ap, sb); (e.project_path, e.approval_policy, e.sandbox)
        }
        fn seen(conflict: bool, existing: bool, seen_text: bool, updated: &str) -> Option<String> { sol::seen_at(conflict, existing, seen_text, updated) }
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
    fn opt(&mut self) -> Option<String> { opt(self.next()) }
    fn vv(&mut self) -> Vv { parse_vv(self.next()) }
}

fn case<L: Lane>(line: &str) -> String {
    let mut t = Tok::new(line);
    let kind = t.w[0];
    match kind {
        "C" => {
            let (l, r) = (t.vv(), t.vv());
            let row = t.opt();
            let (sess, ok, busy, lpresent, ldel) = (t.flag(), t.flag(), t.flag(), t.flag(), t.flag());
            let (lhash, lupd) = (t.opt(), t.opt());
            let me = t.next().to_string();
            let rdel = t.flag();
            let (rupd, ihash) = (t.text(), t.text());
            let (lv, rv) = (L::vv(&l), L::vv(&r));
            let loc = L::loc(lpresent, ldel, &lhash, &lupd);
            let (step, vv, loser) = L::consider(&lv, &rv, &row, sess, ok, busy, &loc, &me, rdel, &rupd, &ihash);
            consider_text(step, &vv, &loser, sess, ldel, rdel)
        }
        "I" => {
            let (kind, ikind, id, iid) = (t.text(), t.text(), t.text(), t.text());
            let devok = t.flag();
            let (ivv, evv) = (t.vv(), t.vv());
            let (ihash, ehash) = (t.text(), t.text());
            let shape: u8 = t.num();
            let shape_ok = (shape == 0 || shape == 4) && ihash == "H";
            (L::item_ok(&kind, &ikind, &id, &iid, devok, &L::vv(&ivv), &L::vv(&evv), &ihash, &ehash, shape_ok) as u8).to_string()
        }
        "N" => {
            let hasw = t.flag();
            let (loser, winner) = (parse_turns(t.next()), parse_turns(t.next()));
            let tomb = parse_keys(t.next());
            match L::needs(&L::turns(&loser), hasw, &L::turns(&winner), &tomb) { 0 => "-", 1 => "D", _ => "E" }.to_string()
        }
        "Y" => { let (title, owner) = (t.text(), t.opt()); format!("{}:{}", hex(&L::ctitle(&title, &owner)), if L::tkey(&owner) { "N" } else { "U" }) }
        "M" => { let (key, id) = (t.text(), t.text()); let keys = parse_keys(t.next()); (L::setting(&key, &id, &keys) as u8).to_string() }
        "Z" => { let (s, d, r): (usize, usize, bool) = (t.num(), t.num(), t.flag()); (L::recon(s, d, r) as u8).to_string() }
        "L" => { let lang = t.opt(); (L::kinstr(&lang) as u8).to_string() }
        "K" => {
            let (own, acc, thr, restarts, docs) = (t.flag(), t.flag(), t.flag(), t.flag(), t.flag());
            let (a, th, d) = L::ckeep(own, acc, thr, restarts, docs);
            format!("{},{},{}", a as u8, th as u8, d as u8)
        }
        "B" => {
            let own = t.flag();
            let (oroot, nroot, oat, nat) = (t.opt(), t.opt(), t.opt(), t.opt());
            let (so, cp) = (t.flag(), t.flag());
            if !own { return "0,0".into(); }
            let (s, c) = L::bkeep(&oroot, &nroot, &oat, &nat, so, cp);
            format!("{},{}", s as u8, c as u8)
        }
        "F" => { let (is_text, known) = (t.flag(), t.flag()); ((!L::dropf(is_text, known)) as u8).to_string() }
        "E" => {
            let me = t.flag();
            let origin = t.opt();
            let pp = t.text();
            let (existing, prior) = (t.flag(), t.flag());
            let (pk, ap, sb) = (t.opt(), t.opt(), t.opt());
            let shown = L::ppath(me, &origin, &Some(pp.clone()), existing).unwrap_or(pp);
            let chosen = if L::usepp(true, shown.starts_with('/')) { shown.clone() } else { "/dir".to_string() };
            let keep = existing && prior;
            let (p, a, s) = if keep { L::execf(&pk, &chosen, &ap, &sb) } else { L::execf(&None, &chosen, &None, &None) };
            format!("{}|{}|{}|{}", hex(&shown), hex(&p), hex(&a), hex(&s))
        }
        "A" => {
            let has = t.flag();
            let (kmode, rkind, kname, sname) = (t.next().to_string(), t.next().to_string(), t.next().to_string(), t.next().to_string());
            let (rsha, ksha) = (t.opt(), t.opt());
            (L::akept(has, &kmode, &rkind, &kname, &sname, &rsha, &ksha) as u8).to_string()
        }
        "S" => {
            let (conflict, existing, seen_text) = (t.flag(), t.flag(), t.flag());
            let updated = t.text();
            match L::seen(conflict, existing, seen_text, &updated) {
                Some(v) => hex(&v),
                None => if existing && seen_text { hex("EXS") } else { "-".to_string() },
            }
        }
        c => panic!("bad case {c}"),
    }
}

// ---- perf (smoke): consider on version vectors, needs_copy on turn lists, the small picks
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

fn mkvv(n: usize, bump: u64) -> Vv { (0..n).map(|k| (format!("device-{k:04}-abcdef"), 10 + (k as u64 * 7 + bump) % 13)).collect() }
fn mkturns(n: usize, edit: usize) -> Vec<Turn> {
    (0..n).map(|k| (format!("{:08x}-1111-4222-8333-{:012x}", k, k * 31), Some(format!("질문 {k} please explain")), Some(if edit != 0 && k % edit == 0 { format!("답 {k} changed") } else { format!("답 {k} 설명") }))).collect()
}

fn perf_consider<L: Lane>(n: usize, merge: bool) -> impl Fn(usize) -> usize {
    // a divergent pair: the local version has a bump the remote lacks and the remote one the other way round
    let (mut l, mut r) = (mkvv(n, 0), mkvv(n, 0));
    l[n / 2].1 += 2; r[n / 3].1 += 3;
    let (lv, rv) = (L::vv(&l), L::vv(&r));
    let hash = Some("a".repeat(64));
    let loc = L::loc(true, false, &Some("b".repeat(64)), &Some("2026-12-01T00:00:00.000Z".to_string()));
    let ihash = "c".repeat(64);
    move |_| {
        let (step, vv, loser) = L::consider(&lv, &rv, if merge { &hash } else { &None }, true, true, false, &loc, "device-0001-abcdef", false, "2026-12-02T00:00:00.000Z", &ihash);
        step as usize + vv.len() + loser.len()
    }
}

fn perf_needs<L: Lane>(n: usize) -> impl Fn(usize) -> usize {
    let (a, b) = (mkturns(n, 0), mkturns(n, 0));
    let (la, lb) = (L::turns(&a), L::turns(&b));
    let tomb: Vec<String> = a.iter().map(|t| t.0.clone()).collect();
    let (hl, hw) = (L::turns(&a[..n / 2]), L::turns(&[]));
    move |k| { L::needs(&la, true, &lb, &tomb) as usize + L::needs(&hl, k % 2 == 0, &hw, &tomb) as usize }
}

fn perf_title<L: Lane>() -> impl Fn(usize) -> usize {
    let owner = Some("내 노트북".to_string());
    let anon: Option<String> = None;
    move |k| {
        let o = if k % 4 == 0 { &anon } else { &owner };
        L::ctitle("긴 대화 제목 with some English words", o).len() + L::tkey(o) as usize
    }
}

fn perf_picks<L: Lane>() -> impl Fn(usize) -> usize {
    let owner = Some("/Users/x/proj".to_string());
    let (keys, key) = (vec!["theme".to_string(), "model".to_string(), "language".to_string(), "autoCompact".to_string()], "language".to_string());
    move |k| {
        let (a, b, c) = L::ckeep(k & 1 == 0, k & 2 == 0, k & 4 == 0, k & 8 == 0, k & 16 == 0);
        let e = L::execf(&None, "/Users/x/proj", &Some("never".to_string()), &None);
        L::setting(&key, &key, &keys) as usize + a as usize + b as usize + c as usize + e.0.len() + e.1.len() + e.2.len()
            + L::ppath(k & 1 == 0, &owner, &owner, k & 2 == 0).map_or(0, |s| s.len()) + L::dropf(k & 1 == 0, k & 2 == 0) as usize
            + L::seen(k & 1 == 0, k & 2 == 0, k & 4 == 0, "2026-12-01T00:00:00.000Z").map_or(0, |s| s.len())
    }
}

fn perf(rounds: usize) {
    for (name, n, calls) in [("consider_M", 8usize, 200000usize), ("consider_L", 64, 20000)] {
        let (h, s) = (perf_consider::<HandLane>(n, true), perf_consider::<SolLane>(n, true));
        cell(name, calls, rounds, &h, &s);
    }
    for (name, n, calls) in [("needs_M", 200usize, 2000usize), ("needs_L", 5000, 50)] {
        let (h, s) = (perf_needs::<HandLane>(n), perf_needs::<SolLane>(n));
        cell(name, calls, rounds, &h, &s);
    }
    let (h, s) = (perf_title::<HandLane>(), perf_title::<SolLane>());
    cell("title_M", 200000, rounds, &h, &s);
    let (h, s) = (perf_picks::<HandLane>(), perf_picks::<SolLane>());
    cell("picks_M", 200000, rounds, &h, &s);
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
