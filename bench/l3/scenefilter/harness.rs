#![allow(dead_code, unused_imports)]
// LMAP-BT harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n>` times both lanes, hand and
// Pruv alternating round by round (the first lane flips every round); a round runs the lane `reps` times (median / reps). The compiled Pruv module is @SOL@, the hand Rust
// is @HAND@. f64 values travel as their 16 hex digit bit pattern. Case lines: judge.mjs `one`.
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

fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }
fn unbits(s: &str) -> f64 { f64::from_bits(u64::from_str_radix(s, 16).unwrap()) }
fn i(s: &str) -> i64 { s.parse().unwrap() }
fn text(w: &str) -> String {
    if w == "-" { return String::new(); }
    let b: Vec<u8> = (0..w.len() / 2).map(|k| u8::from_str_radix(&w[2 * k..2 * k + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

// judge.mjs h / thumb
fn h(s: u32, i: u32) -> u8 {
    let mut x = s.wrapping_mul(0x9E3779B1).wrapping_add(i.wrapping_mul(0x85EBCA77));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B3C6D);
    x ^= x >> 12;
    (x & 0xff) as u8
}
fn thumb(w: &str) -> Vec<u8> {
    if w == "-" { return Vec::new(); }
    let v: Vec<u32> = w.split('.').map(|x| x.parse().unwrap()).collect();
    let (seed, aseed, len, m, d, e) = (v[0], v[1], v[2] as usize, v[3], v[4] as u8, v[5] as u8);
    let mut out = vec![0u8; len];
    let mut j = 0u32;
    for k in 0..len {
        if k % 4 == 3 { out[k] = h(aseed, k as u32); continue; }
        out[k] = (h(seed, k as u32) & 0x7f) + if j < m { d } else if j == m { e } else { 0 };
        j += 1;
    }
    out
}

// @VERDICT_SOL@: the Pruv test_verdict on rs/rust, "skip" on rs/llvm (LMAPBT-G1: the cell is left there).
fn verdict_sol(bytes: &[u8], text_hash: &str, st: &str, scene_has: bool, scene: &[u8], ex_thumbs: &[u8], ex_ends: &[i64],
               ex_hashes: &str, hash_ends: &[i64], scene_set: bool, threshold: f64, watch_text: &str) -> String {
    @VERDICT_SOL@
}

fn frame_line(s: (i64, bool, i64, i64, i64, bool, i64, bool), capture: bool) -> String {
    let n = |has: bool, v: i64| if has { format!("1 {v}") } else { "0 0".into() };
    format!("{} {} {} {} {} {} {}", s.0, n(s.1, s.2), s.3, s.4, n(s.5, s.6), s.7 as u8, capture as u8)
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "V" => {
            let (a, c) = (thumb(w[1]), thumb(w[2]));
            format!("{}|{}", bits(hand::similarity(&a, &c)), bits(sol::similarity(&a, &c)))
        }
        "T" => {
            let mut k = 1;
            let mut next = || { k += 1; w[k - 1] };
            let bytes = thumb(next());
            let text_hash = text(next());
            let st_text = text(next());
            // sample.text undefined and '' read the same: the host passes '' for undefined, the port takes the plain text
            let st = if next() == "1" { st_text } else { String::new() };
            let scene_has = next() == "1";
            let scene = thumb(next());
            let n: usize = next().parse().unwrap();
            let (mut ex_thumbs, mut ex_ends, mut ex_hashes, mut hash_ends) = (Vec::new(), Vec::new(), String::new(), Vec::new());
            for _ in 0..n {
                ex_thumbs.extend(thumb(next()));
                ex_ends.push(ex_thumbs.len() as i64);
                ex_hashes.push_str(&text(next()));
                hash_ends.push(ex_hashes.len() as i64);
            }
            let scene_set = next() == "1";
            let threshold = unbits(next());
            let watch_text = text(next());
            let hv = hand::test_verdict(&bytes, &text_hash, &st, scene_has, &scene, &ex_thumbs, &ex_ends, &ex_hashes, &hash_ends,
                scene_set, threshold, &watch_text);
            let sv = verdict_sol(&bytes, &text_hash, &st, scene_has, &scene, &ex_thumbs, &ex_ends, &ex_hashes, &hash_ends,
                scene_set, threshold, &watch_text);
            format!("{} {} {}|{}", hv.result, hv.reason, bits(hv.similarity), sv)
        }
        "F" => {
            let unobs = w[8] == "1";
            let hp = hand::SceneState { value: i(w[1]), since_has: w[2] == "1", since: i(w[3]), outside: i(w[4]), failures: i(w[5]),
                frames_has: w[6] == "1", frames: i(w[7]), unobservable: unobs };
            let sp = sol::SceneState { value: hp.value, since_has: hp.since_has, since: hp.since, outside: hp.outside,
                failures: hp.failures, frames_has: hp.frames_has, frames: hp.frames, unobservable: unobs };
            let valid = w[9] == "1";
            let (fh, ff, fr) = match w[10] { "U" => (false, false, 0), "N" | "I" | "J" => (true, false, 0), x => (true, true, i(x)) };
            let (matches, now, mode) = (w[11] == "1", i(w[12]), i(w[13]));
            let hold_ms = i(w[15]);
            let hr = hand::filter_frame(hp, valid, fh, ff, fr, matches, now, mode, hold_ms);
            let sr = sol::filter_frame(sp, valid, fh, ff, fr, matches, now, mode, hold_ms);
            let a = hr.state;
            let s = sr.state;
            format!("{}|{}",
                frame_line((a.value, a.since_has, a.since, a.outside, a.failures, a.frames_has, a.frames, a.unobservable), hr.capture),
                frame_line((s.value, s.since_has, s.since, s.outside, s.failures, s.frames_has, s.frames, s.unobservable), sr.capture))
        }
        _ => panic!("bad case {line}"),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// n thumbs of 20,736 bytes compared with one base; mixed near, equal, far and alpha-only differences.
fn perf_thumbs(n: usize) -> (Vec<u8>, Vec<Vec<u8>>) {
    let base = thumb("7.9.20736.0.0.0");
    let all = (0..n).map(|k| match k % 4 {
        0 => thumb(&format!("7.{}.20736.{}.3.1", k, k % 15552)),
        1 => thumb(&format!("{}.9.20736.0.0.0", k + 100)),
        2 => thumb("7.9.20736.13221.6.3"),
        _ => thumb(&format!("7.{}.20736.0.0.0", k)),
    }).collect();
    (base, all)
}

// n frames: mostly valid and increasing, with repeats, invalid captures, missing counts, matches in runs.
fn perf_frames(n: usize) -> Vec<(bool, bool, i64, bool, i64)> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut next = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    let mut frames = 0i64;
    let mut now = 1_700_000_000_000i64;
    (0..n).map(|k| {
        let r = next();
        now += 250 + (r % 1000) as i64;
        if r % 7 != 0 { frames += 1 + (r >> 8) as i64 % 3; }
        let valid = r % 23 != 0;
        let has = r % 31 != 0;
        let matches = (k / 17) % 3 != 0;
        (valid, has, frames, matches, now)
    }).collect()
}

fn time_pair(rounds: usize, reps: usize, n: usize, name: &str, hand_f: &dyn Fn() -> u64, pruv_f: &dyn Fn() -> u64) {
    black_box(hand_f());
    black_box(pruv_f());
    let (mut th, mut tp) = (Vec::new(), Vec::new());
    let (mut ah, mut ap) = (0u64, 0u64);
    let (mut ch, mut cp) = (0u64, 0u64);
    for r in 0..rounds {
        for lane in if r % 2 == 0 { [0, 1] } else { [1, 0] } {
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            let mut c = 0;
            for _ in 0..reps { c = black_box(if lane == 0 { hand_f() } else { pruv_f() }); }
            let e = t.elapsed().as_nanos();
            let a = ALLOCS.load(Ordering::Relaxed) - a0;
            if lane == 0 { th.push(e); ah += a; ch = c; } else { tp.push(e); ap += a; cp = c; }
        }
    }
    for (lane, t, a, c) in [("hand", th, ah, ch), ("pruv", tp, ap, cp)] {
        let m = median(t) as f64 / reps as f64;
        println!("{{\"lane\":\"{name}_{lane}\",\"n\":{n},\"median_ns\":{m:.1},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"check\":{c}}}",
            m / n as f64, a / (rounds * reps) as u64);
    }
}

fn perf(rounds: usize, reps: usize, n_sim: usize, n_frame: usize) {
    let (base, all) = perf_thumbs(n_sim);
    time_pair(rounds, reps, n_sim, "similarity",
        &|| all.iter().map(|t| (hand::similarity(black_box(&base), t) * 1e9) as u64).sum(),
        &|| all.iter().map(|t| (sol::similarity(black_box(&base), t) * 1e9) as u64).sum());
    let fr = perf_frames(n_frame);
    time_pair(rounds, reps, n_frame, "filter_frame",
        &|| {
            let mut st = hand::initial_scene_state();
            let mut caps = 0u64;
            for &(valid, has, frames, matches, now) in fr.iter() {
                let r = hand::filter_frame(black_box(st), valid, has, true, frames, matches, now, 1, 1500);
                st = r.state;
                caps += r.capture as u64;
            }
            caps * 10 + st.value as u64
        },
        &|| {
            let mut st = sol::initial_scene_state();
            let mut caps = 0u64;
            for &(valid, has, frames, matches, now) in fr.iter() {
                let r = sol::filter_frame(black_box(st), valid, has, true, frames, matches, now, 1, 1500);
                st = r.state;
                caps += r.capture as u64;
            }
            caps * 10 + st.value as u64
        });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap(), args[5].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <reps per round> <similarity thumbs> <frames>"),
    }
}
