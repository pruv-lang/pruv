#![allow(dead_code, unused_imports)]
// LMAP-EX harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (env_keep on 100,000 keys (L); guard_name on 100,000 names (L); guard_plan 1,000 calls over 200 files (M)). The
// compiled Pruv module and hand Rust are the SOL / HAND path slots; OUTIMPL adds the rs/llvm result types
// (`PruvOwned<u8>`, `PruvOwned<i64>`). The host halves are here: chooseShell's realpath / stat / exists reads and the
// shell / label / args assembly (`shell!`), runCommand's fork / IPC / timers / settle-once loop (`command!`, driven by
// the same events as judge.mjs), writeIfChanged's fs calls (`write!`) and prepareShellDelegationGuard's readdir / rm /
// mkdir / write loop (`prepare!`). Case encodings as judge.mjs.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm); an int list: `Vec<i64>` or `PruvOwned<i64>`.
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".to_string() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn num(w: &str) -> i64 { w.parse().unwrap() }
fn join(v: &[String]) -> String { if v.is_empty() { "-".to_string() } else { v.join(",") } }

const PS: &str = "C:\\PS\\powershell.exe";

macro_rules! shell {
    ($m:ident, $plat:expr, $given:expr, $real:expr, $is_file:expr, $zsh:expr, $guard:expr, $cmd:expr) => {{
        let (given, guard, cmd): (&str, &str, &str) = ($given, $guard, $cmd);
        let code = $m::shell_pick($plat, given, $real, $is_file, $zsh);
        let shell = match code { 0 => PS, 1 => given, 2 => "/bin/zsh", _ => "/bin/sh" };
        let label = if code == 0 { "PowerShell" } else { shell };
        let mut v = vec![hex(shell.as_bytes()), hex(label.as_bytes())];
        if code == 0 {
            for a in ["-NoProfile", "-NonInteractive", "-Command"] { v.push(hex(a.as_bytes())); }
            v.push(hex($m::ps_command(cmd).bytes()));
        } else {
            v.push(hex(b"-lc"));
            v.push(hex($m::lc_arg(guard, cmd).bytes()));
        }
        v.join(",")
    }};
}

/// runCommand's host: `failed` / settle-once over the decision fns; events as judge.mjs `C`.
macro_rules! command {
    ($m:ident, $sendfail:expr, $evs:expr) => {{
        let (sendfail, evs): (i64, &[&str]) = ($sendfail, $evs);
        let mut out: Option<(i64, i64, bool, bool)> = None;
        let (mut started, mut run_sent, mut run_delivered, mut stop_sent, mut timer_cleared) = (false, false, false, false, false);
        let forked = evs.first() != Some(&"T");
        macro_rules! failed {
            ($ev:expr, $unconf:expr) => {{
                if out.is_none() {
                    let ev: i64 = $ev;
                    let phase = $m::outcome_phase(ev, run_sent, run_delivered, $unconf);
                    out = Some((ev, phase, $m::outcome_stopped(ev, stop_sent, false), $m::outcome_reaped(ev, phase, -1)));
                }
            }};
        }
        if !forked {
            failed!(0, false);
        } else {
            for &ev in evs {
                match ev {
                    "T" => {}
                    "S" => {
                        if stop_sent || out.is_some() { continue; }
                        stop_sent = true;
                    }
                    "R" => {
                        started = true;
                        timer_cleared = true;
                        run_sent = true;
                        if sendfail == 1 { failed!(2, false); continue; }
                        run_delivered = true;
                        if stop_sent && sendfail == 2 { failed!(2, false); }
                    }
                    "M" => { if !timer_cleared && !started { failed!(1, false); } }
                    "ER" => failed!(4, false),
                    "EX" => { timer_cleared = true; failed!(5, false); }
                    _ if ev.starts_with('X') => {
                        let (r, s) = (ev.as_bytes()[1] - b'0', ev.as_bytes()[2] - b'0');
                        if out.is_none() {
                            let phase = 1;
                            out = Some((6, phase, $m::outcome_stopped(6, stop_sent, s != 0),
                                        $m::outcome_reaped(6, phase, if r == 0 { 0 } else { 1 })));
                        }
                    }
                    _ if ev.starts_with('E') => failed!(3, ev == "E1"),
                    _ => panic!("bad event {ev}"),
                }
            }
        }
        match out {
            None => "pending".to_string(),
            Some((e, p, s, r)) => format!("{e}:{p}:{}:{}", s as i64, r as i64),
        }
    }};
}

/// writeIfChanged's host: the fs ops of one write_step for file name `name` (hex).
fn write_ops(step: i64, name: &str, mode: i64, ops: &mut Vec<String>) {
    let h = hex(name.as_bytes());
    match step {
        0 => ops.push("l".into()),
        1 => ops.push(format!("w:{h}:{mode}")),
        2 => { ops.push(format!("w:{h}:{mode}")); ops.push(format!("c:{h}:{mode}")); }
        3 => ops.push(format!("c:{h}:{mode}")),
        _ => {}
    }
}

struct Entry { name: String, kind: i64, content: String }

/// prepareShellDelegationGuard's host over a fake folder of entries.
macro_rules! prepare {
    ($m:ident, $win32:expr, $rdfail:expr, $mkfail:expr, $names:expr, $fs:expr) => {{
        let (win32, rdfail, mkfail, names, fs): (bool, bool, bool, &[String], &[Entry]) = ($win32, $rdfail, $mkfail, $names, $fs);
        let text = $m::script_text(win32);
        let text = std::str::from_utf8(text.bytes()).unwrap().to_string();
        let wanted: Vec<String> = names.iter().map(|n| String::from_utf8($m::guard_name(n, win32).bytes().to_vec()).unwrap()).collect();
        let existing: Vec<String> = if rdfail { Vec::new() } else { fs.iter().map(|e| e.name.clone()).collect() };
        let plan = $m::guard_plan(&wanted, &existing);
        let plan = plan.codes();
        let state = |name: &str| match fs.iter().find(|e| e.name == name) {
            Some(e) => $m::guard_file_state(e.kind, &e.content, &text),
            None => $m::guard_file_state(0, "", &text),
        };
        let mut ops: Vec<String> = Vec::new();
        for (j, e) in existing.iter().enumerate() {
            if plan[wanted.len() + j] == 1 && state(e) == 1 { ops.push(format!("r:{}", hex(e.as_bytes()))); }
        }
        let mut active = 0;
        if $m::guard_active(names.len() as i64) {
            if mkfail {
                ops.push("l".into());
            } else {
                ops.push("m".into());
                let mode = $m::guard_mode(win32);
                for (i, w) in wanted.iter().enumerate() {
                    if plan[i] == 1 { write_ops($m::write_step(state(w), mode), w, mode, &mut ops); }
                }
                active = 1;
            }
        }
        format!("{}/{active}", join(&ops))
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    match w[0] {
        "S" => {
            let plat = num(w[1]);
            let given = if w[2] == "U" { String::new() } else { text(w[2]) };
            let real = if w[3] == "T" { String::new() } else { text(w[3]) };
            let (is_file, zsh) = (w[4] == "1", w[5] == "1");
            let guard = if w[7] == "U" { String::new() } else { text(w[7]) };
            let cmd = text(w[8]);
            format!("{}\t{}", shell!(hand, plat, &given, &real, is_file, zsh, &guard, &cmd),
                    shell!(sol, plat, &given, &real, is_file, zsh, &guard, &cmd))
        }
        "V" => {
            let n = num(w[1]) as usize;
            assert_eq!(w.len(), 2 + n);
            let keys: Vec<String> = w[2..].iter().map(|x| text(x)).collect();
            let f = |v: &[i64]| v.iter().map(|x| x.to_string()).collect::<String>();
            format!("{}\t{}", f(hand::env_keep_mask(&keys).codes()), f(sol::env_keep_mask(&keys).codes()))
        }
        "F" => {
            let p = text(w[1]);
            format!("{}\t{}", hex(hand::result_file(&p).bytes()), hex(sol::result_file(&p).bytes()))
        }
        "T" => format!("{}\t{}", hex(hand::script_text(w[1] == "1").bytes()), hex(sol::script_text(w[1] == "1").bytes())),
        "N" => {
            let (win32, n) = (w[1] == "1", text(w[2]));
            format!("{}\t{}", hex(hand::guard_name(&n, win32).bytes()), hex(sol::guard_name(&n, win32).bytes()))
        }
        "I" | "W" => {
            let t0 = hand::script_text(false);
            let content = match w[2] { "0" => format!("{t0}x"), "1" => t0.clone(), "2" => String::new(), _ => format!("{}x", &t0[..t0.len() - 1]) };
            let kind = num(w[1]);
            if w[0] == "I" {
                return format!("{}\t{}", hand::guard_file_state(kind, &content, &t0), sol::guard_file_state(kind, &content, &t0));
            }
            let mode = num(w[3]);
            let (mut h, mut s) = (Vec::new(), Vec::new());
            write_ops(hand::write_step(hand::guard_file_state(kind, &content, &t0), mode), "f", mode, &mut h);
            write_ops(sol::write_step(sol::guard_file_state(kind, &content, &t0), mode), "f", mode, &mut s);
            format!("{}\t{}", join(&h), join(&s))
        }
        "P" => {
            let win32 = w[1] == "1";
            let (rdfail, mkfail) = (w[2] == "1", w[3] == "1");
            let n = num(w[4]) as usize;
            let names: Vec<String> = (0..n).map(|i| text(w[5 + i])).collect();
            let k = num(w[5 + n]) as usize;
            assert_eq!(w.len(), 6 + n + 3 * k);
            let t = hand::script_text(win32);
            // the fake folder is a JS Map: a repeated name keeps its first position and takes the last entry
            let mut fs: Vec<Entry> = Vec::new();
            for i in 0..k {
                let p = &w[6 + n + 3 * i..9 + n + 3 * i];
                let content = match p[2] { "0" => format!("{t}x"), "1" => t.clone(), "2" => String::new(), _ => format!("{}x", &t[..t.len() - 1]) };
                let e = Entry { name: text(p[0]), kind: num(p[1]), content };
                match fs.iter_mut().find(|x| x.name == e.name) { Some(x) => *x = e, None => fs.push(e) }
            }
            format!("{}\t{}", prepare!(hand, win32, rdfail, mkfail, &names, &fs), prepare!(sol, win32, rdfail, mkfail, &names, &fs))
        }
        "C" => {
            let sf = num(w[1]);
            let evs: Vec<&str> = w[2..].to_vec();
            format!("{}\t{}", command!(hand, sf, &evs), command!(sol, sf, &evs))
        }
        _ => panic!("bad case {line}"),
    }
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

const KEYS: [&str; 16] = ["PATH", "HOME", "SHELL", "LANG", "GIT_AUTHOR_NAME", "SSH_AUTH_SOCK", "npm_config_cache",
    "LAIR_NEXT_TOKEN", "lair_remote_key", "ANTHROPIC_API_KEY", "OPENAI_ORGANIZATION", "XAI_API_KEY", "NODE_OPTIONS",
    "CODEX_HOME", "TERM_PROGRAM_VERSION", "OPENAI_WORKLOAD_IDENTITY_CONTEXT"];
const STEMS: [&str; 6] = ["claude", "codex", "gemini-cli", "grok", "장면 도구", "kiro"];
const EXTS: [&str; 8] = ["", ".sh", ".CMD", ".bat", ".ps1", ".exe", ".py", ".Sh"];

fn name(s: &mut u64) -> String { format!("{}{}", STEMS[(xs(s) % 6) as usize], EXTS[(xs(s) % 8) as usize]) }

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let m = cell == "M";
    let mut s = 0x9E3779B97F4A7C15u64;
    // env_keep: 4,096 keys (the 16 kinds, some with a suffix), 100,000 calls (L)
    let keys: &'static [String] = Box::leak((0..4096).map(|i| {
        let k = KEYS[(xs(&mut s) % 16) as usize];
        if i % 3 == 0 { format!("{k}_{}", i % 97) } else { k.to_string() }
    }).collect::<Vec<_>>().into_boxed_slice());
    // guard_name: 4,096 names, 100,000 calls alternating win32 / posix (L)
    let names: &'static [String] = Box::leak((0..4096).map(|_| name(&mut s)).collect::<Vec<_>>().into_boxed_slice());
    // guard_plan: 16 sets of 200 files (40 wanted with duplicates, 160 existing), 1,000 calls (M)
    let plans: &'static [(Vec<String>, Vec<String>)] = Box::leak((0..16).map(|_| {
        let w: Vec<String> = (0..40).map(|_| format!("{}{}.cmd", STEMS[(xs(&mut s) % 6) as usize], xs(&mut s) % 30)).collect();
        let e: Vec<String> = (0..160).map(|_| format!("{}{}.cmd", STEMS[(xs(&mut s) % 6) as usize], xs(&mut s) % 60)).collect();
        (w, e)
    }).collect::<Vec<_>>().into_boxed_slice());
    type F = Box<dyn Fn() -> u64>;
    let keep = |pruv: bool| -> F {
        Box::new(move || (0..100_000usize).map(|r| {
            let k = black_box(&keys[r % keys.len()]);
            (if pruv { sol::env_keep(k) } else { hand::env_keep(k) }) as u64
        }).sum())
    };
    let gname = |pruv: bool| -> F {
        Box::new(move || (0..100_000usize).map(|r| {
            let (n, w) = black_box((&names[r % names.len()], r % 2 == 0));
            if pruv { sol::guard_name(n, w).bytes().len() as u64 } else { hand::guard_name(n, w).bytes().len() as u64 }
        }).sum())
    };
    let plan = |pruv: bool| -> F {
        Box::new(move || (0..1_000usize).map(|r| {
            let (w, e) = black_box(&plans[r % plans.len()]);
            if pruv { sol::guard_plan(w, e).codes().iter().sum::<i64>() as u64 } else { hand::guard_plan(w, e).iter().sum::<i64>() as u64 }
        }).sum())
    };
    let lanes: Vec<(&str, F)> = if m {
        vec![("plan_hand", plan(false)), ("plan_pruv", plan(true))]
    } else {
        vec![("keep_hand", keep(false)), ("keep_pruv", keep(true)), ("name_hand", gname(false)), ("name_pruv", gname(true))]
    };
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, md, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{md},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
