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
fn int(f: &mut It) -> i64 { take(f).parse().unwrap() }
fn texts(f: &mut It) -> Vec<String> { let n: usize = take(f).parse().unwrap(); (0..n).map(|_| decode(take(f))).collect() }

#[derive(Clone)]
struct Ent { stage: u64, mode: String, sha: String }
fn ents(f: &mut It) -> Vec<Ent> {
    let n: usize = take(f).parse().unwrap();
    (0..n).map(|_| { let stage = take(f).parse().unwrap(); let mode = decode(take(f)); Ent { stage, mode, sha: decode(take(f)) } }).collect()
}

#[derive(Clone)]
struct Pull { attached: bool, upstream: String, lines: Vec<String>, merging: bool, head: String, exp_head: String, exp_up: String,
              inc_code: i64, inc_out: String, anc_code: i64, merge_code: i64, merge_err: String, after: String }

#[derive(Clone)]
enum Case {
    Pull(Pull),
    Push { attached: bool, remote: String, names: Vec<String>, named_code: i64, named_out: String, branch: String, head: String, oid: String,
           urls: Vec<String>, shown: Vec<String> },
    Index { entries: Vec<Ent>, blocked: bool, version: String, hash_code: i64, hash_out: String },
    All { conflicts: bool, keys: Vec<String>, versions: Vec<String>, current: Vec<String> },
    Stage { path: String, entries: Vec<Ent>, version: Option<String>, current: String, old: Option<String>, old_indexed: bool, old_on_disk: bool },
    Unstage { path: String, old: Option<String>, has_head: bool },
    Revert { entries: Vec<Ent>, tracked: bool, on_disk: bool },
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "pull" => {
                let attached = flag(take(f)); let upstream = decode(take(f)); let lines = texts(f); let merging = flag(take(f));
                let head = decode(take(f)); let exp_head = decode(take(f)); let exp_up = decode(take(f)); let inc_code = int(f); let inc_out = decode(take(f));
                let anc_code = int(f); let merge_code = int(f); let merge_err = decode(take(f));
                Self::Pull(Pull { attached, upstream, lines, merging, head, exp_head, exp_up, inc_code, inc_out, anc_code, merge_code, merge_err, after: decode(take(f)) })
            }
            "push" => {
                let attached = flag(take(f)); let remote = decode(take(f)); let names = texts(f); let named_code = int(f); let named_out = decode(take(f));
                let branch = decode(take(f)); let head = decode(take(f)); let oid = decode(take(f)); let urls = texts(f);
                Self::Push { attached, remote, names, named_code, named_out, branch, head, oid, urls, shown: texts(f) }
            }
            "index" => { let entries = ents(f); let blocked = flag(take(f)); let version = decode(take(f)); let hash_code = int(f);
                Self::Index { entries, blocked, version, hash_code, hash_out: decode(take(f)) } }
            "all" => { let conflicts = flag(take(f)); let keys = texts(f); let versions = texts(f); Self::All { conflicts, keys, versions, current: texts(f) } }
            "stage" => { let path = decode(take(f)); let entries = ents(f); let version = option(take(f)); let current = decode(take(f)); let old = option(take(f));
                let old_indexed = flag(take(f)); Self::Stage { path, entries, version, current, old, old_indexed, old_on_disk: flag(take(f)) } }
            "unstage" => { let path = decode(take(f)); let old = option(take(f)); Self::Unstage { path, old, has_head: flag(take(f)) } }
            "revert" => { let entries = ents(f); let tracked = flag(take(f)); Self::Revert { entries, tracked, on_disk: flag(take(f)) } }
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
fn paths(v: &[String]) -> String { v.iter().map(|p| encode(p)).collect::<Vec<_>>().join(" ") }

// ---------------------------------------------------------------- lane adapters: the host flow of each Lair method, one copy per lane.
// `prep` builds the lane's entry values once (outside the timed loop); `exec` runs the flow; `render` = false only black-boxes the answers.
macro_rules! flows {
    ($m:ident, $In:ident, $code:ident, $count:expr, $stale:expr) => {
        pub fn exec(case: &Case, inp: &$In, render: bool) -> String {
            match case {
                Case::Pull(p) => {
                    if let Some(f) = $m::pull_blocker(p.attached, &p.lines, p.merging, &p.head, &p.upstream, &p.exp_head, &p.exp_up) {
                        return if render { format!("fail {}", $code(f)) } else { black_box(f); String::new() };
                    }
                    let Some(count) = $count($m::incoming_count(p.inc_code, &p.inc_out)) else { return if render { "problem incoming".into() } else { String::new() } };
                    if count == 0 {
                        let head = $m::pulled_head(&p.head, "");
                        return if render { format!("pulled 0 {}", encode(head)) } else { black_box(head); String::new() };
                    }
                    match $m::ancestor_verdict(p.anc_code) {
                        $m::Probe::Diverged => return if render { "fail diverged".into() } else { String::new() },
                        $m::Probe::Problem => return if render { "problem ancestor".into() } else { String::new() },
                        $m::Probe::Ancestor => {}
                    }
                    if p.merge_code != 0 {
                        let f = $m::merge_failure(&p.merge_err);
                        return if render { format!("fail {}", $code(f)) } else { black_box(f); String::new() };
                    }
                    let head = $m::pulled_head(&p.after, &p.upstream);
                    if render { format!("pulled {count} {}", encode(head)) } else { black_box(head); String::new() }
                }
                Case::Push { attached, remote, names, named_code, named_out, branch, head, oid, urls, shown } => {
                    let v = $m::push_target_gate(*attached, remote, names, *named_code, named_out, branch, head, oid, urls, shown);
                    if !render { black_box(v); return String::new(); }
                    match v { Some(f) => format!("fail {}", $code(f)), None => "go".into() }
                }
                Case::Index { blocked, version, hash_code, hash_out, entries } => {
                    let g = $m::write_index_gate(&inp.entries, *blocked, version);
                    let word = match g {
                        $m::IndexGate::Missing => "missing", $m::IndexGate::Kind => "kind", $m::IndexGate::Filter => "filter", $m::IndexGate::Conflict => "conflict",
                        $m::IndexGate::Write => match $m::hash_gate(*hash_code, hash_out, &entries[0].sha) {
                            $m::Hashed::Problem => "problem", $m::Hashed::Same => "same", $m::Hashed::Update => "update" },
                    };
                    if render { word.into() } else { black_box(word); String::new() }
                }
                Case::All { conflicts, keys, versions, current } => {
                    if *conflicts { return "conflict".into(); }
                    let v = $stale($m::first_stale(versions, current));
                    if !render { black_box(v); return String::new(); }
                    match v { Some(i) => format!("stale {}", encode(&keys[i])), None => "go".into() }
                }
                Case::Stage { path, version, current, old, old_indexed, old_on_disk, .. } => {
                    match $m::stage_gate(&inp.entries, version, current) {
                        $m::StageGate::Conflict => return if render { "conflict".into() } else { String::new() },
                        $m::StageGate::Stale => return if render { "stale".into() } else { String::new() },
                        $m::StageGate::Go => {}
                    }
                    let v = $m::stage_paths(path, old, *old_indexed, *old_on_disk);
                    if render { format!("add {}", paths(&v)) } else { black_box(v); String::new() }
                }
                Case::Unstage { path, old, has_head } => {
                    let v = $m::unstage_paths(path, old, *has_head);
                    if render { format!("{} {}", if *has_head { "reset" } else { "rm" }, paths(&v)) } else { black_box(v); String::new() }
                }
                Case::Revert { tracked, on_disk, .. } => {
                    let word = match $m::revert_gate(&inp.entries, *tracked, *on_disk) {
                        $m::Revert::Conflict => "conflict", $m::Revert::TrackedInside => "tracked", $m::Revert::Gone => "gone", $m::Revert::Trash => "trash",
                        $m::Revert::Checkout => "checkout" };
                    if render { word.into() } else { black_box(word); String::new() }
                }
            }
        }
    };
}

macro_rules! fail_code {
    ($m:ident) => {
        fn code(f: $m::PullFail) -> &'static str {
            match f { $m::PullFail::Detached => "detached", $m::PullFail::NoUpstream => "no-upstream", $m::PullFail::Conflict => "conflict",
                $m::PullFail::Dirty => "dirty", $m::PullFail::TargetChanged => "target-changed", $m::PullFail::Diverged => "diverged",
                $m::PullFail::OverwriteUntracked => "overwrite-untracked", $m::PullFail::Other => "other" }
        }
    };
}

fn case_entries(case: &Case) -> &[Ent] {
    match case { Case::Index { entries, .. } | Case::Stage { entries, .. } | Case::Revert { entries, .. } => entries, _ => &[] }
}

macro_rules! adapter_rs {
    ($ad:ident, $mm:ident) => {
        mod $ad {
            use super::*;
            use super::$mm as m;
            pub struct In { pub entries: Vec<m::Entry> }
            pub fn prep(case: &Case) -> In {
                In { entries: case_entries(case).iter().map(|e| m::Entry { stage: e.stage, mode: e.mode.clone(), sha: e.sha.clone() }).collect() }
            }
            fail_code!(m);
            flows!(m, In, code, |v: Option<u64>| v, |v: Option<usize>| v);
        }
    };
}

adapter_rs!(ad_hand, hand);
#[cfg(not(llvm))]
adapter_rs!(ad_sol, sol);

#[cfg(llvm)]
mod ad_sol {
    use super::*;
    use super::sol as m;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::{PruvOwned, PruvText};

    pub struct In { pub entries: PruvOwned<e::Entry> }
    fn s(x: &str) -> PruvText { PruvOwned::from_str(x) }
    pub fn prep(case: &Case) -> In {
        let list = case_entries(case);
        let mut entries = PruvOwned::with_capacity(list.len().max(1));
        for x in list { entries.push(e::Entry { stage: x.stage, mode: s(&x.mode), sha: s(&x.sha) }); }
        In { entries }
    }
    fn opt<T>(v: O<T>) -> Option<T> { match v { O::Some(x) => Some(x), O::None => None } }
    fail_code!(m);
    flows!(m, In, code, opt, opt);
}

// ---------------------------------------------------------------- perf cells (smoke): each cell is one host flow where the named entry dominates
fn hash(i: usize) -> String { let a = (i as u64).wrapping_mul(0x9e3779b97f4a7c15); format!("{a:016x}{:016x}{:08x}", a.rotate_left(17), (a >> 7) as u32) }
fn pull_cell(lines: usize) -> Pull {
    let (h, u) = (hash(1), hash(2));
    let status: Vec<String> = (0..lines).map(|i| if i + 1 == lines { format!("1 .M N... 100644 100644 100644 {} {} src/file{i}.rs", h, u) }
        else { format!("# branch.ab +0 -{i}") }).collect();
    Pull { attached: true, upstream: u.clone(), lines: status, merging: false, head: format!("{h}\n"), exp_head: h, exp_up: u,
           inc_code: 0, inc_out: "3\n".into(), anc_code: 0, merge_code: 1, merge_err: String::new(), after: String::new() }
}
fn stderr_tail(cap: usize) -> String {
    let mut t = String::with_capacity(cap);
    let line = "error: Your local changes would be kept; fatal: refusing to merge unrelated histories in src/lib/module.rs\n";
    while t.len() + line.len() <= cap { t.push_str(line); }
    t.push_str("hint: Diverging branches can't be fast-forwarded");
    t
}
fn ent(stage: u64, i: usize) -> Ent { Ent { stage, mode: "100644".into(), sha: hash(i) } }

fn cell(name: &str) -> Case {
    match name {
        "pull_M" => Case::Pull(Pull { lines: pull_cell(2000).lines, ..pull_cell(2000) }),
        "pull_L" => Case::Pull(pull_cell(200000)),
        "merge_M" => Case::Pull(Pull { merge_err: stderr_tail(400), ..pull_cell(0) }),
        "merge_L" => Case::Pull(Pull { merge_err: stderr_tail(6000), ..pull_cell(0) }),
        "index_M" => Case::Index { entries: vec![ent(0, 3)], blocked: false, version: hash(3), hash_code: 0, hash_out: format!("{}\n", hash(4)) },
        "stage_M" => Case::Stage { path: "src/backend/git-changes.ts".into(), entries: vec![ent(0, 5)], version: Some(hash(6)), current: hash(6),
                                   old: Some("src/backend/git.ts".into()), old_indexed: true, old_on_disk: false },
        "push_tiny" => Case::Push { attached: true, remote: "origin".into(), names: vec!["origin".into(), "upstream".into()], named_code: 0, named_out: "main\n".into(),
                                    branch: "main".into(), head: format!("{}\n", hash(7)), oid: hash(7), urls: vec!["https://h/r.git".into()], shown: vec!["https://h/r.git".into()] },
        "revert_tiny" => Case::Revert { entries: vec![ent(0, 8)], tracked: false, on_disk: true },
        "ancestor_tiny" => Case::Pull(Pull { anc_code: 1, ..pull_cell(0) }),
        other => panic!("unknown cell {other}"),
    }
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
                let (h, s) = (ad_hand::prep(&case), ad_sol::prep(&case));
                println!("{}|{}", encode(&ad_hand::exec(&case, &h, true)), encode(&ad_sol::exec(&case, &s, true)));
            }
        }
        Some("perf") => {
            let cell_name = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            let case = cell(cell_name);
            if selected.is_none() || selected == Some("hand") {
                let inp = ad_hand::prep(&case);
                bench("hand", cell_name, rounds, calls, || { black_box(ad_hand::exec(black_box(&case), &inp, false)); });
            }
            if selected.is_none() || selected == Some("pruv") {
                let inp = ad_sol::prep(&case);
                bench("pruv", cell_name, rounds, calls, || { black_box(ad_sol::exec(black_box(&case), &inp, false)); });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
