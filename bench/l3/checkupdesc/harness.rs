#![allow(dead_code, unused_imports)]
// `cases` reads packets on stdin and prints `<hand>\t<pruv>` canonical results; `perf <cell> <lane> <rounds>` times one lane.
// A Pruv `String` result is a std String on rs/rust and a PruvOwned<u8> on rs/llvm, read through the `Bytes` trait
// (run.py fills @OUTIMPL@ with the llvm impl). `Vec<i64>` results are read through `as_slice()` on both.
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { hex(t.bytes()) }
fn hex(bytes: &[u8]) -> String {
    let mut out = String::from("x");
    for b in bytes { out.push_str(&format!("{b:02x}")); }
    out
}
fn unhex(text: &str) -> String {
    let text = text.strip_prefix('x').unwrap();
    let bytes: Vec<u8> = (0..text.len() / 2).map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

macro_rules! parsers {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m;
            pub fn problem(s: &str) -> $m::Problem {
                match s { "fine" => $m::Problem::Fine, "unreadable" => $m::Problem::Unreadable,
                          "sensitive" => $m::Problem::Sensitive, o => panic!("problem {o}") }
            }
            pub fn file_problem(s: &str) -> $m::FileProblem {
                match s { "fine" => $m::FileProblem::Fine, "broken" => $m::FileProblem::Broken,
                          "too-large" => $m::FileProblem::TooLarge, o => panic!("file problem {o}") }
            }
            pub fn verdict(s: &str) -> $m::Verdict {
                match s { "used" => $m::Verdict::Used, "only" => $m::Verdict::Only, "shadowed" => $m::Verdict::Shadowed,
                          "unknown" => $m::Verdict::Unknown, "unread" => $m::Verdict::Unread, o => panic!("verdict {o}") }
            }
            pub fn scope(s: &str) -> $m::Scope {
                match s { "project" => $m::Scope::Project, "user" => $m::Scope::User, o => panic!("scope {o}") }
            }
            pub fn engine(s: &str) -> $m::Engine {
                match s { "claude" => $m::Engine::Claude, "codex" => $m::Engine::Codex, "grok" => $m::Engine::Grok,
                          "opencode" => $m::Engine::Opencode, "qwen" => $m::Engine::Qwen, o => panic!("engine {o}") }
            }
            pub fn ext_kind(s: &str) -> $m::ExtKind {
                match s { "skill" => $m::ExtKind::Skill, "command" => $m::ExtKind::Command, "agent" => $m::ExtKind::Agent,
                          "hook" => $m::ExtKind::Hook, o => panic!("ext kind {o}") }
            }
            pub fn ext_verdict(s: &str) -> $m::ExtVerdict {
                match s { "used" => $m::ExtVerdict::Used, "only" => $m::ExtVerdict::Only, "off" => $m::ExtVerdict::Off,
                          "unknown" => $m::ExtVerdict::Unknown, "unread" => $m::ExtVerdict::Unread, o => panic!("ext verdict {o}") }
            }
            pub fn source(s: &str) -> $m::Source {
                use $m::Source::*;
                match s {
                    "claude-user" => ClaudeUser, "claude-project" => ClaudeProject, "codex-user" => CodexUser,
                    "cursor-user" => CursorUser, "cursor-project" => CursorProject, "windsurf-user" => WindsurfUser,
                    "devin-user" => DevinUser, "devin-project" => DevinProject, "gemini-user" => GeminiUser,
                    "gemini-project" => GeminiProject, "copilot-user" => CopilotUser, "copilot-project" => CopilotProject,
                    "vscode-user" => VscodeUser, "vscode-project" => VscodeProject, "cline-user" => ClineUser,
                    "roo-user" => RooUser, "roo-project" => RooProject, "claude-desktop" => ClaudeDesktop,
                    "opencode-user" => OpencodeUser, "opencode-project" => OpencodeProject, "qwen-user" => QwenUser,
                    "qwen-project" => QwenProject, "kiro-user" => KiroUser, "kiro-project" => KiroProject,
                    "agy-user" => AgyUser, "agy-project" => AgyProject, o => panic!("source {o}"),
                }
            }
        }
    };
}
parsers!(ph, hand);
parsers!(ps, sol);

fn flag(s: &str) -> bool { s == "1" }

// Canonical renderers, shared by both lanes: they take only primitives.
fn desc_text(kind: &str, extra: bool, link: bool) -> String {
    let key = match kind {
        "Broken" => "broken", "TooLarge" => "tooLarge", "Default" => "default", "Shadowed" => "shadowed",
        "Unknown" => "unknown", "Unread" => "unread", "User" => "user", "InFolder" => "inFolder", "Above" => "above",
        "Project" => "project", o => panic!("desc kind {o}"),
    };
    let mut parts = vec![format!("migrate.check.desc.{key}")];
    if extra { parts.push("migrate.check.desc.extraAccounts".to_owned()); }
    if link { parts.push("migrate.check.desc.link".to_owned()); }
    parts.join(" ")
}

fn other_text(kind_count: bool, count: u32, more: u32, desc: &str, imported_part: bool, imported: u32, remote: bool,
              tag: &str, button: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    match desc {
        "ProblemUnreadable" => parts.push("migrate.check.ext.problem.unreadable".to_owned()),
        "ProblemSensitive" => parts.push("migrate.check.ext.problem.sensitive".to_owned()),
        "Own" => parts.push("migrate.check.mcpOther.descOwn".to_owned()),
        "Other" => parts.push("migrate.check.mcpOther.desc".to_owned()),
        "Quiet" => {}
        o => panic!("other desc {o}"),
    }
    if imported_part { parts.push(format!("migrate.check.mcpOther.imported{{n={imported}}}")); }
    if remote { parts.push("migrate.check.mcp.remote".to_owned()); }
    format!("kind={} more={} desc={} tag={} btn={}",
            if kind_count { format!("count{{n={count}}}") } else { "mcp".to_owned() },
            if more > 0 { more.to_string() } else { "-".to_owned() },
            if parts.is_empty() { "-".to_owned() } else { parts.join("+") },
            tag.to_lowercase(), u8::from(button))
}

fn kind_text(name: &str, form: &str, n: u32) -> String {
    let name = format!("migrate.check.ext.name.{}", name.to_lowercase());
    match form {
        "Plain" => name,
        "Count" => format!("migrate.check.ext.kind.count{{name={name};n={n}}}"),
        "CountMore" => format!("migrate.check.ext.kind.countMore{{name={name};n={n}}}"),
        o => panic!("form {o}"),
    }
}

/// One extension description row: `code`, then the engine indices it names.
fn ext_text(rows: &[(i64, Vec<usize>)]) -> String {
    let parts: Vec<String> = rows.iter().map(|(code, engines)| {
        let names = engines.iter().map(|i| format!("L{i}")).collect::<Vec<_>>().join(", ");
        match *code {
            1 => "migrate.check.ext.problem.unreadable".to_owned(),
            2 => "migrate.check.ext.problem.sensitive".to_owned(),
            3 => "migrate.check.ext.hook.noMove".to_owned(),
            4 => format!("migrate.check.ext.hook.runs{{engines={names}}}"),
            5 => "migrate.check.ext.hook.off".to_owned(),
            6 => "migrate.check.ext.skill.defaultAccount".to_owned(),
            10..=15 => {
                let key = ["trust", "appHome", "legacy", "settings", "parent", "appOff"][(*code - 10) as usize];
                format!("migrate.check.ext.why.{key}{{engines={names}}}")
            }
            20 => "migrate.check.ext.extraAccounts".to_owned(),
            21 => "migrate.check.ext.skill.register".to_owned(),
            o => panic!("part code {o}"),
        }
    }).collect();
    parts.join(" ")
}

fn part_code(kind: hand::PartKind) -> i64 {
    use hand::PartKind::*;
    match kind {
        Unreadable => 1, Sensitive => 2, HookNoMove => 3, HookRuns => 4, HookOff => 5, SkillDefaultAccount => 6,
        Why(w) => 10 + w as i64, ExtraAccounts => 20, SkillRegister => 21,
    }
}

/// Decode the flat Pruv rows: code, k, then k engine indices.
fn decode(flat: &[i64]) -> Vec<(i64, Vec<usize>)> {
    let mut rows = Vec::new();
    let mut at = 0;
    while at < flat.len() {
        let (code, k) = (flat[at], flat[at + 1] as usize);
        rows.push((code, flat[at + 2..at + 2 + k].iter().map(|&i| i as usize).collect()));
        at += 2 + k;
    }
    assert_eq!(at, flat.len());
    rows
}

fn file_state_h(c: &str) -> hand::FileState {
    [hand::FileState::Reads, hand::FileState::Default, hand::FileState::Shadowed, hand::FileState::Unknown,
     hand::FileState::Unread][c.parse::<usize>().unwrap()]
}
fn ext_state_h(c: &str) -> hand::ExtState {
    [hand::ExtState::Reads, hand::ExtState::Off, hand::ExtState::Unknown, hand::ExtState::Unread][c.parse::<usize>().unwrap()]
}
fn why_h(c: &str) -> Option<hand::Why> {
    let w = [hand::Why::Trust, hand::Why::AppHome, hand::Why::Legacy, hand::Why::Settings, hand::Why::Parent, hand::Why::AppOff];
    match c.parse::<usize>().unwrap() { 0 => None, k => Some(w[k - 1]) }
}

fn check_line(line: &str) -> (String, String) {
    let mut f = line.split('\t');
    match f.next().unwrap() {
        "J" => {
            let n: usize = f.next().unwrap().parse().unwrap();
            let parts: Vec<String> = (0..n).map(|_| unhex(f.next().unwrap())).collect();
            (hex(hand::join_text(&parts).as_bytes()), text(sol::join_text(&parts)))
        }
        "D" => {
            let (problem, verdict, scope) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap());
            let (in_folder, above, link) = (flag(f.next().unwrap()), flag(f.next().unwrap()), flag(f.next().unwrap()));
            let n: usize = f.next().unwrap().parse().unwrap();
            let mut codes: Vec<&str> = Vec::new();
            let mut extra: Vec<bool> = Vec::new();
            for _ in 0..n {
                let (code, e) = f.next().unwrap().split_once(':').unwrap();
                codes.push(code);
                extra.push(flag(e));
            }
            let states_h: Vec<hand::FileState> = codes.iter().map(|c| file_state_h(c)).collect();
            let states_s: Vec<i64> = codes.iter().map(|c| c.parse().unwrap()).collect();
            let h = hand::file_desc(ph::file_problem(problem), ph::verdict(verdict), ph::scope(scope), in_folder, above, link,
                                    &states_h, &extra);
            let s = sol::file_desc(ps::file_problem(problem), ps::verdict(verdict), ps::scope(scope), in_folder, above, link,
                                   &states_s, &extra);
            (desc_text(&format!("{:?}", h.kind), h.extra, h.link), desc_text(&format!("{:?}", s.kind), s.extra, s.link))
        }
        "E" => {
            let (engine, kind) = (f.next().unwrap(), f.next().unwrap());
            (u8::from(hand::engine_first(ph::engine(engine), ph::source(kind))).to_string(),
             u8::from(sol::engine_first(ps::engine(engine), ps::source(kind))).to_string())
        }
        "F" => {
            let (want, want_path, kind, path) = (f.next().unwrap(), unhex(f.next().unwrap()), f.next().unwrap(), unhex(f.next().unwrap()));
            (u8::from(hand::file_first(ph::source(want), &want_path, ph::source(kind), &path)).to_string(),
             u8::from(sol::file_first(ps::source(want), &want_path, ps::source(kind), &path)).to_string())
        }
        "M" => {
            let problem = f.next().unwrap();
            let source = f.next().unwrap();
            let count: u32 = f.next().unwrap().parse().unwrap();
            let imported: u32 = f.next().unwrap().parse().unwrap();
            let names_len: u32 = f.next().unwrap().parse().unwrap();
            let locked = flag(f.next().unwrap());
            let h = hand::other_row(ph::problem(problem), ph::source(source), count, imported, names_len, locked);
            let s = sol::other_row(ps::problem(problem), ps::source(source), count as i64, imported as i64, names_len as i64, locked);
            (other_text(h.kind_count, count, h.more, &format!("{:?}", h.desc), h.imported_part, imported, h.remote,
                        &format!("{:?}", h.tag), h.button),
             other_text(s.kind_count, count, s.more as u32, &format!("{:?}", s.desc), s.imported_part, imported, s.remote,
                        &format!("{:?}", s.tag), s.button))
        }
        "K" => {
            let (kind, problem) = (f.next().unwrap(), f.next().unwrap());
            let count_more = flag(f.next().unwrap());
            let count: u32 = f.next().unwrap().parse().unwrap();
            let h = hand::ext_kind(ph::ext_kind(kind), ph::problem(problem), count_more, count);
            let s = sol::ext_kind(ps::ext_kind(kind), ps::problem(problem), count_more, count as i64);
            (kind_text(&format!("{:?}", h.name), &format!("{:?}", h.form), h.n),
             kind_text(&format!("{:?}", s.name), &format!("{:?}", s.form), s.n as u32))
        }
        "N" => {
            let kind = f.next().unwrap();
            let count: u32 = f.next().unwrap().parse().unwrap();
            let n: usize = f.next().unwrap().parse().unwrap();
            let names: Vec<String> = (0..n).map(|_| unhex(f.next().unwrap())).collect();
            let more_h = hand::ext_more(ph::ext_kind(kind), count, names.len() as u32);
            let more_s = sol::ext_more(ps::ext_kind(kind), count as i64, names.len() as i64);
            let word = |more: i64| if more > 0 { format!("migrate.check.ext.namesMore{{n={more}}}") } else { String::new() };
            (hex(hand::ext_names(&names, &word(more_h as i64)).as_bytes()),
             text(sol::ext_names(&names, &word(more_s))))
        }
        "X" => {
            let (kind, scope, problem, verdict) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap(), f.next().unwrap());
            let (extra, register) = (flag(f.next().unwrap()), flag(f.next().unwrap()));
            let n: usize = f.next().unwrap().parse().unwrap();
            let mut states: Vec<&str> = Vec::new();
            let mut why: Vec<&str> = Vec::new();
            for _ in 0..n {
                let (s, w) = f.next().unwrap().split_once(':').unwrap();
                states.push(s);
                why.push(w);
            }
            let states_h: Vec<hand::ExtState> = states.iter().map(|c| ext_state_h(c)).collect();
            let why_h: Vec<Option<hand::Why>> = why.iter().map(|c| why_h(c)).collect();
            let states_s: Vec<i64> = states.iter().map(|c| c.parse().unwrap()).collect();
            let why_s: Vec<i64> = why.iter().map(|c| c.parse().unwrap()).collect();
            let h = hand::ext_desc(ph::ext_kind(kind), ph::scope(scope), ph::problem(problem), ph::ext_verdict(verdict),
                                   &states_h, &why_h, extra, register);
            let s = sol::ext_desc(ps::ext_kind(kind), ps::scope(scope), ps::problem(problem), ps::ext_verdict(verdict),
                                  &states_s, &why_s, extra, register);
            let h_rows: Vec<(i64, Vec<usize>)> = h.into_iter().map(|p| (part_code(p.kind), p.engines)).collect();
            (ext_text(&h_rows), ext_text(&decode(s.as_slice())))
        }
        op => panic!("unknown case {op}"),
    }
}

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, bytes) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static METER: Meter = Meter;

fn max_rss_kb() -> usize {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| {
        s.lines().find_map(|l| l.strip_prefix("VmHWM:").map(|v| v.trim().trim_end_matches("kB").trim().parse().unwrap_or(0)))
    }).unwrap_or(0)
}

fn measure(rounds: usize, repetitions: usize, mut operation: impl FnMut(usize) -> usize) {
    let mut samples = Vec::with_capacity(rounds);
    let mut checksum = 0usize;
    for _ in 0..rounds {
        ALLOCS.store(0, Relaxed);
        let start = Instant::now();
        for i in 0..repetitions {
            checksum = checksum.wrapping_add(black_box(operation(black_box(i))));
        }
        let ns = start.elapsed().as_nanos();
        samples.push((ns, ALLOCS.load(Relaxed)));
    }
    samples.sort_unstable();
    let (ns, allocations) = samples[rounds / 2];
    println!("{ns} {allocations} {checksum} {}", max_rss_kb());
}

const SOURCES: [&str; 8] = ["claude-user", "claude-project", "codex-user", "opencode-user", "opencode-project", "agy-user",
                            "kiro-project", "cursor-user"];

fn name_sets() -> Vec<Vec<String>> {
    (0..129).map(|k| (0..k % 33).map(|j| format!("skill-{}", (k + j) % 17)).collect()).collect()
}

fn perf(cell: &str, lane: &str, rounds: usize) {
    macro_rules! file_desc {
        ($m:ident, $p:ident, $states:expr) => {{
            let problems = [$p::file_problem("fine"), $p::file_problem("fine"), $p::file_problem("broken"), $p::file_problem("too-large")];
            let verdicts = [$p::verdict("used"), $p::verdict("only"), $p::verdict("shadowed"), $p::verdict("unknown"), $p::verdict("unread")];
            let scopes = [$p::scope("project"), $p::scope("user")];
            let states = $states;
            let extra = [false, true, false];
            measure(rounds, 1_000_000, |i| {
                let d = $m::file_desc(problems[i % 4], verdicts[i % 5], scopes[i % 2], i % 3 == 0, i % 7 == 0, i % 11 == 0,
                                      &states[i % 4][..(i % 3)], &extra[..(i % 3)]);
                d.kind as usize + usize::from(d.extra) + usize::from(d.link) * 16
            })
        }};
    }
    macro_rules! other_row {
        ($m:ident, $p:ident) => {{
            let problems = [$p::problem("fine"), $p::problem("fine"), $p::problem("unreadable"), $p::problem("sensitive")];
            let sources: Vec<_> = SOURCES.iter().map(|s| $p::source(s)).collect();
            measure(rounds, 1_000_000, |i| {
                let r = $m::other_row(problems[i % 4], sources[i % 8], (i % 9) as _, (i % 5) as _, (i % 4) as _, i % 6 == 0);
                r.more as usize + r.desc as usize * 16 + r.tag as usize * 128 + usize::from(r.all) + usize::from(r.button)
            })
        }};
    }
    macro_rules! engine_first {
        ($m:ident, $p:ident) => {{
            let engines = [$p::engine("claude"), $p::engine("codex"), $p::engine("grok"), $p::engine("opencode"), $p::engine("qwen")];
            let sources: Vec<_> = SOURCES.iter().map(|s| $p::source(s)).collect();
            measure(rounds, 1_000_000, |i| usize::from($m::engine_first(engines[i % 5], sources[(i / 5) % 8])))
        }};
    }
    macro_rules! join_text {
        ($m:ident) => {{
            let sets = name_sets();
            measure(rounds, 100_000, |i| $m::join_text(black_box(&sets[i % 129])).bytes().len())
        }};
    }
    macro_rules! join_names {
        ($m:ident) => {{
            let sets = name_sets();
            measure(rounds, 100_000, |i| $m::ext_names(black_box(&sets[i % 129]), "migrate.check.ext.namesMore{n=3}").bytes().len())
        }};
    }
    match (cell, lane) {
        ("file_desc", "hand") => file_desc!(hand, ph, [
            [hand::FileState::Reads, hand::FileState::Default, hand::FileState::Shadowed],
            [hand::FileState::Reads, hand::FileState::Reads, hand::FileState::Unread],
            [hand::FileState::Unknown, hand::FileState::Default, hand::FileState::Reads],
            [hand::FileState::Unread, hand::FileState::Unread, hand::FileState::Unread]]),
        ("file_desc", "pruv") => file_desc!(sol, ps, [[0i64, 1, 2], [0, 0, 4], [3, 1, 0], [4, 4, 4]]),
        ("other_row", "hand") => other_row!(hand, ph),
        ("other_row", "pruv") => other_row!(sol, ps),
        ("engine_first", "hand") => engine_first!(hand, ph),
        ("engine_first", "pruv") => engine_first!(sol, ps),
        ("join_text", "hand") => join_text!(hand),
        ("join_text", "pruv") => join_text!(sol),
        ("join_names", "hand") => join_names!(hand),
        ("join_names", "pruv") => join_names!(sol),
        ("ext_desc", "hand") => measure(rounds, 300_000, |i| {
            let states = [hand::ExtState::Reads, hand::ExtState::Off, hand::ExtState::Reads, hand::ExtState::Unread];
            let why = [None, Some(hand::Why::Trust), Some(hand::Why::Legacy), Some(hand::Why::Trust)];
            let kinds = [hand::ExtKind::Hook, hand::ExtKind::Skill, hand::ExtKind::Command];
            hand::ext_desc(kinds[i % 3], hand::Scope::User, ph::problem("fine"), hand::ExtVerdict::Off, &states[..(i % 5).min(4)],
                           &why[..(i % 5).min(4)], i % 4 == 0, i % 5 == 0).len()
        }),
        ("ext_desc", "pruv") => measure(rounds, 300_000, |i| {
            let states = [0i64, 1, 0, 3];
            let why = [0i64, 1, 3, 1];
            let kinds = [sol::ExtKind::Hook, sol::ExtKind::Skill, sol::ExtKind::Command];
            let rows = sol::ext_desc(kinds[i % 3], sol::Scope::User, ps::problem("fine"), sol::ExtVerdict::Off, &states[..(i % 5).min(4)],
                                     &why[..(i % 5).min(4)], i % 4 == 0, i % 5 == 0);
            let flat = rows.as_slice();
            let (mut parts, mut at) = (0, 0);
            while at < flat.len() { at += 2 + flat[at + 1] as usize; parts += 1; }
            parts
        }),
        _ => panic!("unknown perf cell/lane {cell}/{lane}"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in io::stdin().lock().lines() {
                let (hand, pruv) = check_line(&line.unwrap());
                println!("{hand}\t{pruv}");
            }
        }
        "perf" => perf(&args[2], &args[3], args[4].parse().unwrap()),
        _ => panic!("expected cases or perf"),
    }
}
