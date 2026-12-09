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

type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn option(field: &str) -> Option<String> { (field != "-").then(|| decode(field)) }
fn flag(field: &str) -> bool { match field { "1" => true, "0" => false, _ => panic!("bad flag {field}") } }
fn count(f: &mut It) -> usize { take(f).parse().unwrap() }
fn code(word: &str, words: &[&str]) -> u8 { words.iter().position(|w| *w == word).unwrap_or_else(|| panic!("bad word {word}")) as u8 }
fn ocode(word: &str, words: &[&str]) -> Option<u8> { (word != "-").then(|| code(word, words)) }
// a JS number as its f64 bits (hand lane)
fn hnum(field: &str) -> Option<f64> { (field != "-").then(|| f64::from_bits(u64::from_str_radix(field.strip_prefix('h').expect("bits"), 16).unwrap())) }
// the host i64 of a JS number (Pruv lane): '-' none, 'K' outside the Pruv domain (KD-2 / KD-3 rows, Pruv lane not compared)
fn pnum(field: &str) -> Option<i64> { match field { "-" | "K" => None, n => Some(n.parse().unwrap()) } }

const TARGET: [&str; 3] = ["Window", "Area", "Whole"];
const EDGE: [&str; 4] = ["Top", "Bottom", "Left", "Right"];
const ACTION: [&str; 16] = ["SaveCapture", "SaveFileCopy", "SaveVersionCopy", "ExportSession", "NoteExport", "DelegationExport", "SaveDiagnostics",
    "BoardAddImage", "ProviderKeyClear", "McpSecretClear", "BrowserPrint", "BrowserPdf", "RecordsBackup", "RecordsImportInspect", "RecordsImport", "Other"];
const TY: [&str; 5] = ["Str", "Num", "Bool", "Obj", "Other"];

#[derive(Clone)]
pub struct HCap { target: u8, window: Option<String>, display: Option<String>, edge: Option<u8>, h: [Option<f64>; 4], p: [Option<i64>; 4], record: bool }
#[derive(Clone)]
pub struct HArg { key: String, ty: u8, text: String, h: Option<f64>, p: Option<i64>, frac: bool }
#[derive(Clone)]
pub struct HSpec {
    key: String, ty: u8, hmax: Option<f64>, pmax: Option<i64>, choices: Option<Vec<String>>, hlow: Option<f64>, plow: Option<i64>, hhigh: Option<f64>,
    phigh: Option<i64>,
}
#[derive(Clone)]
pub struct HScreen { preview: bool, required: Vec<String>, args: Vec<HArg>, specs: Vec<HSpec>, bytes: usize }

enum Case {
    Refs(String),
    Split(Vec<(bool, String)>),
    Cap(HCap),
    Path(u8, Vec<Option<String>>),
    Screen(HScreen),
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "refs" => Self::Refs(decode(take(f))),
            "split" => { let n = count(f); Self::Split((0..n).map(|_| { let w = flag(take(f)); (w, decode(take(f))) }).collect()) }
            "cap" => {
                let target = code(take(f), &TARGET);
                let window = option(take(f));
                let display = option(take(f));
                let edge = ocode(take(f), &EDGE);
                let (mut h, mut p) = ([None; 4], [None; 4]);
                for i in 0..4 { h[i] = hnum(take(f)); p[i] = pnum(take(f)); }
                Self::Cap(HCap { target, window, display, edge, h, p, record: flag(take(f)) })
            }
            "path" => { let a = code(take(f), &ACTION); Self::Path(a, (0..21).map(|_| option(take(f))).collect()) }
            "screen" => {
                let preview = flag(take(f));
                let n = count(f);
                let required = (0..n).map(|_| decode(take(f))).collect();
                let n = count(f);
                let args = (0..n).map(|_| {
                    let key = decode(take(f)); let ty = code(take(f), &TY); let text = option(take(f)).unwrap_or_default();
                    let h = hnum(take(f)); let p = pnum(take(f));
                    HArg { key, ty, text, h, p, frac: flag(take(f)) }
                }).collect();
                let n = count(f);
                let specs = (0..n).map(|_| {
                    let key = decode(take(f)); let ty = code(take(f), &TY);
                    let hmax = hnum(take(f)); let pmax = pnum(take(f));
                    let has = flag(take(f)); let k = count(f);
                    let list: Vec<String> = (0..k).map(|_| decode(take(f))).collect();
                    let hlow = hnum(take(f)); let plow = pnum(take(f)); let hhigh = hnum(take(f)); let phigh = pnum(take(f));
                    HSpec { key, ty, hmax, pmax, choices: has.then_some(list), hlow, plow, hhigh, phigh }
                }).collect();
                Self::Screen(HScreen { preview, required, args, specs, bytes: count(f) })
            }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * value.len());
    out.push('x');
    for b in value.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// ---------------------------------------------------------------- lane adapters
// `$m` holds a lane's functions and plain enums, `$e` its records (the same module except on rs/llvm, whose records are the
// pruv_elements ABI types). t / ot / list build a lane's text, optional text and list; rect / arg / spec build the number
// records, which differ by lane (hand: f64 like Lair; Pruv: host i64, LMAPPLAN103-G1).
macro_rules! records {
    ($m:path, $e:path) => {
        use $m as m;
        use $e as e;
        pub fn target(c: u8) -> m::Target { match c { 0 => m::Target::Window, 1 => m::Target::Area, _ => m::Target::Whole } }
        pub fn edge(c: u8) -> m::Edge { match c { 0 => m::Edge::Top, 1 => m::Edge::Bottom, 2 => m::Edge::Left, _ => m::Edge::Right } }
        pub fn ty(c: u8) -> e::Ty { match c { 0 => e::Ty::Str, 1 => e::Ty::Num, 2 => e::Ty::Bool, 3 => e::Ty::Obj, _ => e::Ty::Other } }
        pub fn action(c: u8) -> m::Action {
            use m::Action::*;
            [SaveCapture, SaveFileCopy, SaveVersionCopy, ExportSession, NoteExport, DelegationExport, SaveDiagnostics, BoardAddImage, ProviderKeyClear,
             McpSecretClear, BrowserPrint, BrowserPdf, RecordsBackup, RecordsImportInspect, RecordsImport, Other][c as usize]
        }
        pub fn parts(x: &[(bool, String)]) -> Parts { list(x.iter().map(|(w, s)| e::Part { wire: *w, text: t(s) }).collect()) }
        pub fn args(v: &[Option<String>]) -> e::Args {
            e::Args {
                destination: ot(&v[0]), path: ot(&v[1]), folder: ot(&v[2]), uploads: ot(&v[3]), tab_id: ot(&v[4]), account_id: ot(&v[5]), key: ot(&v[6]),
                capture_id: ot(&v[7]), turn_id: ot(&v[8]), version_id: ot(&v[9]), session_id: ot(&v[10]), id: ot(&v[11]), delegation_id: ot(&v[12]),
                t_workspace_path: ot(&v[13]), t_result_path: ot(&v[14]), t_generated_path: ot(&v[15]), t_reply_image: ot(&v[16]),
                t_reply_path: ot(&v[17]), t_source_id: ot(&v[18]), t_attachment_id: ot(&v[19]), t_session_id: ot(&v[20]),
            }
        }
        pub fn screen(x: &HScreen) -> Screen {
            Screen { preview: x.preview, required: x.required.clone(), args: list(x.args.iter().map(arg).collect()),
                     specs: list(x.specs.iter().map(spec).collect()), bytes: x.bytes }
        }
        pub fn cap(x: &HCap) -> Cap {
            Cap { target: target(x.target), window: x.window.clone(), display: x.display.clone(), edge: x.edge.map(edge), rect: rect(x), record: x.record }
        }
        pub struct Cap { target: m::Target, window: Option<String>, display: Option<String>, edge: Option<m::Edge>, rect: m::Rect, record: bool }
        pub struct Screen { preview: bool, required: Vec<String>, args: Args, specs: Specs, bytes: usize }

        pub fn m_refs(x: &str) -> usize { m::without_doc_refs(x).len() }
        pub fn m_split(x: &Parts) -> usize { view(&m::split_lines(x)).len() }
        pub fn m_cap(x: &Cap) -> usize { m::capture_line(x.target, &x.window, &x.display, x.edge, &x.rect, x.record).id.len() }
        pub fn m_path(a: m::Action, x: &e::Args) -> usize { view(&m::path_card(a, x)).len() }
        pub fn m_screen(x: &Screen) -> bool { m::screen_arg_problem(x.preview, &x.required, &x.args, &x.specs, x.bytes).is_some() }

        pub fn exec(case: &Case) -> String {
            match case {
                Case::Refs(x) => encode(m::without_doc_refs(x).as_str()),
                Case::Split(x) => view(&m::split_lines(&parts(x))).iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" "),
                Case::Cap(h) => {
                    let x = cap(h);
                    let c = m::capture_line(x.target, &x.window, &x.display, x.edge, &x.rect, x.record);
                    let edge = match oe(c.edge) { Some(e) => format!("{e:?}"), None => "-".into() };
                    format!("{:?} {edge} {} {} {} {} {} {}", c.key, encode(c.id.as_str()), encode(c.x.as_str()), encode(c.y.as_str()),
                            encode(c.width.as_str()), encode(c.height.as_str()), if c.record_limit { 1 } else { 0 })
                }
                Case::Path(a, v) => {
                    let lines = m::path_card(action(*a), &args(v));
                    let lines = view(&lines);
                    if lines.is_empty() { return "0".into(); }
                    let mut s = lines.len().to_string();
                    for l in lines {
                        let labels = view(&l.labels);
                        write!(s, " {:?} {} {}", l.key, encode(l.value.as_str()), labels.len()).unwrap();
                        for b in labels { write!(s, " {:?} {}", b.key, encode(b.value.as_str())).unwrap(); }
                    }
                    s
                }
                Case::Screen(h) => {
                    let x = screen(h);
                    match m::screen_arg_problem(x.preview, &x.required, &x.args, &x.specs, x.bytes) {
                        None => "ok".into(),
                        Some(p) => {
                            let why = format!("{:?}", p.why);
                            let allowed = if why == "Value" { p.allowed.as_str() } else { "" };
                            format!("{why} {} {}", encode(p.field.as_str()), encode(allowed))
                        }
                    }
                }
            }
        }
    };
}

mod ad_hand {
    use super::*;
    type Parts = Vec<e::Part>;
    type Args = Vec<e::Arg>;
    type Specs = Vec<e::Spec>;
    fn t(x: &str) -> String { x.to_string() }
    fn ot(x: &Option<String>) -> Option<String> { x.clone() }
    fn oe<T>(x: Option<T>) -> Option<T> { x }
    fn list<T>(v: Vec<T>) -> Vec<T> { v }
    fn view<T>(v: &Vec<T>) -> &[T] { v }
    fn rect(x: &HCap) -> m::Rect { m::Rect { x: x.h[0], y: x.h[1], width: x.h[2], height: x.h[3] } }
    fn arg(x: &HArg) -> e::Arg { e::Arg { key: t(&x.key), ty: ty(x.ty), text: t(&x.text), num: x.h } }
    fn spec(x: &HSpec) -> e::Spec {
        e::Spec { key: t(&x.key), ty: ty(x.ty), max_len: x.hmax, choices: x.choices.clone(), low: x.hlow, high: x.hhigh }
    }
    records!(super::hand, super::hand);
}

// the Pruv record shapes, shared by rs/rust and rs/llvm
macro_rules! pruv_numbers {
    () => {
        fn rect(x: &HCap) -> m::Rect { m::Rect { x: x.p[0], y: x.p[1], width: x.p[2], height: x.p[3] } }
        fn arg(x: &HArg) -> e::Arg { e::Arg { key: t(&x.key), ty: ty(x.ty), text: t(&x.text), num: oe_in(x.p), frac: x.frac } }
        fn spec(x: &HSpec) -> e::Spec {
            let choices = x.choices.as_deref().unwrap_or(&[]);
            e::Spec { key: t(&x.key), ty: ty(x.ty), max_len: oe_in(x.pmax), choices: list(choices.iter().map(|c| t(c)).collect()),
                      has_choices: x.choices.is_some(), low: oe_in(x.plow), high: oe_in(x.phigh) }
        }
    };
}

#[cfg(not(llvm))]
mod ad_sol {
    use super::*;
    type Parts = Vec<e::Part>;
    type Args = Vec<e::Arg>;
    type Specs = Vec<e::Spec>;
    fn t(x: &str) -> String { x.to_string() }
    fn ot(x: &Option<String>) -> Option<String> { x.clone() }
    fn oe<T>(x: Option<T>) -> Option<T> { x }
    fn oe_in<T>(x: Option<T>) -> Option<T> { x }
    fn list<T>(v: Vec<T>) -> Vec<T> { v }
    fn view<T>(v: &Vec<T>) -> &[T] { v }
    pruv_numbers!();
    records!(super::sol, super::sol);
}

#[cfg(llvm)]
mod ad_sol {
    use super::*;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::{PruvElement, PruvOwned, PruvText};
    type Parts = PruvOwned<e::Part>;
    type Args = PruvOwned<e::Arg>;
    type Specs = PruvOwned<e::Spec>;
    fn t(x: &str) -> PruvText { PruvOwned::from_str(x) }
    fn ot(x: &Option<String>) -> O<PruvText> { match x { Some(v) => O::Some(t(v)), None => O::None } }
    fn oe<T>(x: O<T>) -> Option<T> { match x { O::Some(v) => Some(v), O::None => None } }
    fn oe_in<T>(x: Option<T>) -> O<T> { match x { Some(v) => O::Some(v), None => O::None } }
    fn list<T: PruvElement>(v: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(v.len());
        for x in v { out.push(x); }
        out
    }
    fn view<T>(v: &PruvOwned<T>) -> &[T] { v.as_slice() }
    pruv_numbers!();
    records!(super::sol, super::sol::pruv_elements);
}

// ---------------------------------------------------------------- perf cells (smoke)
fn rng(state: &mut u64) -> u64 { *state ^= *state << 13; *state ^= *state >> 7; *state ^= *state << 17; *state }
fn word(state: &mut u64, n: usize) -> String {
    const CH: [&str; 8] = ["a", "b", " ", "가", "é", "😀", "z", "\t"];
    let mut s = String::with_capacity(n * 2);
    while s.len() < n { s.push_str(CH[(rng(state) % 8) as usize]); }
    s
}
fn num(v: f64) -> (Option<f64>, Option<i64>, bool) { (Some(v), Some(v.floor() as i64), v != v.floor()) }
fn int_spec(key: String, ty: u8, max: Option<i64>, choices: Option<Vec<String>>, low: Option<i64>, high: Option<i64>) -> HSpec {
    HSpec { key, ty, hmax: max.map(|v| v as f64), pmax: max, choices, hlow: low.map(|v| v as f64), plow: low, hhigh: high.map(|v| v as f64), phigh: high }
}
fn arg_of(key: String, spec: &HSpec, st: &mut u64, bad: bool) -> HArg {
    let r = rng(st);
    match spec.ty {
        0 => {
            let text = match &spec.choices {
                Some(c) => if bad { "nope".to_string() } else { c[(r % c.len() as u64) as usize].clone() },
                None => word(st, if bad { 200 } else { 24 }),
            };
            HArg { key, ty: 0, text, h: None, p: None, frac: false }
        }
        1 => {
            let v = if bad { 1000.5 } else { (r % 50) as f64 + if r % 3 == 0 { 0.5 } else { 0.0 } };
            let (h, p, frac) = num(v);
            HArg { key, ty: 1, text: String::new(), h, p, frac }
        }
        _ => HArg { key, ty: 2, text: String::new(), h: None, p: None, frac: false },
    }
}
// `n` screen calls of `width` args against `width + 2` specs; one call in ten breaks one rule (too long, outside, not a choice, unknown, missing)
fn cell_screens(n: usize, width: usize) -> Vec<HScreen> {
    let mut st = 0x9e3779b97f4a7c15u64;
    (0..n).map(|i| {
        let specs: Vec<HSpec> = (0..width + 2).map(|k| {
            let key = format!("field_{k}");
            match k % 4 {
                0 => int_spec(key, 0, Some(64), None, None, None),
                1 => int_spec(key, 0, None, Some(vec!["fast".into(), "slow".into(), "auto".into(), "off".into()]), None, None),
                2 => int_spec(key, 1, None, None, Some(0), Some(100)),
                _ => int_spec(key, 2, None, None, None, None),
            }
        }).collect();
        let bad_at = (i % 10 == 9).then(|| (rng(&mut st) % width as u64) as usize);
        let mut args: Vec<HArg> = (0..width).map(|k| arg_of(specs[k].key.clone(), &specs[k], &mut st, bad_at == Some(k))).collect();
        if bad_at == Some(0) && i % 20 == 19 { args[0].key = "stray".into(); }
        let required = vec![specs[0].key.clone(), specs[1].key.clone()];
        HScreen { preview: false, required, args, specs, bytes: 40 * width }
    }).collect()
}
fn cell_texts(n: usize) -> Vec<String> {
    let mut st = 0x2545f4914f6cdd1du64;
    (0..n).map(|_| {
        let mut s = String::with_capacity(440);
        for k in 0..3 {
            s.push_str(&word(&mut st, 90));
            s.push_str([" (docs/notes/plan-2026.md) ", " （같은 문서 3장） ", "  (docs/a.md)\u{3000}"][k]);
        }
        while s.len() < 400 { s.push_str(&word(&mut st, 8)); }
        s
    }).collect()
}
fn cell_paths(n: usize) -> Vec<(u8, Vec<Option<String>>)> {
    let mut st = 0x6a09e667f3bcc909u64;
    (0..n).map(|i| {
        let v: Vec<Option<String>> = (0..21).map(|k| (rng(&mut st) % 4 != 0).then(|| format!("/Users/me/Projects/app/out-{k}/{}", word(&mut st, 40)))).collect();
        ((i % 16) as u8, v)
    }).collect()
}

macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| match name {
            "screen_arg_problem_M" | "screen_arg_problem_L" => {
                let (n, width) = if name == "screen_arg_problem_M" { (1000, 6) } else { (1, 200) };
                let lanes: Vec<_> = cell_screens(n, width).iter().map($a::screen).collect();
                bench(lane, name, rounds, calls, || { for x in &lanes { black_box($a::m_screen(black_box(x))); } });
            }
            "without_doc_refs_M" => {
                let texts = cell_texts(1000);
                bench(lane, name, rounds, calls, || { for x in &texts { black_box($a::m_refs(black_box(x))); } });
            }
            "path_card_M" => {
                let lanes: Vec<_> = cell_paths(1600).iter().map(|(a, v)| ($a::action(*a), $a::args(v))).collect();
                bench(lane, name, rounds, calls, || { for (a, x) in &lanes { black_box($a::m_path(*a, black_box(x))); } });
            }
            "capture_line_tiny" => {
                let h = HCap { target: 1, window: None, display: Some("display-1".into()), edge: None, h: [Some(10.4), Some(20.5), Some(640.0), Some(480.0)],
                               p: [Some(10), Some(21), Some(640), Some(480)], record: true };
                let x = $a::cap(&h);
                bench(lane, name, rounds, calls, || { black_box($a::m_cap(black_box(&x))); });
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
                println!("{}|{}", encode(&ad_hand::exec(&case)), encode(&ad_sol::exec(&case)));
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
