#![allow(dead_code, unused_imports, unused_mut, unused_variables, unused_assignments)]
// LMAP-EW harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes on decimal_ok
// (L 100,000 texts up to 41 digits), target_code (L 100,000 targets) and replace_code (M 1,000 checks) over seeded inputs.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods.
// `save!` is the host glue of saveBytes (README "Host"): it replays the case's scripted fs queues in the TS order
// (openPending -> writeFile -> commitPending -> finally abandonPending) and asks the entries at every decision; the same
// glue runs on both lanes, only the entries differ.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::VecDeque;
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
    fn text(&mut self) -> String { unhex(self.next()) }
}

const OK: i64 = 0;
const CONFLICT: i64 = 1;
const CHANGED: i64 = 2;
const NOT_FILE: i64 = 3;
const BUSY: i64 = 4;
const UNCONFIRMED: i64 = 5;
const SAME_SOURCE: i64 = 6;
const VERIFY_FAILED: i64 = 7;
const REFUSED: i64 = 8;
const RAW: i64 = 9;
const TARGET_REPLACE: i64 = 10;
const RETHROW: i64 = 0;
const WIRE_REFUSED: i64 = 1;

// the portable `code` string -> errno (README "Entries")
fn errno(code: &str) -> i64 {
    match code { "EPERM" => 1, "ENOENT" => 2, "EACCES" => 13, "EBUSY" => 16, "EEXIST" => 17, "ENOTDIR" => 20, _ => -1 }
}
// a code back to the WireError the TS throws
fn wire_of(code: i64) -> (&'static str, &'static str) {
    match code {
        CONFLICT => ("save-conflict", "wireWork.save.conflict"),
        CHANGED => ("save-target-changed", "wireWork.save.changed"),
        NOT_FILE => ("save-not-file", "wireWork.save.notFile"),
        BUSY => ("save-busy", "wireWork.save.busy"),
        UNCONFIRMED => ("save-unconfirmed", "wireWork.save.unconfirmed"),
        SAME_SOURCE => ("save-same-source", "wireWork.save.sameSource"),
        VERIFY_FAILED => ("save-verify-failed", "wireWork.save.verifyFailed"),
        REFUSED => ("save-refused", "wireWork.save.folderMissing"),
        _ => panic!("no wire for {code}"),
    }
}

// ---------------------------------------------------------------- the scripted world (judge.mjs stub header)
#[derive(Clone)]
struct St { kind: u8, dev: String, ino: String, size: String, mtime: String, ctime: String, mode: u64 }
#[derive(Clone)]
enum Ans { Ok, Err(String), Bool(bool), Stat(St) }
const KEYS: [&str; 18] = ["lF", "lD", "lT", "P", "oD", "cD", "oT", "oF", "hs", "ht", "hm", "hc", "hw", "fs", "fc", "k", "r", "u"];

fn ans(t: &str) -> Ans {
    match t {
        "ok" => Ans::Ok,
        "T" => Ans::Bool(true),
        "F" => Ans::Bool(false),
        _ if t.contains('.') => {
            let p: Vec<&str> = t.split('.').collect();
            Ans::Stat(St { kind: p[0].as_bytes()[0], dev: p[1].into(), ino: p[2].into(), size: p[3].into(), mtime: p[4].into(),
                ctime: p[5].into(), mode: p[6].parse().unwrap() })
        }
        _ => Ans::Err(t.into()),
    }
}

struct World { q: Vec<VecDeque<Ans>>, trace: Vec<String> }
impl World {
    fn parse(t: &mut Toks) -> World {
        let q = KEYS.iter().map(|_| { let s = t.next(); if s == "_" { VecDeque::new() } else { s.split(',').map(ans).collect() } }).collect();
        World { q, trace: Vec::new() }
    }
    fn pop(&mut self, key: &str, dflt: Ans) -> Ans {
        let i = KEYS.iter().position(|k| *k == key).unwrap();
        self.q[i].pop_front().unwrap_or(dflt)
    }
    // one fs call: Ok(answer) or Err(code)
    fn step(&mut self, name: String, key: &str, dflt: Ans) -> Result<Ans, String> {
        self.trace.push(name);
        match self.pop(key, dflt) { Ans::Err(e) => Err(e), a => Ok(a) }
    }
    fn op(&mut self, key: &str) -> Result<(), String> { self.step(key.into(), key, Ans::Ok).map(|_| ()) }
    fn stat(&mut self, key: &str) -> Result<St, String> {
        match self.step(key.into(), key, Ans::Err("ENOENT".into()))? { Ans::Stat(s) => Ok(s), _ => panic!("not a stat") }
    }
    fn plain(&mut self, name: &str) -> bool {
        self.trace.push(name.into());
        matches!(self.pop("P", Ans::Bool(true)), Ans::Bool(true))
    }
}
fn is(b: bool) -> i64 { b as i64 }

enum Fail { Code(i64, String), Raw(String) }
struct Target { code: i64, e: [String; 5] }

// saveBytes on one lane over a scripted world: `result|trace` (judge.mjs encoding)
macro_rules! save {
    ($m:ident, $w:expr, $size:expr, $t:expr) => {{
        let w: &mut World = $w;
        let t: &Target = $t;
        let size: String = $size.to_string();
        let replace = t.code == TARGET_REPLACE;
        // checkedFolder (+ the openPending catch when opening)
        let mut checked_folder = |w: &mut World, opening: i64| -> Result<St, Fail> {
            let info = match w.stat("lF") {
                Err(e) => {
                    let c = $m::folder_code(errno(&e), 0, 0, opening);
                    return Err(if c == RAW { Fail::Raw(e) } else { Fail::Code(c, String::new()) });
                }
                Ok(s) => s,
            };
            let c = $m::folder_code(0, is(info.kind == b'd'), is(info.kind == b'l'), opening);
            if c != OK { return Err(Fail::Code(c, String::new())); }
            let c = $m::plain_code(is(w.plain("pF")));
            if c != OK { return Err(Fail::Code(c, String::new())); }
            Ok(info)
        };
        let verify_replace = |w: &mut World| -> Result<St, Fail> {
            let cur = match w.stat("lD") {
                Err(e) => {
                    let c = $m::replace_code(errno(&e), 0, 0, "", "", "", "", "", &t.e[0], &t.e[1], &t.e[2], &t.e[3], &t.e[4]);
                    return Err(if c == RAW { Fail::Raw(e) } else { Fail::Code(c, String::new()) });
                }
                Ok(s) => s,
            };
            let c = $m::replace_code(0, is(cur.kind == b'l'), is(cur.kind == b'f'), &cur.dev, &cur.ino, &cur.size, &cur.mtime,
                &cur.ctime, &t.e[0], &t.e[1], &t.e[2], &t.e[3], &t.e[4]);
            if c != OK { return Err(Fail::Code(c, String::new())); }
            let c = $m::probe_code(is(w.op("oD").is_ok()));
            if c != OK { return Err(Fail::Code(c, String::new())); }
            w.op("cD").map_err(Fail::Raw)?;
            Ok(cur)
        };
        let mapped = |e: String| -> Fail { let c = $m::errno_code(errno(&e)); if c == RAW { Fail::Raw(e) } else { Fail::Code(c, String::new()) } };
        // openPending
        let open_pending = |w: &mut World| -> Result<(St, St), Fail> {
            let parent = checked_folder(w, 1)?;
            if !replace {
                let c = match w.stat("lD") { Ok(_) => $m::create_code(0), Err(e) => {
                    let c = $m::create_code(errno(&e));
                    if c == RAW { return Err(Fail::Raw(e)); }
                    c
                } };
                if c != OK { return Err(Fail::Code(c, String::new())); }
            } else {
                verify_replace(w)?;
            }
            w.op("oT").map_err(mapped)?;
            let id = match w.stat("ht") {
                Err(e) => { let _ = w.op("hc"); let _ = w.op("u"); return Err(Fail::Raw(e)); }
                Ok(s) => s,
            };
            let c = $m::temp_stat_code(is(id.kind == b'f'));
            if c != OK { let _ = w.op("hc"); let _ = w.op("u"); return Err(Fail::Code(c, String::new())); }
            Ok((id, parent))
        };
        let mut closed = false;
        let mut renamed = false;
        let res: Result<(), Fail> = match open_pending(w) {
            Err(f) => Err(f),
            Ok((id, parent)) => {
                // writeFile + commitPending
                let mut commit = |w: &mut World| -> Result<(), Fail> {
                    w.op("hw").map_err(Fail::Raw)?;
                    w.op("hs").map_err(Fail::Raw)?;
                    let mut written = w.stat("ht").map_err(Fail::Raw)?;
                    let c = $m::written_code(is(written.kind == b'f'), &written.dev, &written.ino, &id.dev, &id.ino, &written.size, &size);
                    if c != OK { return Err(Fail::Code(c, String::new())); }
                    if replace {
                        let cur = verify_replace(w)?;
                        let m = cur.mode & 0o777;
                        w.step(format!("hm{m}"), "hm", Ans::Ok).map_err(Fail::Raw)?;
                        written = w.stat("ht").map_err(Fail::Raw)?;
                    }
                    w.op("hc").map_err(Fail::Raw)?;
                    closed = true;
                    let left = match w.stat("lT") {
                        Err(e) => {
                            let c = $m::left_code(errno(&e), 0, 0, "", "", &id.dev, &id.ino, "", &written.size);
                            return Err(if c == RAW { Fail::Raw(e) } else { Fail::Code(c, String::new()) });
                        }
                        Ok(s) => s,
                    };
                    let c = $m::left_code(0, is(left.kind == b'f'), is(left.kind == b'l'), &left.dev, &left.ino, &id.dev, &id.ino,
                        &left.size, &written.size);
                    if c != OK { return Err(Fail::Code(c, String::new())); }
                    let c = $m::plain_code(is(w.plain("pT")));
                    if c != OK { return Err(Fail::Code(c, String::new())); }
                    let folder = checked_folder(w, 0)?;
                    let c = $m::parent_code(&folder.dev, &folder.ino, &parent.dev, &parent.ino);
                    if c != OK { return Err(Fail::Code(c, String::new())); }
                    if !replace {
                        if let Err(e) = w.op("k") {
                            let c = $m::link_code(errno(&e));
                            return Err(if c == RAW { Fail::Raw(e) } else { Fail::Code(c, String::new()) });
                        }
                    } else {
                        verify_replace(w)?;
                        w.op("r").map_err(mapped)?;
                        renamed = true;
                    }
                    // the unconfirmed block: the detail is the OS text, '' for an inner WireError
                    let unconfirmed = |c: i64, detail: String| -> Result<(), Fail> {
                        if c != OK { return Err(Fail::Code(c, detail)); }
                        Ok(())
                    };
                    match w.stat("lD") {
                        Err(e) => {
                            let c = $m::saved_code(errno(&e), 0, 0, "", "", &id.dev, &id.ino, "", &size);
                            unconfirmed(c, e)?;
                        }
                        Ok(s) => {
                            let c = $m::saved_code(0, is(s.kind == b'f'), is(s.kind == b'l'), &s.dev, &s.ino, &id.dev, &id.ino, &s.size, &size);
                            unconfirmed(c, String::new())?;
                        }
                    }
                    if !replace {
                        if let Err(e) = w.op("u") { unconfirmed($m::after_code(errno(&e)), e)?; }
                    }
                    // syncDirectory: open, sync, finally close (a close error wins)
                    if let Err(e) = w.op("oF") { unconfirmed($m::after_code(errno(&e)), e)?; }
                    let s = w.op("fs");
                    let cl = w.op("fc");
                    let last = match (s, cl) { (_, Err(e)) => Err(e), (Err(e), Ok(())) => Err(e), _ => Ok(()) };
                    if let Err(e) = last { unconfirmed($m::after_code(errno(&e)), e)?; }
                    Ok(())
                };
                let r = commit(w);
                // abandonPending
                if !closed { closed = true; let _ = w.op("hc"); }
                if !renamed {
                    match w.stat("lT") {
                        Err(e) => { let _ = $m::abandon_unlink(errno(&e), 0, "", "", &id.dev, &id.ino); }
                        Ok(s) => {
                            if $m::abandon_unlink(0, is(s.kind == b'f'), &s.dev, &s.ino, &id.dev, &id.ino) { let _ = w.op("u"); }
                        }
                    }
                }
                r
            }
        };
        let out = match res {
            Ok(()) => "ok".to_string(),
            Err(Fail::Raw(e)) => format!("raw:{e}"),
            Err(Fail::Code(c, d)) => { let (code, key) = wire_of(c); format!("{code}:{key}:{d}") }
        };
        format!("{out}|{}", w.trace.join(","))
    }};
}

// One case on one lane. Output forms as judge.mjs.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let mut t = Toks { t: $line.split(' ').collect(), k: 0 };
        match t.next() {
            "S" => {
                let size = t.int();
                let target = Target { code: t.int(), e: [t.text(), t.text(), t.text(), t.text(), t.text()] };
                let mut w = World::parse(&mut t);
                save!($m, &mut w, size, &target)
            }
            "T" => {
                let nullish = t.int();
                let mode = t.int();
                let obj = t.int();
                let mut f: Vec<(i64, String)> = Vec::new();
                for _ in 0..5 { let s = t.int(); f.push((s, t.text())); }
                let c = $m::target_code(nullish, mode, obj, f[0].0, &f[0].1, f[1].0, &f[1].1, f[2].0, &f[2].1, f[3].0, &f[3].1, f[4].0, &f[4].1);
                if c == TARGET_REPLACE {
                    format!("replace:{}", f.iter().map(|x| x.1.clone()).collect::<Vec<_>>().join(","))
                } else if c == CHANGED { "throw:save-target-changed".to_string() } else { "create".to_string() }
            }
            "A" => {
                let target = t.int();
                let ed = t.text(); let ei = t.text(); let _ = (t.next(), t.next(), t.next());
                let dev = t.text(); let ino = t.text();
                let c = $m::source_code(target, &ed, &ei, &dev, &ino);
                if c == OK { "ok".to_string() } else { format!("throw:{}", wire_of(c).0) }
            }
            "R" => {
                let code = t.int();
                let is_wire = t.int();
                let key = t.text(); let message = t.text(); let detail = t.text();
                let k = $m::refused_before_write(code, is_wire);
                if k == RETHROW { "same".to_string() }
                else if k == WIRE_REFUSED { format!("save-refused|{key}|{message}|-") }
                else { format!("save-refused|wireWork.save.sourceFailed|wireWork.save.sourceFailed|{detail}") }
            }
            p => panic!("bad case {p}"),
        }
    }};
}

// ---------------------------------------------------------------- perf
struct Rng(u64);
impl Rng { fn next(&mut self, n: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % n } }

fn digits(r: &mut Rng, n: usize) -> String { (0..n).map(|_| (b'0' + r.next(10) as u8) as char).collect() }
// decimal_ok inputs: 1..41 digits, every 8th with a non-digit at a random place
fn decimal_input(n: usize, seed: u64) -> Vec<String> {
    let mut r = Rng(seed);
    (0..n).map(|k| {
        let l = 1 + r.next(41) as usize;
        let mut s = digits(&mut r, l).into_bytes();
        if k % 8 == 0 { let i = r.next(s.len() as u64) as usize; s[i] = b'x'; }
        String::from_utf8(s).unwrap()
    }).collect()
}
// target_code inputs: replace targets with five 1..40-digit fields (every 16th refused at one field)
fn target_input(n: usize, seed: u64) -> Vec<[String; 5]> {
    let mut r = Rng(seed);
    (0..n).map(|k| {
        let mut f: [String; 5] = Default::default();
        for x in f.iter_mut() { let l = 1 + r.next(40) as usize; *x = digits(&mut r, l); }
        if k % 16 == 0 { let i = r.next(5) as usize; f[i].push('-'); }
        f
    }).collect()
}
// replace_code inputs: identity pairs (19-digit dev / ino / mtime / ctime), every 4th differing in the last field
fn replace_input(n: usize, seed: u64) -> Vec<([String; 5], [String; 5])> {
    let mut r = Rng(seed);
    (0..n).map(|k| {
        let mut a: [String; 5] = Default::default();
        for (i, x) in a.iter_mut().enumerate() { *x = digits(&mut r, if i == 2 { 6 } else { 19 }); }
        let mut b = a.clone();
        if k % 4 == 0 { b[4] = digits(&mut r, 19); }
        (a, b)
    }).collect()
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

macro_rules! lanes {
    ($m:ident, $tag:literal, $dec:expr, $tgt:expr, $rep:expr) => {{
        let dec: &'static Vec<String> = $dec;
        let tgt: &'static Vec<[String; 5]> = $tgt;
        let rep: &'static Vec<([String; 5], [String; 5])> = $rep;
        let v: Vec<(String, String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("decimal_ok_{}", $tag), "100000".into(), 100000, Box::new(move || {
                let mut sum = 0u64;
                for s in dec.iter() { sum += $m::decimal_ok(black_box(s)) as u64; }
                sum
            })),
            (format!("target_code_{}", $tag), "100000".into(), 100000, Box::new(move || {
                let mut sum = 0u64;
                for f in tgt.iter() {
                    sum += $m::target_code(0, 2, 1, 1, black_box(&f[0]), 1, &f[1], 1, &f[2], 1, &f[3], 1, &f[4]) as u64;
                }
                sum
            })),
            (format!("replace_code_{}", $tag), "1000".into(), 100000, Box::new(move || {
                let mut sum = 0u64;
                for _ in 0..100 {
                    for (a, b) in rep.iter() {
                        sum += $m::replace_code(0, 0, 1, black_box(&a[0]), &a[1], &a[2], &a[3], &a[4], &b[0], &b[1], &b[2], &b[3], &b[4]) as u64;
                    }
                }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize) {
    let dec: &'static Vec<String> = Box::leak(Box::new(decimal_input(100000, 7)));
    let tgt: &'static Vec<[String; 5]> = Box::leak(Box::new(target_input(100000, 11)));
    let rep: &'static Vec<([String; 5], [String; 5])> = Box::leak(Box::new(replace_input(1000, 13)));
    let all: Vec<_> = lanes!(hand, "hand", dec, tgt, rep).into_iter().zip(lanes!(sol, "pruv", dec, tgt, rep))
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
