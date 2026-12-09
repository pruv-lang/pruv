#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}
fn hex(s: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * s.len());
    out.push('x');
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn option(field: &str) -> Option<String> { (field != "-").then(|| decode(field)) }
fn flag(field: &str) -> bool { match field { "1" => true, "0" => false, _ => panic!("bad flag {field}") } }

// Neutral inputs; each lane builds its own records from them outside the timed loop.
pub struct HConn { structured: bool, contract: i64, browser: bool }
pub struct HItem { text: String, text1: Option<String>, text_b: Option<String>, text_b1: Option<String> }

enum Case {
    Dedupe(Vec<(bool, String)>),
    Text(HConn, String, HItem),
}

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        match take(&mut f) {
            "dd" => {
                let n: usize = take(&mut f).parse().unwrap();
                Case::Dedupe((0..n).map(|_| (flag(take(&mut f)), decode(take(&mut f)))).collect())
            }
            "tf" => {
                let conn = HConn { structured: flag(take(&mut f)), contract: take(&mut f).parse().unwrap(), browser: flag(take(&mut f)) };
                let kind = decode(take(&mut f));
                let item = HItem { text: decode(take(&mut f)), text1: option(take(&mut f)), text_b: option(take(&mut f)), text_b1: option(take(&mut f)) };
                Case::Text(conn, kind, item)
            }
            other => panic!("bad kind {other}"),
        }
    }
}

fn list_text(v: &Option<Vec<String>>) -> String {
    match v {
        None => "N".to_string(),
        Some(v) => {
            let mut out = format!("L {}", v.len());
            for s in v { out.push(' '); out.push_str(&hex(s)); }
            out
        }
    }
}

macro_rules! lane {
    ($m:path) => {
        use $m as s;
        // the host reads the picked text from its own record
        pub fn read_pick<'a>(p: s::Pick, h: &'a HItem) -> &'a str {
            match p {
                s::Pick::Text => &h.text,
                s::Pick::Text1 => h.text1.as_deref().expect("Text1 picked without text1"),
                s::Pick::TextB => h.text_b.as_deref().expect("TextB picked without textB"),
                s::Pick::TextB1 => h.text_b1.as_deref().expect("TextB1 picked without textB1"),
            }
        }
        pub fn conn(h: &HConn) -> s::Conn { s::Conn { structured: h.structured, contract: h.contract, browser: h.browser } }
        pub fn exec(c: &Case) -> String {
            match c {
                Case::Dedupe(v) => { let l = list(v); list_text(&m_dedupe(&l)) }
                Case::Text(hc, kind, hi) => { let it = item(hi); hex(read_pick(m_pick(&conn(hc), kind, &it), hi)) }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    lane!(super::hand);
    pub type List = Vec<hand::Raw>;
    pub type Item = hand::Texts;
    pub fn list(v: &[(bool, String)]) -> List { v.iter().map(|(b, t)| hand::Raw { is_string: *b, text: t.clone() }).collect() }
    pub fn item(h: &HItem) -> Item { hand::Texts { text: h.text.clone(), text1: h.text1.clone(), text_b: h.text_b.clone(), text_b1: h.text_b1.clone() } }
    pub fn m_dedupe(l: &List) -> Option<Vec<String>> { hand::dedupe_watch_ids(l) }
    pub fn m_pick(c: &hand::Conn, kind: &str, it: &Item) -> hand::Pick { hand::text_pick(c, kind, it) }
}

#[cfg(not(llvm))]
mod ad_sol {
    use super::*;
    lane!(super::sol);
    pub type List = Vec<sol::Raw>;
    pub type Item = sol::Texts;
    pub fn list(v: &[(bool, String)]) -> List { v.iter().map(|(b, t)| sol::Raw { is_string: *b, text: t.clone() }).collect() }
    pub fn item(h: &HItem) -> Item { sol::Texts { text: h.text.clone(), text1: h.text1.clone(), text_b: h.text_b.clone(), text_b1: h.text_b1.clone() } }
    pub fn m_dedupe(l: &List) -> Option<Vec<String>> { sol::dedupe_watch_ids(l) }
    pub fn m_pick(c: &sol::Conn, kind: &str, it: &Item) -> sol::Pick { sol::text_pick(c, kind, it) }
}

#[cfg(llvm)]
mod ad_sol {
    use super::*;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    lane!(super::sol);
    fn t(x: &str) -> PruvText { PruvText::from(x) }
    fn ot(x: &Option<String>) -> e::PruvOption<PruvText> { match x { Some(v) => e::PruvOption::Some(t(v)), None => e::PruvOption::None } }
    pub type List = PruvOwned<e::Raw>;
    pub type Item = e::Texts;
    pub fn list(v: &[(bool, String)]) -> List {
        let mut out = PruvOwned::with_capacity(v.len());
        for (b, s) in v { out.push(e::Raw { is_string: *b, text: t(s) }); }
        out
    }
    pub fn item(h: &HItem) -> Item { e::Texts { text: t(&h.text), text1: ot(&h.text1), text_b: ot(&h.text_b), text_b1: ot(&h.text_b1) } }
    pub fn m_dedupe(l: &List) -> Option<Vec<String>> { sol::dedupe_watch_ids(l) }
    pub fn m_pick(c: &sol::Conn, kind: &str, it: &Item) -> sol::Pick { sol::text_pick(c, kind, it) }
}

// ---------------------------------------------------------------- perf cells (smoke)
// dedupe M: 2000 ids, half duplicates (each id twice, shuffled); L: 20000 ids. text_pick S: one attention item per call.
fn rng(state: &mut u64) -> u64 { *state ^= *state << 13; *state ^= *state >> 7; *state ^= *state << 17; *state }
fn cell_ids(n: usize) -> Vec<(bool, String)> {
    let mut st = 0x9e3779b97f4a7c15u64;
    let mut v: Vec<(bool, String)> = (0..n).map(|i| (true, format!("session-{:016x}", (i / 2) as u64 * 0x2545f4914f6cdd1d))).collect();
    for i in (1..n).rev() { let j = (rng(&mut st) % (i as u64 + 1)) as usize; v.swap(i, j); }
    v
}

macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| match name {
            "dedupe_watch_ids_M" | "dedupe_watch_ids_L" => {
                let l = $a::list(&cell_ids(if name == "dedupe_watch_ids_M" { 2000 } else { 20000 }));
                bench(lane, name, rounds, calls, || { black_box($a::m_dedupe(black_box(&l))); });
            }
            "text_pick_S" => {
                let h = HItem { text: "attention item: approve read_file".into(), text1: Some("attention item (v1)".into()), text_b: None,
                                text_b1: Some("browser approval: open page".into()) };
                let it = $a::item(&h);
                let conns = [$a::conn(&HConn { structured: false, contract: 1, browser: true }), $a::conn(&HConn { structured: true, contract: 2, browser: true }),
                             $a::conn(&HConn { structured: false, contract: 3, browser: false })];
                let kinds = ["attention.changed", "turn.updated"];
                let mut k = 0usize;
                bench(lane, name, rounds, calls, || {
                    k = k.wrapping_add(1);
                    black_box($a::m_pick(black_box(&conns[k % 3]), black_box(kinds[k & 1]), black_box(&it)));
                });
            }
            other => panic!("unknown cell {other}"),
        }
    }};
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut()) {
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","cell":"{cell_name}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", hex(&ad_hand::exec(&case)), hex(&ad_sol::exec(&case)));
            }
        }
        Some("perf") => {
            let cell_name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") { (perf_cells!(ad_hand))(cell_name, "hand", rounds, calls); }
            if selected.is_none() || selected == Some("pruv") { (perf_cells!(ad_sol))(cell_name, "pruv", rounds, calls); }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
