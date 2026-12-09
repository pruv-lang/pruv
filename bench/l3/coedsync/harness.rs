#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Neutral case data; each lane's `ty` module turns it into that lane's records before any timed run.
#[derive(Clone, Copy)]
pub struct PeerD { pub participant: bool, pub role: u8, pub answer: u8 }

// role: 0 owner, 1 editor, 2 viewer. answer: 0 gone, 1 stale, 2 has editor, 3 has viewer.
macro_rules! common {
    ($r:path) => {
        use $r as R;
        pub fn role_in(r: u8) -> R { match r { 0 => R::Owner, 1 => R::Editor, _ => R::Viewer } }
        pub fn role_name(r: R) -> &'static str { match r { R::Owner => "owner", R::Editor => "editor", R::Viewer => "viewer" } }
        pub fn window(len: usize, version: usize, base: usize) -> (usize, usize, usize) {
            let w = sol::window(len, version, base);
            (w.version, w.drop, w.history_base)
        }
        pub fn replacement(old: &str, next: &str) -> Option<(usize, usize, String)> {
            sol::replacement(old, next).map(|c| (c.from, c.to, c.insert))
        }
        pub fn replacement_len(old: &str, next: &str) -> usize {
            sol::replacement(old, next).map_or(0, |c| c.from + c.to + c.insert.len())
        }
    };
}

// hand: Answer::Has(Role) and &[Peer]; rs/rust: fieldless Answer + answer_role (LMAPPLAN111-G1) and &Vec<Peer>;
// rs/llvm: the same records in pruv_elements behind PruvOwned.
#[cfg(lane_hand)]
mod ty {
    use super::{sol, PeerD};
    common!(sol::Role);
    pub type Peers = Vec<sol::Peer>;
    pub fn peers(list: &[PeerD]) -> Peers {
        list.iter().map(|p| sol::Peer {
            kind: if p.participant { sol::Kind::Participant } else { sol::Kind::Owner },
            role: role_in(p.role),
            answer: match p.answer { 0 => sol::Answer::Gone, 1 => sol::Answer::Stale, 2 => sol::Answer::Has(R::Editor), _ => sol::Answer::Has(R::Viewer) },
        }).collect()
    }
    pub fn recheck(p: &Peers) -> (Vec<usize>, Vec<(usize, &'static str)>, Vec<usize>, usize) {
        let r = sol::recheck(p);
        (r.removed, r.role_set.iter().map(|s| (s.at, role_name(s.role))).collect(), r.stale, r.changed)
    }
    pub fn recheck_len(p: &Peers) -> usize {
        let r = sol::recheck(p);
        r.removed.len() + r.role_set.len() + r.stale.len() + r.changed
    }
    pub fn sweep(last: &[i64], now: i64) -> Vec<usize> { sol::sweep(last, now) }
    pub fn sweep_len(last: &[i64], now: i64) -> usize { sol::sweep(last, now).len() }
}

#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::{sol, PeerD};
    common!(sol::Role);
    pub type Peers = Vec<sol::Peer>;
    pub fn peers(list: &[PeerD]) -> Peers {
        list.iter().map(|p| sol::Peer {
            kind: if p.participant { sol::Kind::Participant } else { sol::Kind::Owner },
            role: role_in(p.role),
            answer: match p.answer { 0 => sol::Answer::Gone, 1 => sol::Answer::Stale, _ => sol::Answer::Has },
            answer_role: if p.answer == 2 { R::Editor } else { R::Viewer },
        }).collect()
    }
    pub fn recheck(p: &Peers) -> (Vec<usize>, Vec<(usize, &'static str)>, Vec<usize>, usize) {
        let r = sol::recheck(p);
        (r.removed, r.role_set.iter().map(|s| (s.at, role_name(s.role))).collect(), r.stale, r.changed)
    }
    pub fn recheck_len(p: &Peers) -> usize {
        let r = sol::recheck(p);
        r.removed.len() + r.role_set.len() + r.stale.len() + r.changed
    }
    pub fn sweep(last: &[i64], now: i64) -> Vec<usize> { sol::sweep(last, now) }
    pub fn sweep_len(last: &[i64], now: i64) -> usize { sol::sweep(last, now).len() }
}

#[cfg(lane_llvm)]
mod ty {
    use super::{sol, PeerD};
    use sol::pruv_elements as e;
    use sol::pruv_owned::PruvOwned;
    common!(sol::Role);
    fn erole_in(r: u8) -> e::Role { match r { 0 => e::Role::Owner, 1 => e::Role::Editor, _ => e::Role::Viewer } }
    fn erole_name(r: e::Role) -> &'static str { match r { e::Role::Owner => "owner", e::Role::Editor => "editor", e::Role::Viewer => "viewer" } }
    pub type Peers = PruvOwned<e::Peer>;
    pub fn peers(list: &[PeerD]) -> Peers {
        let mut out = PruvOwned::with_capacity(list.len());
        for p in list {
            out.push(e::Peer {
                kind: if p.participant { e::Kind::Participant } else { e::Kind::Owner },
                role: erole_in(p.role),
                answer: match p.answer { 0 => e::Answer::Gone, 1 => e::Answer::Stale, _ => e::Answer::Has },
                answer_role: if p.answer == 2 { e::Role::Editor } else { e::Role::Viewer },
            });
        }
        out
    }
    pub fn recheck(p: &Peers) -> (Vec<usize>, Vec<(usize, &'static str)>, Vec<usize>, usize) {
        let r = sol::recheck(p);
        (r.removed.as_slice().to_vec(), r.role_set.as_slice().iter().map(|s| (s.at, erole_name(s.role))).collect(),
            r.stale.as_slice().to_vec(), r.changed)
    }
    pub fn recheck_len(p: &Peers) -> usize {
        let r = sol::recheck(p);
        r.removed.len() + r.role_set.len() + r.stale.len() + r.changed
    }
    pub fn sweep(last: &[i64], now: i64) -> Vec<usize> { sol::sweep(last, now).as_slice().to_vec() }
    pub fn sweep_len(last: &[i64], now: i64) -> usize { sol::sweep(last, now).len() }
}
use ty::*;

pub fn hex(s: &str) -> String {
    if s.is_empty() { return "-".to_string(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let bytes: Vec<u8> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn list(v: &[usize]) -> String {
    if v.is_empty() { "-".to_string() } else { v.iter().map(|i| i.to_string()).collect::<Vec<_>>().join("+") }
}

fn case(line: &str) -> String {
    let f: Vec<&str> = line.split('\t').collect();
    match f[0] {
        "W" => {
            let (v, d, b) = window(f[1].parse().unwrap(), f[2].parse().unwrap(), f[3].parse().unwrap());
            format!("{v},{d},{b}")
        }
        "R" => match replacement(&unhex(f[1]), &unhex(f[2])) {
            None => "~".to_string(),
            Some((from, to, insert)) => format!("{from},{to},{}", hex(&insert)),
        },
        "K" => {
            let n: usize = f[1].parse().unwrap();
            let list_d: Vec<PeerD> = f[2..2 + n].iter().map(|t| {
                let b = t.as_bytes();
                PeerD { participant: b[0] == b'P', role: b[1] - b'0', answer: b[2] - b'0' }
            }).collect();
            let (removed, set, stale, changed) = recheck(&peers(&list_d));
            let set = if set.is_empty() { "-".to_string() } else { set.iter().map(|(i, r)| format!("{i}:{r}")).collect::<Vec<_>>().join("+") };
            format!("{}|{}|{}|{}", list(&removed), set, list(&stale), changed)
        }
        "S" => {
            let now: i64 = f[1].parse().unwrap();
            let n: usize = f[2].parse().unwrap();
            let last: Vec<i64> = f[3..3 + n].iter().map(|t| t.parse().unwrap()).collect();
            list(&sweep(&last, now))
        }
        other => panic!("unknown op {other}"),
    }
}

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
struct Counting;
fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}

// A document of about `size` bytes: Korean and ASCII lines with an emoji now and then (all UTF-16 widths).
fn doc(size: usize) -> String {
    let mut s = String::with_capacity(size + 64);
    let mut i = 0usize;
    while s.len() < size {
        s.push_str(&format!("{i:05} 공동 편집 줄 line {} 😀\n", i * 7919 % 1000));
        i += 1;
    }
    s
}
fn edited(base: &str) -> String {
    let mid = base.len() / 2;
    let mut cut = mid;
    while !base.is_char_boundary(cut) { cut += 1; }
    format!("{}바뀐 글 changed 😁{}", &base[..cut], &base[cut..])
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // replacement M: 64 KiB text, one edit in the middle, 1e4 calls; L: 1 MiB, 1e2 calls.
    for (name, size, calls) in [("replacement M", 64 * 1024, 10_000usize), ("replacement L", 1024 * 1024, 100)] {
        let old = doc(size);
        let next = edited(&old);
        cell(name, rounds, || {
            let mut sum = 0usize;
            for _ in 0..calls { sum += black_box(replacement_len(black_box(&old), black_box(&next))); }
            sum
        });
    }
    // recheck M: 64 peers (16 owners, 48 participants: stale / gone / same role / new role), 1e6 calls.
    let list: Vec<PeerD> = (0..64usize).map(|i| PeerD { participant: i % 4 != 0, role: (1 + i % 2) as u8, answer: (i % 7 % 4) as u8 }).collect();
    let ps = peers(&list);
    cell("recheck M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..1_000_000usize { sum += black_box(recheck_len(black_box(&ps))); }
        sum
    });
    // sweep M: 64 peers, a quarter silent past the timeout, 1e6 calls.
    let now = 1_700_000_100_000i64;
    let last: Vec<i64> = (0..64i64).map(|i| if i % 4 == 1 { now - 45_001 - i } else { now - 44_000 + i }).collect();
    cell("sweep M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(sweep_len(black_box(&last), black_box(now + (i % 2) as i64))); }
        sum
    });
    // window S: 1e7 commits around the 2000-update cap.
    cell("window S", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000_000usize {
            let (v, d, b) = window(black_box(1995 + i % 9), black_box(i), black_box(i / 3));
            sum = sum.wrapping_add(v + d + b);
        }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
