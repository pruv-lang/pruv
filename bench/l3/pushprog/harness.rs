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

// A neutral turn; each lane builds its own record from it outside the timed loop.
pub struct HTurn { id: String, status: String, created_at: String, completed_at: Option<String>, has_list: bool, acts: Vec<(String, String)>, dropped: i64 }

enum Case {
    Prog(HTurn, String),
    Lang(String),
}

impl Case {
    fn read(line: &str) -> Case {
        let mut f = line.split_ascii_whitespace();
        match take(&mut f) {
            "prog" => {
                let id = decode(take(&mut f));
                let status = decode(take(&mut f));
                let created_at = decode(take(&mut f));
                let completed_at = option(take(&mut f));
                let has_list = flag(take(&mut f));
                let dropped: i64 = take(&mut f).parse().unwrap();
                let now = decode(take(&mut f));
                let n: usize = take(&mut f).parse().unwrap();
                let acts = (0..n).map(|_| (decode(take(&mut f)), decode(take(&mut f)))).collect();
                Case::Prog(HTurn { id, status, created_at, completed_at, has_list, acts, dropped }, now)
            }
            "lang" => Case::Lang(decode(take(&mut f))),
            other => panic!("bad kind {other}"),
        }
    }
}

macro_rules! answers {
    ($m:path) => {
        use $m as s;
        pub fn state_word(x: s::State) -> &'static str {
            match x { s::State::Running => "running", s::State::Done => "done", s::State::Failed => "failed", s::State::Stopped => "stopped" }
        }
        pub fn prog_text(p: &Option<s::Progress>) -> String {
            match p {
                None => "N".to_string(),
                Some(p) => format!("P {} {} {} {} {} {}", state_word(p.state), hex(&p.turn_id), hex(&p.started_at), hex(&p.updated_at),
                                   p.steps.map_or("-".to_string(), |v| v.to_string()), p.step.as_deref().map_or("-".to_string(), hex)),
            }
        }
        pub fn lang_text(l: Option<s::Lang>) -> String {
            match l { None => "-".into(), Some(s::Lang::Ko) => "ko".into(), Some(s::Lang::En) => "en".into() }
        }
    };
}

mod ad_hand {
    use super::*;
    answers!(super::hand);
    pub fn turn(h: &HTurn) -> hand::ProgressTurn {
        hand::ProgressTurn { id: h.id.clone(), status: h.status.clone(), created_at: h.created_at.clone(), completed_at: h.completed_at.clone(),
            has_list: h.has_list, activity: h.acts.iter().map(|(t, st)| hand::Activity { title: t.clone(), status: st.clone() }).collect(),
            activity_dropped: h.dropped }
    }
    pub type Turn = hand::ProgressTurn;
    pub fn m_prog(t: &Turn, now: &str) -> Option<hand::Progress> { hand::progress_of(t, now) }
    pub fn m_lang(raw: &str) -> Option<hand::Lang> { hand::clean_language(raw) }
    pub fn exec(c: &Case) -> String {
        match c {
            Case::Prog(h, now) => prog_text(&m_prog(&turn(h), now)),
            Case::Lang(raw) => lang_text(m_lang(raw)),
        }
    }
}

#[cfg(not(llvm))]
mod ad_sol {
    use super::*;
    answers!(super::sol);
    pub type Turn = sol::ProgressTurn;
    pub fn turn(h: &HTurn) -> Turn {
        sol::ProgressTurn { id: h.id.clone(), status: h.status.clone(), created_at: h.created_at.clone(), completed_at: h.completed_at.clone(),
            has_list: h.has_list, activity: h.acts.iter().map(|(t, st)| sol::Activity { title: t.clone(), status: st.clone() }).collect(),
            activity_dropped: h.dropped }
    }
    pub fn m_prog(t: &Turn, now: &str) -> Option<sol::Progress> { sol::progress_of(t, now) }
    pub fn m_lang(raw: &str) -> Option<sol::Lang> { sol::clean_language(raw) }
    pub fn exec(c: &Case) -> String {
        match c {
            Case::Prog(h, now) => prog_text(&m_prog(&turn(h), now)),
            Case::Lang(raw) => lang_text(m_lang(raw)),
        }
    }
}

#[cfg(llvm)]
mod ad_sol {
    use super::*;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_owned::{PruvOwned, PruvText};
    answers!(super::sol);
    fn t(x: &str) -> PruvText { PruvText::from(x) }
    pub type Turn = e::ProgressTurn;
    pub fn turn(h: &HTurn) -> Turn {
        let mut activity = PruvOwned::with_capacity(h.acts.len());
        for (title, status) in &h.acts { activity.push(e::Activity { title: t(title), status: t(status) }); }
        e::ProgressTurn { id: t(&h.id), status: t(&h.status), created_at: t(&h.created_at),
            completed_at: match &h.completed_at { Some(v) => e::PruvOption::Some(t(v)), None => e::PruvOption::None },
            has_list: h.has_list, activity, activity_dropped: h.dropped }
    }
    pub fn m_prog(x: &Turn, now: &str) -> Option<sol::Progress> { sol::progress_of(x, now) }
    pub fn m_lang(raw: &str) -> Option<sol::Lang> { sol::clean_language(raw) }
    pub fn exec(c: &Case) -> String {
        match c {
            Case::Prog(h, now) => prog_text(&m_prog(&turn(h), now)),
            Case::Lang(raw) => lang_text(m_lang(raw)),
        }
    }
}

// ---------------------------------------------------------------- perf cells (smoke)
// S: 8 activities, the running one in the middle; M: 2000 activities, the running one near the start (the backwards scan walks
// almost the whole list). Titles are 60-120 chars with leading / trailing spaces so clip trims and cuts.
fn cell_turn(n: usize, running_at: usize) -> HTurn {
    let acts = (0..n).map(|i| {
        let title = format!("  step {i}: {}  ", "편집 read_file src/remote/phone-push.ts ".repeat(1 + i % 3));
        (title, if i == running_at { "running".to_string() } else { "done".to_string() })
    }).collect();
    HTurn { id: "turn-0123456789abcdef".into(), status: "running".into(), created_at: "2026-12-09T05:00:00.000Z".into(),
            completed_at: None, has_list: true, acts, dropped: 3 }
}

macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let now = "2026-12-09T05:00:15.000Z";
            match name {
                "progress_of_S" | "progress_of_M" => {
                    let h = if name == "progress_of_S" { cell_turn(8, 4) } else { cell_turn(2000, 5) };
                    let x = $a::turn(&h);
                    bench(lane, name, rounds, calls, || { black_box($a::m_prog(black_box(&x), black_box(now))); });
                }
                "clean_language_tiny" => {
                    let raws = ["ko", "en", "fr", ""];
                    bench(lane, name, rounds, calls, || { for r in raws { black_box($a::m_lang(black_box(r))); } });
                }
                other => panic!("unknown cell {other}"),
            }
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
