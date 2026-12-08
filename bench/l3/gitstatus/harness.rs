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
fn list<T>(f: &mut It, mut each: impl FnMut(&mut It) -> T) -> Vec<T> {
    let n: usize = take(f).parse().unwrap();
    (0..n).map(|_| each(f)).collect()
}
fn texts(f: &mut It) -> Vec<String> { list(f, |f| decode(take(f))) }

enum Case {
    Status { raw: String, folder: String, limit: usize },
    Names { raw: String, configured: String, upstream: String },
    Outside { folder: String, paths: Vec<String> },
    Push { names: Vec<String> },
    Fetch { upstream: Option<String>, push: Option<String>, names: Vec<String> },
    Badge { raw: String },
    Branches { refs: Vec<(String, String, String)>, names: Vec<String> },
    Renames { raw: String },
    Index { raw: String, path: String },
    Head { raw: String, path: String },
    Attrs { raw: String },
    ReadKind { stages: Vec<usize>, unstaged: bool, work: bool, head: bool },
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "status" => { let raw = decode(take(f)); let folder = decode(take(f)); Self::Status { raw, folder, limit: take(f).parse().unwrap() } }
            "names" => { let raw = decode(take(f)); let configured = decode(take(f)); Self::Names { raw, configured, upstream: decode(take(f)) } }
            "outside" => { let folder = decode(take(f)); Self::Outside { folder, paths: texts(f) } }
            "push" => Self::Push { names: texts(f) },
            "fetch" => { let upstream = option(take(f)); let push = option(take(f)); Self::Fetch { upstream, push, names: texts(f) } }
            "badge" => Self::Badge { raw: decode(take(f)) },
            "rbranches" => {
                let refs = list(f, |f| { let n = decode(take(f)); let o = decode(take(f)); (n, o, decode(take(f))) });
                Self::Branches { refs, names: texts(f) }
            }
            "renames" => Self::Renames { raw: decode(take(f)) },
            "index" => { let raw = decode(take(f)); Self::Index { raw, path: decode(take(f)) } }
            "head" => { let raw = decode(take(f)); Self::Head { raw, path: decode(take(f)) } }
            "attrs" => Self::Attrs { raw: decode(take(f)) },
            "readk" => {
                let stages = list(f, |f| take(f).parse().unwrap());
                let unstaged = flag(take(f));
                let work = flag(take(f));
                Self::ReadKind { stages, unstaged, work, head: flag(take(f)) }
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
fn enc_opt(value: Option<&str>) -> String { match value { Some(s) => encode(s), None => "-".to_string() } }
fn num_opt(value: Option<u64>) -> String { match value { Some(n) => n.to_string(), None => "-".to_string() } }
fn done<T>(render: bool, v: T, f: impl FnOnce(&T) -> String) -> String {
    if render { f(&v) } else { black_box(&v); String::new() }
}

const GROUPS: [&str; 2] = ["staged", "unstaged"];
const KINDS: [&str; 4] = ["added", "deleted", "modified", "conflict"];
const MARKS: [&str; 6] = ["untracked", "added", "deleted", "modified", "renamed", "conflict"];

// ---------------------------------------------------------------- lane adapters
macro_rules! adapter_rs {
    ($ad:ident, $m:ident) => {
        mod $ad {
            use super::*;
            use super::$m as m;

            fn entry_row(e: &m::Entry) -> String {
                let g = match e.group { m::Group::Staged => GROUPS[0], m::Group::Unstaged => GROUPS[1] };
                let k = match e.kind { m::Kind::Added => KINDS[0], m::Kind::Deleted => KINDS[1], m::Kind::Modified => KINDS[2], m::Kind::Conflict => KINDS[3] };
                let mk = match e.mark { m::Mark::Untracked => MARKS[0], m::Mark::Added => MARKS[1], m::Mark::Deleted => MARKS[2], m::Mark::Modified => MARKS[3],
                    m::Mark::Renamed => MARKS[4], m::Mark::Conflict => MARKS[5] };
                format!("e {} {} {g} {k} {mk} {} {} {} {} {}", encode(&e.path), encode(&e.rel), e.untracked as u8, e.submodule as u8,
                    enc_opt(e.old_path.as_deref()), enc_opt(e.old_rel.as_deref()), enc_opt(e.stamp.as_deref()))
            }
            pub fn status(raw: &str, folder: &str, limit: usize, render: bool) -> String {
                let l = m::status_entries(raw, folder);
                let g = m::glance(raw, folder);
                let c = m::cut_list(l.entries.len(), limit);
                let p = m::list_picks(&l.entries, limit);
                done(render, (l, g, c, p), |(l, g, c, p)| {
                    let mut out: Vec<String> = l.entries.iter().map(entry_row).collect();
                    out.push(format!("t {} {} {}", enc_opt(l.track.upstream.as_deref()), num_opt(l.track.ahead), num_opt(l.track.behind)));
                    out.push(format!("g {} {}", enc_opt(g.branch.as_deref()), g.changed));
                    out.push(format!("c {} {}", c.shown, c.dropped));
                    for x in p { out.push(format!("p {} {} {}", x.index, x.count as u8, x.stamp as u8)); }
                    out.join("\n")
                })
            }
            pub fn names(raw: &str, configured: &str, upstream: &str, render: bool) -> String {
                let v = m::remote_names(raw);
                let u = m::upstream_remote(configured, upstream);
                done(render, (v, u), |(v, u)| {
                    let mut out: Vec<String> = v.iter().map(|x| format!("n {}", encode(x))).collect();
                    out.push(format!("u {}", encode(&u)));
                    out.join("\n")
                })
            }
            pub fn outside(folder: &str, paths: &Vec<String>, render: bool) -> String {
                let v = m::outside_staged(paths, folder);
                done(render, v, |v| {
                    let first: Vec<String> = if v.first.is_empty() { vec![encode("")] } else { v.first.iter().map(|x| encode(x)).collect() };
                    format!("o {}\n{}", v.count, first.join("\n"))
                })
            }
            pub fn push(names: &Vec<String>, render: bool) -> String {
                if names.is_empty() { return done(render, (), |_| "none".to_string()); }
                let v = m::push_remote(names);
                done(render, v, |v| match v { m::Chosen::Remote(r) => format!("remote {}", encode(r)), m::Chosen::Ambiguous => "ambiguous".to_string(),
                    m::Chosen::NoRemote => "none".to_string() })
            }
            pub fn fetch(up: &Option<String>, push: &Option<String>, names: &Vec<String>, render: bool) -> String {
                let v = m::fetch_targets(up, push, names);
                done(render, v, |v| format!("f {}", v.iter().map(|x| encode(x)).collect::<Vec<_>>().join(" ")))
            }
            pub fn badge(raw: &str, render: bool) -> String {
                let v = m::badge_line(raw);
                done(render, v, |v| match v {
                    None => "none".to_string(),
                    Some(b) => format!("b {} {} {} {} {} {} {} {} {}", b.has_counts as u8, b.ahead, b.behind, b.has_unpushed as u8, b.unpushed, b.ask_host as u8,
                        encode(&b.host_branch), b.has_host_push as u8, encode(&b.host_push)),
                })
            }
            pub fn branches(refs: &Vec<(String, String, String)>, names: &Vec<String>, render: bool) -> String {
                let refs: Vec<m::RemoteRef> = refs.iter().map(|(n, o, s)| m::RemoteRef { name: n.clone(), oid: o.clone(), symref: s.clone() }).collect();
                let v = m::remote_branches(&refs, names);
                done(render, v, |v| format!("r {}", v.iter().map(|r| format!("{} {} {}", encode(&r.name), encode(&r.remote), r.oid)).collect::<Vec<_>>().join(" ")))
            }
            pub fn renames(raw: &str, render: bool) -> String {
                let v = m::rename_pairs(raw);
                done(render, v, |v| v.iter().map(|p| format!("r {} {}", encode(&p.new_path), encode(&p.old_path))).collect::<Vec<_>>().join("\n"))
            }
            pub fn index(raw: &str, path: &str, render: bool) -> String {
                let v = m::index_entries(raw, path);
                done(render, v, |v| v.iter().map(|e| format!("i {} {} {}", e.mode, e.sha, e.stage)).collect::<Vec<_>>().join("\n"))
            }
            pub fn head(raw: &str, path: &str, render: bool) -> String {
                let v = m::head_entry(raw, path);
                done(render, v, |h| if h.found { format!("h {} {}", h.mode, h.sha) } else { "none".to_string() })
            }
            pub fn attrs(raw: &str, render: bool) -> String {
                let v = m::attributes(raw);
                done(render, v, |a| format!("a {} {}", a.blocked as u8, a.binary as u8))
            }
            pub fn read_kind(stages: &[usize], unstaged: bool, work: bool, head: bool, render: bool) -> String {
                let index: Vec<m::IndexEntry> = stages.iter().map(|s| m::IndexEntry { mode: String::new(), sha: String::new(), stage: *s }).collect();
                let v = m::read_kind(&index, unstaged, work, head);
                done(render, v, |k| format!("k {}", match k { m::Kind::Added => KINDS[0], m::Kind::Deleted => KINDS[1], m::Kind::Modified => KINDS[2], m::Kind::Conflict => KINDS[3] }))
            }
        }
    };
}

adapter_rs!(ad_hand, hand);
#[cfg(not(llvm))]
adapter_rs!(ad_sol, sol);

#[cfg(llvm)]
mod ad_ll {
    use super::*;
    use super::sol as m;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::{PruvOwned, PruvText};

    fn txt(s: &PruvText) -> &str { std::str::from_utf8(s.as_slice()).unwrap() }
    fn s(x: &str) -> PruvText { PruvOwned::from_str(x) }
    fn ot(x: &O<PruvText>) -> Option<&str> { match x { O::Some(t) => Some(txt(t)), O::None => None } }
    fn ou(x: &O<u64>) -> Option<u64> { match x { O::Some(n) => Some(*n), O::None => None } }

    fn entry_row(x: &e::Entry) -> String {
        let g = match x.group { e::Group::Staged => GROUPS[0], e::Group::Unstaged => GROUPS[1] };
        let k = match x.kind { e::Kind::Added => KINDS[0], e::Kind::Deleted => KINDS[1], e::Kind::Modified => KINDS[2], e::Kind::Conflict => KINDS[3] };
        let mk = match x.mark { e::Mark::Untracked => MARKS[0], e::Mark::Added => MARKS[1], e::Mark::Deleted => MARKS[2], e::Mark::Modified => MARKS[3],
            e::Mark::Renamed => MARKS[4], e::Mark::Conflict => MARKS[5] };
        format!("e {} {} {g} {k} {mk} {} {} {} {} {}", encode(txt(&x.path)), encode(txt(&x.rel)), x.untracked as u8, x.submodule as u8,
            enc_opt(ot(&x.old_path)), enc_opt(ot(&x.old_rel)), enc_opt(ot(&x.stamp)))
    }
    pub fn status(raw: &str, folder: &str, limit: usize, render: bool) -> String {
        let l = m::status_entries(raw, folder);
        let g = m::glance(raw, folder);
        let c = m::cut_list(l.entries.len(), limit);
        let p = m::list_picks(&l.entries, limit);
        done(render, (l, g, c, p), |(l, g, c, p)| {
            let mut out: Vec<String> = l.entries.as_slice().iter().map(entry_row).collect();
            out.push(format!("t {} {} {}", enc_opt(ot(&l.track.upstream)), num_opt(ou(&l.track.ahead)), num_opt(ou(&l.track.behind))));
            out.push(format!("g {} {}", enc_opt(g.branch.as_deref()), g.changed));
            out.push(format!("c {} {}", c.shown, c.dropped));
            for x in p.as_slice() { out.push(format!("p {} {} {}", x.index, x.count as u8, x.stamp as u8)); }
            out.join("\n")
        })
    }
    pub fn names(raw: &str, configured: &str, upstream: &str, render: bool) -> String {
        let v = m::remote_names(raw);
        let u = m::upstream_remote(configured, upstream);
        done(render, (v, u), |(v, u)| {
            let mut out: Vec<String> = v.iter().map(|x| format!("n {}", encode(x))).collect();
            out.push(format!("u {}", encode(txt(u))));
            out.join("\n")
        })
    }
    pub fn outside(folder: &str, paths: &Vec<String>, render: bool) -> String {
        let v = m::outside_staged(paths, folder);
        done(render, v, |v| {
            let first: Vec<String> = if v.first.len() == 0 { vec![encode("")] } else { v.first.as_slice().iter().map(|x| encode(txt(x))).collect() };
            format!("o {}\n{}", v.count, first.join("\n"))
        })
    }
    pub fn push(names: &Vec<String>, render: bool) -> String {
        if names.is_empty() { return done(render, (), |_| "none".to_string()); }
        let v = m::push_remote(names);
        done(render, v, |v| match v { e::Chosen::Remote(r) => format!("remote {}", encode(txt(r))), e::Chosen::Ambiguous => "ambiguous".to_string(),
            e::Chosen::NoRemote => "none".to_string() })
    }
    pub fn fetch(up: &Option<String>, push: &Option<String>, names: &Vec<String>, render: bool) -> String {
        let v = m::fetch_targets(up, push, names);
        done(render, v, |v| format!("f {}", v.iter().map(|x| encode(x)).collect::<Vec<_>>().join(" ")))
    }
    pub fn badge(raw: &str, render: bool) -> String {
        let v = m::badge_line(raw);
        done(render, v, |v| match v {
            None => "none".to_string(),
            Some(b) => format!("b {} {} {} {} {} {} {} {} {}", b.has_counts as u8, b.ahead, b.behind, b.has_unpushed as u8, b.unpushed, b.ask_host as u8,
                encode(&b.host_branch), b.has_host_push as u8, encode(&b.host_push)),
        })
    }
    pub fn branches(refs: &Vec<(String, String, String)>, names: &Vec<String>, render: bool) -> String {
        let mut owned = PruvOwned::with_capacity(refs.len());
        for (n, o, y) in refs { owned.push(e::RemoteRef { name: s(n), oid: s(o), symref: s(y) }); }
        let v = m::remote_branches(&owned, names);
        done(render, v, |v| format!("r {}", v.as_slice().iter().map(|r| format!("{} {} {}", encode(txt(&r.name)), encode(txt(&r.remote)), txt(&r.oid))).collect::<Vec<_>>().join(" ")))
    }
    pub fn renames(raw: &str, render: bool) -> String {
        let v = m::rename_pairs(raw);
        done(render, v, |v| v.as_slice().iter().map(|p| format!("r {} {}", encode(txt(&p.new_path)), encode(txt(&p.old_path)))).collect::<Vec<_>>().join("\n"))
    }
    pub fn index(raw: &str, path: &str, render: bool) -> String {
        let v = m::index_entries(raw, path);
        done(render, v, |v| v.as_slice().iter().map(|x| format!("i {} {} {}", txt(&x.mode), txt(&x.sha), x.stage)).collect::<Vec<_>>().join("\n"))
    }
    pub fn head(raw: &str, path: &str, render: bool) -> String {
        let v = m::head_entry(raw, path);
        done(render, v, |h| if h.found { format!("h {} {}", h.mode, h.sha) } else { "none".to_string() })
    }
    pub fn attrs(raw: &str, render: bool) -> String {
        let v = m::attributes(raw);
        done(render, v, |a| format!("a {} {}", a.blocked as u8, a.binary as u8))
    }
    pub fn read_kind(stages: &[usize], unstaged: bool, work: bool, head: bool, render: bool) -> String {
        let mut index = PruvOwned::with_capacity(stages.len());
        for st in stages { index.push(e::IndexEntry { mode: s(""), sha: s(""), stage: *st }); }
        let v = m::read_kind(&index, unstaged, work, head);
        done(render, v, |k| format!("k {}", match k { m::Kind::Added => KINDS[0], m::Kind::Deleted => KINDS[1], m::Kind::Modified => KINDS[2], m::Kind::Conflict => KINDS[3] }))
    }
}

// ---------------------------------------------------------------- glue, one copy per lane
macro_rules! lane {
    ($lane:ident, $ad:ident) => {
        mod $lane {
            use super::*;
            use super::$ad as ad;

            pub fn exec(case: &Case, render: bool) -> String {
                match case {
                    Case::Status { raw, folder, limit } => ad::status(raw, folder, *limit, render),
                    Case::Names { raw, configured, upstream } => ad::names(raw, configured, upstream, render),
                    Case::Outside { folder, paths } => ad::outside(folder, paths, render),
                    Case::Push { names } => ad::push(names, render),
                    Case::Fetch { upstream, push, names } => ad::fetch(upstream, push, names, render),
                    Case::Badge { raw } => ad::badge(raw, render),
                    Case::Branches { refs, names } => ad::branches(refs, names, render),
                    Case::Renames { raw } => ad::renames(raw, render),
                    Case::Index { raw, path } => ad::index(raw, path, render),
                    Case::Head { raw, path } => ad::head(raw, path, render),
                    Case::Attrs { raw } => ad::attrs(raw, render),
                    Case::ReadKind { stages, unstaged, work, head } => ad::read_kind(stages, *unstaged, *work, *head, render),
                }
            }
        }
    };
}

lane!(hand_lane, ad_hand);
#[cfg(not(llvm))]
lane!(sol_lane, ad_sol);
#[cfg(llvm)]
lane!(sol_lane, ad_ll);

// ---------------------------------------------------------------- perf cells (smoke)
fn hash(i: usize) -> String { let a = (i as u64).wrapping_mul(0x9e3779b97f4a7c15); format!("{a:016x}{:016x}{:08x}", a.rotate_left(17), (a >> 7) as u32) }

fn status_raw(records: usize) -> String {
    let mut out: Vec<String> = vec![format!("# branch.oid {}", hash(0)), "# branch.head main".into(), "# branch.upstream origin/main".into(), "# branch.ab +3 -4".into()];
    for i in 0..records {
        let path = format!("sub/dir{}/file{i:05}.txt", i % 17);
        match i % 5 {
            0 => out.push(format!("? {path}")),
            1 => out.push(format!("1 .M N... 100644 100644 100644 {} {} {path}", hash(i), hash(i + 1))),
            2 => out.push(format!("1 M. N... 100644 100644 100644 {} {} {path}", hash(i), hash(i + 1))),
            3 => { out.push(format!("2 R. N... 100644 100644 100644 {} {} R100 {path}", hash(i), hash(i + 1))); out.push(format!("sub/old{i:05}.txt")); }
            _ => out.push(format!("u UU N... 100644 100644 100644 100644 {} {} {} {path}", hash(i), hash(i + 1), hash(i + 2))),
        }
    }
    out.join("\0")
}

fn cell(name: &str) -> Case {
    match name {
        "status_M" => Case::Status { raw: status_raw(2000), folder: "sub".into(), limit: 500 },
        "status_L" => Case::Status { raw: status_raw(40000), folder: "sub".into(), limit: 500 },
        "renames_M" => {
            let mut v: Vec<String> = Vec::new();
            for i in 0..2000 { v.push(if i % 3 == 0 { "C75".into() } else { "R100".into() }); v.push(format!("new{i:05}.txt")); v.push(format!("old{}.txt", i % 700)); }
            Case::Renames { raw: v.join("\0") }
        }
        "index_M" | "head_M" => {
            let recs: Vec<String> = (0..200).map(|i| if name == "index_M" { format!("100644 {} {}\tdir/file{i:03}.txt", hash(i), i % 4) }
                else { format!("100644 blob {}\tdir/file{i:03}.txt", hash(i)) }).collect();
            let raw = recs.join("\0");
            let path = "dir/file199.txt".to_string();
            if name == "index_M" { Case::Index { raw, path } } else { Case::Head { raw, path } }
        }
        "badge_M" => Case::Badge { raw: format!("*\0refs/heads/main\0origin/main\0[ahead 12, behind 3]\0refs/remotes/origin/main\0[ahead 12]") },
        "rbranches_M" => Case::Branches {
            refs: (0..2000).map(|i| (format!("refs/remotes/{}/branch{i:05}", ["origin", "up", "a/b"][i % 3]), hash(i), if i % 50 == 0 { "refs/remotes/origin/main".to_string() } else { String::new() })).collect(),
            names: vec!["origin".into(), "up".into(), "a/b".into()],
        },
        "push_tiny" => Case::Push { names: vec!["up".into(), "origin".into()] },
        "fetch_tiny" => Case::Fetch { upstream: Some("origin".into()), push: Some("fork".into()), names: vec!["origin".into()] },
        other => panic!("unknown cell {other}"),
    }
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut(&Case)) {
    let pool = cell(cell_name);
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(black_box(&pool)); }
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
                println!("{}|{}", encode(&hand_lane::exec(&case, true)), encode(&sol_lane::exec(&case, true)));
            }
        }
        Some("perf") => {
            let cell = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") {
                bench("hand", cell, rounds, calls, |case| { black_box(hand_lane::exec(case, false)); });
            }
            if selected.is_none() || selected == Some("pruv") {
                bench("pruv", cell, rounds, calls, |case| { black_box(sol_lane::exec(case, false)); });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
