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
fn num(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex_bytes(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
fn bytes(p: &mut Words) -> Vec<u8> { unhex_bytes(&word(p)[1..]) }
fn s(p: &mut Words) -> String { String::from_utf8(bytes(p)).unwrap() }
fn hexb(b: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for x in b { write!(out, "{x:02x}").unwrap(); }
    out
}
fn hex(s: &str) -> String { hexb(s.as_bytes()) }
fn hexlist(v: &[String]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|t| hex(t)).collect::<Vec<_>>().join(",") } }
fn ends(v: &[usize]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(",") } }

const COMMIT_WHY: [&str; 6] = ["Timeout", "NoIdentity", "Gpg", "Unmerged", "IndexLock", "Failed"];
const PUSH_WHY: [&str; 5] = ["Timeout", "Rejected", "Auth", "Network", "Failed"];
// GIT_FAILURE_CODES, the Code enum order
const CODES: [&str; 13] = ["auth", "host-key", "network", "timeout", "rejected-non-ff", "dirty", "conflict", "diverged", "no-upstream", "detached", "target-changed", "overwrite-untracked", "other"];
const EOLS: [&str; 4] = ["lf", "crlf", "mixed", "none"];
const CHECKS: [&str; 3] = ["Invalid", "Outside", "Inside"];

// One uniform surface over hand Rust and the two Pruv back ends, in native types. `p_*` are the perf forms: the work and a
// checksum, with no conversion to native types (which would be counted as the lane's own allocations).
trait Lane {
    fn commit(timed_out: bool, stderr: &str) -> (u8, String);
    fn push(timed_out: bool, stderr: &str, command: &str) -> (u8, String, String);
    fn remote(timed_out: bool, stderr: &str) -> u8;
    fn failure(code: u8, stderr: &str) -> (u8, String);
    fn problem(code: i64, stderr: &str, action: &str) -> String;
    fn chunked(weights: &[u64], size: usize, max: u64) -> Vec<usize>;
    fn paths(paths: &[String]) -> Vec<usize>;
    fn eol(bytes: &[u8]) -> Option<u8>;
    fn encode(before: &[u8], text: &str) -> Vec<u8>;
    fn lines(bytes: &[u8]) -> Option<usize>;
    fn fields(line: &str, count: usize) -> Vec<String>;
    fn quick(code: i64, stdout: &str) -> Option<(String, String, Option<String>)>;
    fn target(path: &str, folder: &str) -> u8;
    fn glance(raw: &str) -> Option<String>;
    fn p_commit(stderr: &str) -> usize;
    fn p_push(stderr: &str) -> usize;
    fn p_remote(stderr: &str) -> usize;
    fn p_failure(stderr: &str) -> usize;
    fn p_problem(stderr: &str) -> usize;
    fn p_paths(paths: &Vec<String>) -> usize;
    fn p_eol(bytes: &[u8]) -> usize;
    fn p_fields(lines: &[String]) -> usize;
}

macro_rules! native_lane {
    ($lane:ident, $m:ident, $problem:expr, $encode:expr, $paths:expr, $chunked:expr, $p_paths:expr, $p_problem:expr, $fields:expr, $p_fields:expr) => {
        struct $lane;
        impl Lane for $lane {
            fn commit(t: bool, e: &str) -> (u8, String) { let r = $m::commit_failure(t, e); (r.why as u8, r.output) }
            fn push(t: bool, e: &str, c: &str) -> (u8, String, String) { let r = $m::push_failure(t, e, c); (r.why as u8, r.output, r.terminal) }
            fn remote(t: bool, e: &str) -> u8 { $m::remote_failure_code(t, e) as u8 }
            fn failure(code: u8, e: &str) -> (u8, String) {
                use $m::Code::*;
                let all = [Auth, HostKey, Network, Timeout, RejectedNonFf, Dirty, Conflict, Diverged, NoUpstream, Detached, TargetChanged, OverwriteUntracked, Other];
                let r = $m::git_failure(all[code as usize], e);
                (r.code as u8, r.output)
            }
            fn problem(code: i64, e: &str, a: &str) -> String { $problem(code, e, a).0 }
            fn chunked(w: &[u64], size: usize, max: u64) -> Vec<usize> { $chunked(w, size, max) }
            fn paths(p: &[String]) -> Vec<usize> { $paths(p) }
            fn eol(b: &[u8]) -> Option<u8> { $m::decode_eol(b).map(|e| e as u8) }
            fn encode(before: &[u8], text: &str) -> Vec<u8> { $encode(before, text) }
            fn lines(b: &[u8]) -> Option<usize> { $m::text_lines(b) }
            fn fields(line: &str, count: usize) -> Vec<String> { $fields(line, count) }
            fn quick(code: i64, out: &str) -> Option<(String, String, Option<String>)> { $m::quick_repo(code, out).map(|q| (q.top, q.oid, q.branch)) }
            fn target(p: &str, f: &str) -> u8 { $m::target_path(p, f) as u8 }
            fn glance(raw: &str) -> Option<String> { $m::glance_branch(raw) }
            fn p_commit(e: &str) -> usize { let r = $m::commit_failure(false, e); r.output.len() + r.why as usize }
            fn p_push(e: &str) -> usize { let r = $m::push_failure(false, e, "git push origin main"); r.output.len() + r.terminal.len() + r.why as usize }
            fn p_remote(e: &str) -> usize { $m::remote_failure_code(false, e) as usize }
            fn p_failure(e: &str) -> usize { $m::git_failure($m::Code::Other, e).output.len() }
            fn p_problem(e: &str) -> usize { $p_problem(e) }
            fn p_paths(p: &Vec<String>) -> usize { $p_paths(p) }
            fn p_eol(b: &[u8]) -> usize { $m::decode_eol(b).map_or(9, |e| e as usize) }
            fn p_fields(lines: &[String]) -> usize { lines.iter().map(|l| $p_fields(l)).sum() }
        }
    };
}
// (answer line, perf checksum) of one git_problem result
fn hand_problem(code: i64, e: &str, a: &str) -> (String, usize) {
    match hand::git_problem(code, e, a) {
        hand::Problem::IndexLock => ("I".into(), 1),
        hand::Problem::Dubious => ("D".into(), 1),
        hand::Problem::Detail { line, message } => (format!("T:{}:{}", hex(&line), hex(&message)), line.len() + message.len()),
        hand::Problem::ExitCode { message } => (format!("N:{}", hex(&message)), message.len()),
    }
}
fn hand_paths(p: &[String]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut at = 0;
    for part in hand::chunked_paths(p) { at += part.len(); out.push(at); }
    out
}
fn hand_p_paths(p: &Vec<String>) -> usize { hand::chunked_paths(p).len() }
fn hand_chunked(w: &[u64], size: usize, max: u64) -> Vec<usize> { hand::chunked(w, size, max) }
// Encoded { bom, body } -> the bytes encodeLike returns (P11: the harness puts the BOM in front)
fn bom_body(bom: bool, body: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(3 + body.len());
    if bom { v.extend_from_slice(&[0xEF, 0xBB, 0xBF]); }
    v.extend_from_slice(body);
    v
}
// perf checksum of one git_problem result (no answer formatting in the timed loop)
fn hand_p_problem(e: &str) -> usize {
    match hand::git_problem(128, e, "저장소를 확인") { hand::Problem::Detail { line, message } => line.len() + message.len(), hand::Problem::ExitCode { message } => message.len(), _ => 1 }
}
fn hand_fields(line: &str, count: usize) -> Vec<String> { hand::split_fields(line, count).into_iter().map(|x| x.to_string()).collect() }
fn hand_p_fields(line: &str) -> usize { hand::split_fields(line, 4).len() }
native_lane!(HandLane, hand, hand_problem, hand::encode_like, hand_paths, hand_chunked, hand_p_paths, hand_p_problem, hand_fields, hand_p_fields);

#[cfg(not(llvm))]
fn sol_problem(code: i64, e: &str, a: &str) -> (String, usize) {
    match sol::git_problem(code, e, a) {
        sol::Problem::IndexLock => ("I".into(), 1),
        sol::Problem::Dubious => ("D".into(), 1),
        sol::Problem::Detail(line, message) => (format!("T:{}:{}", hex(&line), hex(&message)), line.len() + message.len()),
        sol::Problem::ExitCode(message) => (format!("N:{}", hex(&message)), message.len()),
    }
}
#[cfg(not(llvm))]
fn sol_encode(b: &[u8], t: &str) -> Vec<u8> { let r = sol::encode_like(b, t); bom_body(r.bom, r.body.as_bytes()) }
// rs/rust takes `&Vec<T>` for a Vec parameter: the copy is the harness boundary, outside the timed p_* form below
#[cfg(not(llvm))]
fn sol_paths(p: &[String]) -> Vec<usize> { sol::chunked_paths(&p.to_vec()) }
#[cfg(not(llvm))]
fn sol_p_paths(p: &Vec<String>) -> usize { sol::chunked_paths(p).len() }
#[cfg(not(llvm))]
fn sol_chunked(w: &[u64], size: usize, max: u64) -> Vec<usize> { sol::chunked(&w.to_vec(), size, max) }
#[cfg(not(llvm))]
fn sol_p_problem(e: &str) -> usize {
    match sol::git_problem(128, e, "저장소를 확인") { sol::Problem::Detail(line, message) => line.len() + message.len(), sol::Problem::ExitCode(message) => message.len(), _ => 1 }
}
// Pruv split_fields returns the field ends (LMAPUH-P1): field k runs from the previous end + 1
fn cut(line: &str, ends: &[usize]) -> Vec<String> {
    let mut out = Vec::with_capacity(ends.len());
    let mut start = 0;
    for &e in ends { out.push(line[start..e].to_string()); start = e + 1; }
    out
}
#[cfg(not(llvm))]
fn sol_fields(line: &str, count: usize) -> Vec<String> { cut(line, &sol::split_fields(line, count)) }
#[cfg(not(llvm))]
fn sol_p_fields(line: &str) -> usize { sol::split_fields(line, 4).len() }
#[cfg(not(llvm))]
native_lane!(SolLane, sol, sol_problem, sol_encode, sol_paths, sol_chunked, sol_p_paths, sol_p_problem, sol_fields, sol_p_fields);

#[cfg(llvm)]
struct SolLane;
#[cfg(llvm)]
mod llvm_lane {
    use super::*;
    use crate::sol::{self, pruv_elements as pe, pruv_owned::{PruvOwned, PruvText}};
    fn own(t: &PruvText) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    impl Lane for SolLane {
        fn commit(t: bool, e: &str) -> (u8, String) { let r = sol::commit_failure(t, e); (r.why as u8, own(&r.output)) }
        fn push(t: bool, e: &str, c: &str) -> (u8, String, String) { let r = sol::push_failure(t, e, c); (r.why as u8, own(&r.output), own(&r.terminal)) }
        fn remote(t: bool, e: &str) -> u8 { sol::remote_failure_code(t, e) as u8 }
        fn failure(code: u8, e: &str) -> (u8, String) {
            use sol::Code::*;
            let all = [Auth, HostKey, Network, Timeout, RejectedNonFf, Dirty, Conflict, Diverged, NoUpstream, Detached, TargetChanged, OverwriteUntracked, Other];
            let r = sol::git_failure(all[code as usize], e);
            (r.code as u8, own(&r.output))
        }
        fn problem(code: i64, e: &str, a: &str) -> String {
            match sol::git_problem(code, e, a) {
                pe::Problem::IndexLock => "I".into(),
                pe::Problem::Dubious => "D".into(),
                pe::Problem::Detail(line, message) => format!("T:{}:{}", hex(&own(&line)), hex(&own(&message))),
                pe::Problem::ExitCode(message) => format!("N:{}", hex(&own(&message))),
            }
        }
        fn chunked(w: &[u64], size: usize, max: u64) -> Vec<usize> { sol::chunked(&PruvOwned::from_slice(w), size, max).as_slice().to_vec() }
        fn paths(p: &[String]) -> Vec<usize> { sol::chunked_paths(p).as_slice().to_vec() }
        fn eol(b: &[u8]) -> Option<u8> { sol::decode_eol(b).map(|e| e as u8) }
        fn encode(before: &[u8], text: &str) -> Vec<u8> { let r = sol::encode_like(before, text); bom_body(r.bom, r.body.as_bytes()) }
        fn lines(b: &[u8]) -> Option<usize> { match sol::text_lines(b) { pe::PruvOption::None => None, pe::PruvOption::Some(n) => Some(n) } }
        fn fields(line: &str, count: usize) -> Vec<String> { super::cut(line, sol::split_fields(line, count).as_slice()) }
        fn quick(code: i64, out: &str) -> Option<(String, String, Option<String>)> { sol::quick_repo(code, out).map(|q| (q.top, q.oid, q.branch)) }
        fn target(p: &str, f: &str) -> u8 { sol::target_path(p, f) as u8 }
        fn glance(raw: &str) -> Option<String> { sol::glance_branch(raw) }
        fn p_commit(e: &str) -> usize { let r = sol::commit_failure(false, e); r.output.len() + r.why as usize }
        fn p_push(e: &str) -> usize { let r = sol::push_failure(false, e, "git push origin main"); r.output.len() + r.terminal.len() + r.why as usize }
        fn p_remote(e: &str) -> usize { sol::remote_failure_code(false, e) as usize }
        fn p_failure(e: &str) -> usize { sol::git_failure(sol::Code::Other, e).output.len() }
        fn p_problem(e: &str) -> usize {
            match sol::git_problem(128, e, "저장소를 확인") { pe::Problem::Detail(l, m) => l.len() + m.len(), pe::Problem::ExitCode(m) => m.len(), _ => 1 }
        }
        fn p_paths(p: &Vec<String>) -> usize { sol::chunked_paths(p).len() }
        fn p_eol(b: &[u8]) -> usize { sol::decode_eol(b).map_or(9, |e| e as usize) }
        fn p_fields(lines: &[String]) -> usize { lines.iter().map(|l| sol::split_fields(l, 4).as_slice().len()).sum() }
    }
}

macro_rules! run {
    ($n:expr, $body:expr) => {{ let (v, t, a, pk) = measure($n, || $body); (v.to_string(), t, a, pk) }};
}

// smoke stderr: `m` bytes of mixed git output (ASCII lines, Korean, an emoji, a user-info URL) that matches no pattern
fn stderr_text(m: usize) -> String {
    let parts = ["remote: Enumerating objects: 12, done.\n", "  hint: 브랜치를 먼저 받아 와 😀\n", "fatal: https://user:tok@example.com/r.git x\n", "\t error: some other trouble\n"];
    let mut t = String::with_capacity(m + 64);
    let mut i = 0;
    while t.len() < m { t.push_str(parts[i % parts.len()]); i += 1; }
    t
}

fn case<L: Lane>(line: &str, n: usize) -> (String, u128, usize, usize) {
    let mut p = line.split_whitespace();
    let p = &mut p;
    match word(p) {
        "C" => { let t = flag(p); let (w, o) = L::commit(t, &s(p)); (format!("C:{}:{}", COMMIT_WHY[w as usize], hex(&o)), 0, 0, 0) }
        "P" => { let t = flag(p); let (e, c) = (s(p), s(p)); let (w, o, term) = L::push(t, &e, &c); (format!("P:{}:{}:{}", PUSH_WHY[w as usize], hex(&o), hex(&term)), 0, 0, 0) }
        "R" => { let t = flag(p); (CODES[L::remote(t, &s(p)) as usize].to_string(), 0, 0, 0) }
        "F" => {
            let c = word(p);
            let code = CODES.iter().position(|x| *x == c).unwrap() as u8;
            let (k, o) = L::failure(code, &s(p));
            (format!("F:{}:{}", CODES[k as usize], hex(&o)), 0, 0, 0)
        }
        "G" => { let code = num(p); let (e, a) = (s(p), s(p)); (L::problem(code, &e, &a), 0, 0, 0) }
        "K" => {
            let size = num(p) as usize;
            let max = match word(p) { "inf" => u64::MAX, m => m.parse().unwrap() };
            let w: Vec<u64> = (0..num(p)).map(|_| word(p).parse().unwrap()).collect();
            (ends(&L::chunked(&w, size, max)), 0, 0, 0)
        }
        "H" => { let v: Vec<String> = (0..num(p)).map(|_| s(p)).collect(); (ends(&L::paths(&v)), 0, 0, 0) }
        "D" => (L::eol(&bytes(p)).map_or("X".into(), |e| EOLS[e as usize].to_string()), 0, 0, 0),
        "E" => { let b = bytes(p); (hexb(&L::encode(&b, &s(p))), 0, 0, 0) }
        "L" => (L::lines(&bytes(p)).map_or("X".into(), |v| v.to_string()), 0, 0, 0),
        "S" => { let l = s(p); let c = num(p) as usize; (hexlist(&L::fields(&l, c)), 0, 0, 0) }
        "Q" => {
            let code = num(p);
            let out = match L::quick(code, &s(p)) { None => "X".into(), Some((t, o, b)) => format!("Q:{}:{}:{}", hex(&t), hex(&o), b.map_or("-".into(), |b| hex(&b))) };
            (out, 0, 0, 0)
        }
        "T" => { let (a, b) = (s(p), s(p)); (CHECKS[L::target(&a, &b) as usize].to_string(), 0, 0, 0) }
        "B" => (L::glance(&s(p)).map_or("-".into(), |h| hex(&h)), 0, 0, 0),
        // ---- smoke cells
        "QC" => { let t = stderr_text(num(p) as usize); run!(n, L::p_commit(black_box(&t))) }
        "QP" => { let t = stderr_text(num(p) as usize); run!(n, L::p_push(black_box(&t))) }
        "QR" => { let t = stderr_text(num(p) as usize); run!(n, L::p_remote(black_box(&t))) }
        "QF" => { let t = stderr_text(num(p) as usize); run!(n, L::p_failure(black_box(&t))) }
        "QG" => run!(n, L::p_problem(black_box("  \nfatal: not a git repository (or any of the parent directories): .git\nmore\n"))),
        "QH" => {
            let m = num(p) as usize;
            let v: Vec<String> = (0..m).map(|i| format!("src/dir-{:03}/file-{i:06}{}.ts", i % 97, if i % 7 == 0 { "-한글😀" } else { "" })).collect();
            run!(n, L::p_paths(black_box(&v)))
        }
        "QD" => {
            let m = num(p) as usize;
            let mut b = Vec::with_capacity(m + 64);
            let mut i = 0usize;
            while b.len() < m { b.extend_from_slice(format!("line {i:07} 한글 text é\r\n").as_bytes()); i += 1; }
            run!(n, L::p_eol(black_box(&b)))
        }
        "QS" => {
            let m = num(p) as usize;
            let v: Vec<String> = (0..m).map(|i| format!("{:o} {i:040x} M\tsrc/file {i}.ts", 0o100644)).collect();
            run!(n, L::p_fields(black_box(&v)))
        }
        other => panic!("unknown case {other}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (answer, time, allocs, peak) = if args[1] == "hand" { case::<HandLane>(&line, n) } else { case::<SolLane>(&line, n) };
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
