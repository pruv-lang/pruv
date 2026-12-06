#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);

fn grew(bytes: usize) {
    COUNT.fetch_add(1, Relaxed);
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { grew(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let result = System.realloc(ptr, layout, size);
        if !result.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            grew(size);
        }
        result
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

#[cfg(unix)]
fn max_rss_bytes() -> Option<u64> {
    use std::os::raw::{c_int, c_long};
    extern "C" { fn getrusage(who: c_int, usage: *mut c_long) -> c_int; }
    // Two timevals precede ru_maxrss in the Linux and Darwin layouts.
    let mut usage = [0 as c_long; 32];
    if unsafe { getrusage(0, usage.as_mut_ptr()) } != 0 { return None; }
    Some(usage[4] as u64 * if cfg!(target_os = "linux") { 1024 } else { 1 })
}
#[cfg(not(unix))]
fn max_rss_bytes() -> Option<u64> { None }

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes { write!(result, "{byte:02x}").unwrap(); }
    result
}
fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let bytes = (0..s.len()).step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

type Words<'a> = std::str::SplitAsciiWhitespace<'a>;
fn num(words: &mut Words<'_>) -> i64 { words.next().unwrap().parse().unwrap() }
fn flag(words: &mut Words<'_>) -> bool { num(words) != 0 }
fn txt(words: &mut Words<'_>) -> String { unhex(words.next().unwrap()) }
fn output(value: impl ToString) -> String {
    match value.to_string().as_str() {
        "true" => "1".into(),
        "false" => "0".into(),
        other => other.into(),
    }
}
macro_rules! decode_enum {
    ($value:expr, $lane:ident, $ty:ident, $($code:literal => $variant:ident),+ $(,)?) => {
        match $value {
            $($code => $lane::$ty::$variant,)+
            code => panic!("invalid {} code: {code}", stringify!($ty)),
        }
    };
}

trait ProtocolCode {
    fn code(self) -> u8;
}

macro_rules! protocol_codes {
    ($lane:ident, $ty:ident, $($variant:ident => $code:literal),+ $(,)?) => {
        impl ProtocolCode for $lane::$ty {
            fn code(self) -> u8 {
                match self {
                    $(Self::$variant => $code,)+
                }
            }
        }
    };
}

macro_rules! lane_codes {
    ($lane:ident) => {
        protocol_codes!($lane, HandshakeReply, Ignore => 0, ReadBody => 1, RejectWithMessage => 2, RejectWithDefaultMessage => 3);
        protocol_codes!($lane, VersionCheck, Unreadable => 0, BelowMinimum => 1, Ready => 2, InitNeeded => 3);
        protocol_codes!($lane, AccountState, ApiKey => 1, ClaudeProfile => 2, Bedrock => 3, OtherProvider => 4, SignedOut => 5, ExtraAccountLogin => 6, DefaultAccountLogin => 7);
        protocol_codes!($lane, UsageReply, Usage => 0, LoginNeeded => 1, RunFailed => 2, NoReply => 3, BadFormat => 4);
        protocol_codes!($lane, LabelStyle, Plain => 0, DefaultNamed => 1);
    };
}

lane_codes!(hand);
#[cfg(not(hand_only))]
lane_codes!(sol);

fn index(value: Option<impl ToString>) -> String {
    value.map_or_else(|| "-1".into(), output)
}

fn default_order(len: usize, remove: Option<impl TryInto<usize>>, append: bool) -> String {
    let remove = remove.map(|row| row.try_into().ok().expect("invalid row index"));
    (0..len)
        .filter(|&row| Some(row) != remove)
        .map(output)
        .chain(append.then(|| "-1".into()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn hand_label(id: &str, display: &str, desc: &str) -> String {
    hex(hand::model_label(id, display, desc).as_bytes())
}
#[cfg(all(not(hand_only), not(llvm)))]
fn sol_label(id: &str, display: &str, desc: &str) -> String {
    hex(sol::model_label(id, display, desc).as_bytes())
}
#[cfg(all(not(hand_only), llvm))]
fn sol_label(id: &str, display: &str, desc: &str) -> String {
    hex(sol::model_label(id, display, desc).as_slice())
}

#[cfg(not(hand_only))]
fn sol_git_bash(memo: Option<bool>, configured: Option<bool>, folders: &[hand::PathObservation]) -> bool {
    use hand::PathObservation::{GitAndBash, NoGit};
    let (git, bash): (Vec<_>, Vec<_>) = folders
        .iter()
        .map(|&folder| (folder != NoGit, folder == GitAndBash))
        .unzip();
    sol::git_bash(memo, configured, &git, &bash)
}

macro_rules! case {
    ($lane:ident, $label:ident, $git_bash:path, $line:expr) => {{
        let mut words = $line.split_ascii_whitespace();
        let op = words.next().unwrap();
        let answer = match op {
            "older" => output($lane::older(num(&mut words), num(&mut words), num(&mut words), num(&mut words), num(&mut words), num(&mut words))),
            "silent_turn_use" => output($lane::silent_turn_use(flag(&mut words))),
            "env_drop" => output($lane::env_drop(decode_enum!(num(&mut words), $lane, EnvKeyKind, 0 => Other, 1 => SessionMarker, 2 => AccountEnv, 3 => AutoCompact), flag(&mut words), flag(&mut words))),
            "powershell_override" => output($lane::powershell_override(flag(&mut words), flag(&mut words), flag(&mut words))),
            "handshake_reply" => output($lane::handshake_reply(flag(&mut words), flag(&mut words), flag(&mut words), flag(&mut words)).code()),
            "handshake_keep" => output($lane::handshake_keep(num(&mut words))),
            "handshake_effort" => output($lane::handshake_effort(num(&mut words))),
            "inspect_version" => output($lane::inspect_version(flag(&mut words), flag(&mut words), flag(&mut words), flag(&mut words), flag(&mut words)).code()),
            "inspect_account" => output($lane::inspect_account(flag(&mut words), flag(&mut words), flag(&mut words), decode_enum!(num(&mut words), $lane, AccountProvider, 0 => FirstParty, 1 => Bedrock, 2 => Other), flag(&mut words), flag(&mut words)).code()),
            "usage_reply" => output($lane::usage_reply(flag(&mut words), flag(&mut words), flag(&mut words), flag(&mut words)).code()),
            "env_configure" => output($lane::env_configure(flag(&mut words))),
            "env_provider" => output($lane::env_provider(flag(&mut words), flag(&mut words))),
            "env_provider_model" => output($lane::env_provider_model(flag(&mut words), flag(&mut words), flag(&mut words))),
            "handshake_note" => output($lane::handshake_note(flag(&mut words), flag(&mut words))),
            "handshake_levels" => output($lane::handshake_levels(flag(&mut words), flag(&mut words))),
            "handshake_fast" => output($lane::handshake_fast(flag(&mut words))),
            "parse_version" => {
                let r = $lane::parse_version(&txt(&mut words));
                match r {
                    Some(v) => format!("1 {} {} {} {} {}", v.a, v.b, v.c, v.start, v.end),
                    None => "0 0 0 0 0 0".into(),
                }
            }
            "default_name" => {
                let r = $lane::default_name(&txt(&mut words));
                match r {
                    Some(span) => format!("{} {}", span.start, span.end),
                    None => "0 0".into(),
                }
            }
            "label_code" => output($lane::label_code(&txt(&mut words), &txt(&mut words)).code()),
            "model_label" => $label(&txt(&mut words), &txt(&mut words), &txt(&mut words)),
            "run_model" | "remember_default" => {
                let model = if op == "run_model" { txt(&mut words) } else { String::new() };
                let id = txt(&mut words);
                let home = txt(&mut words);
                let mut ids = Vec::new();
                let mut homes = Vec::new();
                for _ in 0..num(&mut words) {
                    ids.push(txt(&mut words));
                    homes.push(txt(&mut words));
                }
                if op == "run_model" {
                    index($lane::run_model(&model, &id, &home, &ids, &homes))
                } else {
                    let update = $lane::remember_default(&id, &home, &ids, &homes, flag(&mut words));
                    default_order(ids.len(), update.remove, update.append)
                }
            }
            "default_value" => {
                let slots: Vec<_> = (0..num(&mut words)).map(|_| flag(&mut words)).collect();
                index($lane::default_value(&slots))
            }
            "git_bash" => {
                let memo = num(&mut words);
                let memo = (memo >= 0).then_some(memo == 1);
                let configured = flag(&mut words);
                let exists = flag(&mut words);
                let configured = configured.then_some(exists);
                let folders: Vec<_> = (0..num(&mut words))
                    .map(|_| decode_enum!(num(&mut words), hand, PathObservation, 0 => NoGit, 1 => GitOnly, 2 => GitAndBash))
                    .collect();
                output($git_bash(memo, configured, &folders))
            }
            _ => panic!("unknown operation {op}"),
        };
        assert!(words.next().is_none());
        answer
    }};
}

const CELLS: &[&str] = &["model_label/M", "parse_version/tiny", "older/tiny", "remember_default/M", "default_name/tiny"];

macro_rules! smoke {
    ($lane:ident, $cell:expr, $rounds:expr) => {{
        let ids: Vec<_> = (0..16).map(|i| format!("account-{i}")).collect();
        let homes: Vec<_> = (0..16).map(|i| format!("/home/{i}")).collect();
        let display = format!("{}Opus (1M context)", "Claude / ".repeat(32));
        let desc = "Opus 5.5.1 · model description";
        let base = LIVE.load(Relaxed);
        PEAK.store(base, Relaxed);
        COUNT.store(0, Relaxed);
        let tick = Instant::now();
        for i in 0..$rounds * 10_000 {
            match $cell {
                "model_label/M" => { black_box($lane::model_label("opus", black_box(&display), black_box(desc))); }
                "parse_version/tiny" => { black_box($lane::parse_version(black_box("v2.1.280"))); }
                "older/tiny" => { black_box($lane::older(2, 1, black_box((i % 2 + 279) as i64), 2, 1, 280)); }
                "remember_default/M" => { black_box($lane::remember_default(black_box("account-12"), "/home/12", &ids, &homes, true)); }
                "default_name/tiny" => { black_box($lane::default_name(black_box("Opus 5.5"))); }
                _ => unreachable!(),
            }
        }
        let elapsed = tick.elapsed().as_nanos();
        let allocations = COUNT.load(Relaxed);
        let peak = PEAK.load(Relaxed).saturating_sub(base);
        let rss = max_rss_bytes().map_or_else(|| "unavailable".into(), |bytes| bytes.to_string());
        println!("{} {} ns={} allocs={} peak_heap_B={} max_rss_B={}", stringify!($lane), $cell, elapsed, allocations, peak, rss);
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "perf") {
        let rounds = args.get(2).map_or("5", String::as_str);
        let exe = std::env::current_exe().unwrap();
        let lanes = if cfg!(hand_only) { &["hand"][..] } else { &["hand", "pruv"][..] };
        for cell in CELLS {
            for lane in lanes {
                assert!(std::process::Command::new(&exe).args(["perf-cell", rounds, cell, lane]).status().unwrap().success());
            }
        }
        return;
    }
    if args.get(1).is_some_and(|arg| arg == "perf-cell") {
        let rounds: usize = args[2].parse().unwrap();
        match args[4].as_str() {
            "hand" => smoke!(hand, args[3].as_str(), rounds),
            #[cfg(not(hand_only))]
            "pruv" => smoke!(sol, args[3].as_str(), rounds),
            _ => unreachable!(),
        }
        return;
    }
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let hand = case!(hand, hand_label, hand::git_bash, line);
        #[cfg(not(hand_only))]
        println!("{hand}|{}", case!(sol, sol_label, sol_git_bash, line));
        #[cfg(hand_only)]
        println!("{hand}");
    }
}
