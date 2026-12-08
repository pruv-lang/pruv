#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use hand as h;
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

fn measure(n: usize, f: &mut dyn FnMut() -> usize) -> (usize, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

// ---------------------------------------------------------------- input words
type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn unum(p: &mut Words) -> u64 { word(p).parse().unwrap() }
fn ix(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt_s(p: &mut Words) -> Option<String> { let w = word(p); if w == "-" { None } else { Some(unhex(&w[1..])) } }
fn opt_n(p: &mut Words) -> Option<u64> { let w = word(p); if w == "-" { None } else { Some(w.parse().unwrap()) } }
fn texts(p: &mut Words) -> Vec<String> { (0..ix(p)).map(|_| s(p)).collect() }
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for x in s.as_bytes() { write!(out, "{x:02x}").unwrap(); }
    out
}
fn hexlist(v: &[String]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|t| hex(t)).collect::<Vec<_>>().join(",") } }
fn nums(v: &[usize]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(",") } }
fn b(x: bool) -> u8 { x as u8 }

const OTHERS: [&str; 4] = ["temporary", "missing", "automated", "unknown"];
const ENGINES: [&str; 5] = ["claude", "codex", "grok", "opencode", "qwen"];
const VERDICTS: [&str; 5] = ["used", "only", "shadowed", "unknown", "unread"];
const MODES: [&str; 3] = ["default", "changed", "all-unknown"];
const MCP: [&str; 3] = ["unknown", "none", "used"];
const PROBS: [&str; 2] = ["broken", "too-large"];

fn h_other(i: usize) -> h::Other { [h::Other::Temporary, h::Other::Missing, h::Other::Automated, h::Other::Unknown][i] }
fn h_engine(i: usize) -> h::Engine { [h::Engine::Claude, h::Engine::Codex, h::Engine::Grok, h::Engine::Opencode, h::Engine::Qwen][i] }
fn h_fstate(i: usize) -> h::FState { [h::FState::Reads, h::FState::Default, h::FState::Shadowed, h::FState::Unknown, h::FState::Unread][i] }
fn h_files(i: usize) -> h::Files { [h::Files::Unset, h::Files::ManagedOnly, h::Files::Standard, h::Files::Changed][i] }
fn h_prob(i: usize) -> h::Prob { [h::Prob::Broken, h::Prob::TooLarge][i] }
fn h_walk(i: usize) -> h::Walk { [h::Walk::Root, h::Walk::Git, h::Walk::Folder][i] }
fn h_settings(i: usize) -> h::Settings { [h::Settings::Missing, h::Settings::Failed, h::Settings::Read][i] }
const KINDS: [h::Kind; 26] = {
    use h::Kind::*;
    [ClaudeUser, ClaudeProject, CodexUser, CursorUser, CursorProject, WindsurfUser, DevinUser, DevinProject, GeminiUser, GeminiProject,
     CopilotUser, CopilotProject, VscodeUser, VscodeProject, ClineUser, RooUser, RooProject, ClaudeDesktop, OpencodeUser, OpencodeProject,
     QwenUser, QwenProject, KiroUser, KiroProject, AgyUser, AgyProject]
};
fn opt_other(p: &mut Words) -> Option<h::Other> { let w = word(p); if w == "-" { None } else { Some(h_other(w.parse().unwrap())) } }
fn other_name(o: Option<h::Other>) -> String { o.map_or("-".into(), |o| OTHERS[o as usize].into()) }
fn budget(p: &mut Words) -> h::Budget { h::Budget { left: num(p), time_up: flag(p), gate: flag(p) } }

/// one merge_entry call of a J case
#[derive(Clone)]
struct MergeOp { dir: String, folder: Option<String>, rel: String, path: String, found: h::Found }
fn found(p: &mut Words) -> h::Found {
    let link = flag(p);
    let size = opt_n(p);
    let problem = match word(p) { "-" => None, w => Some(h_prob(w.parse().unwrap())) };
    h::Found { link, size, problem, id: opt_s(p) }
}
fn entry(p: &mut Words) -> h::Entry {
    let dir = s(p);
    let folder = opt_s(p);
    let id = opt_s(p);
    let rels = texts(p);
    let path = s(p);
    let link = flag(p);
    let size = opt_n(p);
    let problem = match word(p) { "-" => None, w => Some(h_prob(w.parse().unwrap())) };
    h::Entry { dir, folder, id, rels, path, link, size, problem }
}
fn entries_text(v: &[h::Entry]) -> String {
    if v.is_empty() { return "_".into(); }
    v.iter().map(|e| format!("{}|{}|{}|{}|{}|{}|{}|{}", hex(&e.dir), e.folder.as_deref().map_or("-".into(), hex), e.id.as_deref().map_or("-".into(), hex),
        hexlist(&e.rels), hex(&e.path), b(e.link), e.size.map_or("-".into(), |x| x.to_string()), e.problem.map_or("-", |x| PROBS[x as usize])))
        .collect::<Vec<_>>().join(" ")
}
fn mcp_files(p: &mut Words) -> Vec<h::McpFile> { (0..ix(p)).map(|_| h::McpFile { kind: KINDS[ix(p)], problem: flag(p), count: ix(p) }).collect() }

// ---------------------------------------------------------------- smoke inputs (hand types; lanes convert outside the timed loop)
fn smoke_paths(m: usize) -> Vec<(String, String)> {
    (0..m).map(|i| {
        let root = format!("/tmp/r{:03}", i % 50);
        let path = match i % 4 {
            0 => format!("{root}/w/{i}"),
            1 => format!("/tmp/r{:03}x/{i}", i % 50),
            2 => root.clone(),
            _ => format!("/home/me/p{i}/한글"),
        };
        (root, path)
    }).collect()
}
fn smoke_merges(m: usize) -> Vec<MergeOp> {
    let names = ["AGENTS.md", "CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.override.md", "QWEN.md"];
    (0..m).map(|i| {
        let dir = format!("/w/d{}", i % 16);
        let same = i % 2 == 1;
        MergeOp {
            dir: dir.clone(), folder: if i % 7 == 0 { Some(".github".into()) } else { None }, rel: names[i % 5].into(),
            path: format!("{dir}/{}", names[i % 5]),
            found: h::Found { link: i % 3 == 0, size: Some(i as u64), problem: None, id: Some(if same { format!("1:{}", (i - 1) % 64) } else { format!("1:{i}") }) },
        }
    }).collect()
}
fn smoke_states(m: usize) -> Vec<Vec<h::EngineState>> {
    (0..m).map(|i| (0..8).map(|k| h::EngineState { engine: h_engine((i + k) % 5), state: h_fstate((i * 7 + k * 3) % 5) }).collect()).collect()
}
fn smoke_keys(m: usize) -> Vec<h::MainKey> {
    (0..m).map(|i| h::MainKey {
        id: (i as u64 * 7919) % m as u64 + 1, last_ms: if i % 9 == 0 { None } else { Some(1_700_000_000_000 + ((i as u64 * 104729) % 5000) * 1000) },
        inspected: i % 11 != 0, other: i % 13 == 0,
    }).collect()
}
fn smoke_adds(m: usize) -> Vec<h::Add> {
    (0..m).map(|i| h::Add { engine: h_engine(i % 5), count: 3, approx: i % 17 == 0, lair: (i % 2) as i64, human: 1, last_ms: Some(1_700_000_000_000 + (i as i64 % 977) * 13) }).collect()
}
fn smoke_display(m: usize) -> Vec<String> { (0..m).map(|i| format!("/home/me/work/p{}/sub/AGENTS.md", i % 300)).collect() }

// One surface over hand Rust and the two Pruv back ends, in hand types. The smoke form `bench` builds the lane's own inputs
// first and returns the timed body.
trait Lane {
    fn spend(b: h::Budget, count: i64) -> h::Spend;
    fn renew(b: h::Budget) -> h::Opened;
    fn release(b: h::Budget) -> h::Opened;
    fn inside_root(root: &str, path: &str) -> bool;
    fn in_temp(roots: &Vec<String>, path: &str) -> bool;
    fn inspect_order(a: bool, t: bool, p: bool) -> Option<h::Other>;
    fn row_other(o: Option<h::Other>, lair: u64, human: u64) -> Option<h::Other>;
    fn row_name(folder: &str) -> String;
    fn add(line: h::Line, e: &h::Add) -> h::Line;
    fn publish(o: Option<h::Other>, broad: bool, log_at: Option<usize>, consumed: usize) -> h::Publish;
    fn page(log_len: usize, offset: i64, consumed: usize) -> h::PageOut;
    fn main_order(rows: &Vec<h::MainKey>) -> h::MainOrder;
    fn main_window(total: usize, offset: i64) -> h::Window;
    fn add_to(list: Vec<String>, items: &Vec<String>) -> Vec<String>;
    fn merges(ops: &[MergeOp]) -> Vec<h::Entry>;
    fn verdict_of(states: &Vec<h::EngineState>) -> h::Verdict;
    fn scope_dirs(walk: h::Walk, chain: usize, git: Option<usize>) -> usize;
    fn listed(project: &Vec<h::Entry>, user: &Vec<h::Entry>) -> Vec<usize>;
    fn claude_rules_mode(s: h::Settings, plugins: &Vec<h::Plugin>) -> h::Mode;
    fn extra_accounts(line: &Vec<h::Engine>, with: &Vec<h::Engine>, failed: bool) -> Vec<usize>;
    fn display_of(user: bool, home: &str, folder: &str, path: &str) -> h::Display;
    fn opencode_mcp(files: &Vec<h::McpFile>, entries: &Vec<h::McpEntry>) -> h::McpLine;
    fn mcp_other_order(files: &Vec<h::McpFile>) -> Vec<usize>;
    fn facts_of(entries: &Vec<h::Entry>, folder: &str, codex: bool, cd: &Vec<String>, opencode: bool, od: &Vec<String>) -> h::Facts;
    fn bench(cell: &str, m: usize) -> Box<dyn FnMut() -> usize>;
}

struct HandLane;
impl Lane for HandLane {
    fn spend(b: h::Budget, c: i64) -> h::Spend { h::spend(b, c) }
    fn renew(b: h::Budget) -> h::Opened { h::renew(b) }
    fn release(b: h::Budget) -> h::Opened { h::release(b) }
    fn inside_root(r: &str, p: &str) -> bool { h::inside_root(r, p) }
    fn in_temp(r: &Vec<String>, p: &str) -> bool { h::in_temp(r, p) }
    fn inspect_order(a: bool, t: bool, p: bool) -> Option<h::Other> { h::inspect_order(a, t, p) }
    fn row_other(o: Option<h::Other>, l: u64, hu: u64) -> Option<h::Other> { h::row_other(o, l, hu) }
    fn row_name(f: &str) -> String { h::row_name(f).to_string() }
    fn add(mut line: h::Line, e: &h::Add) -> h::Line { h::add(&mut line, e); line }
    fn publish(o: Option<h::Other>, br: bool, at: Option<usize>, c: usize) -> h::Publish { h::publish(o, br, at, c) }
    fn page(n: usize, o: i64, c: usize) -> h::PageOut { h::page(n, o, c) }
    fn main_order(r: &Vec<h::MainKey>) -> h::MainOrder { h::main_order(r) }
    fn main_window(t: usize, o: i64) -> h::Window { h::main_window(t, o) }
    fn add_to(mut list: Vec<String>, items: &Vec<String>) -> Vec<String> { h::add_to(&mut list, items); list }
    fn merges(ops: &[MergeOp]) -> Vec<h::Entry> {
        let mut v = Vec::new();
        for op in ops { h::merge_entry(&mut v, &op.dir, op.folder.as_deref(), &op.rel, &op.path, &op.found); }
        v
    }
    fn verdict_of(s: &Vec<h::EngineState>) -> h::Verdict { h::verdict_of(s) }
    fn scope_dirs(w: h::Walk, c: usize, g: Option<usize>) -> usize { h::scope_dirs(w, c, g) }
    fn listed(p: &Vec<h::Entry>, u: &Vec<h::Entry>) -> Vec<usize> { h::listed(p, u) }
    fn claude_rules_mode(s: h::Settings, p: &Vec<h::Plugin>) -> h::Mode { h::claude_rules_mode(s, p) }
    fn extra_accounts(l: &Vec<h::Engine>, w: &Vec<h::Engine>, f: bool) -> Vec<usize> { h::extra_accounts(l, w, f) }
    fn display_of(u: bool, home: &str, folder: &str, path: &str) -> h::Display { h::display_of(u, home, folder, path) }
    fn opencode_mcp(f: &Vec<h::McpFile>, e: &Vec<h::McpEntry>) -> h::McpLine { h::opencode_mcp(f, e) }
    fn mcp_other_order(f: &Vec<h::McpFile>) -> Vec<usize> { h::mcp_other_order(f) }
    fn facts_of(e: &Vec<h::Entry>, f: &str, c: bool, cd: &Vec<String>, o: bool, od: &Vec<String>) -> h::Facts { h::facts_of(e, f, c, cd, o, od) }
    fn bench(cell: &str, m: usize) -> Box<dyn FnMut() -> usize> {
        match cell {
            "spend" => Box::new(move || {
                let mut bud = h::Budget { left: 200_000, time_up: false, gate: false };
                let mut sum = 0usize;
                for _ in 0..m {
                    let s = h::spend(bud, 7);
                    bud = if s.wait { h::renew(s.budget).budget } else { s.budget };
                    sum += s.pause as usize;
                }
                sum + bud.left as usize
            }),
            "page" => Box::new(move || {
                let (mut c, mut off, mut sum) = (0usize, 0usize, 0usize);
                loop {
                    let p = h::page(m, off as i64, c);
                    c = p.consumed;
                    sum += p.next - p.at;
                    if !p.more { break; }
                    off = p.next;
                }
                sum + c
            }),
            "inside" => { let v = smoke_paths(m); Box::new(move || v.iter().filter(|(r, p)| h::inside_root(r, p)).count()) }
            "merge" => { let ops = smoke_merges(m); Box::new(move || Self::merges(&ops).iter().map(|e| e.rels.len()).sum()) }
            "verdict" => { let v = smoke_states(m); Box::new(move || v.iter().map(|s| h::verdict_of(s) as usize).sum()) }
            "main_order" => { let v = smoke_keys(m); Box::new(move || { let o = h::main_order(&v); o.order.len() + o.order[0] + o.folded }) }
            "add" => {
                let adds = smoke_adds(m);
                Box::new(move || {
                    let mut line = h::Line { engines: Vec::new(), lair: 0, human: 0, last_ms: None };
                    for a in &adds { h::add(&mut line, a); }
                    line.engines.len() + line.lair as usize
                })
            }
            "display" => { let v = smoke_display(m); Box::new(move || v.iter().map(|p| h::display_of(true, "/home/me", "/home/me/work/p1", p).text.len()).sum()) }
            "row_other" => Box::new(|| h::row_other(black_box(None), black_box(0), black_box(0)).map_or(9, |o| o as usize)),
            "inspect" => Box::new(|| h::inspect_order(black_box(true), black_box(false), black_box(true)).map_or(9, |o| o as usize)),
            _ => panic!("cell {cell}"),
        }
    }
}

// ---------------------------------------------------------------- rs/rust lane (sol has its own copies of the types)
#[cfg(not(llvm))]
mod rlane {
    use super::*;
    use crate::sol as s;
    fn budget(x: h::Budget) -> s::Budget { s::Budget { left: x.left, time_up: x.time_up, gate: x.gate } }
    fn budget_b(x: s::Budget) -> h::Budget { h::Budget { left: x.left, time_up: x.time_up, gate: x.gate } }
    fn opened_b(x: s::Opened) -> h::Opened { h::Opened { budget: budget_b(x.budget), woke: x.woke } }
    fn other(x: h::Other) -> s::Other { [s::Other::Temporary, s::Other::Missing, s::Other::Automated, s::Other::Unknown][x as usize] }
    fn other_b(x: s::Other) -> h::Other { h_other(x as usize) }
    pub fn engine(x: h::Engine) -> s::Engine { [s::Engine::Claude, s::Engine::Codex, s::Engine::Grok, s::Engine::Opencode, s::Engine::Qwen][x as usize] }
    fn line(x: h::Line) -> s::Line {
        s::Line { engines: x.engines.iter().map(|k| s::Slot { engine: engine(k.engine), count: k.count, approx: k.approx }).collect(), lair: x.lair, human: x.human, last_ms: x.last_ms }
    }
    fn line_b(x: s::Line) -> h::Line {
        h::Line { engines: x.engines.iter().map(|k| h::Slot { engine: h_engine(k.engine as usize), count: k.count, approx: k.approx }).collect(), lair: x.lair, human: x.human, last_ms: x.last_ms }
    }
    pub fn add(x: &h::Add) -> s::Add { s::Add { engine: engine(x.engine), count: x.count, approx: x.approx, lair: x.lair, human: x.human, last_ms: x.last_ms } }
    pub fn key(x: &h::MainKey) -> s::MainKey { s::MainKey { id: x.id, last_ms: x.last_ms, inspected: x.inspected, other: x.other } }
    fn prob(x: h::Prob) -> s::Prob { [s::Prob::Broken, s::Prob::TooLarge][x as usize] }
    pub fn found(x: &h::Found) -> s::Found { s::Found { link: x.link, size: x.size, problem: x.problem.map(prob), id: x.id.clone() } }
    fn entry(x: &h::Entry) -> s::Entry {
        s::Entry { dir: x.dir.clone(), folder: x.folder.clone(), id: x.id.clone(), rels: x.rels.clone(), path: x.path.clone(), link: x.link, size: x.size, problem: x.problem.map(prob) }
    }
    fn entry_b(x: &s::Entry) -> h::Entry {
        h::Entry { dir: x.dir.clone(), folder: x.folder.clone(), id: x.id.clone(), rels: x.rels.clone(), path: x.path.clone(), link: x.link, size: x.size, problem: x.problem.map(|p| h_prob(p as usize)) }
    }
    pub fn state(x: &h::EngineState) -> s::EngineState {
        s::EngineState { engine: engine(x.engine), state: [s::FState::Reads, s::FState::Default, s::FState::Shadowed, s::FState::Unknown, s::FState::Unread][x.state as usize] }
    }
    fn kind(x: h::Kind) -> s::Kind {
        use s::Kind::*;
        [ClaudeUser, ClaudeProject, CodexUser, CursorUser, CursorProject, WindsurfUser, DevinUser, DevinProject, GeminiUser, GeminiProject,
         CopilotUser, CopilotProject, VscodeUser, VscodeProject, ClineUser, RooUser, RooProject, ClaudeDesktop, OpencodeUser, OpencodeProject,
         QwenUser, QwenProject, KiroUser, KiroProject, AgyUser, AgyProject][x as usize]
    }
    fn file(x: &h::McpFile) -> s::McpFile { s::McpFile { kind: kind(x.kind), problem: x.problem, count: x.count } }
    pub fn merges(ops: &[(s::Found, MergeOp)]) -> Vec<s::Entry> {
        let mut v = Vec::new();
        for (f, op) in ops {
            v = s::merge_entry(v, &op.dir, op.folder.is_some(), op.folder.as_deref().unwrap_or(""), &op.rel, &op.path, f);
        }
        v
    }

    pub struct SolLane;
    impl Lane for SolLane {
        fn spend(x: h::Budget, c: i64) -> h::Spend { let r = s::spend(budget(x), c); h::Spend { budget: budget_b(r.budget), wait: r.wait, pause: r.pause } }
        fn renew(x: h::Budget) -> h::Opened { opened_b(s::renew(budget(x))) }
        fn release(x: h::Budget) -> h::Opened { opened_b(s::release(budget(x))) }
        fn inside_root(r: &str, p: &str) -> bool { s::inside_root(r, p) }
        fn in_temp(r: &Vec<String>, p: &str) -> bool { s::in_temp(r, p) }
        fn inspect_order(a: bool, t: bool, p: bool) -> Option<h::Other> { s::inspect_order(a, t, p).map(other_b) }
        fn row_other(o: Option<h::Other>, l: u64, hu: u64) -> Option<h::Other> { s::row_other(o.map(other), l, hu).map(other_b) }
        fn row_name(f: &str) -> String { s::row_name(f).to_string() }
        fn add(l: h::Line, e: &h::Add) -> h::Line { line_b(s::add(line(l), add(e))) }
        fn publish(o: Option<h::Other>, br: bool, at: Option<usize>, c: usize) -> h::Publish { let r = s::publish(o.map(other), br, at, c); h::Publish { remember: r.remember, append: r.append } }
        fn page(n: usize, o: i64, c: usize) -> h::PageOut { let r = s::page(n, o, c); h::PageOut { at: r.at, next: r.next, more: r.more, consumed: r.consumed } }
        fn main_order(r: &Vec<h::MainKey>) -> h::MainOrder { let o = s::main_order(&r.iter().map(key).collect()); h::MainOrder { order: o.order, folded: o.folded } }
        fn main_window(t: usize, o: i64) -> h::Window { let r = s::main_window(t, o); h::Window { at: r.at, next: r.next, more: r.more } }
        fn add_to(list: Vec<String>, items: &Vec<String>) -> Vec<String> { s::add_to(&list, items) }
        fn merges(ops: &[MergeOp]) -> Vec<h::Entry> {
            let v: Vec<_> = ops.iter().map(|o| (found(&o.found), o.clone())).collect();
            merges(&v).iter().map(entry_b).collect()
        }
        fn verdict_of(x: &Vec<h::EngineState>) -> h::Verdict {
            use h::Verdict::*;
            [Used, Only, Shadowed, Unknown, Unread][s::verdict_of(&x.iter().map(state).collect()) as usize]
        }
        fn scope_dirs(w: h::Walk, c: usize, g: Option<usize>) -> usize { s::scope_dirs([s::Walk::Root, s::Walk::Git, s::Walk::Folder][w as usize], c, g) }
        fn listed(p: &Vec<h::Entry>, u: &Vec<h::Entry>) -> Vec<usize> { s::listed(&p.iter().map(entry).collect(), &u.iter().map(entry).collect()) }
        fn claude_rules_mode(st: h::Settings, p: &Vec<h::Plugin>) -> h::Mode {
            let files = [s::Files::Unset, s::Files::ManagedOnly, s::Files::Standard, s::Files::Changed];
            let v: Vec<s::Plugin> = p.iter().map(|x| s::Plugin { files: files[x.files as usize], disabled: x.disabled }).collect();
            [h::Mode::Plain, h::Mode::Changed, h::Mode::AllUnknown][s::claude_rules_mode([s::Settings::Missing, s::Settings::Failed, s::Settings::Read][st as usize], &v) as usize]
        }
        fn extra_accounts(l: &Vec<h::Engine>, w: &Vec<h::Engine>, f: bool) -> Vec<usize> {
            let of = |v: &Vec<h::Engine>| v.iter().map(|e| s::EngineOf { engine: engine(*e) }).collect::<Vec<_>>();
            s::extra_accounts(&of(l), &of(w), f)
        }
        fn display_of(u: bool, home: &str, folder: &str, path: &str) -> h::Display { let d = s::display_of(u, home, folder, path); h::Display { text: d.text, above: d.above } }
        fn opencode_mcp(f: &Vec<h::McpFile>, e: &Vec<h::McpEntry>) -> h::McpLine {
            let es: Vec<s::McpEntry> = e.iter().map(|x| s::McpEntry { file: x.file, name: x.name.clone(), live: x.live }).collect();
            let r = s::opencode_mcp(&f.iter().map(file).collect(), &es);
            h::McpLine { verdict: [h::McpVerdict::Unknown, h::McpVerdict::NoServers, h::McpVerdict::Used][r.verdict as usize], servers: r.servers }
        }
        fn mcp_other_order(f: &Vec<h::McpFile>) -> Vec<usize> { s::mcp_other_order(&f.iter().map(file).collect()) }
        fn facts_of(e: &Vec<h::Entry>, f: &str, c: bool, cd: &Vec<String>, o: bool, od: &Vec<String>) -> h::Facts {
            let r = s::facts_of(&e.iter().map(entry).collect(), f, c, cd, o, od);
            h::Facts {
                agents: r.agents, overrides: r.overrides, claude: r.claude, claude_nested: r.claude_nested, claude_local: r.claude_local, qwen: r.qwen,
                opencode_above: r.opencode_above.map(|a| [h::Above::Agents, h::Above::Claude][a as usize]), claude_above: r.claude_above,
                codex_above: r.codex_above, agents_at: r.agents_at,
            }
        }
        fn bench(cell: &str, m: usize) -> Box<dyn FnMut() -> usize> {
            match cell {
                "spend" => Box::new(move || {
                    let mut bud = s::Budget { left: 200_000, time_up: false, gate: false };
                    let mut sum = 0usize;
                    for _ in 0..m {
                        let r = s::spend(bud, 7);
                        bud = if r.wait { s::renew(r.budget).budget } else { r.budget };
                        sum += r.pause as usize;
                    }
                    sum + bud.left as usize
                }),
                "page" => Box::new(move || {
                    let (mut c, mut off, mut sum) = (0usize, 0usize, 0usize);
                    loop {
                        let p = s::page(m, off as i64, c);
                        c = p.consumed;
                        sum += p.next - p.at;
                        if !p.more { break; }
                        off = p.next;
                    }
                    sum + c
                }),
                "inside" => { let v = smoke_paths(m); Box::new(move || v.iter().filter(|(r, p)| s::inside_root(r, p)).count()) }
                "merge" => {
                    let v: Vec<_> = smoke_merges(m).into_iter().map(|o| (found(&o.found), o)).collect();
                    Box::new(move || merges(&v).iter().map(|e| e.rels.len()).sum())
                }
                "verdict" => {
                    let v: Vec<Vec<s::EngineState>> = smoke_states(m).iter().map(|x| x.iter().map(state).collect()).collect();
                    Box::new(move || v.iter().map(|x| s::verdict_of(x) as usize).sum())
                }
                "main_order" => {
                    let v: Vec<s::MainKey> = smoke_keys(m).iter().map(key).collect();
                    Box::new(move || { let o = s::main_order(&v); o.order.len() + o.order[0] + o.folded })
                }
                "add" => {
                    let adds: Vec<s::Add> = smoke_adds(m).iter().map(add).collect();
                    Box::new(move || {
                        let mut l = s::Line { engines: Vec::new(), lair: 0, human: 0, last_ms: None };
                        for a in &adds { l = s::add(l, *a); }
                        l.engines.len() + l.lair as usize
                    })
                }
                "display" => { let v = smoke_display(m); Box::new(move || v.iter().map(|p| s::display_of(true, "/home/me", "/home/me/work/p1", p).text.len()).sum()) }
                "row_other" => Box::new(|| s::row_other(black_box(None), black_box(0), black_box(0)).map_or(9, |o| o as usize)),
                "inspect" => Box::new(|| s::inspect_order(black_box(true), black_box(false), black_box(true)).map_or(9, |o| o as usize)),
                _ => panic!("cell {cell}"),
            }
        }
    }
}
#[cfg(not(llvm))]
use rlane::SolLane;

// ---------------------------------------------------------------- rs/llvm lane (records in Vecs cross as pruv_elements)
#[cfg(llvm)]
mod llane {
    use super::*;
    use crate::sol::{self as s, pruv_elements as pe, pruv_elements::PruvOption, pruv_owned::{PruvElement, PruvOwned}};
    fn text(t: &str) -> PruvOwned<u8> { PruvOwned::from_str(t) }
    fn text_of(t: &PruvOwned<u8>) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    fn vec<T: PruvElement>(v: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(v.len());
        for x in v { out.push(x); }
        out
    }
    fn opt<T>(x: Option<T>) -> PruvOption<T> { match x { None => PruvOption::None, Some(v) => PruvOption::Some(v) } }
    fn opt_b<T: Copy>(x: &PruvOption<T>) -> Option<T> { match x { PruvOption::None => None, PruvOption::Some(v) => Some(*v) } }
    // the pe enums are fieldless #[repr(i64)]: the tag is the variant index
    fn tag<T>(x: &T) -> usize { unsafe { *(x as *const T as *const i64) as usize } }
    fn pe_engine(x: h::Engine) -> pe::Engine { unsafe { std::mem::transmute::<i64, pe::Engine>(x as i64) } }
    fn pe_prob(x: h::Prob) -> pe::Prob { unsafe { std::mem::transmute::<i64, pe::Prob>(x as i64) } }
    fn pe_fstate(x: h::FState) -> pe::FState { unsafe { std::mem::transmute::<i64, pe::FState>(x as i64) } }
    fn pe_files(x: h::Files) -> pe::Files { unsafe { std::mem::transmute::<i64, pe::Files>(x as i64) } }
    fn pe_kind(x: h::Kind) -> pe::Kind { unsafe { std::mem::transmute::<i64, pe::Kind>(x as i64) } }
    fn other(x: h::Other) -> s::Other { [s::Other::Temporary, s::Other::Missing, s::Other::Automated, s::Other::Unknown][x as usize] }
    fn other_b(x: s::Other) -> h::Other { h_other(x as usize) }
    fn budget(x: h::Budget) -> s::Budget { s::Budget { left: x.left, time_up: x.time_up, gate: x.gate } }
    fn budget_b(x: s::Budget) -> h::Budget { h::Budget { left: x.left, time_up: x.time_up, gate: x.gate } }
    fn opened_b(x: s::Opened) -> h::Opened { h::Opened { budget: budget_b(x.budget), woke: x.woke } }
    fn line(x: h::Line) -> pe::Line {
        pe::Line {
            engines: vec(x.engines.iter().map(|k| pe::Slot { engine: pe_engine(k.engine), count: k.count, approx: k.approx }).collect()),
            lair: x.lair, human: x.human, last_ms: opt(x.last_ms),
        }
    }
    fn line_b(x: &pe::Line) -> h::Line {
        h::Line {
            engines: x.engines.as_slice().iter().map(|k| h::Slot { engine: h_engine(tag(&k.engine)), count: k.count, approx: k.approx }).collect(),
            lair: x.lair, human: x.human, last_ms: opt_b(&x.last_ms),
        }
    }
    fn add(x: &h::Add) -> pe::Add { pe::Add { engine: pe_engine(x.engine), count: x.count, approx: x.approx, lair: x.lair, human: x.human, last_ms: opt(x.last_ms) } }
    fn key(x: &h::MainKey) -> pe::MainKey { pe::MainKey { id: x.id, last_ms: opt(x.last_ms), inspected: x.inspected, other: x.other } }
    fn found(x: &h::Found) -> pe::Found { pe::Found { link: x.link, size: opt(x.size), problem: opt(x.problem.map(pe_prob)), id: opt(x.id.as_deref().map(text)) } }
    fn entry(x: &h::Entry) -> pe::Entry {
        pe::Entry {
            dir: text(&x.dir), folder: opt(x.folder.as_deref().map(text)), id: opt(x.id.as_deref().map(text)),
            rels: vec(x.rels.iter().map(|r| text(r)).collect()), path: text(&x.path), link: x.link, size: opt(x.size), problem: opt(x.problem.map(pe_prob)),
        }
    }
    fn entry_b(x: &pe::Entry) -> h::Entry {
        let os = |t: &PruvOption<PruvOwned<u8>>| match t { PruvOption::None => None, PruvOption::Some(v) => Some(text_of(v)) };
        h::Entry {
            dir: text_of(&x.dir), folder: os(&x.folder), id: os(&x.id), rels: x.rels.as_slice().iter().map(text_of).collect(), path: text_of(&x.path),
            link: x.link, size: opt_b(&x.size), problem: match &x.problem { PruvOption::None => None, PruvOption::Some(p) => Some(h_prob(tag(p))) },
        }
    }
    fn entries(v: &Vec<h::Entry>) -> PruvOwned<pe::Entry> { vec(v.iter().map(entry).collect()) }
    fn state(x: &h::EngineState) -> pe::EngineState { pe::EngineState { engine: pe_engine(x.engine), state: pe_fstate(x.state) } }
    fn file(x: &h::McpFile) -> pe::McpFile { pe::McpFile { kind: pe_kind(x.kind), problem: x.problem, count: x.count } }
    fn files(v: &Vec<h::McpFile>) -> PruvOwned<pe::McpFile> { vec(v.iter().map(file).collect()) }
    fn engines(v: &Vec<h::Engine>) -> PruvOwned<pe::EngineOf> { vec(v.iter().map(|e| pe::EngineOf { engine: pe_engine(*e) }).collect()) }
    fn merges(ops: &[(pe::Found, MergeOp)]) -> PruvOwned<pe::Entry> {
        let mut v = PruvOwned::with_capacity(0);
        for (f, op) in ops {
            v = s::merge_entry(v, &op.dir, op.folder.is_some(), op.folder.as_deref().unwrap_or(""), &op.rel, &op.path, f);
        }
        v
    }

    pub struct SolLane;
    impl Lane for SolLane {
        fn spend(x: h::Budget, c: i64) -> h::Spend { let r = s::spend(budget(x), c); h::Spend { budget: budget_b(r.budget), wait: r.wait, pause: r.pause } }
        fn renew(x: h::Budget) -> h::Opened { opened_b(s::renew(budget(x))) }
        fn release(x: h::Budget) -> h::Opened { opened_b(s::release(budget(x))) }
        fn inside_root(r: &str, p: &str) -> bool { s::inside_root(r, p) }
        fn in_temp(r: &Vec<String>, p: &str) -> bool { s::in_temp(r, p) }
        fn inspect_order(a: bool, t: bool, p: bool) -> Option<h::Other> { s::inspect_order(a, t, p).map(other_b) }
        fn row_other(o: Option<h::Other>, l: u64, hu: u64) -> Option<h::Other> { s::row_other(o.map(other), l, hu).map(other_b) }
        fn row_name(f: &str) -> String { s::row_name(f).to_string() }
        fn add(l: h::Line, e: &h::Add) -> h::Line { line_b(&s::add(line(l), &add(e))) }
        fn publish(o: Option<h::Other>, br: bool, at: Option<usize>, c: usize) -> h::Publish { let r = s::publish(o.map(other), br, &opt(at), c); h::Publish { remember: r.remember, append: r.append } }
        fn page(n: usize, o: i64, c: usize) -> h::PageOut { let r = s::page(n, o, c); h::PageOut { at: r.at, next: r.next, more: r.more, consumed: r.consumed } }
        fn main_order(r: &Vec<h::MainKey>) -> h::MainOrder {
            let o = s::main_order(&vec(r.iter().map(key).collect()));
            h::MainOrder { order: o.order.as_slice().to_vec(), folded: o.folded }
        }
        fn main_window(t: usize, o: i64) -> h::Window { let r = s::main_window(t, o); h::Window { at: r.at, next: r.next, more: r.more } }
        fn add_to(list: Vec<String>, items: &Vec<String>) -> Vec<String> { s::add_to(&list, items) }
        fn merges(ops: &[MergeOp]) -> Vec<h::Entry> {
            let v: Vec<_> = ops.iter().map(|o| (found(&o.found), o.clone())).collect();
            merges(&v).as_slice().iter().map(entry_b).collect()
        }
        fn verdict_of(x: &Vec<h::EngineState>) -> h::Verdict {
            use h::Verdict::*;
            [Used, Only, Shadowed, Unknown, Unread][s::verdict_of(&vec(x.iter().map(state).collect())) as usize]
        }
        fn scope_dirs(w: h::Walk, c: usize, g: Option<usize>) -> usize { s::scope_dirs([s::Walk::Root, s::Walk::Git, s::Walk::Folder][w as usize], c, &opt(g)) }
        fn listed(p: &Vec<h::Entry>, u: &Vec<h::Entry>) -> Vec<usize> { s::listed(&entries(p), &entries(u)).as_slice().to_vec() }
        fn claude_rules_mode(st: h::Settings, p: &Vec<h::Plugin>) -> h::Mode {
            let v = vec(p.iter().map(|x| pe::Plugin { files: pe_files(x.files), disabled: x.disabled }).collect());
            [h::Mode::Plain, h::Mode::Changed, h::Mode::AllUnknown][s::claude_rules_mode([s::Settings::Missing, s::Settings::Failed, s::Settings::Read][st as usize], &v) as usize]
        }
        fn extra_accounts(l: &Vec<h::Engine>, w: &Vec<h::Engine>, f: bool) -> Vec<usize> { s::extra_accounts(&engines(l), &engines(w), f).as_slice().to_vec() }
        fn display_of(u: bool, home: &str, folder: &str, path: &str) -> h::Display { let d = s::display_of(u, home, folder, path); h::Display { text: d.text, above: d.above } }
        fn opencode_mcp(f: &Vec<h::McpFile>, e: &Vec<h::McpEntry>) -> h::McpLine {
            let es = vec(e.iter().map(|x| pe::McpEntry { file: x.file, name: text(&x.name), live: x.live }).collect());
            let r = s::opencode_mcp(&files(f), &es);
            h::McpLine { verdict: [h::McpVerdict::Unknown, h::McpVerdict::NoServers, h::McpVerdict::Used][tag(&r.verdict)], servers: r.servers }
        }
        fn mcp_other_order(f: &Vec<h::McpFile>) -> Vec<usize> { s::mcp_other_order(&files(f)).as_slice().to_vec() }
        fn facts_of(e: &Vec<h::Entry>, f: &str, c: bool, cd: &Vec<String>, o: bool, od: &Vec<String>) -> h::Facts {
            let r = s::facts_of(&entries(e), f, c, cd, o, od);
            h::Facts {
                agents: r.agents, overrides: r.overrides, claude: r.claude, claude_nested: r.claude_nested, claude_local: r.claude_local, qwen: r.qwen,
                opencode_above: r.opencode_above.map(|a| [h::Above::Agents, h::Above::Claude][a as usize]), claude_above: r.claude_above,
                codex_above: r.codex_above, agents_at: r.agents_at,
            }
        }
        fn bench(cell: &str, m: usize) -> Box<dyn FnMut() -> usize> {
            match cell {
                "spend" => Box::new(move || {
                    let mut bud = s::Budget { left: 200_000, time_up: false, gate: false };
                    let mut sum = 0usize;
                    for _ in 0..m {
                        let r = s::spend(bud, 7);
                        bud = if r.wait { s::renew(r.budget).budget } else { r.budget };
                        sum += r.pause as usize;
                    }
                    sum + bud.left as usize
                }),
                "page" => Box::new(move || {
                    let (mut c, mut off, mut sum) = (0usize, 0usize, 0usize);
                    loop {
                        let p = s::page(m, off as i64, c);
                        c = p.consumed;
                        sum += p.next - p.at;
                        if !p.more { break; }
                        off = p.next;
                    }
                    sum + c
                }),
                "inside" => { let v = smoke_paths(m); Box::new(move || v.iter().filter(|(r, p)| s::inside_root(r, p)).count()) }
                "merge" => {
                    let v: Vec<_> = smoke_merges(m).into_iter().map(|o| (found(&o.found), o)).collect();
                    Box::new(move || merges(&v).as_slice().iter().map(|e| e.rels.len()).sum())
                }
                "verdict" => {
                    let v: Vec<PruvOwned<pe::EngineState>> = smoke_states(m).iter().map(|x| vec(x.iter().map(state).collect())).collect();
                    Box::new(move || v.iter().map(|x| s::verdict_of(x) as usize).sum())
                }
                "main_order" => {
                    let v = vec(smoke_keys(m).iter().map(key).collect());
                    Box::new(move || { let o = s::main_order(&v); o.order.len() + o.order.as_slice()[0] + o.folded })
                }
                "add" => {
                    let adds: Vec<pe::Add> = smoke_adds(m).iter().map(add).collect();
                    Box::new(move || {
                        let mut l = pe::Line { engines: PruvOwned::with_capacity(0), lair: 0, human: 0, last_ms: PruvOption::None };
                        for a in &adds { l = s::add(l, a); }
                        l.engines.len() + l.lair as usize
                    })
                }
                "display" => { let v = smoke_display(m); Box::new(move || v.iter().map(|p| s::display_of(true, "/home/me", "/home/me/work/p1", p).text.len()).sum()) }
                "row_other" => Box::new(|| s::row_other(black_box(None), black_box(0), black_box(0)).map_or(9, |o| o as usize)),
                "inspect" => Box::new(|| s::inspect_order(black_box(true), black_box(false), black_box(true)).map_or(9, |o| o as usize)),
                _ => panic!("cell {cell}"),
            }
        }
    }
}
#[cfg(llvm)]
use llane::SolLane;

// ---------------------------------------------------------------- cases
fn case<L: Lane>(line: &str, n: usize) -> (String, u128, usize, usize) {
    let mut p = line.split_whitespace();
    let p = &mut p;
    let out = match word(p) {
        "B" => { let bu = budget(p); let r = L::spend(bu, num(p)); format!("S:{}:{}:{}:{}:{}", r.budget.left, b(r.budget.time_up), b(r.budget.gate), b(r.wait), b(r.pause)) }
        k @ ("N" | "E") => {
            let bu = budget(p);
            let r = if k == "N" { L::renew(bu) } else { L::release(bu) };
            format!("O:{}:{}:{}:{}", r.budget.left, b(r.budget.time_up), b(r.budget.gate), b(r.woke))
        }
        "I" => { let (r, q) = (s(p), s(p)); b(L::inside_root(&r, &q)).to_string() }
        "T" => { let roots = texts(p); b(L::in_temp(&roots, &s(p))).to_string() }
        "O" => other_name(L::inspect_order(flag(p), flag(p), flag(p))),
        "W" => { let o = opt_other(p); other_name(L::row_other(o, unum(p), unum(p))) }
        "M" => hex(&L::row_name(&s(p))),
        "A" => {
            let slots = (0..ix(p)).map(|_| h::Slot { engine: h_engine(ix(p)), count: num(p), approx: flag(p) }).collect();
            let l = h::Line { engines: slots, lair: num(p), human: num(p), last_ms: opt_n(p).map(|x| x as i64) };
            let e = h::Add { engine: h_engine(ix(p)), count: num(p), approx: flag(p), lair: num(p), human: num(p), last_ms: opt_n(p).map(|x| x as i64) };
            let r = L::add(l, &e);
            let sl: Vec<String> = r.engines.iter().map(|k| format!("{}/{}/{}", ENGINES[k.engine as usize], k.count, b(k.approx))).collect();
            format!("L:{}:{}:{}:{}", if sl.is_empty() { "_".into() } else { sl.join(",") }, r.lair, r.human, r.last_ms.map_or("-".into(), |x| x.to_string()))
        }
        "P" => { let o = opt_other(p); let br = flag(p); let at = opt_n(p).map(|x| x as usize); let r = L::publish(o, br, at, ix(p)); format!("{}:{}", b(r.remember), b(r.append)) }
        "G" => { let r = L::page(ix(p), num(p), ix(p)); format!("{}:{}:{}:{}", r.at, r.next, b(r.more), r.consumed) }
        "X" => { let r = L::main_window(ix(p), num(p)); format!("{}:{}:{}", r.at, r.next, b(r.more)) }
        "K" => {
            let keys: Vec<h::MainKey> = (0..ix(p)).map(|_| h::MainKey { id: unum(p), last_ms: opt_n(p), inspected: flag(p), other: flag(p) }).collect();
            let r = L::main_order(&keys);
            format!("{}|{}", nums(&r.order), r.folded)
        }
        "D" => { let list = texts(p); let items = texts(p); hexlist(&L::add_to(list, &items)) }
        "J" => {
            let ops: Vec<MergeOp> = (0..ix(p)).map(|_| {
                let dir = s(p);
                let folder = opt_s(p);
                let rel = s(p);
                let path = s(p);
                MergeOp { dir, folder, rel, path, found: found(p) }
            }).collect();
            entries_text(&L::merges(&ops))
        }
        "V" => { let st: Vec<h::EngineState> = (0..ix(p)).map(|_| h::EngineState { engine: h_engine(ix(p)), state: h_fstate(ix(p)) }).collect(); VERDICTS[L::verdict_of(&st) as usize].into() }
        "S" => { let w = h_walk(ix(p)); let c = ix(p); let g = opt_n(p).map(|x| x as usize); L::scope_dirs(w, c, g).to_string() }
        "L" => {
            let mk = |p: &mut Words| -> Vec<h::Entry> {
                (0..ix(p)).map(|i| h::Entry { dir: "/d".into(), folder: None, id: opt_s(p), rels: vec!["AGENTS.md".into()], path: format!("/d/{i}"), link: false, size: None, problem: None }).collect()
            };
            let (pr, us) = (mk(p), mk(p));
            nums(&L::listed(&pr, &us))
        }
        "C" => { let st = h_settings(ix(p)); let pl: Vec<h::Plugin> = (0..ix(p)).map(|_| h::Plugin { files: h_files(ix(p)), disabled: flag(p) }).collect(); MODES[L::claude_rules_mode(st, &pl) as usize].into() }
        "Y" => {
            let l: Vec<h::Engine> = (0..ix(p)).map(|_| h_engine(ix(p))).collect();
            let w: Vec<h::Engine> = (0..ix(p)).map(|_| h_engine(ix(p))).collect();
            let r = L::extra_accounts(&l, &w, flag(p));
            let names: Vec<&str> = r.iter().map(|&i| ENGINES[l[i] as usize]).collect();
            if names.is_empty() { "_".into() } else { names.join(",") }
        }
        "Q" => { let u = flag(p); let (hm, f, q) = (s(p), s(p), s(p)); let d = L::display_of(u, &hm, &f, &q); format!("{}:{}", hex(&d.text), b(d.above)) }
        "H" => {
            let f = mcp_files(p);
            let e: Vec<h::McpEntry> = (0..ix(p)).map(|_| h::McpEntry { file: ix(p), name: s(p), live: flag(p) }).collect();
            let r = L::opencode_mcp(&f, &e);
            format!("{}:{}", MCP[r.verdict as usize], r.servers)
        }
        "R" => nums(&L::mcp_other_order(&mcp_files(p))),
        "F" => {
            let es: Vec<h::Entry> = (0..ix(p)).map(|_| entry(p)).collect();
            let folder = s(p);
            let c = flag(p);
            let cd = texts(p);
            let o = flag(p);
            let od = texts(p);
            let r = L::facts_of(&es, &folder, c, &cd, o, &od);
            format!("F:{}{}{}{}{}{}:{}:{}:{}:{}", b(r.agents), b(r.overrides), b(r.claude), b(r.claude_nested), b(r.claude_local), b(r.qwen),
                r.opencode_above.map_or("-", |a| ["agents", "claude"][a as usize]), b(r.claude_above), r.codex_above, r.agents_at.map_or("-".into(), |x| x.to_string()))
        }
        // ---- smoke cells: Z <cell> <m>
        "Z" => {
            let cell = word(p);
            let mut body = L::bench(cell, ix(p));
            let (v, t, a, pk) = measure(n, &mut *body);
            return (v.to_string(), t, a, pk);
        }
        other => panic!("unknown case {other}"),
    };
    (out, 0, 0, 0)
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
