#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::Pos;
#[cfg(not(lane_llvm))]
use sol::{Fit, TargetKind};

// One case per input line: `S <hex>` (state.json bytes) or `T <hex>` (targets.json bytes). The answer line matches
// judge.mjs: the status, or `ok` with the value fields; strings that may hold any text travel hex-encoded.
fn bytes_of(t: &str) -> Vec<u8> {
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect()
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn bits(x: f64) -> String { format!("{:016x}", x.to_bits()) }
fn list(items: &[String]) -> String { if items.is_empty() { "-".to_string() } else { items.join(",") } }
fn pos_name(p: Pos) -> &'static str {
    match p { Pos::Center => "center", Pos::Top => "top", Pos::Bottom => "bottom", Pos::Left => "left", Pos::Right => "right" }
}
#[cfg(not(lane_llvm))]
fn fit_name(f: Fit) -> &'static str {
    match f { Fit::Cover => "cover", Fit::Contain => "contain", Fit::Tile => "tile", Fit::Center => "center" }
}
#[cfg(not(lane_llvm))]
fn kind_name(k: TargetKind) -> &'static str { match k { TargetKind::Set => "set", TargetKind::Session => "session" } }

// The lane's answer as (ok, active, order, warnings) / (ok, revision, item rows, warnings).
#[cfg(lane_hand)]
mod ty {
    use super::*;
    use sol::ThemeParse;
    pub fn state(input: &[u8]) -> String {
        match sol::parse_theme_state(input) {
            ThemeParse::Ready { value, warnings } =>
                format!("ok {} {} {}", value.active.as_deref().unwrap_or("~"), list(&value.order), list(&warnings)),
            ThemeParse::FormatNewer => "format-newer".to_string(),
            ThemeParse::LoadFailed => "load-failed".to_string(),
        }
    }
    pub fn state_size(input: &[u8]) -> usize {
        match sol::parse_theme_state(input) {
            ThemeParse::Ready { value, .. } => value.order.len() + value.active.map_or(0, |a| a.len()),
            _ => 1,
        }
    }
    pub fn targets(input: &[u8]) -> String {
        match sol::parse_targets_file(input) {
            ThemeParse::Ready { value, warnings } => {
                let rows: Vec<String> = value.items.iter().map(|it| {
                    let b = &it.bg.bg;
                    format!("{},{},{},{},{},{},{},{},{},{},{}", it.host, kind_name(it.kind), it.id, b.image.as_deref().unwrap_or("~"),
                        bits(b.opacity), fit_name(b.fit), pos_name(b.position), bits(b.blur),
                        it.bg.range.map_or("~".to_string(), |r| format!("{}-{}", r.lo, r.hi)), b.source.as_deref().unwrap_or("~"), hex(&it.seen_at))
                }).collect();
                format!("ok {} {} {}", bits(value.revision), if rows.is_empty() { "-".to_string() } else { rows.join(";") }, list(&warnings))
            }
            ThemeParse::FormatNewer => "format-newer".to_string(),
            ThemeParse::LoadFailed => "load-failed".to_string(),
        }
    }
    pub fn targets_size(input: &[u8]) -> usize {
        match sol::parse_targets_file(input) {
            ThemeParse::Ready { value, warnings } => value.items.len() * 7 + value.items.iter().map(|it| it.seen_at.len()).sum::<usize>() + warnings.len(),
            _ => 1,
        }
    }
}

#[cfg(not(lane_hand))]
mod ty {
    use super::*;
    use sol::Status;
    fn status(s: Status) -> Option<String> {
        match s { Status::Ready => None, Status::FormatNewer => Some("format-newer".to_string()), Status::LoadFailed => Some("load-failed".to_string()) }
    }
    // StateParse has no warnings field: parseThemeState's list is always empty.
    #[cfg(not(lane_llvm))]
    pub fn state(input: &[u8]) -> String {
        let r = sol::parse_theme_state(input);
        if let Some(s) = status(r.status) { return s; }
        format!("ok {} {} -", r.active.as_deref().unwrap_or("~"), list(&r.order))
    }
    #[cfg(not(lane_llvm))]
    pub fn state_size(input: &[u8]) -> usize {
        let r = sol::parse_theme_state(input);
        if r.status != Status::Ready { return 1; }
        r.order.len() + r.active.map_or(0, |a| a.len())
    }
    // The llvm entry returns its ABI records (PruvOption, PruvOwned<PruvText>); read them as they are.
    #[cfg(lane_llvm)]
    fn status_llvm(s: sol::pruv_elements::Status) -> Option<String> {
        use sol::pruv_elements::Status as S;
        match s { S::Ready => None, S::FormatNewer => Some("format-newer".to_string()), S::LoadFailed => Some("load-failed".to_string()) }
    }
    #[cfg(lane_llvm)]
    pub fn state(input: &[u8]) -> String {
        use sol::pruv_elements::PruvOption;
        let r = sol::parse_theme_state(input);
        if let Some(s) = status_llvm(r.status) { return s; }
        let order: Vec<String> = r.order.as_slice().iter().map(|t| t.as_str().to_string()).collect();
        let active = match &r.active { PruvOption::Some(t) => t.as_str(), PruvOption::None => "~" };
        format!("ok {} {} -", active, list(&order))
    }
    #[cfg(lane_llvm)]
    pub fn state_size(input: &[u8]) -> usize {
        use sol::pruv_elements::PruvOption;
        let r = sol::parse_theme_state(input);
        if r.status != sol::pruv_elements::Status::Ready { return 1; }
        r.order.len() + match &r.active { PruvOption::Some(t) => t.len(), PruvOption::None => 0 }
    }
    #[cfg(not(lane_llvm))]
    pub fn targets(input: &[u8]) -> String {
        let r = sol::parse_targets_file(input);
        if let Some(s) = status(r.status) { return s; }
        let rows: Vec<String> = r.items.iter().map(|it| {
            format!("{},{},{},{},{},{},{},{},{},{},{}", it.host, kind_name(it.kind), it.id, it.image, bits(it.opacity), fit_name(it.fit),
                pos_name(it.position), bits(it.blur), it.range.as_ref().map_or("~".to_string(), |g| format!("{}-{}", g.lo, g.hi)),
                if it.source.is_empty() { "~" } else { &it.source }, hex(&it.seen_at))
        }).collect();
        format!("ok {} {} {}", bits(r.revision), if rows.is_empty() { "-".to_string() } else { rows.join(";") }, list(&r.warnings))
    }
    #[cfg(not(lane_llvm))]
    pub fn targets_size(input: &[u8]) -> usize {
        let r = sol::parse_targets_file(input);
        if r.status != Status::Ready { return 1; }
        r.items.len() * 7 + r.items.iter().map(|it| it.seen_at.len()).sum::<usize>() + r.warnings.len()
    }
}

fn case(line: &str) -> String {
    let (op, data) = line.split_once(' ').expect("case");
    let input = bytes_of(data);
    match op {
        "S" => ty::state(&input),
        #[cfg(not(lane_llvm))]
        "T" => ty::targets(&input),
        _ => "skip".to_string(),
    }
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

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

// A state.json with 200 order entries: 15 distinct theme ids repeated (so the 20-id cut never ends the walk) and
// every third entry not an id; the walk reads all 200.
fn state_doc() -> Vec<u8> {
    let mut s = String::from("{\"formatVersion\":1,\"active\":\"t-000000000007\",\"order\":[");
    for k in 0..200usize {
        if k > 0 { s.push(','); }
        if k % 3 == 2 { write!(s, "\"theme-{k}\"").unwrap(); } else { write!(s, "\"t-{:012}\"", k % 15).unwrap(); }
    }
    s.push_str("]}");
    s.into_bytes()
}

// A targets.json with `n` items: every tenth has a bad host (a warning), the rest a blurred target background with
// range, source and seenAt. Past 200 kept items the rest are walked for warnings and dropped.
fn targets_doc(n: usize) -> Vec<u8> {
    let mut s = String::from("{\"formatVersion\":1,\"format\":\"lair-theme-targets\",\"revision\":42.5,\"items\":[");
    for k in 0..n {
        if k > 0 { s.push(','); }
        let host = if k % 10 == 9 { "remote" } else if k % 2 == 0 { "local" } else { "h-pc_01" };
        let kind = if k % 3 == 0 { "set" } else { "session" };
        write!(s, "{{\"host\":\"{host}\",\"kind\":\"{kind}\",\"id\":\"s-{k:06}:main\",\"bg\":{{\"image\":\"{:016x}.jpg\",\"opacity\":0.35,\
            \"fit\":\"contain\",\"position\":\"bottom right\",\"blur\":8,\"range\":[3,250],\"source\":\"{:016x}.png\"}},\
            \"seenAt\":\"2026-12-09T10:{:02}:00.000Z\"}}", 0xabc000 + k, 0xdef000 + k, k % 60).unwrap();
    }
    s.push_str("]}");
    s.into_bytes()
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    let state = state_doc();
    cell("theme_state M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..20_000usize { sum += ty::state_size(black_box(&state)); }
        sum
    });
    #[cfg(not(lane_llvm))]
    {
        let medium = targets_doc(200);
        cell("targets_file M", rounds, || {
            let mut sum = 0usize;
            for _ in 0..1_000usize { sum += ty::targets_size(black_box(&medium)); }
            sum
        });
        let large = targets_doc(2000);
        cell("targets_file L", rounds, || {
            let mut sum = 0usize;
            for _ in 0..100usize { sum += ty::targets_size(black_box(&large)); }
            sum
        });
    }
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
