#![allow(dead_code, unused_imports)]
// LMAP-UP harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@/gatepaths.rs. Texts are `x<hex of UTF-8>` (`x` alone is the empty
// text), an option text `-` for None, a project `x<id>,x<path>,x<realPath>`, flags 0 / 1. Case lines:
//   K x<kind>                                        classify_app_request_kind     -> V / C / R / P
//   R x<kind> preview                                read_action                   -> V / C / R / P
//   L x<channel> kind action mode raised changes_raised prevent_sleep browser_view   channel_group  -> group letter or -
//   I x<channel>                                     is_registered                 -> T / F
//   V remote participant full phone web x<channel> kind action mode raised changes_raised prevent_sleep browser_view -> 0..4
//   O full participant                               outside_refused               -> T / F
//   S n x<text>                                      the 7 participant predicates (n = 0..6) -> T / F
//   Y x<key>                                         content_key, path_key         -> two of T / F
//   U x<id> x<path>                                  virtual_root                  -> x<hex>
//   Z n project*                                     hide_roots                    -> `x<root>:x<virt>` joined by `|`
//   H x<text> x<key> n project*                      hide (the host walk: a content key leaves a text alone) -> x<hex>
//   E x<text> x<key> n project*                      reveal (same walk)            -> x<hex>
//   P opt                                            is_project_root               -> T / F
//   T opt max                                        clip_title                    -> x<hex> or -
// The host side of Lair (the walk over a value, the request-raise verdicts, the browser view table) is a table or arrives as
// flags in the case line, the same for every lane.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/gatepaths.rs"] mod gatepaths;
    pub use self::gatepaths::*;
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
fn tf(b: bool) -> String { (if b { "T" } else { "F" }).into() }
fn letter(g: u8) -> String { ["V", "C", "R", "P"][g as usize].into() }

#[derive(Clone)]
struct NArgs { kind: Option<String>, action: Option<String>, mode: Option<String>, raised: bool, changes_raised: bool, psleep: bool, bview: bool }
#[derive(Clone)]
struct NProj { id: String, path: String, real: String }

trait Lane {
    fn kind(k: &str) -> u8; // 0 view, 1 change, 2 read-mark, 3 pc-look
    fn read(k: &str, preview: bool) -> u8;
    fn chan(c: &str, a: &NArgs) -> Option<u8>;
    fn registered(c: &str) -> bool;
    fn verdict(remote: bool, part: bool, full: bool, phone: bool, web: bool, c: &str, a: &NArgs) -> u8;
    fn outside(full: bool, part: bool) -> bool;
    fn pset(n: usize, t: &str) -> bool;
    fn content(k: &str) -> bool;
    fn pathk(k: &str) -> bool;
    fn vroot(id: &str, path: &str) -> String;
    fn roots(p: &[NProj]) -> Vec<(String, String)>;
    fn hide(text: &str, key: &str, p: &[NProj]) -> String;
    fn reveal(text: &str, key: &str, p: &[NProj]) -> String;
    fn proot(p: &Option<String>) -> bool;
    fn clip(t: &Option<String>, max: usize) -> Option<String>;
}

struct HandLane;
struct SolLane;

macro_rules! g8 {
    ($m:ident, $g:expr) => { match $g { $m::Group::View => 0, $m::Group::Change => 1, $m::Group::ReadMark => 2, $m::Group::PcLook => 3 } };
}
macro_rules! v8 {
    ($m:ident, $v:expr) => { match $v { $m::Verdict::Pass => 0, $m::Verdict::Participant => 1, $m::Verdict::UnknownAction => 2, $m::Verdict::ViewOnly => 3, $m::Verdict::PcOnly => 4 } };
}
macro_rules! std_lane {
    ($lane:ty, $m:ident) => {
        impl Lane for $lane {
            fn kind(k: &str) -> u8 { g8!($m, $m::classify_app_request_kind(k)) }
            fn read(k: &str, p: bool) -> u8 { g8!($m, $m::read_action(k, p)) }
            fn chan(c: &str, a: &NArgs) -> Option<u8> { $m::channel_group(c, &Self::args(a)).map(|g| g8!($m, g)) }
            fn registered(c: &str) -> bool { $m::is_registered(c) }
            fn verdict(remote: bool, part: bool, full: bool, phone: bool, web: bool, c: &str, a: &NArgs) -> u8 {
                v8!($m, $m::app_action_verdict(remote, part, full, phone, web, c, &Self::args(a)))
            }
            fn outside(full: bool, part: bool) -> bool { $m::outside_refused(full, part) }
            fn pset(n: usize, t: &str) -> bool {
                match n { 0 => $m::is_run_kind(t), 1 => $m::is_run_provider(t), 2 => $m::is_session_read(t), 3 => $m::is_file_target(t),
                    4 => $m::is_project_view_action(t), 5 => $m::is_project_edit_action(t), _ => $m::is_collab_channel(t) }
            }
            fn content(k: &str) -> bool { $m::content_key(k) }
            fn pathk(k: &str) -> bool { $m::path_key(k) }
            fn vroot(id: &str, path: &str) -> String { $m::virtual_root(id, path) }
            fn roots(p: &[NProj]) -> Vec<(String, String)> {
                let r = $m::hide_roots(&Self::projs(p));
                r.iter().map(|x| (x.root.clone(), x.virt.clone())).collect()
            }
            fn hide(text: &str, key: &str, p: &[NProj]) -> String {
                let roots = $m::hide_roots(&Self::projs(p));
                if !key.is_empty() && $m::content_key(key) { text.to_string() } else { $m::hide_text(text, key, &roots) }
            }
            fn reveal(text: &str, key: &str, p: &[NProj]) -> String {
                if !key.is_empty() && $m::content_key(key) { text.to_string() } else { $m::reveal_text(text, key, &Self::projs(p)) }
            }
            fn proot(p: &Option<String>) -> bool { $m::is_project_root(p) }
            fn clip(t: &Option<String>, max: usize) -> Option<String> { $m::clip_title(t, max) }
        }
        impl $lane {
            fn args(a: &NArgs) -> $m::Args {
                $m::Args { kind: a.kind.clone(), action: a.action.clone(), mode: a.mode.clone(), raised: a.raised, changes_raised: a.changes_raised,
                    prevent_sleep_set: a.psleep, browser_view: a.bview }
            }
            fn projs(p: &[NProj]) -> Vec<$m::Proj> { p.iter().map(|x| $m::Proj { id: x.id.clone(), path: x.path.clone(), real_path: x.real.clone() }).collect() }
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
    fn oopt(o: &Option<String>) -> pe::PruvOption<PruvOwned<u8>> { match o { Some(s) => pe::PruvOption::Some(ostr(s)), None => pe::PruvOption::None } }
    fn args(a: &NArgs) -> pe::Args {
        pe::Args { kind: oopt(&a.kind), action: oopt(&a.action), mode: oopt(&a.mode), raised: a.raised, changes_raised: a.changes_raised,
            prevent_sleep_set: a.psleep, browser_view: a.bview }
    }
    fn projs(p: &[NProj]) -> PruvOwned<pe::Proj> {
        let mut o = PruvOwned::with_capacity(p.len());
        for x in p { o.push(pe::Proj { id: ostr(&x.id), path: ostr(&x.path), real_path: ostr(&x.real) }); }
        o
    }
    fn g(x: sol::Group) -> u8 { g8!(sol, x) }
    impl Lane for SolLane {
        fn kind(k: &str) -> u8 { g(sol::classify_app_request_kind(k)) }
        fn read(k: &str, p: bool) -> u8 { g(sol::read_action(k, p)) }
        fn chan(c: &str, a: &NArgs) -> Option<u8> { sol::channel_group(c, &args(a)).map(g) }
        fn registered(c: &str) -> bool { sol::is_registered(c) }
        fn verdict(remote: bool, part: bool, full: bool, phone: bool, web: bool, c: &str, a: &NArgs) -> u8 {
            v8!(sol, sol::app_action_verdict(remote, part, full, phone, web, c, &args(a)))
        }
        fn outside(full: bool, part: bool) -> bool { sol::outside_refused(full, part) }
        fn pset(n: usize, t: &str) -> bool {
            match n { 0 => sol::is_run_kind(t), 1 => sol::is_run_provider(t), 2 => sol::is_session_read(t), 3 => sol::is_file_target(t),
                4 => sol::is_project_view_action(t), 5 => sol::is_project_edit_action(t), _ => sol::is_collab_channel(t) }
        }
        fn content(k: &str) -> bool { sol::content_key(k) }
        fn pathk(k: &str) -> bool { sol::path_key(k) }
        fn vroot(id: &str, path: &str) -> String { own(&sol::virtual_root(id, path)) }
        fn roots(p: &[NProj]) -> Vec<(String, String)> {
            let r = sol::hide_roots(&projs(p));
            r.as_slice().iter().map(|x| (own(&x.root), own(&x.virt))).collect()
        }
        fn hide(text: &str, key: &str, p: &[NProj]) -> String {
            let roots = sol::hide_roots(&projs(p));
            if !key.is_empty() && sol::content_key(key) { text.to_string() } else { own(&sol::hide_text(text, key, &roots)) }
        }
        fn reveal(text: &str, key: &str, p: &[NProj]) -> String {
            if !key.is_empty() && sol::content_key(key) { text.to_string() } else { own(&sol::reveal_text(text, key, &projs(p))) }
        }
        fn proot(p: &Option<String>) -> bool { sol::is_project_root(p) }
        fn clip(t: &Option<String>, max: usize) -> Option<String> { sol::clip_title(t, max) }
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
    fn proj(&mut self) -> NProj { let t = self.next(); let f: Vec<&str> = t.split(',').collect(); NProj { id: unhex(f[0]), path: unhex(f[1]), real: unhex(f[2]) } }
    fn projs(&mut self) -> Vec<NProj> { let n: usize = self.num(); (0..n).map(|_| self.proj()).collect() }
    fn args(&mut self) -> NArgs {
        NArgs { kind: self.opt(), action: self.opt(), mode: self.opt(), raised: self.flag(), changes_raised: self.flag(), psleep: self.flag(), bview: self.flag() }
    }
}

fn case<L: Lane>(line: &str) -> String {
    let mut t = Tok::new(line);
    match line.as_bytes()[0] {
        b'K' => { let k = t.text(); letter(L::kind(&k)) }
        b'R' => { let k = t.text(); let p = t.flag(); letter(L::read(&k, p)) }
        b'L' => { let c = t.text(); let a = t.args(); L::chan(&c, &a).map_or("-".to_string(), letter) }
        b'I' => { let c = t.text(); tf(L::registered(&c)) }
        b'V' => {
            let (remote, part, full, phone, web) = (t.flag(), t.flag(), t.flag(), t.flag(), t.flag());
            let c = t.text();
            let a = t.args();
            L::verdict(remote, part, full, phone, web, &c, &a).to_string()
        }
        b'O' => { let (f, p) = (t.flag(), t.flag()); tf(L::outside(f, p)) }
        b'S' => { let n: usize = t.num(); let x = t.text(); tf(L::pset(n, &x)) }
        b'Y' => { let k = t.text(); format!("{}{}", tf(L::content(&k)), tf(L::pathk(&k))) }
        b'U' => { let (id, p) = (t.text(), t.text()); hex(&L::vroot(&id, &p)) }
        b'Z' => { let p = t.projs(); L::roots(&p).iter().map(|(r, v)| format!("{}:{}", hex(r), hex(v))).collect::<Vec<_>>().join("|") }
        b'H' => { let (x, k) = (t.text(), t.text()); let p = t.projs(); hex(&L::hide(&x, &k, &p)) }
        b'E' => { let (x, k) = (t.text(), t.text()); let p = t.projs(); hex(&L::reveal(&x, &k, &p)) }
        b'P' => { let o = t.opt(); tf(L::proot(&o)) }
        b'T' => { let o = t.opt(); let m: usize = t.num(); L::clip(&o, m).map_or("-".to_string(), |s| hex(&s)) }
        c => panic!("bad case {}", c as char),
    }
}

// ---- perf (smoke): the channel table, the key tests, hide / reveal over a prose text, the title clip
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

fn prose(n: usize, projs: &[NProj]) -> String {
    let mut r = String::new();
    for k in 0..n {
        match k % 4 {
            0 => r.push_str(&format!("고친 파일은 {}/src/mod{k}/part.rs 이고 이어서 확인했어. ", projs[k % projs.len()].path)),
            1 => r.push_str(&format!("see {}\\docs\\guide{k}.md and the notes. ", projs[k % projs.len()].real)),
            2 => r.push_str("그대로 두면 돼, nothing else changed here. "),
            _ => r.push_str(&format!("/var/log/app{k}.log 도 같이 봤고 😀 결과는 좋았어요. ")),
        }
    }
    r
}

fn p_hide<L: Lane>(text: &str, projs: &[NProj]) -> usize {
    L::hide(text, "message", projs).len() + L::hide("/work/alpha/src/main.rs", "path", projs).len() + L::hide("/etc/passwd", "absPath", projs).len()
}

fn p_reveal<L: Lane>(texts: &[String], projs: &[NProj]) -> usize {
    texts.iter().map(|t| L::reveal(t, "path", projs).len()).sum()
}

fn perf(rounds: usize) {
    let projs: Vec<NProj> = (0..4).map(|k| NProj { id: format!("p{k}0000000-0000-0000-0000-00000000000{k}"), path: format!("/work/alpha{k}/proj/"), real: format!("/private/work/alpha{k}/proj") }).collect();
    // hide_text: M = a 20 KB reply x 2000 calls, L = a 200 KB reply x 200 calls
    for (name, n, calls) in [("hide_M", 200usize, 2000usize), ("hide_L", 2000, 200)] {
        let text = prose(n, &projs);
        cell(name, calls, rounds, &|_| p_hide::<HandLane>(&text, &projs), &|_| p_hide::<SolLane>(&text, &projs));
    }
    // reveal_text: 64 virtual paths x 4000 calls
    let virts: Vec<String> = (0..64).map(|k| format!("/shared/p{}0000000-0000-0000-0000-00000000000{}/proj/src/dir{k}/file{k}.rs", k % 4, k % 4)).collect();
    cell("reveal_M", 4000, rounds, &|_| p_reveal::<HandLane>(&virts, &projs), &|_| p_reveal::<SolLane>(&virts, &projs));
    // channel_group / app_action_verdict over a spread of channels: the table scans
    let chans: Vec<String> = ["lair:request", "lair:notes", "lair:session-turns", "lair:project-files", "remote:browser", "lair:remote-enable", "lair:capture-save",
        "remote:update", "lair:history-list", "lair:unknown-channel", "lair:comments", "remote:host-admin", "lair:app-setting-get", "lair:dictation-model-download"]
        .iter().map(|s| s.to_string()).collect();
    let a = NArgs { kind: Some("list".into()), action: Some("status".into()), mode: None, raised: false, changes_raised: false, psleep: false, bview: true };
    cell("verdict_tiny", 20000, rounds, &|k| chans.iter().map(|c| HandLane::verdict(k & 1 == 0, false, k & 2 == 0, k & 4 == 0, false, c, &a) as usize).sum(),
        &|k| chans.iter().map(|c| SolLane::verdict(k & 1 == 0, false, k & 2 == 0, k & 4 == 0, false, c, &a) as usize).sum());
    // path_key / content_key over key names
    let keys: Vec<&str> = vec!["path", "text", "absPath", "files", "name", "targetDir", "existingFile", "from", "to", "query", "realPathHint", "title", "folderName", "projectRootKey"];
    cell("keys_tiny", 40000, rounds, &|_| keys.iter().map(|k| HandLane::pathk(k) as usize + HandLane::content(k) as usize).sum(),
        &|_| keys.iter().map(|k| SolLane::pathk(k) as usize + SolLane::content(k) as usize).sum());
    // virtual_root / is_project_root / clip_title
    cell("vroot_tiny", 40000, rounds, &|_| HandLane::vroot("11111111-2222-3333-4444-555555555555", "/Users/x/workspace/projects/pruv/").len(),
        &|_| SolLane::vroot("11111111-2222-3333-4444-555555555555", "/Users/x/workspace/projects/pruv/").len());
    let title = Some("  보낼 글 제목이 조금 긴 편이야 😀 with some English words in the middle of it  ".to_string());
    cell("clip_tiny", 40000, rounds, &|_| HandLane::clip(&title, 40).map_or(0, |s| s.len()), &|_| SolLane::clip(&title, 40).map_or(0, |s| s.len()));
    let root_text = Some("././/./".to_string());
    cell("proot_tiny", 100000, rounds, &|_| HandLane::proot(&root_text) as usize, &|_| SolLane::proot(&root_text) as usize);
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
