#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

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

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> i64 { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> { word(p).strip_prefix('x').map(unhex) }
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn hexlist(v: &[String]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|t| hex(t)).collect::<Vec<_>>().join(",") } }
fn opt_hex(o: &Option<String>) -> String { o.as_ref().map_or("-".to_string(), |t| hex(t)) }

// One uniform surface over hand Rust and the two Pruv back ends, in native types. `p_*` are the perf forms: the work and a
// checksum, with no conversion to native types (which would be counted as the lane's own allocations).
trait Lane {
    fn parse(v: &str) -> (bool, Vec<String>);
    fn env(n: &str, v: &str) -> Option<String>;
    fn path(p: &str) -> String;
    fn render(words: &[String], dir: &str, path: &str) -> Option<String>;
    fn unit(text: &str) -> (bool, Option<String>, bool, Vec<String>);
    fn linger(code: i64, out: &str) -> u8;
    fn restarts(s: &str) -> Option<i64>;
    fn trimmed(s: &str) -> String;
    fn linger_cmd(user: &str) -> String;
    fn steps(info: bool, installed: bool, cur: &Option<String>, running: &str, sup: bool, present: bool, pointed: &Option<String>, enabled: &str, linger: u8, dir: &str) -> Vec<(u8, u8, u8)>;
    fn plan(root: bool, replace: bool, no_start: bool, installed: bool, sup: bool, live_running: bool, live_service: &Option<String>, present: bool, same: bool, active: &str) -> (u8, bool, bool);
    fn install_steps(stop_old: bool, stop: i64, reload: i64, enable: i64) -> u8;
    fn confirm(running: bool, pid: Option<i64>, main: Option<i64>) -> bool;
    fn uninstall(sup: bool, present: bool, disable: i64, reload: i64) -> u8;
    fn sub(print: bool, sub: &Option<String>) -> u8;
    fn p_parse(v: &str) -> usize;
    fn p_render(words: &[String], dir: &str, path: &str) -> usize;
    fn p_path(p: &str) -> usize;
    fn p_unit(text: &str) -> usize;
    fn p_steps(dir: &str) -> usize;
    fn p_plan(active: &str) -> usize;
}

macro_rules! native_lane {
    ($lane:ident, $m:ident, $opt:ident, $vec:ident, $text:ident) => {
        struct $lane;
        impl Lane for $lane {
            fn parse(v: &str) -> (bool, Vec<String>) { match $m::parse_exec_start(v) { Some(w) => (true, w), None => (false, Vec::new()) } }
            fn env(n: &str, v: &str) -> Option<String> { $m::serialize_environment(n, v) }
            fn path(p: &str) -> String { $text!($m::service_path_value(p)) }
            fn render(words: &[String], dir: &str, path: &str) -> Option<String> { $m::render_unit($vec!(words), dir, path) }
            fn unit(text: &str) -> (bool, Option<String>, bool, Vec<String>) { let r = $m::read_unit_text(text); (r.present, r.data_dir, r.ok, r.words) }
            fn linger(code: i64, out: &str) -> u8 { match $m::read_linger(code, out) { $m::Linger::Yes => 0, $m::Linger::No => 1, $m::Linger::Unknown => 2 } }
            fn restarts(s: &str) -> Option<i64> { $m::restarts(s) }
            fn trimmed(s: &str) -> String { $text!($m::trimmed_or_unknown(s)) }
            fn linger_cmd(user: &str) -> String { $text!($m::linger_command(user)) }
            fn steps(info: bool, installed: bool, cur: &Option<String>, running: &str, sup: bool, present: bool, pointed: &Option<String>, enabled: &str, linger: u8, dir: &str) -> Vec<(u8, u8, u8)> {
                let install = $m::InstallView { has_info: info, installed, current: cur.clone(), running: running.to_string() };
                let linger = match linger { 0 => $m::Linger::Yes, 1 => $m::Linger::No, _ => $m::Linger::Unknown };
                let svc = $m::SvcView { supported: sup, present, pointed: pointed.clone(), enabled: enabled.to_string(), linger };
                $m::setup_steps(&install, &svc, dir).into_iter().map(|r| (r.step as u8, r.state as u8, r.why as u8)).collect()
            }
            fn plan(root: bool, replace: bool, no_start: bool, installed: bool, sup: bool, live_running: bool, live_service: &Option<String>, present: bool, same: bool, active: &str) -> (u8, bool, bool) {
                let r = $m::install_plan(root, replace, no_start, installed, sup, live_running, $opt!(live_service), present, same, active);
                (r.stop as u8, r.stop_old, r.replaced)
            }
            fn install_steps(stop_old: bool, stop: i64, reload: i64, enable: i64) -> u8 { $m::install_steps(stop_old, stop, reload, enable) as u8 }
            fn confirm(running: bool, pid: Option<i64>, main: Option<i64>) -> bool { $m::confirm_poll(running, pid, main) }
            fn uninstall(sup: bool, present: bool, disable: i64, reload: i64) -> u8 { $m::uninstall_plan(sup, present, disable, reload) as u8 }
            fn sub(print: bool, sub: &Option<String>) -> u8 { $m::service_sub(print, $opt!(sub)) as u8 }
            fn p_parse(v: &str) -> usize { $m::parse_exec_start(v).map_or(0, |w| w.iter().map(|w| w.len() + 1).sum::<usize>() + 1) }
            fn p_render(words: &[String], dir: &str, path: &str) -> usize { $m::render_unit($vec!(words), dir, path).map_or(0, |t| t.len()) }
            fn p_path(p: &str) -> usize { $m::service_path_value(p).len() }
            fn p_unit(text: &str) -> usize { let r = $m::read_unit_text(text); r.words.len() + r.data_dir.map_or(0, |d| d.len()) }
            fn p_steps(dir: &str) -> usize {
                let install = $m::InstallView { has_info: true, installed: true, current: Some("v1".to_string()), running: "v1".to_string() };
                let svc = $m::SvcView { supported: true, present: true, pointed: Some(dir.to_string()), enabled: "enabled".to_string(), linger: $m::Linger::No };
                $m::setup_steps(&install, &svc, dir).len()
            }
            fn p_plan(active: &str) -> usize {
                $m::install_plan(false, true, false, true, true, true, $opt!(&Some("systemd".to_string())), true, false, active).stop as usize
            }
        }
    };
}
macro_rules! hand_opt { ($o:expr) => { $o.as_deref() }; }
macro_rules! sol_opt { ($o:expr) => { $o }; }
macro_rules! hand_vec { ($w:expr) => { $w }; }
macro_rules! sol_vec { ($w:expr) => { $w.to_vec() }; }
macro_rules! native_text { ($t:expr) => { $t }; }
#[cfg(llvm)]
macro_rules! sol_text { ($t:expr) => { $t.into_string() }; }
#[cfg(not(llvm))]
macro_rules! sol_text { ($t:expr) => { $t }; }
native_lane!(HandLane, hand, hand_opt, hand_vec, native_text);
native_lane!(SolLane, sol, sol_opt, sol_vec, sol_text);

const STEPS: [&str; 3] = ["install", "service", "linger"];
const STATES: [&str; 4] = ["ok", "todo", "unknown", "na"];
const WHYS: [&str; 12] = ["Repo", "Package", "OtherCurrent", "Installed", "NoSystemd", "NoUnit", "OtherFolder", "NotEnabled", "Running", "LingerOff", "LingerUnknown", "LingerOn"];
const STOPS: [&str; 7] = ["Root", "NotInstalled", "NoSystemd", "LiveOutside", "OtherUnit", "NoStartWhileActive", "Go"];
const ISTEPS: [&str; 4] = ["StopFailed", "ReloadFailed", "EnableFailed", "Done"];
const UNPLANS: [&str; 5] = ["NoSystemd", "NoUnit", "DisableFailed", "ReloadFailed", "Removed"];
const SUBS: [&str; 5] = ["Print", "Install", "Status", "Uninstall", "Usage"];
const LINGERS: [&str; 3] = ["yes", "no", "unknown"];

macro_rules! run {
    ($n:expr, $body:expr, $fmt:expr) => {{ let (v, t, a, pk) = measure($n, || $body); ($fmt(v), t, a, pk) }};
}

fn case<L: Lane>(line: &str, n: usize) -> (String, u128, usize, usize) {
    let mut p = line.split_whitespace();
    let p = &mut p;
    match word(p) {
        "E" => { let (ok, w) = L::parse(&s(p)); (if ok { format!("O{}", hexlist(&w)) } else { "N".into() }, 0, 0, 0) }
        "V" => { let (a, b) = (s(p), s(p)); (L::env(&a, &b).map_or("X".into(), |t| hex(&t)), 0, 0, 0) }
        "P" => (hex(&L::path(&s(p))), 0, 0, 0),
        "R" => {
            let k = num(p);
            let words: Vec<String> = (0..k).map(|_| s(p)).collect();
            let (dir, path) = (s(p), s(p));
            (L::render(&words, &dir, &path).map_or("X".into(), |t| hex(&t)), 0, 0, 0)
        }
        "U" => { let (present, dir, ok, w) = L::unit(&s(p)); (format!("U:{}:{}:{}:{}", present as u8, opt_hex(&dir), ok as u8, hexlist(&w)), 0, 0, 0) }
        "S" => {
            let lcode = num(p);
            let (lout, eout, aout, rout, user) = (s(p), s(p), s(p), s(p), s(p));
            let linger = L::linger(lcode, &lout);
            let count = L::restarts(&rout).map_or("-".to_string(), |v| v.to_string());
            let warn = if linger == 1 { hex(&L::linger_cmd(&user)) } else { "-".into() };
            (format!("S:{}:{}:{}:{}:{}", LINGERS[linger as usize], count, hex(&L::trimmed(&eout)), hex(&L::trimmed(&aout)), warn), 0, 0, 0)
        }
        "D" => {
            let dir = s(p);
            let (info, installed, cur, running) = (flag(p), flag(p), opt(p), s(p));
            let (sup, file, text, res, eout, lcode, lout) = (flag(p), flag(p), s(p), word(p), s(p), num(p), s(p));
            let (present, fdir, _, _) = if file { L::unit(&text) } else { (false, None, false, Vec::new()) };
            let present = file && present;
            let pointed = match (&fdir, res) { (None, _) => None, (Some(_), "s") => Some(dir.clone()), (Some(_), "o") => Some("/elsewhere".to_string()), _ => None };
            let rows = L::steps(info, installed, &cur, &running, sup, present, &pointed, &L::trimmed(&eout), L::linger(lcode, &lout), &dir);
            (rows.iter().map(|&(a, b, c)| format!("{}.{}.{}", STEPS[a as usize], STATES[b as usize], WHYS[c as usize])).collect::<Vec<_>>().join(","), 0, 0, 0)
        }
        "I" => {
            let (root, replace, no_start, installed, sup, live_running) = (flag(p), flag(p), flag(p), flag(p), flag(p), flag(p));
            let live_service = opt(p);
            let (file, text, res, dir, active) = (flag(p), s(p), word(p), s(p), s(p));
            let (stop_c, reload_c, enable_c) = (num(p), num(p), num(p));
            let polls: Vec<(bool, Option<i64>, String)> = (0..num(p)).map(|_| { let r = flag(p); let pid = word(p); (r, pid.parse().ok(), s(p)) }).collect();
            let (present, fdir) = if file { let (pr, d, _, _) = L::unit(&text); (pr, d) } else { (false, None) };
            let same = match (&fdir, res) { (None, _) => false, (Some(_), "s") => true, (Some(_), "o") => false, (Some(d), _) => *d == dir };
            let (stop, stop_old, replaced) = L::plan(root, replace, no_start, installed, sup, live_running, &live_service, present, same, &active);
            if stop != 6 { return (STOPS[stop as usize].to_string(), 0, 0, 0); }
            let exec = vec!["/inst/current/bin/lair".to_string()];
            if L::render(&exec, &dir, &L::path("/a:/usr/bin:rel:/b")).is_none() { return ("Render".into(), 0, 0, 0); }
            let step = L::install_steps(stop_old, stop_c, reload_c, enable_c);
            if step != 3 { return (ISTEPS[step as usize].to_string(), 0, 0, 0); }
            let poll = if no_start { "-".to_string() } else {
                let hit = (0..3).find_map(|i| { let (r, pid, main) = &polls[i.min(polls.len() - 1)]; let m = L::restarts(main); if L::confirm(*r, *pid, m) { Some(m.map_or("none".to_string(), |v| v.to_string())) } else { None } });
                hit.map_or("t".to_string(), |m| format!("c{m}"))
            };
            (format!("Go:{}:{}:{}", replaced as u8, stop_old as u8, poll), 0, 0, 0)
        }
        "N" => { let (sup, file, d, r) = (flag(p), flag(p), num(p), num(p)); (UNPLANS[L::uninstall(sup, file, d, r) as usize].to_string(), 0, 0, 0) }
        "C" => { let print = flag(p); let sub = opt(p); (SUBS[L::sub(print, &sub) as usize].to_string(), 0, 0, 0) }
        // ---- smoke cells
        "QP" => {
            let m = num(p) as usize;
            let value = (0..m).map(|i| match i % 4 { 0 => format!("\"/opt/lair/bin/word-{i:05}-padding-xxxxxxxx\""), 1 => format!("\"say \\\"hi\\\" {i:05} 100%% $${i:03}\""), 2 => format!("plain-{i:05}-0123456789-0123456789-ab"), _ => format!("\"a b\\\\c {i:05} 0123456789012345\"") }).collect::<Vec<_>>().join(" ");
            run!(n, L::p_parse(black_box(&value)), |v: usize| v.to_string())
        }
        "QR" => {
            let m = num(p) as usize;
            let words: Vec<String> = (0..m).map(|i| format!("/opt/lair/bin/word-{i:05}-\"q\"-100%-$x")).collect();
            run!(n, L::p_render(black_box(&words), "/data/lair", "/usr/local/bin:/usr/bin:/bin"), |v: usize| v.to_string())
        }
        "QV" => {
            let m = num(p) as usize;
            let path = (0..m).map(|i| format!("/opt/dir-{:05}/bin", i % (m / 2).max(1))).collect::<Vec<_>>().join(":");
            run!(n, L::p_path(black_box(&path)), |v: usize| v.to_string())
        }
        "QU" => {
            let m = num(p) as usize;
            let mut text: String = (0..m - 1).map(|i| format!("Key{i:05}=value-{i:05}-0123456789\n")).collect();
            text.push_str("ExecStart=\"/opt/lair/bin/lair\" \"host\" \"serve\" \"--data-dir=/data/lair\"\n");
            run!(n, L::p_unit(black_box(&text)), |v: usize| v.to_string())
        }
        "QS" => run!(n, L::p_steps(black_box("/data/lair")), |v: usize| v.to_string()),
        "QI" => run!(n, L::p_plan(black_box("active\n")), |v: usize| v.to_string()),
        other => panic!("unknown case {other}"),
    }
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
