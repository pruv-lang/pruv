#![allow(dead_code, unused_imports, unused_variables, unused_mut)]
// LMAP-EF harness (re-shaped by LMAP-AAR): `cases <file>` prints `<hand>\t<pruv>` per case line in judge.mjs's output
// format; `perf <rounds>` times the smoke cells; `mem <lane>` runs one lane once and prints its allocations and peak
// heap. One file for rs/rust and rs/llvm: the compiled Pruv module is @SOL@, the hand Rust @HAND@.
// The host below is the plumbing createBranchRequest keeps (store, git lookups, copies, names, wire keys); every
// decision goes through the lane's module, one copy of the host per lane (macro). Case-line codes become the enums and
// records here only. Texts are `x` + UTF-8 hex, `N` null.
//   S whole status copied | E whole at | F whole sending kind input prompt | W engine cap present sites off
//   X engine cap present sites off (createWebOf)
//   C status resolved has_ev sources cited web plan revise exec ids attachment_ids
//   K none items ids
//   B <39 fields in run.py host_line order>
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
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
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

// branch_title returns String on rs/rust and PruvText on rs/llvm
trait Bytes { fn text_bytes(&self) -> Vec<u8>; }
impl Bytes for String { fn text_bytes(&self) -> Vec<u8> { self.as_bytes().to_vec() } }
@OUTIMPL@

const MODES: [&str; 4] = ["undefined", "execute", "plan", "research"];

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn opt(h: &str) -> Option<String> {
    if h == "N" || h == "U" { return None; }
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    Some(String::from_utf8(b).unwrap())
}
fn un(h: &str) -> String { opt(h).unwrap() }
fn list(s: &str) -> Vec<&str> { if s == "-" { Vec::new() } else { s.split(',').collect() } }
fn pairs(s: &str) -> HashMap<String, String> {
    list(s).iter().map(|p| { let (k, v) = p.split_once(':').unwrap(); (un(k), un(v)) }).collect()
}
fn b(s: &str) -> bool { s == "1" }
fn n(s: &str) -> i64 { s.parse().unwrap() }
fn u(s: &str) -> usize { s.parse().unwrap() }
// control characters in an output line (judge.mjs `esc`)
fn esc(s: String) -> String {
    s.chars().map(|c| if (c as u32) < 32 { format!("<{:02x}>", c as u32) } else { c.to_string() }).collect()
}

// input index -> (has text, has attachments, attachments) as judge.mjs's list
fn input_of(i: i64) -> (bool, bool, bool) {
    match i { 2 => (true, false, false), 3 => (false, true, true), 4 => (false, true, false), 5 => (true, true, false), _ => (false, false, false) }
}

// case codes -> the lane's enums
macro_rules! engine {
    ($m:ident, $c:expr) => {{
        use $m::Engine as E;
        const ALL: [fn() -> $m::Engine; 10] = [|| E::Codex, || E::Claude, || E::Agy, || E::Grok, || E::Opencode,
            || E::Kiro, || E::Qwen, || E::Gemini, || E::Copilot, || E::Cursor];
        match $c {
            -1 => None,
            10 => Some($m::EngineName::Unknown),
            11 => Some($m::EngineName::Empty),
            k => Some($m::EngineName::Known(ALL[k as usize]())),
        }
    }};
}
macro_rules! status {
    ($m:ident, $c:expr) => {{
        use $m::TurnStatus as T;
        match $c { 0 => T::Running, 1 => T::WaitingApproval, 2 => T::Stopping, 3 => T::Completed, 4 => T::Failed,
            5 => T::Interrupted, _ => T::Unknown }
    }};
}
macro_rules! kind {
    ($m:ident, $c:expr) => {{
        use $m::BranchKind as K;
        match $c { 0 => K::Rewind, 1 => K::Edit, 2 => K::Regenerate, _ => K::Compare }
    }};
}
macro_rules! mode {
    ($m:ident, $c:expr) => {
        match $c { 0 => None, 1 => Some($m::AskedMode::Execute), _ => Some($m::AskedMode::Other) }
    };
}

macro_rules! small {
    ($m:ident, $f:expr) => {{
        let f: &Vec<&str> = $f;
        match f[0] {
            "S" => match $m::branch_start_refusal(b(f[1]), status!($m, n(f[2])), $m::copied_turn(b(f[3]), false)) {
                None => "0", Some($m::StartRefusal::Copied) => "1", Some($m::StartRefusal::Running) => "2" }.to_string(),
            "E" => $m::branch_copy_end(b(f[1]), u(f[2])).to_string(),
            "F" => {
                let (ht, ha, at) = input_of(n(f[4]));
                let fill = $m::branch_fill(b(f[1]), b(f[2]), kind!($m, n(f[3])), ht, ha, at);
                let text = match fill.source { $m::FillSource::Input => "IN",
                    $m::FillSource::AtPrompt if b(f[5]) => "AT", _ => "-" };
                format!("{},{}", text, if fill.attachments { 1 } else { 0 })
            }
            "W" => {
                let web = $m::WebPolicy { off: b(f[3]) && b(f[5]), sites: if b(f[3]) { u(f[4]) } else { 0 } };
                let e = $m::engine_for_web($m::engine_or_codex(engine!($m, n(f[1]))));
                match $m::web_refusal_kind(e, n(f[2]) == 1, web) {
                    None => "0", Some($m::WebRefusal::Acp) => "1", Some($m::WebRefusal::Engine) => "2" }.to_string()
            }
            _ => {
                let web = if b(f[3]) { Some($m::WebPolicy { off: b(f[5]), sites: u(f[4]) }) } else { None };
                match $m::create_web(web, engine!($m, n(f[1])), n(f[2]) == 1) {
                    $m::CreateWeb::Absent => "-", $m::CreateWeb::Keep => "K",
                    $m::CreateWeb::Refused($m::WebRefusal::Acp) => "R:acp",
                    $m::CreateWeb::Refused($m::WebRefusal::Engine) => "R:engine" }.to_string()
            }
        }
    }};
}

// copiedTurnOf
macro_rules! copied {
    ($m:ident, $f:expr) => {{
        let f: &Vec<&str> = $f;
        let ids = pairs(f[10]);
        let att = pairs(f[11]);
        let old = if b(f[2]) { ",OLD" } else { "" };
        let mut out = vec![match $m::copied_status(status!($m, n(f[1])), b(f[2])) {
            $m::CopiedStatus::Completed => format!("s=completed{old}"),
            $m::CopiedStatus::Failed => format!("s=failed{old}"),
            $m::CopiedStatus::Interrupted => format!("s=interrupted{old}"),
            $m::CopiedStatus::Unknown => format!("s=unknown{old}"),
            $m::CopiedStatus::UnknownNow => "s=unknown,NOW".to_string(),
        }];
        if b(f[3]) {
            // sources: a truthy attachmentId the attachment map holds is remapped
            let srcs: Vec<Option<String>> = list(f[4]).iter().map(|x| opt(x)).collect();
            let keys: Vec<String> = srcs.iter().map(|x| x.clone().unwrap_or_default()).collect();
            let got = $m::remap_cites(&att, &keys);
            out.push("src=".to_string() + &srcs.iter().zip(got.iter()).map(|(s, g)| match s {
                None => "~".to_string(), Some(s) if s.is_empty() || g.is_empty() => s.clone(), Some(_) => g.clone() }).collect::<Vec<_>>().join(","));
            let cited: Vec<Option<String>> = list(f[5]).iter().map(|x| opt(x)).collect();
            let keys: Vec<String> = cited.iter().map(|x| x.clone().unwrap_or_default()).collect();
            let got = $m::remap_cites(&ids, &keys);
            out.push("cited=".to_string() + &cited.iter().zip(got.iter()).filter_map(|(s, g)| match s {
                None => Some("~".to_string()), Some(_) if g.is_empty() => None, Some(_) => Some(g.clone()) }).collect::<Vec<_>>().join(","));
            if f[6] != "_" {
                let web: Vec<Option<String>> = list(f[6]).iter().map(|x| opt(x)).collect();
                let keys: Vec<String> = web.iter().map(|x| x.clone().unwrap_or_default()).collect();
                let got = $m::remap_cites(&ids, &keys);
                out.push("web=".to_string() + &web.iter().zip(got.iter()).enumerate().map(|(i, (s, g))| match s {
                    None => format!("u{i}"), Some(_) if g.is_empty() => format!("u{i}?unknown"), Some(_) => format!("u{i}>{g}") })
                    .collect::<Vec<_>>().join(","));
            }
        }
        // planOf / reviseOf / plan.executionTurnId: a truthy id is remapped or deleted
        let one = |x: &str| -> String {
            match opt(x) {
                None => "-".to_string(),
                Some(s) if s.is_empty() => s,
                Some(s) => { let g = $m::remap_cites(&ids, &vec![s]); if g[0].is_empty() { "-".to_string() } else { g[0].clone() } }
            }
        };
        out.push(format!("plan={} revise={} exec={}", one(f[7]), one(f[8]), one(f[9])));
        out.join(" ")
    }};
}

macro_rules! compactions {
    ($m:ident, $f:expr) => {{
        let f: &Vec<&str> = $f;
        let ids = pairs(f[3]);
        let mut out: Vec<String> = Vec::new();
        if !b(f[1]) && f[2] != "-" {
            for item in f[2].split(';') {
                let x: Vec<&str> = item.split(',').collect();
                let summary = opt(x[3]);
                let after = opt(x[4]).unwrap_or_default();
                let covers_in = opt(x[5]);
                let covers = covers_in.clone().unwrap_or_default();
                let keep = match $m::compaction_keep(&ids, b(x[0]), b(x[1]), b(x[2]), summary.is_some(),
                                                    summary.as_deref().unwrap_or(""), &after, &covers) {
                    $m::CompactionKeep::Drop => continue,
                    $m::CompactionKeep::Keep => false,
                    $m::CompactionKeep::KeepCovers => true,
                };
                let g = $m::remap_cites(&ids, &vec![after.clone(), covers.clone()]);
                // Keep: the `...rest` spread keeps the source coversTurnId as it was (README A-1, kept as Lair)
                let kept = if keep { g[1].clone() } else { covers_in.unwrap_or_else(|| "-".to_string()) };
                out.push(format!("{}>{}", g[0], kept));
            }
        }
        if out.is_empty() { "_".to_string() } else { out.join(" ") }
    }};
}

// createBranchRequest: the host emulation of judge.mjs's fake deps
macro_rules! branch {
    ($m:ident, $f:expr) => {{
        let f: &Vec<&str> = $f;
        let title = un(f[1]);
        let (src_engine, src_effort, src_mode) = (n(f[2]), b(f[3]), n(f[4]));
        let web = $m::WebPolicy { off: b(f[5]) && b(f[7]), sites: if b(f[5]) { u(f[6]) } else { 0 } };
        let (assistant, worktree) = (b(f[8]), b(f[9]));
        let turn_atts: Vec<usize> = list(f[10]).iter().map(|x| n(x).max(0) as usize).collect();
        let at = u(f[11]);
        let (status, copied, exec_mode) = (n(f[12]), b(f[13]), n(f[14]));
        let prompt = opt(f[15]);
        let (kind, whole, op) = (n(f[16]), b(f[17]), n(f[18]));
        let (req_engine, req_model, req_effort) = (n(f[19]), n(f[20]), n(f[21]));
        let input = n(f[22]);
        let itext = un(f[23]);
        let (sending, allow, check) = (b(f[24]), b(f[25]), b(f[26]));
        let rmode = n(f[27]);
        let rtext = un(f[28]);
        let (keep, delivery, missing, refuse, cap) = (u(f[29]), b(f[30]), u(f[31]), n(f[32]), n(f[33]));
        let (found, top, commit, ws) = (b(f[34]), b(f[35]), b(f[36]), b(f[37]));
        let copies: Vec<bool> = list(f[38]).iter().map(|x| b(x)).collect();
        let record: Vec<String> = list(f[39]).iter().map(|x| un(x)).collect();
        let total: usize = turn_atts.iter().sum();
        let compare = kind == 3;
        let src = engine!($m, src_engine);
        let engine = $m::pick_engine(compare, engine!($m, req_engine), src);
        let asked = if exec_mode != 0 { exec_mode } else { src_mode };
        let refused_mode = |m: i64| refuse & (1 << m) != 0;
        let ask = $m::BranchAsk { whole, status: status!($m, status), copied, op_bad: op == 2, kind: kind!($m, kind),
            req_engine: engine!($m, req_engine), src_engine: src, assistant, asked_mode: mode!($m, asked),
            asked_refused: refused_mode(asked), sites_cap: cap == 1, web, repro: sending };
        let run = $m::CompareRun { repro_mode: mode!($m, rmode), repro_refused: refused_mode(rmode), found, top, commit,
            workspace: ws };
        use $m::BranchRefusal as R;
        let refusal = $m::branch_refusal(ask, run).map(|r| match r {
            R::Copied => "R:branchFromCopied".to_string(),
            R::Running => "R:branchTurnRunning".to_string(),
            R::RestoreOp => "R:branchRestoreOpMissing".to_string(),
            R::EngineUnknown => "R:engineUnknown".to_string(),
            R::AskedMode => format!("R:mode:{}", MODES[asked as usize]),
            R::WebAcp => "R:webSitesUnsupported.acp".to_string(),
            R::WebEngine => "R:webSitesUnsupported".to_string(),
            R::ReproMode => format!("R:mode:{}", MODES[rmode as usize]),
            R::CompareRunUnavailable => "R:compareRunUnavailable".to_string(),
            R::CompareRunNotGit => "R:compareRunNotGit".to_string(),
            R::CompareRunCommitGone => "R:compareRunCommitGone".to_string(),
            R::NoWorkspace => "R:wireWork.workspace.noneChosen".to_string(),
        });
        if let Some(text) = refusal {
            text
        } else {
            let same = $m::same_engine(engine, src);
            let req_model_s = ["m1", "m2", ""][req_model.max(0) as usize];
            let ek = $m::keep_effort(compare, req_effort == 1, same, req_model >= 0, req_model_s, "m1", src_effort);
            use $m::KeepEffort as Eff;
            let (k, e) = if !compare { ("-", match ek { Eff::Source => "low", _ => "-" }) } else {
                match ek { Eff::Request => ("high", "high"), Eff::Source => if src_effort { ("low", "low") } else { ("U", "-") }, Eff::Null => ("N", "-") } };
            let end = $m::branch_copy_end(whole, at);
            let (ht, ha, att) = input_of(input);
            let fill = $m::branch_fill(whole, sending, kind!($m, kind), ht, ha, att);
            let held: usize = turn_atts[..end].iter().sum();
            let mine = if sending { keep } else if fill.attachments { turn_atts[at] } else { 0 };
            let wanted = held + mine;
            let fill_text: Option<String> = match fill.source { $m::FillSource::Input => Some(itext.clone()),
                $m::FillSource::AtPrompt => prompt.clone(), $m::FillSource::None => None };
            if wanted > 0 && !ws {
                "R:wireWork.workspace.noneChosen".to_string()
            } else {
                let cp: Vec<bool> = copies[..wanted].to_vec();
                let refused = $m::attach_refused(held, sending, &cp);
                let refused: &[usize] = refused.as_slice();
                let stop = if sending { $m::stop(refused.len(), missing, allow, check) } else { None };
                let first = (0..mine).filter(|j| cp[held + j]).count();
                match stop {
                    Some($m::Stop::Refused) => format!("R:branchAttachCopyFailed:{}", refused.iter()
                        .map(|&i| format!("'a{}'(no)", total + i - held)).collect::<Vec<_>>().join(", ")),
                    Some($m::Stop::Missing) => format!("R:missing:{}", missing + 1),
                    Some($m::Stop::Check) => "CHECK".to_string(),
                    None => if sending && $m::branch_input_gone(&rtext, first, delivery) {
                        "R:branchInputGone".to_string()
                    } else {
                        let t = $m::branch_title(&title, assistant);
                        // start is set only by an execute repro in a compare outside the settings assistant (the refusal chain passed)
                        let start = compare && sending && !assistant && rmode == 1;
                        let w = if worktree && !start {
                            $m::merge_session_ids(&record, "u1").join(",")
                        } else { "-".to_string() };
                        let d = match &fill_text { Some(s) => match $m::draft_end(s) { None => "-".to_string(), Some(e) => hex(&s.as_bytes()[..e]) } None => "-".to_string() };
                        let m_ = if sending && missing > 0 { $m::missing_kept(missing).to_string() } else { "-".to_string() };
                        format!("OK t={} k={} e={} a={} m={} w={} d={} f={} n={}", hex(&t.text_bytes()), k, e, if same { "acc" } else { "-" }, m_, w, d,
                            if sending { first.to_string() } else { "-".to_string() }, end)
                    }
                }
            }
        }
    }};
}

fn case(line: &str) -> String {
    let f: Vec<&str> = line.split(' ').collect();
    let (h, s) = match f[0] {
        "C" => (copied!(hand, &f), copied!(sol, &f)),
        "K" => (compactions!(hand, &f), compactions!(sol, &f)),
        "B" => (branch!(hand, &f), branch!(sol, &f)),
        _ => (small!(hand, &f), small!(sol, &f)),
    };
    format!("{}\t{}", esc(h), esc(s))
}

// ---------------------------------------------------------------- perf (smoke)
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn titles(count: usize, max: usize) -> Vec<String> {
    let chars = ['a', '갈', '😀', '·', ' '];
    (0..count).map(|i| {
        let len = (i * 37) % (max + 1);
        let mut s: String = (0..len).map(|k| chars[(i + k) % chars.len()]).collect();
        if i % 3 == 0 { s.push_str(" · 갈래"); }
        s
    }).collect()
}

type Lane = (&'static str, usize, Box<dyn Fn() -> u64>);

fn lanes() -> Vec<Lane> {
    let codes: &'static Vec<[i64; 8]> = Box::leak(Box::new((0..100_000).map(|i: i64|
        [i % 7, i % 13 - 1, (i / 7) % 12 - 1, i % 4, (i / 3) % 3 - 1, (i / 5) % 3, i % 2, (i / 11) % 2]).collect()));
    let tm: &'static Vec<String> = Box::leak(Box::new(titles(1_000, 200)));
    let tl: &'static Vec<String> = Box::leak(Box::new(titles(100_000, 200)));
    let ids: &'static Vec<String> = Box::leak(Box::new((0..50).map(|i| format!("session-{}", i % 40)).collect()));
    let cites: &'static Vec<String> = Box::leak(Box::new((0..20).map(|i| format!("turn-{i}")).collect()));
    let map: &'static HashMap<String, String> = Box::leak(Box::new(
        (0..20).filter(|i| i % 3 != 0).map(|i| (format!("turn-{i}"), format!("copy-{i}"))).collect()));
    // the arguments are built outside the timed region, in each lane's own types
    macro_rules! refusal { ($m:ident) => {{
        let args: &'static Vec<($m::BranchAsk, $m::CompareRun)> = Box::leak(Box::new(codes.iter().map(|c| (
            $m::BranchAsk { whole: c[6] == 1, status: status!($m, c[0]), copied: c[7] == 1, op_bad: false,
                kind: kind!($m, c[3]), req_engine: engine!($m, c[2]), src_engine: engine!($m, c[1]), assistant: false,
                asked_mode: mode!($m, c[5]), asked_refused: c[6] == 0, sites_cap: c[4] == 1,
                web: $m::WebPolicy { off: false, sites: c[5] as usize }, repro: c[7] == 1 },
            $m::CompareRun { repro_mode: mode!($m, c[3] % 3), repro_refused: false, found: true, top: true,
                commit: c[6] == 1, workspace: true })).collect()));
        Box::new(move || black_box(args).iter().map(|(a, r)| {
            match $m::branch_refusal(*black_box(a), *black_box(r)) { None => 0u64, Some(x) => 1 + x as u64 } }).sum())
    }} }
    macro_rules! web { ($m:ident) => {{
        let args: &'static Vec<(Option<$m::WebPolicy>, Option<$m::EngineName>, bool)> = Box::leak(Box::new(codes.iter().map(|c| (
            if c[0] == 0 { None } else { Some($m::WebPolicy { off: c[7] == 1, sites: c[5] as usize }) },
            engine!($m, c[1]), c[4] == 1)).collect()));
        Box::new(move || black_box(args).iter().map(|&(w, e, cap)| {
            match $m::create_web(w, e, cap) { $m::CreateWeb::Absent => 0u64, $m::CreateWeb::Keep => 1,
                $m::CreateWeb::Refused($m::WebRefusal::Acp) => 2, $m::CreateWeb::Refused($m::WebRefusal::Engine) => 3 } }).sum())
    }} }
    macro_rules! title { ($m:ident, $t:expr) => { Box::new(move || black_box($t).iter().map(|t| title_len!($m, t)).sum()) } }
    macro_rules! title_len { ($m:ident, $t:expr) => {{ let s = $m::branch_title($t, false); s.len() as u64 }} }
    macro_rules! merge { ($m:ident) => { Box::new(move || (0..10_000).map(|i| $m::merge_session_ids(black_box(ids), if i % 2 == 0 { "session-3" } else { "new" }).len() as u64).sum()) } }
    macro_rules! remap { ($m:ident) => { Box::new(move || (0..10_000).map(|_| $m::remap_cites(black_box(map), black_box(cites)).len() as u64).sum()) } }
    vec![
        ("branch_refusal_L_hand", 100_000, refusal!(hand)), ("branch_refusal_L_pruv", 100_000, refusal!(sol)),
        ("create_web_L_hand", 100_000, web!(hand)), ("create_web_L_pruv", 100_000, web!(sol)),
        ("branch_title_M_hand", 1_000, title!(hand, tm)), ("branch_title_M_pruv", 1_000, title!(sol, tm)),
        ("branch_title_L_hand", 100_000, title!(hand, tl)), ("branch_title_L_pruv", 100_000, title!(sol, tl)),
        ("merge_session_ids_L_hand", 10_000, merge!(hand)), ("merge_session_ids_L_pruv", 10_000, merge!(sol)),
        ("remap_cites_L_hand", 10_000, remap!(hand)), ("remap_cites_L_pruv", 10_000, remap!(sol)),
    ]
}

fn perf(rounds: usize) {
    let lanes = lanes();
    // rounds interleave the lanes so no lane keeps a fixed position after another lane's large free
    for (_, _, f) in lanes.iter() { black_box(f()); }
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); lanes.len()];
    let mut checks = vec![0u64; lanes.len()];
    for r in 0..rounds {
        for k in 0..lanes.len() {
            let x = (k + r) % lanes.len();
            let t = Instant::now();
            checks[x] = black_box((lanes[x].2)());
            times[x].push(t.elapsed().as_nanos());
        }
    }
    for (x, (name, n, _)) in lanes.iter().enumerate() {
        let m = median(times[x].clone());
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"check\":{}}}", checks[x]);
    }
}

// one run of one lane: allocations, and the peak heap above what was live before the run
fn mem(name: &str) {
    let lanes = lanes();
    let (_, _, f) = lanes.iter().find(|l| l.0 == name).unwrap();
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let l0 = LIVE.load(Ordering::Relaxed);
    PEAK.store(l0, Ordering::Relaxed);
    black_box(f());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - l0);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap()),
        "mem" => mem(&args[2]),
        _ => panic!("usage: cases <file> | perf <rounds> | mem <lane>"),
    }
}
