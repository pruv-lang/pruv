#![allow(dead_code, unused_imports, unused_mut)]
// LMAP-EV harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes on host_id_ok
// (L 100,000 ids), the readMetadata glue ending in metadata_code (L 100,000 records) and children_survive (M 1,000 calls
// over 200 children), over seeded inputs.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. No entry returns a Vec, so OUTIMPL stays empty.
// The macros are the host glue (README "Host"): they call the entries in the TS order on what the case's world gives,
// and print the refusal as `kind:key` (the host throws DataLockError(kind, .., wire(key))). The same glue runs on both
// lanes, only the entries differ.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;
@OUTIMPL@

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn ints(&mut self) -> Vec<i64> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(|v| v.parse().unwrap()).collect() } }
}

const UNKNOWN_ID: &str = "미확보";
const ABSENT: i64 = 0;
const ALIVE: i64 = 1;
const PRESENCE: [&str; 3] = ["absent", "alive", "unknown"];
const START_TIME_UNKNOWN: i64 = 50;

// refusal code -> `kind:key` (README "Codes"); 0 ok, 1 null
fn verdict(code: i64) -> String {
    let s = match code {
        0 => "ok", 1 => "null",
        10 => "io:metaReadFailed", 11 => "kind:metaSymlink", 12 => "kind:fileNotRegular", 13 => "kind:fileLinks",
        14 => "permission:fileMode", 15 => "permission:unixUser", 16 => "permission:fileOwner", 17 => "corruption:metaFormat",
        18 => "corruption:metaReleasedAt", 19 => "corruption:metaHelper", 20 => "corruption:metaBackend",
        21 => "corruption:metaCleanup", 22 => "corruption:metaChildren", 23 => "corruption:metaChild",
        30 => "kind:pathEmpty", 31 => "kind:dirNotFound", 32 => "io:dirStatFailed", 33 => "kind:dirNotDirectory",
        34 => "kind:pathSymlink", 35 => "io:inputPathFailed", 37 => "permission:dirOwner", 38 => "permission:dirMode",
        39 => "kind:notLocalFs", 40 => "io:fsCheckFailed",
        50 => "io:startTimeUnknown", 51 => "contention:inUse", 52 => "stale-owner:ownerUnknown",
        53 => "stale-owner:childAlive", 54 => "stale-owner:childUnknown",
        _ => return format!("code:{code}"),
    };
    s.to_string()
}

// One readMetadata record as host fields (run.py meta_tokens order).
#[derive(Clone)]
struct Meta {
    stat_err: i64, is_link: bool, mode: i64, nlink: i64, uid_known: bool, uid: i64, me: i64, read_err: i64,
    parsed_ok: bool, version_one: bool, pid: i64, start: i64, nonce_kind: i64, nonce: String, acquired: i64, released: i64,
    h: [i64; 7], b: [i64; 6], c: [i64; 5], ch_kind: i64, ch: Vec<i64>, ch_pid: Vec<i64>, ch_start: Vec<i64>,
}
fn parse_meta(t: &mut Toks) -> Meta {
    Meta {
        stat_err: t.int(), is_link: t.flag(), mode: t.int(), nlink: t.int(), uid_known: t.flag(), uid: t.int(), me: t.int(),
        read_err: t.int(), parsed_ok: t.flag(), version_one: t.flag(), pid: t.int(), start: t.int(), nonce_kind: t.int(),
        nonce: t.text(), acquired: t.int(), released: t.int(),
        h: [t.int(), t.int(), t.int(), t.int(), t.int(), t.int(), t.int()],
        b: [t.int(), t.int(), t.int(), t.int(), t.int(), t.int()],
        c: [t.int(), t.int(), t.int(), t.int(), t.int()],
        ch_kind: t.int(), ch: t.ints(), ch_pid: t.ints(), ch_start: t.ints(),
    }
}

// readMetadata glue: assertRegularFile (0o600) first, then the record blocks, then the order of l208-249
macro_rules! meta {
    ($m:ident, $x:expr) => {{
        let x: &Meta = $x;
        let regular = $m::regular_code(x.mode, x.nlink, 384, x.uid_known, x.uid, x.me);
        let h = $m::helper_ok(x.h[0], x.h[1], x.h[2], x.h[3], x.h[4], x.h[5], x.h[6]);
        let b = $m::backend_ok(x.b[0], x.b[1], x.b[2], x.b[3], x.b[4], x.b[5]);
        let c = $m::cleanup_ok(x.c[0], x.c[1], x.c[2], x.c[3], x.c[4]);
        let ch = $m::children_code(x.ch_kind, &x.ch, &x.ch_pid, &x.ch_start);
        $m::metadata_code(x.stat_err, x.is_link, regular, x.read_err, x.parsed_ok, x.version_one, x.pid, x.start,
            x.nonce_kind, &x.nonce, x.acquired, x.released, h, b, c, ch)
    }};
}

// probeProcess world of one pid: kill errno, start id known, observed start id
struct Proc { kill: i64, known: bool, observed: String }
fn parse_proc(t: &mut Toks) -> Proc { Proc { kill: t.int(), known: t.flag(), observed: t.text() } }

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "H" => ($m::host_id_ok(&t.text()) as i64).to_string(),
            "R" => {
                let input = t.text();
                let real_ok = t.flag();
                let path = t.text();
                let v: Vec<i64> = (0..13).map(|_| t.int()).collect();
                verdict($m::resolve_code(&input, real_ok, &path, v[0] != 0, v[1] != 0, v[2] != 0, v[3] != 0, v[4] != 0,
                    v[5] != 0, v[6], v[7], v[8], v[9] != 0, v[10] != 0, v[11] != 0, v[12]))
            }
            "M" => { let x = parse_meta(&mut t); verdict(meta!($m, &x)) }
            "P" => {
                let pid = t.int();
                let p = parse_proc(&mut t);
                let start = t.text();
                let c = $m::probe_code(pid, p.kill, p.known, &p.observed, &start);
                let a = $m::process_alive(pid, p.kill, p.known, &p.observed, &start);
                format!("{}.{}", PRESENCE[c as usize], a as i64)
            }
            "T" => {
                let pid = t.int();
                let now_boot = t.text();
                let entry_boot = t.text();
                let entry_start = t.text();
                let p = parse_proc(&mut t);
                let c = $m::helper_code(pid, &now_boot, &entry_boot, p.kill, &entry_start, p.known, &p.observed, UNKNOWN_ID);
                if c == ABSENT { PRESENCE[c as usize].to_string() } else { format!("{}.{}", PRESENCE[c as usize], $m::block_code(c)) }
            }
            "V" => {
                let has_meta = t.flag();
                let self_known = t.flag();
                let self_start = t.text();
                let meta_pid = t.int();
                let my_pid = t.int();
                let meta_start = t.text();
                let released_present = t.flag();
                let released = t.text();
                let o = parse_proc(&mut t);
                let n = t.int();
                let mut pres = Vec::new();
                for _ in 0..n {
                    let pid = t.int();
                    let p = parse_proc(&mut t);
                    let start = t.text();
                    pres.push($m::probe_code(pid, p.kill, p.known, &p.observed, &start));
                }
                let owner = $m::probe_code(meta_pid, o.kill, o.known, &o.observed, &meta_start);
                verdict($m::previous_code(has_meta, self_known, &self_start, meta_pid, my_pid, &meta_start, released_present,
                    &released, owner, &pres))
            }
            "N" => {
                let n = t.int();
                let mut pres = Vec::new();
                for _ in 0..n.max(0) {
                    let pid = t.int();
                    let p = parse_proc(&mut t);
                    let start = t.text();
                    pres.push($m::probe_code(pid, p.kill, p.known, &p.observed, &start));
                }
                verdict($m::children_survive(&pres))
            }
            "B" => {
                let has_prev = t.flag();
                let self_known = t.flag();
                let self_start = t.text();
                let prev_pid = t.int();
                let my_pid = t.int();
                let prev_start = t.text();
                let f: Vec<bool> = (0..4).map(|_| t.flag()).collect();
                let mask = $m::carry_mask(has_prev, self_known, &self_start, prev_pid, my_pid, &prev_start, f[0], f[1], f[2], f[3]);
                if mask == -START_TIME_UNKNOWN { verdict(START_TIME_UNKNOWN) } else { mask.to_string() }
            }
            "Q" => {
                // checkPreviousBackend with Date.now counting 0, 1, 2 ..: deadline = 0 + wait, poll k checks now = 2k + 1
                let has_entry = t.flag();
                let wait = t.int();
                let pid = t.int();
                let entry_start = t.text();
                let entry_boot = t.text();
                let n = t.int() as usize;
                let polls: Vec<(String, Proc)> = (0..n).map(|_| { let b = t.text(); (b, parse_proc(&mut t)) }).collect();
                let mut k = 0usize;
                let mut clears = 0;
                let state = loop {
                    let presence = if has_entry {
                        let (boot, p) = &polls[k.min(n - 1)];
                        $m::helper_code(pid, boot, &entry_boot, p.kill, &entry_start, p.known, &p.observed, UNKNOWN_ID)
                    } else { ABSENT };
                    match $m::poll_code(has_entry, presence, 2 * k as i64 + 1, wait) {
                        0 => break "clear",
                        1 => { clears += 1; break "clear" }
                        2 => break PRESENCE[presence as usize],
                        _ => k += 1,
                    }
                };
                format!("{state}|{clears}")
            }
            "F" => {
                let present = t.flag();
                let current = t.text();
                let entry = t.text();
                // forgetPreviousBackend: on a match the host clears the entry (the lock stub returns true)
                if $m::forget_ok(present, &current, &entry) { "1|1".to_string() } else { "0|0".to_string() }
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Rng(u64);
impl Rng { fn next(&mut self, n: u64) -> i64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((self.0 >> 33) % n) as i64 } }

const HEX: &[u8] = b"0123456789abcdefABCDEF";
fn ids_input(n: usize, seed: u64) -> Vec<String> {
    let mut r = Rng(seed);
    (0..n).map(|_| {
        let mut b: Vec<u8> = (0..36).map(|k| if k == 8 || k == 13 || k == 18 || k == 23 { b'-' } else { HEX[r.next(22) as usize] }).collect();
        // one in four is broken late (a full walk that fails), one in eight early
        match r.next(8) { 0 | 1 => b[30] = b'g', 2 => b[0] = b'-', _ => {} }
        String::from_utf8(b).unwrap()
    }).collect()
}
fn metas_input(n: usize, seed: u64) -> Vec<Meta> {
    let mut r = Rng(seed);
    let ids = ids_input(64, seed + 1);
    (0..n).map(|_| {
        let good = r.next(10) != 0;
        let m = |r: &mut Rng, v: i64| if good || r.next(4) != 0 { v } else { r.next(7) };
        let nch = r.next(4) as usize;
        Meta {
            stat_err: if r.next(50) == 0 { 1 } else { 0 }, is_link: false, mode: 33152, nlink: 1, uid_known: true, uid: 501,
            me: 501, read_err: 0, parsed_ok: true, version_one: true, pid: 3, start: 4, nonce_kind: 4,
            nonce: ids[r.next(64) as usize].clone(), acquired: 4, released: m(&mut r, 4),
            h: [m(&mut r, 6), 4, 4, 3, 4, 4, r.next(4)], b: [m(&mut r, 6), 4, 4, 3, 4, 4], c: [m(&mut r, 6), 4, 2, 5, 5],
            ch_kind: 5, ch: (0..nch).map(|_| m(&mut r, 6)).collect(), ch_pid: vec![3; nch], ch_start: vec![4; nch],
        }
    }).collect()
}
fn children_input(seed: u64) -> Vec<Vec<i64>> {
    // 16 lists of 200 presences: mostly all absent (a full walk), some with an alive / unknown child late
    let mut r = Rng(seed);
    (0..16).map(|k| {
        let mut v = vec![ABSENT; 200];
        if k % 4 == 1 { v[150 + r.next(50) as usize] = ALIVE; }
        if k % 4 == 2 { v[150 + r.next(50) as usize] = 2; }
        v
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $tag:literal, $ids:expr, $metas:expr, $ch:expr) => {{
        let ids: &'static Vec<String> = $ids;
        let metas: &'static Vec<Meta> = $metas;
        let ch: &'static Vec<Vec<i64>> = $ch;
        let v: Vec<(String, String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("host_id_ok_{}", $tag), "100000".into(), ids.len(), Box::new(move || {
                let mut sum = 0u64;
                for s in ids.iter() { sum += $m::host_id_ok(black_box(s)) as u64; }
                sum
            })),
            (format!("metadata_code_{}", $tag), "100000".into(), metas.len(), Box::new(move || {
                let mut sum = 0u64;
                for x in metas.iter() { sum += meta!($m, black_box(x)) as u64; }
                sum
            })),
            (format!("children_survive_{}", $tag), "200".into(), 1000, Box::new(move || {
                let mut sum = 0u64;
                for k in 0..1000 { sum += $m::children_survive(black_box(&ch[k % ch.len()])) as u64; }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize) {
    let ids: &'static Vec<String> = Box::leak(Box::new(ids_input(100000, 7)));
    let metas: &'static Vec<Meta> = Box::leak(Box::new(metas_input(100000, 11)));
    let ch: &'static Vec<Vec<i64>> = Box::leak(Box::new(children_input(13)));
    let all: Vec<_> = lanes!(hand, "hand", ids, metas, ch).into_iter().zip(lanes!(sol, "pruv", ids, metas, ch))
        .flat_map(|(h, p)| [h, p]).collect();
    for (name, n, calls, f) in all.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds {
            let t = Instant::now();
            sum = black_box(f());
            times.push(t.elapsed().as_nanos());
        }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                println!("{}\t{}", case!(hand, line), case!(sol, line));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
