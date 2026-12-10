#![allow(dead_code, unused_imports)]
// LMAP-D harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <n> <hand|pruv>` times one side.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. The two modules have the same item names, so every
// helper is written once as a macro and expanded per module.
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
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(s: &str) -> String {
    if s == "-" { return String::new(); }
    let b: Vec<u8> = (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

macro_rules! side {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::$m as m;
            use m::*;
            pub fn mode(i: i64) -> Mode { [Mode::Research, Mode::Generate, Mode::Write, Mode::Check][i as usize] }
            pub fn platform(i: i64) -> Platform { [Platform::Darwin, Platform::Win32, Platform::Linux, Platform::Other][i as usize] }
            pub fn code(i: i64) -> TunnelCode {
                use TunnelCode::*;
                [Auth, Hostkey, Refused, Timeout, Forward, Negotiate, Other, MissingBinary, UnsupportedPlatform, DownloadFailed,
                 DigestMismatch, BinaryBroken, LoginRunning, LoginTimeout, LoginCancelled, LoginFailed, LoginNeeded, CertInvalid,
                 NoZone, ZoneUnknown, NameInvalid, NameTaken, DnsConflict, Permission, Network, ApiFailed, CreateFailed,
                 RouteFailed, TokenInvalid, TokenStorageUnavailable, TokenLocked, EdgeDown, DoorOff, PublicUnreachable,
                 PublicProtected, DeleteBusy, DeleteFailed, DnsCleanupFailed, TargetChanged, Busy, GuestMode, Failed, Spawn, NotReady, Exited][i as usize]
            }
            // Caps fields are read by variant index.
            fn files(x: i64) -> &'static str { ["scope", "copy", "none"][x as usize] }
            fn shell(x: i64) -> &'static str { ["none", "read-only", "approval", "copy"][x as usize] }
            fn write(x: i64) -> &'static str { ["none", "copy"][x as usize] }
            fn web(x: i64) -> &'static str { ["policy", "none"][x as usize] }
            fn group(g: Group) -> &'static str {
                match g { Group::Notifications => "notifications", Group::Chat => "chat", Group::Run => "run",
                    Group::Recovery => "recovery", Group::App => "app", Group::NewChat => "newChat" }
            }
            pub fn engine(name: &str) -> String {
                match engine_of(name) {
                    None => "none".into(),
                    Some(e) => (0..10).map(engine_at).position(|x| x == e).unwrap().to_string(),
                }
            }
            fn engine_at(i: usize) -> Engine {
                use Engine::*;
                [Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor][i]
            }
            pub fn caps_line(name: &str, mode_i: i64) -> String {
                let c = effective_capabilities(engine_of(name), mode(mode_i));
                format!("{} {} {} {} {}", files(c.files as i64), shell(c.shell as i64), write(c.write as i64), web(c.web as i64),
                    c.output_limit.map_or("none".to_string(), |v| v.to_string()))
            }
            fn key_index(k: SettingKey) -> usize {
                use SettingKey::*;
                [OsNotifications, AnswerLanguage, AnswerDetail, ChangeMarks, EmptyPaneOpen, SubSessionRunning, AutoCompactTokens,
                 OutputFolderOff, RequestBudget, RecoveryAutoResume, RecoveryOnLimit, RecoveryOverloadFallback,
                 ReleaseNotesShowAfterUpdate, CommonMemoryAutoSave, AppActionsEnabled, NewChatEngine, NewChatModels,
                 NewChatEfforts].iter().position(|x| *x == k).unwrap()
            }
            pub fn setting(name: &str, tag: i64, a: i64, text: &str, kc: i64, items: &[i64], ints: &[bool]) -> String {
                let Some(k) = setting_key_of(name) else { return "none".into() };
                let v = match tag { 0 => Value::Null, 1 => Value::Bool(a != 0), 2 => Value::Int(a), 3 => Value::Num, 4 => Value::Text,
                    5 => Value::Object, _ => Value::Other };
                let s = match parse_value(k, v, text) {
                    Parsed::Invalid => "invalid".to_string(),
                    Parsed::Null => "null".into(),
                    Parsed::Bool(b) => b.to_string(),
                    Parsed::Int(n) => format!("i:{n}"),
                    Parsed::Choice(i) => format!("c:{i}"),
                    Parsed::Object if k == SettingKey::RequestBudget =>
                        if parse_budget(usize::try_from(kc).unwrap(), items, ints) { "budget".into() } else { "invalid".into() },
                    Parsed::Object => "object".into(),
                };
                format!("{} {} {}", key_index(k), group(group_of(k)), s)
            }
            pub fn asset(name: &str) -> String {
                use AssetKey::*;
                match asset_key_of(name) {
                    None => "none".into(),
                    Some(k) => format!("{} {}", [DarwinArm64, Win32X64, LinuxX64, LinuxArm64, LinuxX64Deb, LinuxArm64Deb]
                        .iter().position(|x| *x == k).unwrap(), is_desktop_asset(k) as i64),
                }
            }
            pub fn exe(p: i64, name: &str) -> String { (executable_allowed(platform(p), name) as i64).to_string() }
            pub fn tunnel(c: i64, terminal: bool, permanent: bool, retries: u64) -> String {
                match after_run(code(c), terminal, permanent, retries) {
                    Step::Failed(r) => format!("failed {r}"),
                    Step::Retrying(d, r) => format!("retrying {d} {r}"),
                }
            }
        }
    };
}
side!(h, hand);
side!(s, sol);

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let n = |i: usize| w[i].parse::<i64>().unwrap();
    // A retry count is never negative: the packet is rejected here, before the call (KD-1).
    let retries = |i: usize| w[i].parse::<u64>().unwrap();
    match w[0] {
        "E" => { let x = unhex(w[1]); format!("{}|{}", h::engine(&x), s::engine(&x)) }
        "C" => { let x = unhex(w[1]); format!("{}|{}", h::caps_line(&x, n(2)), s::caps_line(&x, n(2))) }
        "S" => {
            let (name, text) = (unhex(w[1]), unhex(w[4]));
            let items: Vec<i64> = (6..11).map(n).collect();
            let ints: Vec<bool> = (11..16).map(|i| n(i) != 0).collect();
            format!("{}|{}", h::setting(&name, n(2), n(3), &text, n(5), &items, &ints),
                s::setting(&name, n(2), n(3), &text, n(5), &items, &ints))
        }
        "A" => { let x = unhex(w[1]); format!("{}|{}", h::asset(&x), s::asset(&x)) }
        "X" => { let x = unhex(w[2]); format!("{}|{}", h::exe(n(1), &x), s::exe(n(1), &x)) }
        "T" => format!("{}|{}", h::tunnel(n(1), n(2) != 0, n(3) != 0, retries(4)), s::tunnel(n(1), n(2) != 0, n(3) != 0, retries(4))),
        _ => panic!("bad case {line}"),
    }
}

// Deterministic perf inputs: key names (hits and near misses), engines x modes, values, run endings.
const NAMES: [&str; 12] = ["osNotifications", "answerLanguage", "newChat.efforts", "recovery.onLimit", "requestBudget",
    "toString", "newChat.engin", "appActionsEnabled", "subSessionRunning", "x", "releaseNotes.showAfterUpdate", "autoRestart"];
const ENGINES: [&str; 12] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor", "gpt", ""];
const ASSETS: [&str; 8] = ["darwin-arm64", "win32-x64", "linux-x64", "linux-arm64", "linux-x64-deb", "linux-arm64-deb", "mac", "linux-x64-rpm"];

fn xs(n: usize) -> Vec<u64> {
    let mut s: u64 = 0x9E3779B97F4A7C15;
    (0..n).map(|_| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s }).collect()
}

macro_rules! lanes {
    ($m:ident, $r:expr) => {{
        use $m::*;
        let r: &Vec<u64> = $r;
        let lookup = move || -> u64 { r.iter().map(|&x| {
            setting_key_of(black_box(NAMES[(x % 12) as usize])).map_or(7, |k| group_of(k) as u64)
                + engine_of(black_box(ENGINES[((x >> 8) % 12) as usize])).map_or(3, |e| e as u64)
                + asset_key_of(black_box(ASSETS[((x >> 16) % 8) as usize])).map_or(1, |k| is_desktop_asset(k) as u64) }).sum() };
        let capsl = move || -> u64 { r.iter().map(|&x| {
            let e = [Some(Engine::Codex), Some(Engine::Claude), Some(Engine::Grok), Some(Engine::Kiro), Some(Engine::Cursor), None][(x % 6) as usize];
            let mo = [Mode::Research, Mode::Generate, Mode::Write, Mode::Check][((x >> 8) % 4) as usize];
            let c = effective_capabilities(black_box(e), black_box(mo));
            c.files as u64 + c.shell as u64 + c.output_limit.unwrap_or(1) }).sum() };
        let parse = move || -> u64 { r.iter().map(|&x| {
            let k = [SettingKey::OsNotifications, SettingKey::SubSessionRunning, SettingKey::AutoCompactTokens, SettingKey::AnswerDetail,
                SettingKey::RequestBudget, SettingKey::NewChatEngine][(x % 6) as usize];
            let v = [Value::Bool(true), Value::Int((x >> 8) as i64 % 10), Value::Int(150000), Value::Text, Value::Null, Value::Object][((x >> 12) % 6) as usize];
            let t = ["full", "claude", "standard", "nope"][((x >> 20) % 4) as usize];
            match parse_value(black_box(k), black_box(v), black_box(t)) { Parsed::Invalid => 1, Parsed::Int(n) => n as u64, Parsed::Choice(i) => i as u64 + 2, _ => 3 } }).sum() };
        let retry = move || -> u64 { r.iter().map(|&x| {
            match after_run(black_box(if x & 7 == 0 { TunnelCode::Auth } else { TunnelCode::Refused }), black_box(x & 8 == 0 && x & 16 == 0),
                black_box(false), black_box((x >> 8) % 7)) { Step::Failed(r) => r, Step::Retrying(d, r) => d + r } }).sum() };
        (lookup, capsl, parse, retry)
    }};
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, n: usize, side: &str) {
    let r = xs(n);
    let (hl, hc, hp, hr) = lanes!(hand, &r);
    let (sl, sc, sp, sr) = lanes!(sol, &r);
    let lanes: [(&str, &dyn Fn() -> u64); 8] = [
        ("lookup_hand", &hl), ("lookup_pruv", &sl), ("caps_hand", &hc), ("caps_pruv", &sc),
        ("parse_hand", &hp), ("parse_pruv", &sp), ("retry_hand", &hr), ("retry_pruv", &sr),
    ];
    for (name, f) in lanes.iter().filter(|(name, _)| name.ends_with(side)) {
        black_box(f());
        let mut times = Vec::with_capacity(rounds);
        let live = LIVE.load(Ordering::Relaxed);
        PEAK.store(live, Ordering::Relaxed);
        let a0 = ALLOCS.load(Ordering::Relaxed);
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
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> <hand|pruv>"),
    }
}
