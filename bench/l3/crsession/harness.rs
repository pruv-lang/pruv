#![allow(dead_code, unused_imports)]
// LMAP-FI / LMAP-ZF harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell> <hand|pruv>`
// times one lane (one process per lane, so run.py can read its max RSS). The compiled Pruv module is @SOL@, the hand
// Rust hand/crsession.rs. Both back ends give the same Rust types; a Pruv `String` result is read with `.as_str()`.
// The case text is turned into the modules' enums / records only here. The host steps (reading args fields, the deps
// answers, the wire keys, the step runner) run here on the case, the same case judge.mjs gives the TS; the decisions
// are the module's.
#[path = "@SOL@"] mod sol;
mod hand {
    #[path = "@HAND@/crsession.rs"] pub mod crsession;
}
use hand::crsession as hd;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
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
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

const ENGINES: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
const AK: &str = "wireWork.appAction.";

fn unhex(t: &str) -> String {
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &[u8]) -> String { s.iter().map(|b| format!("{b:02x}")).collect() }
// hex up to 64 bytes ('-' for none), else `#<bytes>:<FNV-1a 32 hex>` (judge.mjs dig).
fn dig(s: &str) -> String {
    let b = s.as_bytes();
    if b.is_empty() { return "-".into(); }
    if b.len() <= 64 { return hx(b); }
    let mut h: u32 = 0x811c9dc5;
    for &c in b { h ^= c as u32; h = h.wrapping_mul(0x01000193); }
    format!("#{}:{:08x}", b.len(), h)
}

// A value field: absent (`-`), not a string (`#`), a string (`s<hex>`).
#[derive(Clone)]
enum V { A, N, S(String) }
fn val(t: &str) -> V { match t { "-" => V::A, "#" => V::N, _ => V::S(unhex(&t[1..])) } }
impl V {
    fn is_str(&self) -> bool { matches!(self, V::S(_)) }
    fn given(&self) -> bool { !matches!(self, V::A) }
    fn s(&self) -> &str { if let V::S(x) = self { x } else { "" } }
    fn repr(&self) -> String { match self { V::A => "A".into(), V::N => "N".into(), V::S(x) => format!("S{}", dig(x)) } }
}
fn vals(t: &str) -> Vec<V> { if t == "." { Vec::new() } else { t.split(',').map(val).collect() } }
fn strs(t: &str) -> Vec<String> { vals(t).iter().map(|v| v.s().to_string()).collect() }
fn nums(t: &str) -> Vec<usize> { if t == "." { Vec::new() } else { t.split(',').map(|k| k.parse().unwrap()).collect() } }
fn flag(t: &str) -> bool { t == "1" }

// The boundary conversions, written once per module (the two have their own types).
macro_rules! conv {
    ($m:ident, $name:ident) => {
        mod $name {
            use super::*;
            pub fn engine_id(name: &str) -> Option<$m::EngineId> {
                use $m::EngineId::*;
                let ids = [Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor];
                ENGINES.iter().position(|e| *e == name).map(|k| ids[k])
            }
            pub fn engine(v: &V) -> $m::EngineArg {
                match v {
                    V::A => $m::EngineArg::Absent,
                    V::N => $m::EngineArg::NotString,
                    V::S(x) if x.is_empty() => $m::EngineArg::Empty,
                    V::S(x) => match engine_id(x) { Some(id) => $m::EngineArg::Known(id), None => $m::EngineArg::Other },
                }
            }
            pub fn account_use(n: usize) -> $m::AccountUse {
                use $m::AccountUse::*;
                [Ok, Limited, LoggedOut, Unusable][n]
            }
            pub fn kind(v: &V) -> $m::ArgKind {
                match v { V::A => $m::ArgKind::Absent, V::N => $m::ArgKind::NotString, V::S(_) => $m::ArgKind::Str }
            }
            pub fn check(n: usize) -> $m::Check {
                [$m::Check::Pass, $m::Check::Wire, $m::Check::Other][n]
            }
        }
    };
}
conv!(hd, conv_hd);
conv!(sol, conv_sol);

// One case on one lane. Forms are judge.mjs's (`one`), one letter per export.
macro_rules! case {
    ($m:ident, $cv:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let is_create = |name: &V| name.is_str() && $m::is_create_session(name.s());
        match w[0] {
            "M" => format!("account,title,tag,text {},{},{}", $m::title_max(), $m::tag_max(), $m::text_max()),
            "R" => {
                let (name, psid) = (val(w[1]), val(w[2]));
                if is_create(&name) && $m::this_parent(psid.is_str(), psid.s()) { format!("S{}", dig("SID")) } else { psid.repr() }
            }
            "E" => {
                // engine model owners psid pexists pengine fallback
                let (engine, model, owners, psid) = (val(w[1]), val(w[2]), strs(w[3]), val(w[4]));
                let (pexists, pengine, fallback) = (flag(w[5]), val(w[6]), val(w[7]));
                let parent = if psid.is_str() && pexists { $cv::engine(&pengine) } else { $m::EngineArg::Absent };
                let ids: Vec<$m::EngineId> = owners.iter().map(|o| $cv::engine_id(o).unwrap()).collect();
                let model_ok = model.is_str() && !model.s().is_empty();
                match $m::pick_engine($cv::engine(&engine), model_ok, &ids, parent, $cv::engine(&fallback)) {
                    $m::EnginePick::Owner(k) => format!("KS{}", dig(&owners[k])),
                    $m::EnginePick::UseParent => format!("KS{}", dig(pengine.s())),
                    $m::EnginePick::UseFallback => format!("KS{}", dig(fallback.s())),
                    $m::EnginePick::Keep => format!("K{}", engine.repr()),
                    $m::EnginePick::Mismatch => format!("X{AK}createModelMismatch"),
                    $m::EnginePick::UnknownModel => format!("X{AK}createModelUnknown"),
                }
            }
            "A" => {
                // account engine psid pexists pengine paccount fallback ukeys uvals login preauto
                let (account, engine, psid) = (val(w[1]), val(w[2]), val(w[3]));
                let (pexists, pengine, paccount, fallback) = (flag(w[4]), val(w[5]), val(w[6]), val(w[7]));
                let uses: HashMap<String, usize> = strs(w[8]).into_iter().zip(nums(w[9])).collect();
                let login: usize = w[10].parse().unwrap();
                let eng = if engine.is_str() { engine.s() } else { "codex" };
                let parent = psid.is_str() && pexists;
                // `delete args.accountAuto` first, whatever the case put there (preauto, w[11])
                let plan = $m::account_plan(account.given(), eng, parent && pengine.is_str(), pengine.s(),
                                            if parent { paccount.s() } else { "" }, fallback.s());
                match plan {
                    $m::AccountPlan::Given => format!("{} auto=0", account.repr()),
                    $m::AccountPlan::ParentLogin => format!("{} auto=1", account.repr()),
                    $m::AccountPlan::Try(c) => {
                        let mut ids: Vec<&str> = Vec::new();
                        if c.parent { ids.push(paccount.s()); }
                        if c.fallback { ids.push(fallback.s()); }
                        let us: Vec<$m::AccountUse> = ids.iter().map(|id| $cv::account_use(*uses.get(*id).unwrap_or(&0))).collect();
                        match $m::pick_account(&us, $cv::account_use(login)) {
                            Some(k) => format!("S{} auto=1", dig(ids[k])),
                            None => "A auto=1".into(),
                        }
                    }
                }
            }
            "U" => {
                // engine account login state lim found fengine blocked limnow
                let (engine, account, login) = (val(w[1]), val(w[2]), w[3]);
                let facts = $m::AccountFacts {
                    has_account: account.is_str() && !account.s().is_empty(),
                    removed: login == "1",
                    found: flag(w[6]),
                    found_engine: val(w[7]).s().to_string(),
                    engine: engine.s().to_string(),
                    blocked: flag(w[8]),
                    login_required: flag(w[4]),
                    limited: flag(w[5]),
                    limited_now: flag(w[9]),
                };
                match $m::account_use(&facts) {
                    $m::AccountUse::Ok => "ok",
                    $m::AccountUse::Limited => "limited",
                    $m::AccountUse::LoggedOut => "logged-out",
                    $m::AccountUse::Unusable => "unusable",
                }.to_string()
            }
            "W" => {
                let (engine, account) = (val(w[1]), val(w[2]));
                let (lu, au): (usize, usize) = (w[3].parse().unwrap(), w[4].parse().unwrap());
                let eng = if engine.is_str() { engine.s() } else { "codex" };
                let pass = $m::warn_account(account.is_str(), account.s());
                let seen = format!("{} {}", dig(eng), if pass { account.repr() } else { "A".into() });
                format!("{} {}", seen, if $m::limit_warning($cv::account_use(if pass { au } else { lu })) { "Y" } else { "N" })
            }
            "H" => {
                let (name, keys) = (val(w[1]), strs(w[2]));
                let vs: Vec<&str> = if w[3] == "." { Vec::new() } else { w[3].split(',').collect() };
                let on = |k: &str| keys.iter().zip(&vs).any(|(x, v)| x == k && *v != "u");
                let c = is_create(&name);
                let has = c && $m::has_extras(on("title"), on("tag"), on("text"));
                let kept: Vec<String> = keys.iter().filter(|k| !c || !$m::is_extra_key(k)).map(|k| format!("k{}", dig(k))).collect();
                format!("{} {}", if has { "Y" } else { "N" }, if kept.is_empty() { ".".into() } else { kept.join(",") })
            }
            "P" => {
                // title text tag read ids names shown
                let (title, txt, tag) = (val(w[1]), val(w[2]), val(w[3]));
                match $m::precheck($cv::kind(&title), title.s(), $cv::kind(&txt), txt.s(), $cv::kind(&tag), tag.s()) {
                    $m::Precheck::Ready => "O-".to_string(),
                    $m::Precheck::TitleBad => format!("X{AK}createTitleInvalid"),
                    $m::Precheck::TextBad => format!("X{AK}createTextInvalid"),
                    $m::Precheck::TagBad => format!("X{AK}createTagInvalid"),
                    $m::Precheck::NeedTags => {
                        let (ids, names, shown) = (strs(w[5]), strs(w[6]), strs(w[7]));
                        let out = match $m::pick_tag(tag.s(), flag(w[4]), &ids, &names, &shown) {
                            $m::TagPick::Found(k) => format!("O{}", dig(&ids[k])),
                            $m::TagPick::Unreadable => format!("X{AK}createTagUnreadable"),
                            $m::TagPick::Ambiguous => format!("X{AK}createTagAmbiguous"),
                            $m::TagPick::Missing => format!("X{AK}createTagMissing"),
                        };
                        format!("{out} r")
                    }
                }
            }
            "C" => {
                let line = |v: &V, max: usize| if v.is_str() { $m::card_line(v.s(), max).as_str().to_string() } else { String::new() };
                let parts = [("createTitle", line(&val(w[1]), $m::card_title_max())),
                             ("createTag", line(&val(w[2]), $m::card_title_max())),
                             ("createText", line(&val(w[3]), $m::card_text_max()))];
                let shown: Vec<String> = parts.iter().filter(|(_, x)| !x.is_empty()).map(|(k, x)| format!("{k}={}", dig(x))).collect();
                if shown.is_empty() { "U".into() } else { shown.join(" ") }
            }
            "Q" => {
                // name issue keys exp rec web wk fk
                let name = val(w[1]);
                if !is_create(&name) { "U".to_string() } else if flag(w[2]) {
                    let path = if w[3] == "n" { String::new() } else { $m::join_path(&strs(w[3])).as_str().to_string() };
                    let exp = $m::clip(val(w[4]).s(), 300).as_str().to_string();
                    let rec = $m::clip(val(w[5]).s(), 80).as_str().to_string();
                    let key = if exp.is_empty() { "inputFieldNoExpect" } else { "inputField" };
                    format!("I {} {} {} h{} wireWork.request.{key}", dig(&path), dig(&exp), dig(&rec),
                            if $m::model_hint(&path) { 1 } else { 0 })
                } else {
                    let web = if val(w[6]).given() { Some($cv::check(w[7].parse().unwrap())) } else { None };
                    match $m::value_problem(web, $cv::check(w[8].parse().unwrap())) {
                        None => "U".to_string(),
                        Some($m::ValueProblem::Web) => "V web wireWork.web.bad".to_string(),
                        Some($m::ValueProblem::Folder) => "V projectPath wireWork.folder.bad".to_string(),
                        Some($m::ValueProblem::Rethrow) => "T".to_string(),
                    }
                }
            }
            "L" => {
                // created pp nf cf made fb iso
                let (pp, fb) = (val(w[2]), val(w[6]));
                let truthy = |v: &V| v.is_str() && !v.s().is_empty();
                let facts = $m::PlaceFacts { created: flag(w[1]), chat_folder: flag(w[4]), made: flag(w[5]), fallback: truthy(&fb),
                                             isolation: flag(w[7]), no_folder: flag(w[3]), project_path: truthy(&pp) };
                match $m::place_work(&facts) {
                    Some($m::Place::Pending) => "P".to_string(),
                    Some($m::Place::Folder) => format!("F{}", dig(pp.s())),
                    None => "-".to_string(),
                }
            }
            "F" => {
                // title tagid text res st: the host runs the plan; the runner's answer per call is res[i]
                let (title, tagid, txt, res, st) = (val(w[1]), val(w[2]), val(w[3]), w[4].as_bytes(), val(w[5]));
                let steps = $m::follow_steps(title.is_str(), tagid.given(), txt.is_str());
                let word = |s: $m::Step| match s { $m::Step::Title => "title", $m::Step::Tag => "tag", $m::Step::Text => "text" };
                let (mut did, mut calls) = (Vec::new(), Vec::new());
                let mut tail = None;
                let mut sent = "-".to_string();
                for (i, &s) in steps.iter().enumerate() {
                    calls.push($m::step_action(s).as_str().to_string());
                    match res[i] {
                        b'o' => {
                            did.push(word(s));
                            if word(s) == "text" && st.is_str() { sent = format!("S{}", dig(st.s())); }
                        }
                        k => {
                            let unknown = k == b'u';
                            let not_run: Vec<&str> = steps[i + 1..].iter().map(|&x| word(x)).collect();
                            let key = if k == b'i' { "given".to_string() } else {
                                match $m::follow_failure(unknown) {
                                    $m::FollowFailure::Unknown => format!("{AK}createFollowUnknown"),
                                    $m::FollowFailure::Failed => format!("{AK}createFollowFailed"),
                                }
                            };
                            tail = Some(format!("step={} notRun={} unk={} uf={} key={key} sent=-", word(s),
                                                if not_run.is_empty() { ".".into() } else { not_run.join(",") },
                                                unknown as i64, unknown as i64));
                            break;
                        }
                    }
                }
                let did = if did.is_empty() { ".".into() } else { did.join(",") };
                let calls = if calls.is_empty() { ".".into() } else { calls.join(",") };
                match tail {
                    Some(t) => format!("did={did} {t} calls={calls}"),
                    None => format!("did={did} step=- notRun=- unk=- uf=0 key=- sent={sent} calls={calls}"),
                }
            }
            _ => panic!("bad case {}", $line),
        }
    }};
}

// Perf cells (brief): precheck + pick_tag L over 100,000 tags (the tag is missing, so both scans run in full);
// pick_account M 1,000,000 calls over 8 accounts; card_line L a 1 MiB text (max 300, and a whole copy with max 2^21);
// account_use M 1,000,000 calls over 64 fact records.
fn rng(seed: u64) -> impl FnMut() -> u64 { let mut s = seed; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::with_capacity(rounds);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let live = LIVE.load(Ordering::Relaxed);
    PEAK.store(live, Ordering::Relaxed);
    let mut sum = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        sum = black_box(f());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    let peak = PEAK.load(Ordering::Relaxed) - live;
    let m = median(times);
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"peak_heap\":{peak},\"check\":{sum}}}",
        m as f64 / n as f64);
}

macro_rules! perf_lane {
    ($m:ident, $cv:ident, $lane:expr, $rounds:expr, $cell:expr) => {{
        let mut next = rng(0x9E3779B97F4A7C15);
        let rounds = $rounds;
        match $cell {
            "pick_tag" => {
                let n = 100_000;
                let ids: Vec<String> = (0..n).map(|k| format!("tag-{k:06}")).collect();
                let names: Vec<String> = (0..n).map(|k| if k % 3 == 0 { String::new() } else { format!(" Name {k} ") }).collect();
                let shown: Vec<String> = (0..n).map(|_| format!("Shown name {}", next() % 1_000_000)).collect();
                let tag = String::from("  Missing Tag Name ");
                time($lane, n, rounds, &|| {
                    let p = $m::precheck($m::ArgKind::Absent, "", $m::ArgKind::Str, black_box("hello"), $m::ArgKind::Str, black_box(&tag));
                    let r = $m::pick_tag(black_box(&tag), true, black_box(&ids), black_box(&names), black_box(&shown));
                    (p == $m::Precheck::NeedTags) as u64 + 2 * (r == $m::TagPick::Missing) as u64
                });
            }
            "pick_account" => {
                let n = 1_000_000;
                let sets: Vec<Vec<$m::AccountUse>> = (0..64).map(|_| (0..8).map(|_| {
                    let r = next() % 16;
                    $cv::account_use(if r == 0 { 0 } else { 1 + (r % 3) as usize })
                }).collect()).collect();
                time($lane, n, rounds, &|| (0..n).map(|i| match $m::pick_account(black_box(&sets[i % 64]), $cv::account_use(i % 4)) {
                    Some(k) => k as u64 + 1,
                    None => 0,
                }).sum());
            }
            "card_line" => {
                let n = 1 << 20;
                let mut s = String::from("\u{3000} ");
                while s.len() < n - 8 {
                    let r = next();
                    s.push_str(match r % 5 { 0 => "word ", 1 => "é", 2 => "한", 3 => "😀", _ => "x" });
                }
                s.push_str(" \u{feff}");
                time($lane, n, rounds, &|| {
                    let a = $m::card_line(black_box(&s), 300).as_str().len();
                    let b = $m::card_line(black_box(&s), 1 << 21).as_str().len();
                    (a + b) as u64
                });
            }
            "account_use" => {
                let n = 1_000_000;
                let facts: Vec<$m::AccountFacts> = (0..64).map(|_| {
                    let r = next();
                    let eng = ENGINES[(r % 3) as usize];
                    $m::AccountFacts { has_account: r & 8 != 0, removed: r % 31 == 0, found: r % 13 != 0,
                        found_engine: if r % 11 == 0 { "claude".to_string() } else { eng.to_string() }, engine: eng.to_string(),
                        blocked: r % 17 == 0, login_required: r % 7 == 0, limited: r & 16 != 0, limited_now: r & 32 != 0 }
                }).collect();
                time($lane, n, rounds, &|| (0..n).map(|i| match $m::account_use(black_box(&facts[i % 64])) {
                    $m::AccountUse::Ok => 1u64,
                    $m::AccountUse::Limited => 2,
                    $m::AccountUse::LoggedOut => 3,
                    $m::AccountUse::Unusable => 4,
                }).sum());
            }
            c => panic!("bad cell {c}"),
        }
    }};
}

fn perf(rounds: usize, cell: &str, lane: &str) {
    match lane {
        "hand" => perf_lane!(hd, conv_hd, "hand", rounds, cell),
        "pruv" => perf_lane!(sol, conv_sol, "pruv", rounds, cell),
        _ => panic!("bad lane {lane}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() {
                out.push_str(&case!(hd, conv_hd, line));
                out.push('\t');
                out.push_str(&case!(sol, conv_sol, line));
                out.push('\n');
            }
            print!("{out}");
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3], &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell> <hand|pruv>"),
    }
}
