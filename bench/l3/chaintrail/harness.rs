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

// The packet is read into the hand record types (the neutral host model); the Pruv lane converts them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn lang(f: &mut It) -> h::Lang { match take(f) { "K" => h::Lang::Ko, "E" => h::Lang::En, x => panic!("bad lang {x}") } }
fn merge(f: &mut It) -> Option<h::MergeAct> {
    match take(f) { "-" => None, "m" => Some(h::MergeAct::Merge), "s" => Some(h::MergeAct::SyncBase), "c" => Some(h::MergeAct::Clean),
        "r" => Some(h::MergeAct::Recheck), x => panic!("bad merge {x}") }
}

pub struct TrailCase { prev: Option<Vec<String>>, ai: Option<String>, title: String, id: String, target: String }
pub struct StepCase { card: String, merge: Option<h::MergeAct>, lang: h::Lang }
pub struct EngCase { t: h::EngTitle, lang: h::Lang }
pub enum Case { Trail(TrailCase), Sent(String), Step(StepCase), Eng(EngCase), Blocked(Vec<h::Prob>) }
impl Case {
    fn read(line: &str) -> Case {
        let mut f: It = line.split_ascii_whitespace();
        let f = &mut f;
        let case = match take(f) {
            "t" => {
                let prev = match take(f) { "-" => None, "P" => { let n = num(f); Some((0..n).map(|_| text(f)).collect()) } x => panic!("bad prev {x}") };
                Case::Trail(TrailCase { prev, ai: otext(f), title: text(f), id: text(f), target: text(f) })
            }
            "s" => Case::Sent(text(f)),
            "p" => Case::Step(StepCase { card: text(f), merge: merge(f), lang: lang(f) }),
            "e" => {
                let same_lang = flag(f);
                let add_project_evidence = flag(f);
                Case::Eng(EngCase { t: h::EngTitle { same_lang, title: text(f), title_ko: text(f), title_en: text(f), add_project_evidence }, lang: lang(f) })
            }
            "b" => {
                let n = num(f);
                Case::Blocked((0..n).map(|_| h::Prob { n: num(f), card_title_ko: text(f), card_title_en: text(f), merge: merge(f), text_ko: text(f), text_en: text(f),
                    has_i18n: flag(f) }).collect())
            }
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// The host writes JSON.stringify of a string.
fn jstr(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\u{8}' => o.push_str("\\b"), '\t' => o.push_str("\\t"), '\n' => o.push_str("\\n"),
            '\u{c}' => o.push_str("\\f"), '\r' => o.push_str("\\r"), c if (c as u32) < 0x20 => write!(o, "\\u{:04x}", c as u32).unwrap(), c => o.push(c),
        }
    }
    o.push('"');
    o
}

// Record conversion from the host model plus the host's JSON writers for the typed results; `t`, `opt` and `list` are the lane's builders.
macro_rules! convert {
    ($e:path) => {
        use $e as e;
        fn lg(l: h::Lang) -> e::Lang { match l { h::Lang::Ko => e::Lang::Ko, h::Lang::En => e::Lang::En } }
        fn mg(m: &Option<h::MergeAct>) -> Option<e::MergeAct> {
            m.as_ref().map(|x| match x { h::MergeAct::Merge => e::MergeAct::Merge, h::MergeAct::SyncBase => e::MergeAct::SyncBase,
                h::MergeAct::Clean => e::MergeAct::Clean, h::MergeAct::Recheck => e::MergeAct::Recheck })
        }
        pub enum Rec { Trail(Option<Vec<String>>, Option<String>, String, String, String), Sent(String), Step(String, Option<e::MergeAct>, e::Lang),
            Eng(e::EngTitle, e::Lang), Blocked(Vec<e::Prob>) }
        pub fn rec(c: &Case) -> Rec {
            match c {
                Case::Trail(x) => Rec::Trail(opt(&x.prev, |v| list(v, |s| t(s))), opt(&x.ai, |s| t(s)), t(&x.title), t(&x.id), t(&x.target)),
                Case::Sent(s) => Rec::Sent(t(s)),
                Case::Step(x) => Rec::Step(t(&x.card), mg(&x.merge), lg(x.lang)),
                Case::Eng(x) => Rec::Eng(e::EngTitle { same_lang: x.t.same_lang, title: t(&x.t.title), title_ko: t(&x.t.title_ko), title_en: t(&x.t.title_en),
                    add_project_evidence: x.t.add_project_evidence }, lg(x.lang)),
                Case::Blocked(v) => Rec::Blocked(list(v, |p| e::Prob { n: p.n, card_title_ko: t(&p.card_title_ko), card_title_en: t(&p.card_title_en), merge: mg(&p.merge),
                    text_ko: t(&p.text_ko), text_en: t(&p.text_en), has_i18n: p.has_i18n })),
            }
        }
        pub fn exec(r: &Rec) -> String {
            match r {
                Rec::Trail(p, a, ti, id, tg) => {
                    let v = e::chain_trail(p, a, ti, id, tg);
                    let mut o = String::from("[");
                    for (i, s) in v.iter().enumerate() { if i > 0 { o.push(','); } o.push_str(&jstr(s.as_str())); }
                    o.push(']');
                    o
                }
                Rec::Sent(s) => jstr(e::sent_title(s).as_str()),
                Rec::Step(c, m, l) => jstr(e::step_title(c, *m, *l).as_str()),
                Rec::Eng(x, l) => jstr(e::engine_title(x, *l).as_str()),
                Rec::Blocked(v) => match e::blocked_reasons(v) {
                    None => "-".to_string(),
                    Some(x) => format!("{{\"reason\":{},\"reasonEn\":{}}}", jstr(x.ko.as_str()), jstr(x.en.as_str())),
                },
            }
        }
        pub fn shape(r: &Rec) {
            match r {
                Rec::Trail(p, a, ti, id, tg) => { black_box(e::chain_trail(black_box(p), black_box(a), black_box(ti), black_box(id), black_box(tg))); }
                Rec::Sent(s) => { black_box(e::sent_title(black_box(s))); }
                Rec::Step(c, m, l) => { black_box(e::step_title(black_box(c), black_box(*m), black_box(*l))); }
                Rec::Eng(x, l) => { black_box(e::engine_title(black_box(x), black_box(*l))); }
                Rec::Blocked(v) => { black_box(e::blocked_reasons(black_box(v))); }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::hand);
}
mod ad_sol {
    use super::*;
    fn t(x: &str) -> String { x.to_string() }
    fn opt<A, B>(x: &Option<A>, f: impl Fn(&A) -> B) -> Option<B> { x.as_ref().map(f) }
    fn list<A, B>(x: &[A], f: impl Fn(&A) -> B) -> Vec<B> { x.iter().map(f).collect() }
    convert!(super::sol);
}

// ---------------------------------------------------------------- perf cells (smoke)
// chain_trail_S: no stored trail, ASCII titles, 1e6 calls. _M: stored trail of 8 Korean titles with a few astral chars, titles of 80-200 units, 1e5 calls.
// step_title_S: all 5 arms in turn, 1e6 calls. engine_title_S: 1e6 calls. blocked_reasons_M: 30 problems with Korean texts of 100-400 units, 1e4 calls;
// _L: 200 problems, 1e3 calls.
fn korean(units: usize, seed: usize) -> String {
    let base = ["가나다라마바사", "경로 /Users/me/x 를", "😀 막힘", "다시 확인해 줘", "설정 열기 실패"];
    let mut s = String::new();
    let mut i = seed;
    while s.chars().map(char::len_utf16).sum::<usize>() < units { s.push_str(base[i % base.len()]); s.push(' '); i += 1; }
    s
}
fn cell_case(name: &str) -> Case {
    match name {
        "chain_trail_S" => Case::Trail(TrailCase { prev: None, ai: None, title: "Fix the build".into(), id: "sess-0001".into(), target: "Review the diff".into() }),
        "chain_trail_M" => Case::Trail(TrailCase { prev: Some((0..8).map(|i| format!("{}{}", korean(30 + 3 * i, i), if i % 3 == 0 { "😀" } else { "" })).collect()),
            ai: None, title: korean(150, 1), id: "sess-0001".into(), target: korean(200, 2) }),
        "step_title_S" => Case::Step(StepCase { card: "Open page".into(), merge: None, lang: h::Lang::Ko }),
        "engine_title_S" => Case::Eng(EngCase { t: h::EngTitle { same_lang: false, title: "카드 제목".into(), title_ko: "한글 제목".into(), title_en: "English title".into(),
            add_project_evidence: false }, lang: h::Lang::En }),
        "blocked_reasons_M" | "blocked_reasons_L" => {
            let n = if name.ends_with('M') { 30 } else { 200 };
            Case::Blocked((0..n).map(|i| h::Prob { n: i + 1, card_title_ko: format!("카드 {i}"), card_title_en: format!("Card {i}"),
                merge: if i % 7 == 0 { Some(h::MergeAct::SyncBase) } else { None }, text_ko: korean(100 + (i * 37) % 300, i), text_en: korean(100 + (i * 41) % 300, i + 1),
                has_i18n: true }).collect())
        }
        other => panic!("unknown cell {other}"),
    }
}
// step_title_S rotates over its 5 arms through this list.
fn step_cases() -> Vec<Rec5> {
    vec![(None, "Open page"), (Some(h::MergeAct::Merge), "x"), (Some(h::MergeAct::SyncBase), "x"), (Some(h::MergeAct::Clean), "x"), (Some(h::MergeAct::Recheck), "x")]
}
type Rec5 = (Option<h::MergeAct>, &'static str);
static TICK: AtomicUsize = AtomicUsize::new(0);
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            if name == "step_title_S" {
                let recs: Vec<$a::Rec> = step_cases().iter().map(|(m, c)| $a::rec(&Case::Step(StepCase { card: c.to_string(), merge: *m, lang: h::Lang::Ko }))).collect();
                bench(lane, name, rounds, calls, || { let n = TICK.fetch_add(1, Relaxed) % recs.len(); $a::shape(&recs[n]); });
            } else {
                let case = cell_case(name);
                let r = $a::rec(&case);
                bench(lane, name, rounds, calls, || $a::shape(&r));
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
                println!("{}|{}", hex(&ad_hand::exec(&ad_hand::rec(&case))), hex(&ad_sol::exec(&ad_sol::rec(&case))));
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
