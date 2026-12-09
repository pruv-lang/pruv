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

// The packet is read into the hand record types (the neutral host model); both lanes convert them outside the timed loop.
use hand as h;
type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn text(f: &mut It) -> String { decode(take(f)) }
fn otext(f: &mut It) -> Option<String> { match take(f) { "-" => None, x => Some(decode(x)) } }
fn flag(f: &mut It) -> bool { match take(f) { "1" => true, "0" => false, x => panic!("bad flag {x}") } }
fn num(f: &mut It) -> usize { take(f).parse().unwrap() }
fn lang(x: &str) -> h::Lang { match x { "ko" => h::Lang::Ko, "en" => h::Lang::En, _ => panic!("bad lang {x}") } }
fn act(x: &str) -> h::MergeAct {
    match x { "Merge" => h::MergeAct::Merge, "SyncBase" => h::MergeAct::SyncBase, "Clean" => h::MergeAct::Clean, "Recheck" => h::MergeAct::Recheck, _ => panic!("bad action {x}") }
}
fn method_arg(x: &str) -> h::MethodArg {
    match x { "absent" => h::MethodArg::Absent, "squash" => h::MethodArg::Squash, "merge" => h::MethodArg::Merge, "other" => h::MethodArg::Other, _ => panic!("bad method {x}") }
}
fn method(x: &str) -> h::Method { match x { "Squash" => h::Method::Squash, "Merge" => h::Method::Merge, _ => panic!("bad method {x}") } }
fn preview(f: &mut It) -> (Option<h::Preview>, Option<String>) {
    match take(f) {
        "-" => (None, None),
        "P" => {
            let (error, key) = (otext(f), otext(f));
            let (base, head) = (text(f), text(f));
            let (files, dropped, dirty, behind, ahead) = (num(f), num(f), num(f), num(f), num(f));
            let (source_branch, message) = (otext(f), text(f));
            (Some(h::Preview { error, base, head, files, dropped, dirty, behind, ahead, source_branch, message }), key)
        }
        x => panic!("bad preview {x}"),
    }
}

// Host pieces that are not ported: the i18n keys that ride beside `basis.problem` and `preview.error`.
struct StepCase { lang: h::Lang, step: h::StepIn, basis: Option<h::Basis>, basis_key: Option<String>, error_key: Option<String> }
enum Case {
    Args(StepCase),
    Lines(h::LinesIn, h::Lang),
    Project(h::Lang, h::Lang, String, h::Now),
    Worktree(h::Lang, h::Lang, h::MergeAct, h::Live, Option<String>, Option<String>),
}

impl Case {
    fn read(line_text: &str) -> Case {
        let mut f = line_text.split_ascii_whitespace();
        let case = match take(&mut f) {
            "a" => {
                let lang = lang(take(&mut f));
                let action = act(take(&mut f));
                let prior_problem = otext(&mut f);
                let _prior_key = otext(&mut f);
                let method = method_arg(take(&mut f));
                let message = otext(&mut f);
                let (discard, delete_branch) = (flag(&mut f), flag(&mut f));
                let (basis, basis_key, error_key) = match take(&mut f) {
                    "-" => (None, None, None),
                    "B" => {
                        let (dir, source_root, branch, fingerprint, problem) = (otext(&mut f), otext(&mut f), otext(&mut f), otext(&mut f), otext(&mut f));
                        let basis_key = otext(&mut f);
                        let (preview, error_key) = preview(&mut f);
                        (Some(h::Basis { dir, source_root, branch, preview, fingerprint, problem }), basis_key, error_key)
                    }
                    x => panic!("bad basis {x}"),
                };
                Case::Args(StepCase { lang, step: h::StepIn { action, prior_problem, method, message, discard, delete_branch }, basis, basis_key, error_key })
            }
            "l" => {
                let lang = lang(take(&mut f));
                let action = act(take(&mut f));
                let method = method(take(&mut f));
                let (dir, source_root) = (text(&mut f), otext(&mut f));
                let (preview, _) = preview(&mut f);
                let (red_message, red_head) = (text(&mut f), text(&mut f));
                let (discard, delete_branch) = (flag(&mut f), flag(&mut f));
                Case::Lines(h::LinesIn { action, method, dir, source_root, preview, red_message, red_head, discard, delete_branch }, lang)
            }
            "c" => {
                let (l, tl) = (lang(take(&mut f)), lang(take(&mut f)));
                let evidence = text(&mut f);
                let now = match take(&mut f) { "E" => h::Now::Error, "P" => h::Now::Path(text(&mut f), flag(&mut f)), x => panic!("bad now {x}") };
                Case::Project(l, tl, evidence, now)
            }
            "w" => {
                let (l, tl) = (lang(take(&mut f)), lang(take(&mut f)));
                let action = act(take(&mut f));
                let live = h::Live { dir: otext(&mut f), head: otext(&mut f), fingerprint: otext(&mut f) };
                Case::Worktree(l, tl, action, live, otext(&mut f), otext(&mut f))
            }
            x => panic!("bad case {x}"),
        };
        assert!(f.next().is_none(), "packet has extra fields");
        case
    }
}

// Answers are canonical text the judge writes: `a` the sorted `key:value` writes, `l` the count and lines, `c` / `w` the verdict.
fn tok_s(s: &str) -> String { format!("s{}", &hex(s)[1..]) }
fn tok_o(o: &Option<String>) -> String { match o { Some(s) => tok_s(s), None => "~".to_string() } }
fn tok_k(o: &Option<String>) -> String { match o { Some(s) => format!("k{}", &hex(s)[1..]), None => "~".to_string() } }
fn tok_b(b: bool) -> String { (if b { "b1" } else { "b0" }).to_string() }
fn written(mut entries: Vec<(&'static str, String)>) -> String {
    entries.sort_by(|a, b| a.0.cmp(b.0));
    entries.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join("\n")
}
fn why_name(w: h::Why) -> &'static str {
    match w { h::Why::PathChanged => "PathChanged", h::Why::NoWorktree => "NoWorktree", h::Why::NoHead => "NoHead", h::Why::HeadMoved => "HeadMoved", h::Why::DirtyChanged => "DirtyChanged" }
}

// Both lanes run the same conversion and rendering with their own entries (`e` is hand or the Pruv solution).
macro_rules! lane {
    ($name:ident, $e:path) => {
        mod $name {
            use super::*;
            use $e as e;
            fn t(x: &str) -> String { x.to_string() }
            fn ot(x: &Option<String>) -> Option<String> { x.clone() }
            fn lang(x: h::Lang) -> e::Lang { match x { h::Lang::Ko => e::Lang::Ko, h::Lang::En => e::Lang::En } }
            fn act(x: h::MergeAct) -> e::MergeAct {
                match x { h::MergeAct::Merge => e::MergeAct::Merge, h::MergeAct::SyncBase => e::MergeAct::SyncBase, h::MergeAct::Clean => e::MergeAct::Clean, h::MergeAct::Recheck => e::MergeAct::Recheck }
            }
            fn preview(p: &h::Preview) -> e::Preview {
                e::Preview { error: ot(&p.error), base: t(&p.base), head: t(&p.head), files: p.files, dropped: p.dropped, dirty: p.dirty, behind: p.behind, ahead: p.ahead,
                    source_branch: ot(&p.source_branch), message: t(&p.message) }
            }
            fn live(l: &h::Live) -> e::Live { e::Live { dir: ot(&l.dir), head: ot(&l.head), fingerprint: ot(&l.fingerprint) } }
            pub enum Rec {
                Args { step: e::StepIn, basis: Option<e::Basis>, lang: e::Lang, host: HostArgs },
                Lines(e::LinesIn, e::Lang),
                Project(e::Lang, e::Lang, String, e::Now),
                Worktree(e::Lang, e::Lang, e::MergeAct, e::Live, Option<String>, Option<String>),
            }
            // The neutral host data render_args needs beside the lane's `MergeArgs`.
            pub struct HostArgs { action: h::MergeAct, basis_problem: Option<String>, basis_key: Option<String>, error: Option<String>, error_key: Option<String>,
                preview_ok: bool, has_basis: bool }
            pub fn rec(c: &Case) -> Rec {
                match c {
                    Case::Args(s) => {
                        let (basis_problem, preview_ok, error) = match &s.basis {
                            Some(b) => (b.problem.clone(), match &b.preview { Some(p) => p.error.as_deref().map_or(true, |x| x.is_empty()), None => false },
                                b.preview.as_ref().and_then(|p| p.error.clone())),
                            None => (None, false, None),
                        };
                        Rec::Args {
                            step: e::StepIn { action: act(s.step.action), prior_problem: ot(&s.step.prior_problem),
                                method: match s.step.method { h::MethodArg::Absent => e::MethodArg::Absent, h::MethodArg::Squash => e::MethodArg::Squash,
                                    h::MethodArg::Merge => e::MethodArg::Merge, h::MethodArg::Other => e::MethodArg::Other },
                                message: ot(&s.step.message), discard: s.step.discard, delete_branch: s.step.delete_branch },
                            basis: s.basis.as_ref().map(|b| e::Basis { dir: ot(&b.dir), source_root: ot(&b.source_root), branch: ot(&b.branch),
                                preview: b.preview.as_ref().map(preview), fingerprint: ot(&b.fingerprint), problem: ot(&b.problem) }),
                            lang: lang(s.lang),
                            host: HostArgs { action: s.step.action, basis_problem, basis_key: s.basis_key.clone(), error, error_key: s.error_key.clone(), preview_ok, has_basis: s.basis.is_some() },
                        }
                    }
                    Case::Lines(i, l) => Rec::Lines(
                        e::LinesIn { action: act(i.action), method: match i.method { h::Method::Squash => e::Method::Squash, h::Method::Merge => e::Method::Merge },
                            dir: t(&i.dir), source_root: ot(&i.source_root), preview: i.preview.as_ref().map(preview), red_message: t(&i.red_message), red_head: t(&i.red_head),
                            discard: i.discard, delete_branch: i.delete_branch },
                        lang(*l)),
                    Case::Project(l, tl, ev, now) => Rec::Project(lang(*l), lang(*tl), t(ev),
                        match now { h::Now::Error => e::Now::Error, h::Now::Path(p, r) => e::Now::Path(t(p), *r) }),
                    Case::Worktree(l, tl, a, lv, eh, ef) => Rec::Worktree(lang(*l), lang(*tl), act(*a), live(lv), ot(eh), ot(ef)),
                }
            }
            fn render_args(a: &e::MergeArgs, l: e::Lang, host: &HostArgs) -> String {
                let mut w: Vec<(&'static str, String)> = Vec::new();
                if !host.has_basis {
                    if let Some(p) = a.problem {
                        w.push(("problem", tok_o(&e::problem_text(p, l))));
                        w.push(("problemI18n", tok_k(&e::problem_key(p))));
                    }
                    return written(w);
                }
                w.push(("target", tok_o(&a.target)));
                match a.problem {
                    None => {}
                    Some(e::Problem::FromBasis) => { w.push(("problem", tok_o(&host.basis_problem))); w.push(("problemI18n", tok_k(&host.basis_key))); }
                    Some(e::Problem::FromPreview) => { w.push(("problem", tok_o(&host.error))); w.push(("problemI18n", tok_k(&host.error_key))); }
                    Some(p) => { w.push(("problem", tok_o(&e::problem_text(p, l)))); w.push(("problemI18n", tok_k(&e::problem_key(p)))); }
                }
                match host.action {
                    h::MergeAct::Merge => {
                        w.push(("args.method", tok_s(match a.method { e::Method::Merge => "merge", e::Method::Squash => "squash" })));
                        if host.preview_ok {
                            w.push(("args.message", tok_o(&a.message)));
                            w.push(("args.expectHead", tok_o(&a.expect_head)));
                            w.push(("expectFingerprint", tok_o(&a.expect_fingerprint)));
                        }
                    }
                    h::MergeAct::Clean => { w.push(("args.discard", tok_b(a.discard))); w.push(("args.deleteBranch", tok_b(a.delete_branch))); }
                    h::MergeAct::SyncBase => {}
                    h::MergeAct::Recheck => {}
                }
                written(w)
            }
            fn render_recheck(r: e::Recheck, l: e::Lang, tl: e::Lang) -> String {
                match r {
                    e::Recheck::Go => "G".to_string(),
                    e::Recheck::Skip => format!("K{}\u{1}{}", e::registered_meantime(tl).as_str().to_string(), e::registered_meantime(l).as_str().to_string()),
                    e::Recheck::GoExpect(head) => format!("E{}", tok_s(&head)),
                    e::Recheck::Stop(why) => {
                        let name = match why { e::Why::PathChanged => why_name(h::Why::PathChanged), e::Why::NoWorktree => why_name(h::Why::NoWorktree),
                            e::Why::NoHead => why_name(h::Why::NoHead), e::Why::HeadMoved => why_name(h::Why::HeadMoved), e::Why::DirtyChanged => why_name(h::Why::DirtyChanged) };
                        format!("S{name}\u{1}{}\u{1}{}", e::why_text(why, l).as_str().to_string(), e::why_text(why, tl).as_str().to_string())
                    }
                }
            }
            pub fn exec(r: &Rec) -> String {
                match r {
                    Rec::Args { step, basis, lang, host } => render_args(&e::merge_args(step, basis), *lang, host),
                    Rec::Lines(i, l) => { let ls = e::merge_lines(i, *l); format!("{}\u{1}{}", ls.len(), ls.join("\u{1}")) }
                    Rec::Project(l, tl, ev, now) => render_recheck(e::recheck_project(ev, now), *l, *tl),
                    Rec::Worktree(l, tl, a, lv, eh, ef) => render_recheck(e::recheck_worktree(*a, lv, eh, ef), *l, *tl),
                }
            }
            // timed: the verdict / args / lines are dropped as returned.
            pub fn shape(r: &Rec) {
                match r {
                    Rec::Args { step, basis, .. } => { black_box(e::merge_args(black_box(step), black_box(basis))); }
                    Rec::Lines(i, l) => { black_box(e::merge_lines(black_box(i), *l)); }
                    Rec::Project(_, _, ev, now) => { black_box(e::recheck_project(black_box(ev), black_box(now))); }
                    Rec::Worktree(_, _, a, lv, eh, ef) => { black_box(e::recheck_worktree(*a, black_box(lv), black_box(eh), black_box(ef))); }
                }
            }
        }
    };
}
lane!(ad_hand, super::hand);
lane!(ad_sol, super::sol);

// ---------------------------------------------------------------- perf cells (smoke)
// args_S: merge with a preview, 1e6 calls. args_M: each action and problem path in turn, 1e6 calls. lines_S: sync-base, 1e6 calls. lines_M: merge with dirty files,
// a source branch and a 3 KB redacted message (the clip works), 1e5 calls. recheck_S: each verdict in turn, 1e6 calls.
fn some(s: &str) -> Option<String> { Some(s.to_string()) }
fn clip(s: &str, n: usize) -> String { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1; } s[..n].to_string() }
fn big(unit: &str, n: usize) -> String { clip(&unit.repeat(n / unit.len() + 1), n) }
fn preview_of(error: Option<&str>, message: &str) -> h::Preview {
    h::Preview { error: error.map(str::to_string), base: "main".into(), head: "0123456789abcdef0123456789abcdef01234567".into(), files: 12, dropped: 3, dirty: 4, behind: 2, ahead: 5,
        source_branch: some("feature/한글-branch"), message: message.into() }
}
fn basis_of(preview: Option<h::Preview>, problem: Option<&str>) -> Option<h::Basis> {
    Some(h::Basis { dir: some("/Users/me/worktrees/pruv-0042"), source_root: some("/Users/me/Projects/pruv"), branch: some("lair/feature"), preview, fingerprint: some("fp-0123456789"),
        problem: problem.map(str::to_string) })
}
fn step_of(action: h::MergeAct, method: h::MethodArg, message: Option<String>, prior: Option<&str>) -> h::StepIn {
    h::StepIn { action, prior_problem: prior.map(str::to_string), method, message, discard: true, delete_branch: true }
}
fn args_case(step: h::StepIn, basis: Option<h::Basis>) -> Case { Case::Args(StepCase { lang: h::Lang::Ko, step, basis, basis_key: None, error_key: None }) }
fn lines_in(action: h::MergeAct, preview: Option<h::Preview>, red_message: String) -> h::LinesIn {
    h::LinesIn { action, method: h::Method::Squash, dir: "/Users/me/worktrees/pruv-0042".into(), source_root: some("/Users/me/Projects/pruv"), preview, red_message,
        red_head: "0123456789abcdef0123456789abcdef01234567".into(), discard: true, delete_branch: false }
}
fn cell_cases(name: &str) -> Vec<Case> {
    use h::{MergeAct as A, MethodArg as M};
    match name {
        "args_S" => vec![args_case(step_of(A::Merge, M::Squash, some("  commit text  "), None), basis_of(Some(preview_of(None, "preview text")), None))],
        "args_M" => {
            let ok = || basis_of(Some(preview_of(None, "preview text")), None);
            vec![
                args_case(step_of(A::Merge, M::Merge, None, None), ok()),
                args_case(step_of(A::Merge, M::Other, some("x"), None), ok()),
                args_case(step_of(A::Merge, M::Absent, some(&"a".repeat(4001)), None), ok()),
                args_case(step_of(A::Merge, M::Squash, None, None), basis_of(Some(preview_of(Some("diff failed"), "m")), None)),
                args_case(step_of(A::Merge, M::Squash, None, None), basis_of(None, Some("basis problem"))),
                args_case(step_of(A::SyncBase, M::Absent, None, None), basis_of(Some(preview_of(Some("diff failed"), "m")), None)),
                args_case(step_of(A::Clean, M::Absent, None, None), ok()),
                args_case(step_of(A::Recheck, M::Absent, None, Some("prior")), ok()),
                args_case(step_of(A::Merge, M::Squash, None, None), None),
            ]
        }
        "lines_S" => vec![Case::Lines(lines_in(h::MergeAct::SyncBase, Some(preview_of(None, "m")), String::new()), h::Lang::Ko)],
        "lines_M" => {
            let mut i = lines_in(h::MergeAct::Merge, Some(preview_of(None, "m")), big("커밋 글 😀 message ", 3072));
            i.method = h::Method::Merge;
            vec![Case::Lines(i, h::Lang::En)]
        }
        "recheck_S" => {
            let live = |dir: Option<&str>, head: Option<&str>, fp: Option<&str>| h::Live { dir: dir.map(str::to_string), head: head.map(str::to_string), fingerprint: fp.map(str::to_string) };
            vec![
                Case::Project(h::Lang::Ko, h::Lang::En, "/p".into(), h::Now::Path("/p".into(), false)),
                Case::Project(h::Lang::Ko, h::Lang::En, "/p".into(), h::Now::Path("/p".into(), true)),
                Case::Project(h::Lang::Ko, h::Lang::En, "/p".into(), h::Now::Path("/q".into(), false)),
                Case::Worktree(h::Lang::Ko, h::Lang::En, h::MergeAct::Merge, live(None, None, None), None, None),
                Case::Worktree(h::Lang::Ko, h::Lang::En, h::MergeAct::Merge, live(Some("/w"), None, None), None, None),
                Case::Worktree(h::Lang::Ko, h::Lang::En, h::MergeAct::Merge, live(Some("/w"), Some("h2"), Some("f")), some("h1"), some("f")),
                Case::Worktree(h::Lang::Ko, h::Lang::En, h::MergeAct::Merge, live(Some("/w"), Some("h1"), Some("g")), some("h1"), some("f")),
                Case::Worktree(h::Lang::Ko, h::Lang::En, h::MergeAct::Merge, live(Some("/w"), Some("h1"), Some("f")), some("h1"), some("f")),
                Case::Worktree(h::Lang::Ko, h::Lang::En, h::MergeAct::Clean, live(Some("/w"), None, None), None, None),
            ]
        }
        other => panic!("unknown cell {other}"),
    }
}
macro_rules! perf_cells {
    ($a:ident) => {{
        |name: &str, lane: &str, rounds: usize, calls: usize| {
            let recs: Vec<_> = cell_cases(name).iter().map($a::rec).collect();
            let mut at = 0usize;
            bench(lane, name, rounds, calls, || { $a::shape(&recs[at]); at += 1; if at == recs.len() { at = 0; } });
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
