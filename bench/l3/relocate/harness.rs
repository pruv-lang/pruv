#![allow(dead_code, unused_imports, clippy::too_many_arguments)]
// LMAP-ABS harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <n>` times both lanes
// (alternating); `rss <cell> <n> hand|pruv` runs one lane once (run.py reads its max RSS). The compiled Pruv module is
// @SOL@, the hand Rust is @HAND@. A case line is `C` + the tokens run.py's harness_line writes (README.md "Entries");
// bools are 0/1, a list is `_` (empty) or comma-joined, texts are `x` + UTF-8 hex, an absent text is `~`. The output
// is `<rel>|<busy>|<plan>|<nf>|<pa>|<keep>|<after>|<disp>|<undo>` as judge.mjs prints it (nf / keep / after are `-`
// when the plan is refused; pa is the projectAfterMove value in hex or `~` for undefined). Packets live only here.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let live = LIVE.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(live, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn opt(h: &str) -> Option<String> { if h == "~" { None } else { Some(unhex(h)) } }
fn hx(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o.push_str(&format!("{b:02x}")); } o }
fn items(w: &str) -> Vec<&str> { if w == "_" { Vec::new() } else { w.split(',').collect() } }

// the neutral form of one input; each lane converts it into its module's types
#[derive(Default, Clone)]
struct In {
    // relocatable
    has_workspace: bool, restart: bool, active: bool, preparing: bool, sess_no_folder: bool, folder: u8,
    // busy: term 0 none / 1 ended / 2 live; a hold is (admin, key holds path, path holds key)
    present: bool, term: u8, any_running: bool, has_run: bool, main_applying: bool, any_lock: bool, any_scheduled: bool,
    holds: Vec<(bool, bool, bool)>,
    // plan: path 0 absent / 1 no folder / 2 invalid / 3 valid; project 0 absent / 1 null / 2 known / 3 unknown
    has_worktree: bool, req_no_folder: bool, path: u8, target: String, project_path: String,
    expect_from: Option<String>, undo_of: Option<String>, last: Option<(String, String, String, bool)>,
    root_within: bool, policy_found: bool, checked: u8, project: u8,
    // project_after
    arg: String, found: Option<String>, current: Option<String>,
    // commit
    n_relocs: usize, n_turns: usize,
    // dispatched: (id, pending)
    turns: Vec<(String, bool)>, turn_query: String,
}

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::{hx, In};
            use super::$m as m;

            pub struct Args {
                pub x: In,
                pub s: m::SessionState,
                pub holds: Vec<m::Hold>,
                pub last: m::Last,
                pub turns: Vec<m::Turn>,
                folder: m::FolderCheck,
                path: m::PathArg,
                checked: m::FolderCheck,
                project: m::ProjectArg,
            }

            fn folder(n: u8) -> m::FolderCheck {
                match n { 0 => m::FolderCheck::Ok, 1 => m::FolderCheck::FolderProblem, _ => m::FolderCheck::Other }
            }

            pub fn args(x: &In) -> Args {
                Args {
                    s: m::SessionState {
                        present: x.present,
                        term: match x.term { 0 => None, 1 => Some(m::TermState::Ended), _ => Some(m::TermState::Live) },
                        any_running: x.any_running, has_run: x.has_run, main_applying: x.main_applying,
                        any_lock: x.any_lock, any_scheduled: x.any_scheduled,
                    },
                    holds: x.holds.iter().map(|h| m::Hold { admin: h.0, key_holds_path: h.1, path_holds_key: h.2 }).collect(),
                    last: match &x.last {
                        None => m::Last::Missing,
                        Some((a, b, c, d)) => m::Last::Move(a.clone(), b.clone(), c.clone(), *d),
                    },
                    turns: x.turns.iter().map(|t| m::Turn { id: t.0.clone(), pending: t.1 }).collect(),
                    folder: folder(x.folder),
                    path: match x.path {
                        0 => m::PathArg::Absent, 1 => m::PathArg::NoFolder, 2 => m::PathArg::Invalid, _ => m::PathArg::Valid },
                    checked: folder(x.checked),
                    project: match x.project {
                        0 => m::ProjectArg::Absent, 1 => m::ProjectArg::Null, 2 => m::ProjectArg::Known,
                        _ => m::ProjectArg::Unknown },
                    x: x.clone(),
                }
            }

            fn busy_name(b: m::Busy) -> &'static str {
                match b {
                    m::Busy::Terminal => "Terminal", m::Busy::Delegation => "Delegation", m::Busy::Apply => "Apply",
                    m::Busy::Restore => "Restore" }
            }

            #[inline(always)]
            pub fn plan(a: &Args) -> Result<(), m::Refusal> {
                let x = &a.x;
                m::plan_move(a.s, &a.holds, x.has_worktree, x.sess_no_folder, a.folder, x.req_no_folder, a.path,
                    &x.target, &x.project_path, &x.expect_from, &x.undo_of, &a.last, x.root_within, x.policy_found,
                    a.checked, a.project)
            }

            // a small number per plan answer, for the perf check sum
            pub fn code(r: Result<(), m::Refusal>) -> u64 {
                match r {
                    Ok(()) => 0,
                    Err(m::Refusal::Busy(_)) => 1, Err(m::Refusal::Worktree) => 2, Err(m::Refusal::PathRequired) => 3,
                    Err(m::Refusal::TargetInvalid) => 4, Err(m::Refusal::Same) => 5, Err(m::Refusal::Changed) => 6,
                    Err(m::Refusal::UndoMismatch) => 7, Err(m::Refusal::Outside) => 8, Err(m::Refusal::Checked) => 9,
                    Err(m::Refusal::NoProject) => 10,
                }
            }

            #[inline(always)]
            pub fn busy(a: &Args) -> u64 {
                match m::busy_reason(a.s, &a.holds) {
                    None => 0, Some(m::Busy::Terminal) => 1, Some(m::Busy::Delegation) => 2, Some(m::Busy::Apply) => 3,
                    Some(m::Busy::Restore) => 4 }
            }

            #[inline(always)]
            pub fn disp(turns: &Vec<m::Turn>, q: &str) -> bool { m::dispatched(turns, q) }

            pub fn out(a: &Args) -> String {
                let x = &a.x;
                let r = plan(a);
                let plan_text = match r {
                    Ok(()) => "Ok".to_string(),
                    Err(m::Refusal::Busy(b)) => format!("Busy({})", busy_name(b)),
                    Err(m::Refusal::Worktree) => "Worktree".into(),
                    Err(m::Refusal::PathRequired) => "PathRequired".into(),
                    Err(m::Refusal::TargetInvalid) => "TargetInvalid".into(),
                    Err(m::Refusal::Same) => "Same".into(),
                    Err(m::Refusal::Changed) => "Changed".into(),
                    Err(m::Refusal::UndoMismatch) => "UndoMismatch".into(),
                    Err(m::Refusal::Outside) => "Outside".into(),
                    Err(m::Refusal::Checked) => "Checked".into(),
                    Err(m::Refusal::NoProject) => "NoProject".into(),
                };
                let pa = match m::project_after(a.project, &x.found, &x.current) {
                    m::ProjectAfter::Request => hx(&x.arg),
                    m::ProjectAfter::Clear => "~".to_string(),
                    m::ProjectAfter::Found => hx(x.found.as_deref().unwrap_or("!no found")),
                    m::ProjectAfter::Current => hx(x.current.as_deref().unwrap_or("!no current")),
                };
                let no_folder = m::plan_no_folder(x.req_no_folder, a.path);
                let (nf, keep, after) = if r.is_ok() {
                    ((no_folder as u8).to_string(), m::relocations_keep(x.n_relocs).to_string(),
                     m::after_turn(x.n_turns).map_or("-".to_string(), |i| i.to_string()))
                } else { ("-".into(), "-".into(), "-".into()) };
                let undo = match &x.undo_of {
                    None => "-".to_string(),
                    Some(u) => (m::undo_matches(&a.last, u, &x.project_path, &x.target, no_folder) as u8).to_string(),
                };
                format!("{}|{}|{}|{}|{}|{}|{}|{}|{}",
                    m::relocatable(x.has_workspace, x.restart, x.active, x.preparing, x.sess_no_folder, a.folder) as u8,
                    m::busy_reason(a.s, &a.holds).map_or("-", busy_name),
                    plan_text, nf, pa, keep, after, m::dispatched(&a.turns, &x.turn_query) as u8, undo)
            }
        }
    };
}
lane!(h, hand);
lane!(p, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    assert_eq!(w[0], "C", "bad case {line}");
    assert_eq!(w.len(), 38, "bad case {line}");
    let b = |i: usize| w[i] == "1";
    let n = |i: usize| w[i].parse::<u8>().unwrap();
    let t = |i: usize| unhex(w[i]);
    let x = In {
        has_workspace: b(1), restart: b(2), active: b(3), preparing: b(4), sess_no_folder: b(5), folder: n(6),
        present: b(7), term: n(8), any_running: b(9), has_run: b(10), main_applying: b(11), any_lock: b(12),
        any_scheduled: b(13),
        holds: items(w[14]).iter().map(|h| { let h = h.as_bytes(); (h[0] == b'1', h[1] == b'1', h[2] == b'1') }).collect(),
        has_worktree: b(15), req_no_folder: b(16), path: n(17), target: t(18), project_path: t(19),
        expect_from: opt(w[20]), undo_of: opt(w[21]),
        last: if b(22) { Some((t(23), t(24), t(25), b(26))) } else { None },
        root_within: b(27), policy_found: b(28), checked: n(29), project: n(30), arg: t(31), found: opt(w[32]),
        current: opt(w[33]), n_relocs: w[34].parse().unwrap(), n_turns: w[35].parse().unwrap(),
        turns: items(w[36]).iter().map(|x| { let (id, p) = x.split_once(':').unwrap(); (unhex(id), p == "1") }).collect(),
        turn_query: t(37),
    };
    format!("{}\t{}", h::out(&h::args(&x)), p::out(&p::args(&x)))
}

// ---------------------------------------------------------------- perf (smoke)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn uuid(u: u64) -> String {
    let (a, b) = (u.wrapping_mul(0x9E3779B97F4A7C15), u.wrapping_mul(0xC2B2AE3D27D4EB4F));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xffff, a & 0xffff, b >> 48, b & 0xffff_ffff_ffff)
}

// n planMove calls over one shared request shape: 64 write holds all of kind admin, none over the folder (the walk runs
// through all 64), a request to an absolute folder under the workspace with expectFrom and undoOf set and matching, so
// every check runs and the plan goes ahead. Paths are /Users/<x>/Projects/<uuid> as Lair sees them.
fn plans(n: usize) -> Vec<In> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..n).map(|i| {
        let from = format!("/Users/me/Projects/{}", uuid(i as u64));
        let to = format!("/Users/me/Projects/{}", uuid(xs(&mut s)));
        let id = uuid(xs(&mut s));
        In { present: true, holds: vec![(true, false, false); 64], path: 3, target: from.clone(),
             project_path: to.clone(), expect_from: Some(to.clone()), undo_of: Some(id.clone()),
             last: Some((id, to, from, false)), root_within: true, project: 2, ..Default::default() }
    }).collect()
}

// 1024 sessions that are present and idle, with no, one or two holds (the last one over the folder in a quarter)
fn busies() -> Vec<In> {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    (0..1024).map(|_| {
        let v = xs(&mut s);
        let mut holds = vec![(false, true, true); (v % 3) as usize];
        if v >> 8 & 3 == 0 { if let Some(l) = holds.last_mut() { l.0 = true; } }
        In { present: v >> 16 & 15 != 0, term: (v >> 24 & 1) as u8, any_scheduled: v >> 32 & 15 == 0, holds,
             ..Default::default() }
    }).collect()
}

// n turns with uuid ids, every 7th still pending; 100 queries per round: ids of turns spread over the list and misses.
fn turns(n: usize) -> (In, Vec<String>) {
    let turns: Vec<(String, bool)> = (0..n).map(|i| (uuid(i as u64 + 7), i % 7 == 3)).collect();
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let qs = (0..100).map(|k| if k % 10 == 9 { uuid(1 << 40 | k) } else { turns[(xs(&mut s) % n as u64) as usize].0.clone() })
        .collect();
    (In { turns, ..Default::default() }, qs)
}

type Lane = Box<dyn Fn() -> u64>;

macro_rules! cell {
    ($name:ident, $cell:expr, $n:expr) => {{
        let n: usize = $n;
        match $cell {
            "plan_move" => {
                let v: Vec<$name::Args> = plans(n).iter().map($name::args).collect();
                Box::new(move || black_box(&v).iter().fold(0u64, |a, x| a.wrapping_mul(31).wrapping_add($name::code($name::plan(x)) + 1))) as Lane
            }
            "busy_reason" => {
                let v: Vec<$name::Args> = busies().iter().map($name::args).collect();
                Box::new(move || {
                    let v = black_box(&v);
                    (0..n).fold(0u64, |a, i| a.wrapping_mul(31).wrapping_add($name::busy(black_box(&v[i & 1023])) + 1))
                }) as Lane
            }
            "dispatched" => {
                let (x, qs) = turns(n);
                let a = $name::args(&x);
                Box::new(move || {
                    let (a, qs) = (black_box(&a), black_box(&qs));
                    qs.iter().fold(0u64, |s, q| s.wrapping_mul(3).wrapping_add($name::disp(&a.turns, q) as u64 + 1))
                }) as Lane
            }
            _ => panic!("cell plan_move|busy_reason|dispatched"),
        }
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str, n: usize) {
    // hand and Pruv alternate round by round, the first one flipping each round
    let lanes: [(&str, Lane); 2] = [("hand", cell!(h, cell, n)), ("pruv", cell!(p, cell, n))];
    let mut times = [Vec::new(), Vec::new()];
    let mut allocs = [0u64, 0u64];
    let mut peak = [0u64, 0u64];
    let mut check = [0u64, 0u64];
    for k in 0..2 { check[k] = black_box((lanes[k].1)()); }
    for r in 0..rounds {
        for s in 0..2 {
            let k = (r + s) % 2;
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let l0 = LIVE.load(Ordering::Relaxed);
            PEAK.store(l0, Ordering::Relaxed);
            let t = Instant::now();
            check[k] = black_box((lanes[k].1)());
            let e = t.elapsed().as_nanos();
            allocs[k] += ALLOCS.load(Ordering::Relaxed) - a0;
            peak[k] = peak[k].max(PEAK.load(Ordering::Relaxed) - l0);
            times[k].push(e);
        }
    }
    for k in 0..2 {
        let m = median(std::mem::take(&mut times[k]));
        println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{},\"peak_bytes\":{},\"check\":{}}}",
            lanes[k].0, allocs[k] / rounds as u64, peak[k], check[k]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], args[4].parse().unwrap()),
        "rss" => {
            let n: usize = args[3].parse().unwrap();
            let f: Lane = if args[4] == "hand" { cell!(h, args[2].as_str(), n) } else { cell!(p, args[2].as_str(), n) };
            black_box(f());
        }
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <n> | rss <cell> <n> hand|pruv"),
    }
}
