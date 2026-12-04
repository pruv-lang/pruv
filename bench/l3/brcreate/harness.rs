#![allow(dead_code, unused_imports, unused_variables, unused_mut)]
// LMAP-EF harness: `cases <file>` prints `<hand>\t<pruv>` per case line in judge.mjs's output format; `perf <rounds>`
// times the smoke cells. The compiled Pruv root module is @SOL@, the String-map module @ANS@ (rs/rust only: built with
// `--cfg noans` on rs/llvm, LG16-L1, where C and K lines print `~`), the hand Rust @HAND@.
// The host below is the plumbing createBranchRequest keeps (store, git lookups, copies, names, wire keys); every
// decision goes through the lane's module, one copy of the host per lane (macro). Texts are `x` + UTF-8 hex, `N` null.
//   S whole status copied | E whole at | F whole sending kind input prompt | W engine cap present sites off
//   C status resolved has_ev sources cited web plan revise exec ids attachment_ids
//   K none items ids
//   B <39 fields in run.py host_line order>
#[path = "@SOL@"] mod sol;
#[cfg(not(noans))] #[path = "@ANS@"] mod ans;
#[path = "@HAND@"] mod hand;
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

// branch_title returns String on rs/rust and PruvOwned<u8> on rs/llvm
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
#[cfg(noans)]
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }

const STATUS: [&str; 7] = ["running", "waiting-approval", "stopping", "completed", "failed", "interrupted", "unknown"];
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

// input index -> (has text, has attachments, attachments) as judge.mjs's list
fn input_of(i: i64) -> (bool, bool, bool) {
    match i { 2 => (true, false, false), 3 => (false, true, true), 4 => (false, true, false), 5 => (true, true, false), _ => (false, false, false) }
}
fn mode_code(m: i64) -> i64 { if m == 0 { 0 } else if m == 1 { 1 } else { 2 } }

macro_rules! small {
    ($m:ident, $f:expr) => {{
        let f: &Vec<&str> = $f;
        match f[0] {
            "S" => $m::branch_start_refusal(b(f[1]), n(f[2]), $m::copied_turn(b(f[3]), false)).to_string(),
            "E" => $m::branch_copy_end(b(f[1]), n(f[2])).to_string(),
            "F" => {
                let (ht, ha, at) = input_of(n(f[4]));
                let code = $m::branch_fill_code(b(f[1]), b(f[2]), n(f[3]), ht, ha, at);
                let text = match code % 4 { 1 => "IN", 2 if b(f[5]) => "AT", _ => "-" };
                format!("{},{}", text, if code >= 4 { 1 } else { 0 })
            }
            _ => {
                let sites = if b(f[3]) { n(f[4]) } else { 0 };
                $m::web_refusal_kind($m::engine_or_codex(n(f[1])), n(f[2]), sites, b(f[3]) && b(f[5])).to_string()
            }
        }
    }};
}

// copiedTurnOf: $m the root module, $p the map module
macro_rules! copied {
    ($m:ident, $p:ident, $f:expr) => {{
        let f: &Vec<&str> = $f;
        let ids = pairs(f[10]);
        let att = pairs(f[11]);
        let st = $m::copied_status(n(f[1]), b(f[2]));
        let mut out = vec![if st == 7 { "s=unknown,NOW".to_string() } else {
            format!("s={}{}", STATUS[st as usize], if b(f[2]) { ",OLD" } else { "" }) }];
        if b(f[3]) {
            // sources: a truthy attachmentId the attachment map holds is remapped
            let srcs: Vec<Option<String>> = list(f[4]).iter().map(|x| opt(x)).collect();
            let keys: Vec<String> = srcs.iter().map(|x| x.clone().unwrap_or_default()).collect();
            let got = $p::remap_cites(&att, &keys);
            out.push("src=".to_string() + &srcs.iter().zip(got.iter()).map(|(s, g)| match s {
                None => "~".to_string(), Some(s) if s.is_empty() || g.is_empty() => s.clone(), Some(_) => g.clone() }).collect::<Vec<_>>().join(","));
            let cited: Vec<Option<String>> = list(f[5]).iter().map(|x| opt(x)).collect();
            let keys: Vec<String> = cited.iter().map(|x| x.clone().unwrap_or_default()).collect();
            let got = $p::remap_cites(&ids, &keys);
            out.push("cited=".to_string() + &cited.iter().zip(got.iter()).filter_map(|(s, g)| match s {
                None => Some("~".to_string()), Some(_) if g.is_empty() => None, Some(_) => Some(g.clone()) }).collect::<Vec<_>>().join(","));
            if f[6] != "_" {
                let web: Vec<Option<String>> = list(f[6]).iter().map(|x| opt(x)).collect();
                let keys: Vec<String> = web.iter().map(|x| x.clone().unwrap_or_default()).collect();
                let got = $p::remap_cites(&ids, &keys);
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
                Some(s) => { let g = $p::remap_cites(&ids, &vec![s]); if g[0].is_empty() { "-".to_string() } else { g[0].clone() } }
            }
        };
        out.push(format!("plan={} revise={} exec={}", one(f[7]), one(f[8]), one(f[9])));
        out.join(" ")
    }};
}

macro_rules! compactions {
    ($p:ident, $f:expr) => {{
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
                let code = $p::compaction_keep_code(&ids, b(x[0]), b(x[1]), b(x[2]), summary.is_some(),
                                                    summary.as_deref().unwrap_or(""), &after, &covers);
                if code == 0 { continue; }
                let g = $p::remap_cites(&ids, &vec![after.clone(), covers.clone()]);
                // code 1: the `...rest` spread keeps the source coversTurnId as it was (README A-1, kept as Lair)
                let kept = if code == 2 { g[1].clone() } else { covers_in.unwrap_or_else(|| "-".to_string()) };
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
        let sites = if b(f[5]) { n(f[6]) } else { 0 };
        let off = b(f[5]) && b(f[7]);
        let (assistant, worktree) = (b(f[8]), b(f[9]));
        let turn_atts: Vec<i64> = list(f[10]).iter().map(|x| n(x)).collect();
        let at = n(f[11]);
        let (status, copied, exec_mode) = (n(f[12]), b(f[13]), n(f[14]));
        let prompt = opt(f[15]);
        let (kind, whole, op) = (n(f[16]), b(f[17]), n(f[18]));
        let (req_engine, req_model, req_effort) = (n(f[19]), n(f[20]), n(f[21]));
        let input = n(f[22]);
        let itext = un(f[23]);
        let (sending, allow, check) = (b(f[24]), b(f[25]), b(f[26]));
        let rmode = n(f[27]);
        let rtext = un(f[28]);
        let (keep, delivery, missing, refuse, cap) = (n(f[29]), b(f[30]), n(f[31]), n(f[32]), n(f[33]));
        let (found, top, commit, ws) = (b(f[34]), b(f[35]), b(f[36]), b(f[37]));
        let copies: Vec<i64> = list(f[38]).iter().map(|x| n(x)).collect();
        let record: Vec<String> = list(f[39]).iter().map(|x| un(x)).collect();
        let total: i64 = turn_atts.iter().map(|&x| x.max(0)).sum();
        let compare = kind == 3;
        let engine = $m::pick_engine(compare, req_engine, src_engine);
        let asked = if exec_mode != 0 { exec_mode } else { src_mode };
        let refused_mode = |m: i64| refuse & (1 << m) != 0;
        let code = $m::branch_refusal_code(whole, status, copied, op == 2, kind, req_engine, src_engine, assistant,
            mode_code(asked), refused_mode(asked), cap, sites, off, sending, mode_code(rmode), refused_mode(rmode),
            found, top, commit, ws);
        let keys = ["", "branchFromCopied", "branchTurnRunning", "branchRestoreOpMissing", "engineUnknown", "", "webSitesUnsupported.acp",
            "webSitesUnsupported", "", "compareRunUnavailable", "compareRunNotGit", "compareRunCommitGone", "wireWork.workspace.noneChosen"];
        if code == 5 {
            format!("R:mode:{}", MODES[asked as usize])
        } else if code == 8 {
            format!("R:mode:{}", MODES[rmode as usize])
        } else if code != 0 {
            format!("R:{}", keys[code as usize])
        } else {
            let same = $m::same_engine(engine, src_engine);
            let req_model_s = ["m1", "m2", ""][req_model.max(0) as usize];
            let ek = $m::keep_effort_code(compare, req_effort == 1, same, req_model >= 0, req_model_s, "m1", src_effort);
            let (k, e) = if !compare { ("-", if ek == 2 { "low" } else { "-" }) } else {
                match ek { 1 => ("high", "high"), 2 => if src_effort { ("low", "low") } else { ("U", "-") }, _ => ("N", "-") } };
            let end = $m::branch_copy_end(whole, at);
            let (ht, ha, att) = input_of(input);
            let fill = $m::branch_fill_code(whole, sending, kind, ht, ha, att);
            let held: i64 = turn_atts[..end as usize].iter().map(|&x| x.max(0)).sum();
            let mine = if sending { keep } else if fill >= 4 { turn_atts[at as usize].max(0) } else { 0 };
            let wanted = held + mine;
            let fill_text: Option<String> = match fill % 4 { 1 => Some(itext.clone()), 2 => prompt.clone(), _ => None };
            if wanted > 0 && !ws {
                "R:wireWork.workspace.noneChosen".to_string()
            } else {
                let cp: Vec<i64> = copies[..wanted as usize].to_vec();
                let refused = $m::attach_refused(wanted, held, sending, &cp);
                let refused = refused.as_slice();
                let stop = if sending { $m::stop_code(refused.len() as i64, missing, allow, check) } else { 0 };
                let first: i64 = (0..mine).filter(|j| cp[(held + j) as usize] != 0).count() as i64;
                if stop == 1 {
                    format!("R:branchAttachCopyFailed:{}", refused.iter().map(|&i| format!("'a{}'(no)", total + i - held))
                        .collect::<Vec<_>>().join(", "))
                } else if stop == 2 {
                    format!("R:missing:{}", missing + 1)
                } else if stop == 3 {
                    "CHECK".to_string()
                } else if sending && $m::branch_input_gone(&rtext, first, delivery) {
                    "R:branchInputGone".to_string()
                } else {
                    let t = $m::branch_title(&title, assistant);
                    // start is set only by an execute repro in a compare outside the settings assistant (the refusal chain passed)
                    let start = compare && sending && !assistant && rmode == 1;
                    let w = if worktree && !start {
                        $m::merge_session_ids(&record, "u1").join(",")
                    } else { "-".to_string() };
                    let d = match &fill_text { Some(s) => { let e = $m::draft_end(s); if e < 0 { "-".to_string() } else { hex(&s.as_bytes()[..e as usize]) } } None => "-".to_string() };
                    let m_ = if sending && missing > 0 { $m::missing_kept(missing).to_string() } else { "-".to_string() };
                    format!("OK t={} k={} e={} a={} m={} w={} d={} f={} n={}", hex(t.bytes()), k, e, if same { "acc" } else { "-" }, m_, w, d,
                        if sending { first.to_string() } else { "-".to_string() }, end)
                }
            }
        }
    }};
}

#[cfg(not(noans))]
fn maps_case(f: &Vec<&str>) -> String {
    if f[0] == "C" { format!("{}\t{}", copied!(hand, hand, f), copied!(sol, ans, f)) }
    else { format!("{}\t{}", compactions!(hand, f), compactions!(ans, f)) }
}
#[cfg(noans)]
fn maps_case(_f: &Vec<&str>) -> String { "~\t~".to_string() }

fn case(line: &str) -> String {
    let f: Vec<&str> = line.split(' ').collect();
    match f[0] {
        "C" | "K" => maps_case(&f),
        "B" => format!("{}\t{}", branch!(hand, &f), branch!(sol, &f)),
        _ => format!("{}\t{}", small!(hand, &f), small!(sol, &f)),
    }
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

fn lane(name: &'static str, n: usize, f: Box<dyn Fn() -> u64>) -> (&'static str, usize, Box<dyn Fn() -> u64>) { (name, n, f) }

fn perf(rounds: usize) {
    let codes: Vec<[i64; 8]> = (0..100_000).map(|i: i64| [i % 7, i % 13 - 1, (i / 7) % 12 - 1, i % 4, (i / 3) % 3 - 1, (i / 5) % 3, i % 2, (i / 11) % 2]).collect();
    let tm = titles(1_000, 200);
    let tl = titles(100_000, 200);
    let ids: Vec<String> = (0..50).map(|i| format!("session-{}", i % 40)).collect();
    let cites: Vec<String> = (0..20).map(|i| format!("turn-{i}")).collect();
    let map: HashMap<String, String> = (0..20).filter(|i| i % 3 != 0).map(|i| (format!("turn-{i}"), format!("copy-{i}"))).collect();
    let (cd, tmr, tlr, idr): (&'static Vec<[i64; 8]>, &'static Vec<String>, &'static Vec<String>, &'static Vec<String>) =
        (Box::leak(Box::new(codes)), Box::leak(Box::new(tm)), Box::leak(Box::new(tl)), Box::leak(Box::new(ids)));
    macro_rules! refusal { ($m:ident) => { Box::new(move || black_box(cd).iter().map(|c| $m::branch_refusal_code(c[6] == 1, c[0], c[7] == 1, false, c[3], c[2],
        c[1], false, c[5], c[6] == 0, c[4], c[5], false, c[7] == 1, c[3] % 3, false, true, true, c[6] == 1, true) as u64).sum()) } }
    macro_rules! title { ($m:ident, $t:expr) => { Box::new(move || black_box($t).iter().map(|t| $m::branch_title(t, false).bytes().len() as u64).sum()) } }
    macro_rules! merge { ($m:ident) => { Box::new(move || (0..10_000).map(|i| $m::merge_session_ids(black_box(idr), if i % 2 == 0 { "session-3" } else { "new" }).len() as u64).sum()) } }
    let mut lanes = vec![
        lane("branch_refusal_code_L_hand", 100_000, refusal!(hand)), lane("branch_refusal_code_L_pruv", 100_000, refusal!(sol)),
        lane("branch_title_M_hand", 1_000, title!(hand, tmr)), lane("branch_title_M_pruv", 1_000, title!(sol, tmr)),
        lane("branch_title_L_hand", 100_000, title!(hand, tlr)), lane("branch_title_L_pruv", 100_000, title!(sol, tlr)),
        lane("merge_session_ids_L_hand", 10_000, merge!(hand)), lane("merge_session_ids_L_pruv", 10_000, merge!(sol)),
    ];
    #[cfg(not(noans))]
    {
        let (mp, ct) = (Box::leak(Box::new(map)), Box::leak(Box::new(cites)));
        let (mp, ct): (&'static HashMap<String, String>, &'static Vec<String>) = (mp, ct);
        lanes.push(lane("remap_cites_L_hand", 10_000, Box::new(move || (0..10_000).map(|_| hand::remap_cites(black_box(mp), black_box(ct)).len() as u64).sum())));
        lanes.push(lane("remap_cites_L_pruv", 10_000, Box::new(move || (0..10_000).map(|_| ans::remap_cites(black_box(mp), black_box(ct)).len() as u64).sum())));
    }
    // rounds interleave the lanes so no lane keeps a fixed position after another lane's large free
    for (_, _, f) in lanes.iter() { black_box(f()); }
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); lanes.len()];
    let mut allocs = vec![0u64; lanes.len()];
    let mut checks = vec![0u64; lanes.len()];
    for r in 0..rounds {
        for k in 0..lanes.len() {
            let x = (k + r) % lanes.len();
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            checks[x] = black_box((lanes[x].2)());
            times[x].push(t.elapsed().as_nanos());
            allocs[x] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for (x, (name, n, _)) in lanes.iter().enumerate() {
        let m = median(times[x].clone());
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"allocs_per_round\":{},\"check\":{}}}", allocs[x] / rounds as u64, checks[x]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
