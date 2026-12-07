#![allow(dead_code, unused_imports)]
// `cases` reads packets on stdin and prints `<hand>\t<pruv>` canonical results; `perf <cell> <lane> <rounds>` times one lane.
// The packets and the kebab-case names are harness only: both lanes take real enums, structs and Options.
// Pruv counts are i64 (entry requires cover 0..=4294967295); hand counts are u32, converted here.
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

macro_rules! names {
    ($m:ident, $parse:ident, $show:ident, $ty:ident, [$(($v:ident, $s:literal)),* $(,)?]) => {
        fn $parse(s: &str) -> Option<$m::$ty> {
            match s { "-" => None, $($s => Some($m::$ty::$v),)* o => panic!("{} {o}", stringify!($ty)) }
        }
        fn $show(v: Option<$m::$ty>) -> &'static str {
            match v { None => "-", $(Some($m::$ty::$v) => $s,)* }
        }
    };
}
macro_rules! small {
    ($m:ident, $p:ident) => {
        mod $p {
            use super::$m;
            pub fn run_state(s: &str) -> $m::RunState {
                match s { "stopped" => $m::RunState::Stopped, "starting" => $m::RunState::Starting, "ready" => $m::RunState::Ready,
                          "retrying" => $m::RunState::Retrying, "failed" => $m::RunState::Failed, o => panic!("run state {o}") }
            }
            pub fn run_state_name(s: $m::RunState) -> &'static str {
                match s { $m::RunState::Stopped => "stopped", $m::RunState::Starting => "starting", $m::RunState::Ready => "ready",
                          $m::RunState::Retrying => "retrying", $m::RunState::Failed => "failed" }
            }
            pub fn check(s: &str) -> $m::PublicCheck {
                match s { "unknown" => $m::PublicCheck::Unknown, "checking" => $m::PublicCheck::Checking, "ok" => $m::PublicCheck::Good,
                          "protected" => $m::PublicCheck::Protected, "unreachable" => $m::PublicCheck::Unreachable, o => panic!("check {o}") }
            }
            pub fn check_name(s: $m::PublicCheck) -> &'static str {
                match s { $m::PublicCheck::Unknown => "unknown", $m::PublicCheck::Checking => "checking", $m::PublicCheck::Good => "ok",
                          $m::PublicCheck::Protected => "protected", $m::PublicCheck::Unreachable => "unreachable" }
            }
            pub fn event(s: &str) -> $m::TunnelStateName {
                match s { "starting" => $m::TunnelStateName::Starting, "ready" => $m::TunnelStateName::Ready,
                          "retrying" => $m::TunnelStateName::Retrying, "failed" => $m::TunnelStateName::Failed,
                          "closed" => $m::TunnelStateName::Closed, o => panic!("event {o}") }
            }
            pub fn mode(s: &str) -> Option<$m::Mode> {
                match s { "-" => None, "named" => Some($m::Mode::Named), "token" => Some($m::Mode::Token), o => panic!("mode {o}") }
            }
            pub fn mode_name(m: Option<$m::Mode>) -> &'static str {
                match m { None => "-", Some($m::Mode::Named) => "named", Some($m::Mode::Token) => "token" }
            }
            pub fn stage(s: &str) -> $m::Stage {
                match s { "none" => $m::Stage::Fresh, "created" => $m::Stage::Created, "routed" => $m::Stage::Routed, o => panic!("stage {o}") }
            }
            pub fn via(s: &str) -> Option<$m::Via> {
                match s { "-" => None, "cloudflare" => Some($m::Via::Cloudflare), "proxy" => Some($m::Via::Proxy),
                          "ssh" => Some($m::Via::Ssh), o => panic!("via {o}") }
            }
        }
    };
}
small!(hand, ph);
small!(sol, ps);
names!(hand, ph_code, ph_code_name, Code, [(MissingBinary, "missing-binary"), (UnsupportedPlatform, "unsupported-platform"), (DownloadFailed, "download-failed"), (DigestMismatch, "digest-mismatch"), (BinaryBroken, "binary-broken"), (LoginRunning, "login-running"), (LoginTimeout, "login-timeout"), (LoginCancelled, "login-cancelled"), (LoginFailed, "login-failed"), (LoginNeeded, "login-needed"), (CertInvalid, "cert-invalid"), (NoZone, "no-zone"), (ZoneUnknown, "zone-unknown"), (NameInvalid, "name-invalid"), (NameTaken, "name-taken"), (DnsConflict, "dns-conflict"), (Permission, "permission"), (Network, "network"), (ApiFailed, "api-failed"), (CreateFailed, "create-failed"), (RouteFailed, "route-failed"), (TokenInvalid, "token-invalid"), (TokenStorageUnavailable, "token-storage-unavailable"), (TokenLocked, "token-locked"), (EdgeDown, "edge-down"), (DoorOff, "door-off"), (PublicUnreachable, "public-unreachable"), (PublicProtected, "public-protected"), (DeleteBusy, "delete-busy"), (DeleteFailed, "delete-failed"), (DnsCleanupFailed, "dns-cleanup-failed"), (TargetChanged, "target-changed"), (Busy, "busy"), (GuestMode, "guest-mode"), (Failed, "failed")]);
names!(sol, ps_code, ps_code_name, Code, [(MissingBinary, "missing-binary"), (UnsupportedPlatform, "unsupported-platform"), (DownloadFailed, "download-failed"), (DigestMismatch, "digest-mismatch"), (BinaryBroken, "binary-broken"), (LoginRunning, "login-running"), (LoginTimeout, "login-timeout"), (LoginCancelled, "login-cancelled"), (LoginFailed, "login-failed"), (LoginNeeded, "login-needed"), (CertInvalid, "cert-invalid"), (NoZone, "no-zone"), (ZoneUnknown, "zone-unknown"), (NameInvalid, "name-invalid"), (NameTaken, "name-taken"), (DnsConflict, "dns-conflict"), (Permission, "permission"), (Network, "network"), (ApiFailed, "api-failed"), (CreateFailed, "create-failed"), (RouteFailed, "route-failed"), (TokenInvalid, "token-invalid"), (TokenStorageUnavailable, "token-storage-unavailable"), (TokenLocked, "token-locked"), (EdgeDown, "edge-down"), (DoorOff, "door-off"), (PublicUnreachable, "public-unreachable"), (PublicProtected, "public-protected"), (DeleteBusy, "delete-busy"), (DeleteFailed, "delete-failed"), (DnsCleanupFailed, "dns-cleanup-failed"), (TargetChanged, "target-changed"), (Busy, "busy"), (GuestMode, "guest-mode"), (Failed, "failed")]);
names!(hand, ph_tunnel, ph_tunnel_name, TunnelCode, [(MissingBinary, "missing-binary"), (UnsupportedPlatform, "unsupported-platform"), (DownloadFailed, "download-failed"), (DigestMismatch, "digest-mismatch"), (BinaryBroken, "binary-broken"), (LoginRunning, "login-running"), (LoginTimeout, "login-timeout"), (LoginCancelled, "login-cancelled"), (LoginFailed, "login-failed"), (LoginNeeded, "login-needed"), (CertInvalid, "cert-invalid"), (NoZone, "no-zone"), (ZoneUnknown, "zone-unknown"), (NameInvalid, "name-invalid"), (NameTaken, "name-taken"), (DnsConflict, "dns-conflict"), (Permission, "permission"), (Network, "network"), (ApiFailed, "api-failed"), (CreateFailed, "create-failed"), (RouteFailed, "route-failed"), (TokenInvalid, "token-invalid"), (TokenStorageUnavailable, "token-storage-unavailable"), (TokenLocked, "token-locked"), (EdgeDown, "edge-down"), (DoorOff, "door-off"), (PublicUnreachable, "public-unreachable"), (PublicProtected, "public-protected"), (DeleteBusy, "delete-busy"), (DeleteFailed, "delete-failed"), (DnsCleanupFailed, "dns-cleanup-failed"), (TargetChanged, "target-changed"), (Busy, "busy"), (GuestMode, "guest-mode"), (Failed, "failed"), (Spawn, "spawn"), (NotReady, "not-ready"), (Exited, "exited"), (Auth, "auth"), (Hostkey, "hostkey"), (Refused, "refused"), (Timeout, "timeout"), (Forward, "forward"), (Negotiate, "negotiate"), (Other, "other")]);
names!(sol, ps_tunnel, ps_tunnel_name, TunnelCode, [(MissingBinary, "missing-binary"), (UnsupportedPlatform, "unsupported-platform"), (DownloadFailed, "download-failed"), (DigestMismatch, "digest-mismatch"), (BinaryBroken, "binary-broken"), (LoginRunning, "login-running"), (LoginTimeout, "login-timeout"), (LoginCancelled, "login-cancelled"), (LoginFailed, "login-failed"), (LoginNeeded, "login-needed"), (CertInvalid, "cert-invalid"), (NoZone, "no-zone"), (ZoneUnknown, "zone-unknown"), (NameInvalid, "name-invalid"), (NameTaken, "name-taken"), (DnsConflict, "dns-conflict"), (Permission, "permission"), (Network, "network"), (ApiFailed, "api-failed"), (CreateFailed, "create-failed"), (RouteFailed, "route-failed"), (TokenInvalid, "token-invalid"), (TokenStorageUnavailable, "token-storage-unavailable"), (TokenLocked, "token-locked"), (EdgeDown, "edge-down"), (DoorOff, "door-off"), (PublicUnreachable, "public-unreachable"), (PublicProtected, "public-protected"), (DeleteBusy, "delete-busy"), (DeleteFailed, "delete-failed"), (DnsCleanupFailed, "dns-cleanup-failed"), (TargetChanged, "target-changed"), (Busy, "busy"), (GuestMode, "guest-mode"), (Failed, "failed"), (Spawn, "spawn"), (NotReady, "not-ready"), (Exited, "exited"), (Auth, "auth"), (Hostkey, "hostkey"), (Refused, "refused"), (Timeout, "timeout"), (Forward, "forward"), (Negotiate, "negotiate"), (Other, "other")]);

fn flag(s: &str) -> bool { s == "1" }
fn bit(b: bool) -> char { if b { '1' } else { '0' } }

/// One info packet: `state,connections,code,check`.
fn info_h(s: &str) -> hand::Info {
    let mut p = s.split(',');
    hand::Info { state: ph::run_state(p.next().unwrap()), connections: p.next().unwrap().parse().unwrap(),
                 code: ph_code(p.next().unwrap()), public_check: ph::check(p.next().unwrap()) }
}
fn info_s(s: &str) -> sol::Info {
    let mut p = s.split(',');
    sol::Info { state: ps::run_state(p.next().unwrap()), connections: p.next().unwrap().parse().unwrap(),
                code: ps_code(p.next().unwrap()), public_check: ps::check(p.next().unwrap()) }
}
fn show_h(i: hand::Info) -> String {
    format!("{} {} {} {}", ph::run_state_name(i.state), i.connections, ph_code_name(i.code), ph::check_name(i.public_check))
}
fn show_s(i: sol::Info) -> String {
    assert!((0..=4294967295).contains(&i.connections));
    format!("{} {} {} {}", ps::run_state_name(i.state), i.connections, ps_code_name(i.code), ps::check_name(i.public_check))
}

fn check_line(line: &str) -> (String, String) {
    let mut f = line.split('\t');
    match f.next().unwrap() {
        "C" => {
            let c = f.next().unwrap();
            (ph_code_name(hand::to_run_code(ph_tunnel(c))).to_owned(), ps_code_name(sol::to_run_code(ps_tunnel(c))).to_owned())
        }
        "S" => {
            let (a, b) = (f.next().unwrap(), f.next().unwrap());
            (bit(hand::same_info(info_h(a), info_h(b))).to_string(), bit(sol::same_info(info_s(a), info_s(b))).to_string())
        }
        "W" => {
            let p: Vec<&str> = f.collect();
            let port: u32 = p[9].parse().unwrap();
            let h = hand::wanted(hand::WantFacts {
                desired_running: flag(p[0]), has_tunnel: flag(p[1]), mode: ph::mode(p[2]), stage: ph::stage(p[3]), cleanup_failed: flag(p[4]),
                has_snapshot: flag(p[5]), door_on: flag(p[6]), enabled: flag(p[7]), via: ph::via(p[8]), port });
            let s = sol::wanted(sol::WantFacts {
                desired_running: flag(p[0]), has_tunnel: flag(p[1]), mode: ps::mode(p[2]), stage: ps::stage(p[3]), cleanup_failed: flag(p[4]),
                has_snapshot: flag(p[5]), door_on: flag(p[6]), enabled: flag(p[7]), via: ps::via(p[8]), port: port as i64 });
            let show_h = match h.kind {
                hand::WantKind::Run => format!("run {} {}", h.port, ph::mode_name(h.mode)),
                hand::WantKind::Stop => format!("stop {}", ph_code_name(h.code)),
            };
            let show_s = match s.kind {
                sol::WantKind::Run => format!("run {} {}", s.port, ps::mode_name(s.mode)),
                sol::WantKind::Stop => format!("stop {}", ps_code_name(s.code)),
            };
            (show_h, show_s)
        }
        "T" => {
            let (start, state, code, timer) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap(), flag(f.next().unwrap()));
            let h = hand::next_info(info_h(start), hand::Event { state: ph::event(state), code: ph_tunnel(code) });
            let e = hand::event_effects(ph::event(state));
            let hand_text = format!("{} {}{}{}{}{}{}", show_h(h), bit(e.stop_poll), bit(e.start_poll && !timer), bit(e.reset_tries),
                                    bit(e.read_count), bit(e.check_public), bit(e.block));
            let s = sol::next_info(info_s(start), sol::Event { state: ps::event(state), code: ps_tunnel(code) });
            let e = sol::event_effects(ps::event(state));
            let sol_text = format!("{} {}{}{}{}{}{}", show_s(s), bit(e.stop_poll), bit(e.start_poll && !timer), bit(e.reset_tries),
                                   bit(e.read_count), bit(e.check_public), bit(e.block));
            (spaced(&hand_text), spaced(&sol_text))
        }
        op => panic!("unknown case {op}"),
    }
}
/// The judge prints the six effect flags separated by spaces; the harness builds them as one run of bits.
fn spaced(text: &str) -> String {
    let (head, bits) = text.rsplit_once(' ').unwrap();
    let mut out = head.to_owned();
    for b in bits.chars() { out.push(' '); out.push(b); }
    out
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

const CLOUD: [&str; 36] = ["missing-binary", "unsupported-platform", "download-failed", "digest-mismatch", "binary-broken", "login-running", "login-timeout", "login-cancelled", "login-failed", "login-needed", "cert-invalid", "no-zone", "zone-unknown", "name-invalid", "name-taken", "dns-conflict", "permission", "network", "api-failed", "create-failed", "route-failed", "token-invalid", "token-storage-unavailable", "token-locked", "edge-down", "door-off", "public-unreachable", "public-protected", "delete-busy", "delete-failed", "dns-cleanup-failed", "target-changed", "busy", "guest-mode", "failed", "-"];
const TUNNEL: [&str; 11] = ["spawn", "not-ready", "exited", "auth", "hostkey", "refused", "timeout", "forward", "negotiate", "other", "-"];

fn perf(cell: &str, lane: &str, rounds: usize) {
    macro_rules! to_run_code {
        ($m:ident, $tunnel:ident, $code:ident) => {{
            let codes: Vec<Option<$m::TunnelCode>> = CLOUD.iter().chain(TUNNEL.iter()).map(|c| $tunnel(c)).collect();
            measure(rounds, 1_000_000, |i| {
                let r = $m::to_run_code(codes[i % codes.len()]);
                r.map_or(0, |c| c as usize + 1)
            })
        }};
    }
    macro_rules! wanted {
        ($m:ident, $p:ident, $port:ty) => {{
            let modes = [$p::mode("-"), $p::mode("named"), $p::mode("token")];
            let stages = [$p::stage("none"), $p::stage("created"), $p::stage("routed")];
            let vias = [$p::via("-"), $p::via("cloudflare"), $p::via("proxy"), $p::via("ssh")];
            measure(rounds, 1_000_000, |i| {
                let w = $m::wanted($m::WantFacts {
                    desired_running: i % 13 != 0, has_tunnel: i % 17 != 0, mode: modes[i % 3], stage: stages[(i / 3) % 3],
                    cleanup_failed: i % 7 == 0, has_snapshot: i % 19 != 0, door_on: i % 5 != 0, enabled: i % 11 != 0,
                    via: vias[(i / 5) % 4], port: (i % 65536) as $port });
                w.kind as usize + w.port as usize + w.mode.map_or(0, |m| m as usize + 1) * 3 + w.code.map_or(0, |c| c as usize + 1) * 7
            })
        }};
    }
    macro_rules! next_info {
        ($m:ident, $p:ident, $tunnel:ident, $conn:ty) => {{
            let states = ["stopped", "starting", "ready", "retrying", "failed"];
            let checks = ["unknown", "checking", "ok", "protected", "unreachable"];
            let events = ["starting", "ready", "retrying", "failed", "closed"];
            let codes: Vec<Option<$m::TunnelCode>> = CLOUD.iter().chain(TUNNEL.iter()).map(|c| $tunnel(c)).collect();
            let cur: Vec<$m::Info> = (0..25).map(|k| $m::Info { state: $p::run_state(states[k % 5]), connections: (k % 4) as $conn,
                code: None, public_check: $p::check(checks[k / 5]) }).collect();
            let ev: Vec<$m::TunnelStateName> = events.iter().map(|e| $p::event(e)).collect();
            measure(rounds, 1_000_000, |i| {
                let r = $m::next_info(cur[i % 25], $m::Event { state: ev[(i / 25) % 5], code: codes[i % codes.len()] });
                r.state as usize + r.connections as usize * 8 + r.public_check as usize * 64 + r.code.map_or(0, |c| c as usize + 1) * 512
            })
        }};
    }
    macro_rules! same_info {
        ($m:ident, $p:ident, $conn:ty) => {{
            let states = ["stopped", "starting", "ready", "retrying", "failed"];
            let checks = ["unknown", "checking", "ok", "protected", "unreachable"];
            let infos: Vec<$m::Info> = (0..50).map(|k| $m::Info { state: $p::run_state(states[k % 5]), connections: (k % 3) as $conn,
                code: None, public_check: $p::check(checks[(k / 5) % 5]) }).collect();
            measure(rounds, 10_000_000, |i| usize::from($m::same_info(infos[i % 50], infos[(i / 50 + i) % 50])))
        }};
    }
    match (cell, lane) {
        ("to_run_code", "hand") => to_run_code!(hand, ph_tunnel, ph_code),
        ("to_run_code", "pruv") => to_run_code!(sol, ps_tunnel, ps_code),
        ("wanted", "hand") => wanted!(hand, ph, u32),
        ("wanted", "pruv") => wanted!(sol, ps, i64),
        ("next_info", "hand") => next_info!(hand, ph, ph_tunnel, u32),
        ("next_info", "pruv") => next_info!(sol, ps, ps_tunnel, i64),
        ("same_info", "hand") => same_info!(hand, ph, u32),
        ("same_info", "pruv") => same_info!(sol, ps, i64),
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
