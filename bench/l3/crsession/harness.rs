#![allow(dead_code, unused_imports)]
// LMAP-FI harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust hand/crsession.rs. A Pruv `String` result is a std String on rs/rust
// and a PruvText on rs/llvm, read through `Bytes`; Vec<i64> results through `Ints`, Vec<i64> arguments built with
// `ints_in` (run.py fills the OUTIMPL slot below with the PruvText adapter for rs/llvm).
// The host steps (reading args fields, the deps answers, the wire keys, the step runner) run here on the case, the same
// case judge.mjs gives the TS; the decisions are the module's.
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
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
trait FromInts { fn from_ints(v: &[i64]) -> Self; }
impl FromInts for Vec<i64> { fn from_ints(v: &[i64]) -> Self { v.to_vec() } }
fn ints_in<T: FromInts>(v: &[i64]) -> T { T::from_ints(v) }
@OUTIMPL@
fn text<T: Bytes>(t: T) -> String { String::from_utf8(t.bytes().to_vec()).unwrap() }

// Result codes (root.pruv / hand consts; Pruv consts are private, so the harness keeps its own copy).
const E_ABSENT: i64 = -1;
const E_NOT_STRING: i64 = -2;
const KEEP: i64 = -1;
const MISMATCH: i64 = -2;
const UNKNOWN_MODEL: i64 = -3;
const USE_PARENT: i64 = -4;
const USE_FALLBACK: i64 = -5;
const STOP: i64 = 1;
const CAND_PARENT: i64 = 1;
const PRE_OK: i64 = 0;
const PRE_NEED_TAGS: i64 = 1;
const PRE_TITLE_BAD: i64 = 2;
const PRE_TEXT_BAD: i64 = 3;
const TAG_UNREADABLE: i64 = -1;
const TAG_AMBIGUOUS: i64 = -2;
const VALUE_NONE: i64 = 0;
const VALUE_WEB: i64 = 1;
const VALUE_FOLDER: i64 = 2;
const PLACE_PENDING: i64 = 1;
const PLACE_FOLDER: i64 = 2;
const STEP_TITLE: i64 = 1;
const STEP_TAG: i64 = 2;
const FOLLOW_UNKNOWN: i64 = 2;
const USES: [&str; 4] = ["ok", "limited", "logged-out", "unusable"];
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
    fn kind(&self) -> i64 { match self { V::A => 0, V::N => 1, V::S(_) => 2 } }
    fn repr(&self) -> String { match self { V::A => "A".into(), V::N => "N".into(), V::S(x) => format!("S{}", dig(x)) } }
    // engine code: -1 absent, -2 not a string, 0 '', 1..10 ENGINE_IDS, 11 any other string
    fn engine(&self) -> i64 {
        match self {
            V::A => E_ABSENT,
            V::N => E_NOT_STRING,
            V::S(x) if x.is_empty() => 0,
            V::S(x) => ENGINES.iter().position(|e| e == x).map(|k| k as i64 + 1).unwrap_or(11),
        }
    }
}
fn vals(t: &str) -> Vec<V> { if t == "." { Vec::new() } else { t.split(',').map(val).collect() } }
fn strs(t: &str) -> Vec<String> { vals(t).iter().map(|v| v.s().to_string()).collect() }
fn nums(t: &str) -> Vec<i64> { if t == "." { Vec::new() } else { t.split(',').map(|k| k.parse().unwrap()).collect() } }
fn flag(t: &str) -> bool { t == "1" }
fn create(m_is: bool, name: &V) -> bool { name.is_str() && m_is }

// One case on one lane. Forms are judge.mjs's (`one`), one letter per export.
macro_rules! case {
    ($m:ident, $line:expr) => {{
        let w: Vec<&str> = $line.split(' ').collect();
        let is_create = |name: &V| name.is_str() && $m::is_create_session(name.s());
        match w[0] {
            "M" => format!("{},{},{}", $m::title_max(), $m::tag_max(), $m::text_max()),
            "R" => {
                let (name, psid) = (val(w[1]), val(w[2]));
                if is_create(&name) && $m::this_parent(psid.is_str(), psid.s()) { format!("S{}", dig("SID")) } else { psid.repr() }
            }
            "E" => {
                // engine model owners psid pexists pengine fallback
                let (engine, model, owners, psid) = (val(w[1]), val(w[2]), strs(w[3]), val(w[4]));
                let (pexists, pengine, fallback) = (flag(w[5]), val(w[6]), val(w[7]));
                let parent = if psid.is_str() && pexists { pengine.engine() } else { E_ABSENT };
                let codes: Vec<i64> = owners.iter().map(|o| V::S(o.clone()).engine()).collect();
                let model_ok = model.is_str() && !model.s().is_empty();
                let r = $m::pick_engine(engine.engine(), model_ok, &ints_in(&codes), parent, fallback.engine());
                match r {
                    k if k >= 0 => format!("KS{}", dig(&owners[k as usize])),
                    USE_PARENT => format!("KS{}", dig(pengine.s())),
                    USE_FALLBACK => format!("KS{}", dig(fallback.s())),
                    KEEP => format!("K{}", engine.repr()),
                    MISMATCH => format!("X{AK}createModelMismatch"),
                    UNKNOWN_MODEL => format!("X{AK}createModelUnknown"),
                    c => panic!("bad engine code {c}"),
                }
            }
            "A" => {
                // account engine psid pexists pengine paccount fallback ukeys uvals login
                let (account, engine, psid) = (val(w[1]), val(w[2]), val(w[3]));
                let (pexists, pengine, paccount, fallback) = (flag(w[4]), val(w[5]), val(w[6]), val(w[7]));
                let uses: HashMap<String, i64> = strs(w[8]).into_iter().zip(nums(w[9])).collect();
                let login: i64 = w[10].parse().unwrap();
                let eng = if engine.is_str() { engine.s() } else { "codex" };
                let parent = psid.is_str() && pexists;
                let pv = $m::account_plan(account.given(), eng, parent && pengine.is_str(), pengine.s(),
                                          if parent { paccount.s() } else { "" }, fallback.s());
                let plan = pv.ints();
                if plan[0] == STOP { account.repr() } else {
                    let ids: Vec<&str> = plan[1..].iter().map(|&c| if c == CAND_PARENT { paccount.s() } else { fallback.s() }).collect();
                    let us: Vec<i64> = ids.iter().map(|id| *uses.get(*id).unwrap_or(&0)).collect();
                    let k = $m::pick_account(&ints_in(&us), login);
                    if k >= 0 { format!("S{}", dig(ids[k as usize])) } else { "A".into() }
                }
            }
            "U" => {
                // engine account login state lim found fengine blocked
                let (engine, account, login) = (val(w[1]), val(w[2]), w[3]);
                let has = account.is_str() && !account.s().is_empty();
                let r = $m::account_use(has, login == "1", flag(w[6]), val(w[7]).s(), engine.s(), flag(w[8]), flag(w[4]), flag(w[5]));
                USES[r as usize].to_string()
            }
            "W" => {
                let (engine, account) = (val(w[1]), val(w[2]));
                let (lu, au): (i64, i64) = (w[3].parse().unwrap(), w[4].parse().unwrap());
                let eng = if engine.is_str() { engine.s() } else { "codex" };
                let pass = $m::warn_account(account.is_str(), account.s());
                let seen = format!("{} {}", dig(eng), if pass { account.repr() } else { "A".into() });
                format!("{} {}", seen, if $m::limit_warning(if pass { au } else { lu }) { "Y" } else { "N" })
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
                let r = $m::precheck(title.kind(), title.s(), txt.kind(), txt.s(), tag.kind(), tag.s());
                match r {
                    PRE_OK => "O-".to_string(),
                    PRE_TITLE_BAD => format!("X{AK}createTitleInvalid"),
                    PRE_TEXT_BAD => format!("X{AK}createTextInvalid"),
                    PRE_NEED_TAGS => {
                        let (ids, names, shown) = (strs(w[5]), strs(w[6]), strs(w[7]));
                        let k = $m::pick_tag(tag.s(), flag(w[4]), &ids, &names, &shown);
                        let out = match k {
                            k if k >= 0 => format!("O{}", dig(&ids[k as usize])),
                            TAG_UNREADABLE => format!("X{AK}createTagUnreadable"),
                            TAG_AMBIGUOUS => format!("X{AK}createTagAmbiguous"),
                            _ => format!("X{AK}createTagMissing"),
                        };
                        format!("{out} r")
                    }
                    _ => format!("X{AK}createTagInvalid"),
                }
            }
            "C" => {
                let line = |v: &V, max: i64| if v.is_str() { text($m::card_line(v.s(), max)) } else { String::new() };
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
                    let path = if w[3] == "n" { String::new() } else { text($m::join_path(&strs(w[3]))) };
                    let exp = text($m::clip(val(w[4]).s(), 300));
                    let rec = text($m::clip(val(w[5]).s(), 80));
                    let key = if exp.is_empty() { "inputFieldNoExpect" } else { "inputField" };
                    format!("I {} {} {} h{} wireWork.request.{key}", dig(&path), dig(&exp), dig(&rec),
                            if $m::model_hint(&path) { 1 } else { 0 })
                } else {
                    match $m::value_problem(val(w[6]).given(), w[7].parse().unwrap(), w[8].parse().unwrap()) {
                        VALUE_NONE => "U".to_string(),
                        VALUE_WEB => "V web wireWork.web.bad".to_string(),
                        VALUE_FOLDER => "V projectPath wireWork.folder.bad".to_string(),
                        _ => "T".to_string(),
                    }
                }
            }
            "L" => {
                // created pp nf cf made fb iso
                let (pp, fb) = (val(w[2]), val(w[6]));
                let truthy = |v: &V| v.is_str() && !v.s().is_empty();
                match $m::place_work(flag(w[1]), flag(w[4]), flag(w[5]), truthy(&fb), flag(w[7]), flag(w[3]), truthy(&pp)) {
                    PLACE_PENDING => "P".to_string(),
                    PLACE_FOLDER => format!("F{}", dig(pp.s())),
                    _ => "-".to_string(),
                }
            }
            "F" => {
                // title tagid text res st: the host runs the plan; the runner's answer per call is res[i]
                let (title, tagid, txt, res, st) = (val(w[1]), val(w[2]), val(w[3]), w[4].as_bytes(), val(w[5]));
                let sv = $m::follow_steps(title.is_str(), tagid.given(), txt.is_str());
                let steps = sv.ints();
                let word = |s: i64| if s == STEP_TITLE { "title" } else if s == STEP_TAG { "tag" } else { "text" };
                let (mut did, mut calls) = (Vec::new(), Vec::new());
                let mut tail = None;
                let mut sent = "-".to_string();
                for (i, &s) in steps.iter().enumerate() {
                    calls.push(text($m::step_action(s)));
                    match res[i] {
                        b'o' => {
                            did.push(word(s));
                            if word(s) == "text" && st.is_str() { sent = format!("S{}", dig(st.s())); }
                        }
                        k => {
                            let unknown = k == b'u';
                            let not_run: Vec<&str> = steps[i + 1..].iter().map(|&x| word(x)).collect();
                            let key = if k == b'i' { "given".to_string() } else if $m::follow_failure(unknown) == FOLLOW_UNKNOWN {
                                format!("{AK}createFollowUnknown") } else { format!("{AK}createFollowFailed") };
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
// pick_account M 1,000,000 calls over 8 accounts; card_line L a 1 MiB text (max 300, and a whole copy with max 2^21).
fn rng(seed: u64) -> impl FnMut() -> u64 { let mut s = seed; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn time(name: &str, n: usize, rounds: usize, f: &dyn Fn() -> u64) {
    black_box(f());
    let mut times = Vec::new();
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let mut sum = 0;
    for _ in 0..rounds {
        let t = Instant::now();
        sum = black_box(f());
        times.push(t.elapsed().as_nanos());
    }
    let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
    let m = median(times);
    println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
        m as f64 / n as f64);
}

macro_rules! lanes {
    ($name:expr, $n:expr, $rounds:expr, |$m:ident| $body:expr) => {{
        { use hd as $m; time(&format!("{}_hand", $name), $n, $rounds, &|| $body); }
        { use sol as $m; time(&format!("{}_pruv", $name), $n, $rounds, &|| $body); }
    }};
}

fn perf(rounds: usize, cell: &str) {
    let mut next = rng(0x9E3779B97F4A7C15);
    match cell {
        "pick_tag" => {
            let n = 100_000;
            let ids: Vec<String> = (0..n).map(|k| format!("tag-{k:06}")).collect();
            let names: Vec<String> = (0..n).map(|k| if k % 3 == 0 { String::new() } else { format!(" Name {k} ") }).collect();
            let shown: Vec<String> = (0..n).map(|k| format!("Shown name {}", next() % 1_000_000)).collect();
            let tag = String::from("  Missing Tag Name ");
            lanes!("pick_tag", n, rounds, |m| {
                let p = m::precheck(0, "", 2, black_box("hello"), 2, black_box(&tag));
                (p + m::pick_tag(black_box(&tag), true, black_box(&ids), black_box(&names), black_box(&shown))) as u64
            });
        }
        "pick_account" => {
            let n = 1_000_000;
            let sets: Vec<Vec<i64>> = (0..64).map(|_| (0..8).map(|_| { let r = next() % 16; if r == 0 { 0 } else { 1 + (r % 3) as i64 } }).collect()).collect();
            macro_rules! acc_lane {
                ($m:ident, $lane:expr) => {{
                    let ys: Vec<_> = sets.iter().map(|s| ints_in(s)).collect();
                    time($lane, n, rounds, &|| (0..n).map(|i| ($m::pick_account(black_box(&ys[i % 64]), (i % 4) as i64) + 1) as u64).sum());
                }};
            }
            acc_lane!(hd, "pick_account_hand");
            acc_lane!(sol, "pick_account_pruv");
        }
        "card_line" => {
            let n = 1 << 20;
            let mut s = String::from("\u{3000} ");
            while s.len() < n - 8 {
                let r = next();
                s.push_str(match r % 5 { 0 => "word ", 1 => "é", 2 => "한", 3 => "😀", _ => "x" });
            }
            s.push_str(" \u{feff}");
            lanes!("card_line", n, rounds, |m| {
                let a = text(m::card_line(black_box(&s), 300)).len();
                let b = m::card_line(black_box(&s), 1 << 21).bytes().len();
                (a + b) as u64
            });
        }
        _ => panic!("bad cell {cell}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let mut out = String::new();
            for line in text.lines() {
                out.push_str(&case!(hd, line));
                out.push('\t');
                out.push_str(&case!(sol, line));
                out.push('\n');
            }
            print!("{out}");
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <cell>"),
    }
}
