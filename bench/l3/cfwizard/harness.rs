#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, Read};
use std::time::Instant;

#[cfg(pruv_llvm)]
use sol::pruv_elements as abi;
#[cfg(not(pruv_llvm))]
use sol as abi;

type Fields<'a> = std::str::SplitWhitespace<'a>;

fn next<'a>(f: &mut Fields<'a>) -> &'a str {
    f.next().expect("missing input field")
}

fn flag(f: &mut Fields<'_>) -> bool {
    match next(f) {
        "0" => false,
        "1" => true,
        value => panic!("invalid flag {value}"),
    }
}

fn unhex(value: &str) -> String {
    let digits = value.strip_prefix('s').unwrap();
    assert_eq!(digits.len() % 2, 0);
    String::from_utf8((0..digits.len()).step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::from("s");
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

#[cfg(pruv_llvm)]
fn port_hex(value: sol::pruv_owned::PruvOwned<u8>) -> String { hex(value.as_slice()) }
#[cfg(not(pruv_llvm))]
fn port_hex(value: String) -> String { hex(value.as_bytes()) }

fn optional<T>(value: &str, parse: impl FnOnce(&str) -> T) -> Option<T> {
    (value != "-").then(|| parse(value))
}

fn addresses(f: &mut Fields<'_>) -> Vec<String> {
    let n = next(f).parse::<usize>().unwrap();
    (0..n).map(|_| unhex(next(f))).collect()
}

// Parse a wire token into the corresponding type in either implementation.
macro_rules! wire_input {
    ($name:ident, $ty:ident, $($token:literal => $variant:ident),+ $(,)?) => {
        macro_rules! $name {
            ($m:ident, $value:expr) => {
                match $value {
                    $($token => $m::$ty::$variant,)+
                    bad => panic!("invalid {}: {bad}", stringify!($ty)),
                }
            }
        }
    };
}

wire_input!(code, CfCode,
    "missing-binary" => MissingBinary,
    "unsupported-platform" => UnsupportedPlatform,
    "download-failed" => DownloadFailed,
    "digest-mismatch" => DigestMismatch,
    "binary-broken" => BinaryBroken,
    "login-running" => LoginRunning,
    "login-timeout" => LoginTimeout,
    "login-cancelled" => LoginCancelled,
    "login-failed" => LoginFailed,
    "login-needed" => LoginNeeded,
    "cert-invalid" => CertInvalid,
    "no-zone" => NoZone,
    "zone-unknown" => ZoneUnknown,
    "name-invalid" => NameInvalid,
    "name-taken" => NameTaken,
    "dns-conflict" => DnsConflict,
    "permission" => Permission,
    "network" => Network,
    "api-failed" => ApiFailed,
    "create-failed" => CreateFailed,
    "route-failed" => RouteFailed,
    "token-invalid" => TokenInvalid,
    "token-storage-unavailable" => TokenStorageUnavailable,
    "token-locked" => TokenLocked,
    "edge-down" => EdgeDown,
    "door-off" => DoorOff,
    "public-unreachable" => PublicUnreachable,
    "public-protected" => PublicProtected,
    "delete-busy" => DeleteBusy,
    "delete-failed" => DeleteFailed,
    "dns-cleanup-failed" => DnsCleanupFailed,
    "target-changed" => TargetChanged,
    "busy" => Busy,
    "guest-mode" => GuestMode,
    "failed" => Failed,
);
wire_input!(mode, Mode, "token" => Token, "named" => Named);
wire_input!(stage, Stage, "none" => Unset, "created" => Created, "routed" => Routed);
wire_input!(state, RunState, "stopped" => Stopped, "starting" => Starting, "ready" => Ready,
    "retrying" => Retrying, "failed" => Failed);
wire_input!(check, Check, "unknown" => Unknown, "checking" => Checking, "ok" => Passed,
    "protected" => Protected, "unreachable" => Unreachable);

macro_rules! retry_wire {
    ($m:ident, $out:expr) => {
        match $out {
            $m::RetryKind::Plain => "plain",
            $m::RetryKind::Login => "remote.cf.retry.login",
            $m::RetryKind::Rename => "remote.cf.retry.rename",
            $m::RetryKind::Check => "remote.cf.retry.check",
        }
    };
}

macro_rules! mode_wire {
    ($m:ident, $out:expr) => {
        match $out { None => "-", Some($m::Mode::Token) => "token", Some($m::Mode::Named) => "named" }
    };
}

macro_rules! flags_wire {
    ($out:expr) => {{
        let flags = $out;
        format!("{}|{}|{}|{}", flags.blocked.expect("blocked code") as usize,
            u8::from(flags.force_login), u8::from(flags.domain_needed), u8::from(flags.rename_needed))
    }};
}

macro_rules! steps_wire {
    ($m:ident, $out:expr) => {
        $out.as_slice().iter().map(|step| {
            let id = match step.id {
                $m::StepId::Bin => "bin",
                $m::StepId::Token => "token",
                $m::StepId::Door => "door",
                $m::StepId::Run => "run",
                $m::StepId::Check => "check",
                $m::StepId::Login => "login",
                $m::StepId::Create => "create",
            };
            format!("cf-{id}:{}", u8::from(step.done))
        }).collect::<Vec<_>>().join(",")
    };
}

macro_rules! run_wire {
    ($m:ident, $out:expr) => {
        run_text(&format!("{:?}", $out))
    };
}

fn run_text(debug: &str) -> String {
    match debug.strip_prefix("Ready(").and_then(|rest| rest.strip_suffix(')')) {
        Some(count) => format!("ready|{count}"),
        None => debug.to_ascii_lowercase(),
    }
}

#[derive(Clone, Copy)]
enum Lane { Cases, Hand, Port }

const REPEATS: u128 = 64;

fn time<T>(mut call: impl FnMut() -> T) -> u128 {
    let start = Instant::now();
    for _ in 0..REPEATS { black_box(call()); }
    start.elapsed().as_nanos()
}

fn pair(h: impl std::fmt::Display, p: impl std::fmt::Display) -> String {
    format!("{h}\t{p}")
}

fn row(line: &str, lane: Lane) -> (String, u128) {
    let mut f = line.split_whitespace();
    macro_rules! lanes {
        ($h:expr, $p:expr, |$hand:ident, $port:ident| $wire:expr) => {{
            assert!(f.next().is_none());
            match lane {
                Lane::Cases => { let $hand = $h; let $port = $p; ($wire, 0) }
                Lane::Hand => (String::new(), time(|| $h)),
                Lane::Port => (String::new(), time(|| $p)),
            }
        }};
    }
    match next(&mut f) {
        "code_of" => {
            let raw = unhex(next(&mut f));
            lanes!(hand::code_of(black_box(&raw)), sol::code_of(black_box(&raw)),
                |h, p| pair(h as usize, p as usize))
        }
        "retry_kind" => {
            let blocked = next(&mut f);
            lanes!(hand::retry_kind(optional(blocked, |s| code!(hand, s))),
                sol::retry_kind(optional(blocked, |s| code!(sol, s))),
                |h, p| pair(retry_wire!(hand, h), retry_wire!(sol, p)))
        }
        "block_flags" => {
            let blocked = next(&mut f);
            let force_login = flag(&mut f);
            let domain_needed = flag(&mut f);
            let rename_needed = flag(&mut f);
            let code = next(&mut f);
            let h = hand::BlockFlags {
                blocked: optional(blocked, |s| code!(hand, s)), force_login, domain_needed, rename_needed,
            };
            let p = sol::BlockFlags {
                blocked: optional(blocked, |s| code!(sol, s)), force_login, domain_needed, rename_needed,
            };
            lanes!(hand::block_flags(h, code!(hand, code)), sol::block_flags(p, code!(sol, code)),
                |h, p| pair(flags_wire!(h), flags_wire!(p)))
        }
        "route_saved" => {
            let enabled = flag(&mut f);
            let via = flag(&mut f);
            let host = unhex(next(&mut f));
            let rows = addresses(&mut f);
            lanes!(hand::route_saved(black_box(enabled), black_box(via), black_box(&rows), black_box(&host)),
                sol::route_saved(black_box(enabled), black_box(via), black_box(&rows), black_box(&host)),
                |h, p| pair(u8::from(h), u8::from(p)))
        }
        "step_defs" => {
            let (h, p) = if flag(&mut f) {
                let found = flag(&mut f);
                let mode = next(&mut f);
                let logged_in = flag(&mut f);
                let stage = next(&mut f);
                let run = next(&mut f);
                let connections = next(&mut f).parse::<i64>().unwrap();
                let check = next(&mut f);
                let token_saved = flag(&mut f);
                macro_rules! record {
                    ($m:ident) => {
                        $m::CfState { found, mode: optional(mode, |s| mode!($m, s)), logged_in,
                            stage: stage!($m, stage), run: state!($m, run), connections,
                            check: check!($m, check), token_saved }
                    };
                }
                (Some(record!(hand)), Some(record!(sol)))
            } else { (None, None) };
            let host = optional(next(&mut f), unhex);
            let rows = addresses(&mut f);
            let off = flag(&mut f);
            let enabled = flag(&mut f);
            let via = flag(&mut f);
            let branch = next(&mut f);
            let waiting = flag(&mut f);
            let hb = mode!(hand, branch);
            let pb = mode!(sol, branch);
            lanes!(hand::step_defs(black_box(h), black_box(host.as_deref()), black_box(&rows),
                        black_box(off), black_box(enabled), black_box(via), black_box(hb), black_box(waiting)),
                sol::step_defs(black_box(p), black_box(&host), black_box(&rows),
                        black_box(off), black_box(enabled), black_box(via), black_box(pb), black_box(waiting)),
                |h, p| pair(steps_wire!(hand, h), steps_wire!(abi, p)))
        }
        "other_mode" => {
            let current = next(&mut f);
            let branch = next(&mut f);
            lanes!(hand::other_mode(optional(current, |s| mode!(hand, s)), mode!(hand, branch)),
                sol::other_mode(optional(current, |s| mode!(sol, s)), mode!(sol, branch)),
                |h, p| pair(mode_wire!(hand, h), mode_wire!(sol, p)))
        }
        "normalize_host" => {
            let raw = unhex(next(&mut f));
            lanes!(hand::normalize_host(black_box(&raw)), sol::normalize_host(black_box(&raw)),
                |h, p| pair(hex(h.as_bytes()), port_hex(p)))
        }
        "public_host" => {
            let raw = unhex(next(&mut f));
            lanes!(hand::public_host(&raw), sol::public_host(&raw), |h, p| pair(u8::from(h), u8::from(p)))
        }
        "token_inputs_ready" => {
            let mode = next(&mut f);
            let saved = flag(&mut f);
            let present = flag(&mut f);
            let raw = unhex(next(&mut f));
            lanes!(hand::token_inputs_ready(optional(mode, |s| mode!(hand, s)), saved, present, &raw),
                sol::token_inputs_ready(optional(mode, |s| mode!(sol, s)), saved, present, &raw),
                |h, p| pair(u8::from(h), u8::from(p)))
        }
        "checked_ok" => {
            let check = next(&mut f);
            lanes!(hand::checked_ok(optional(check, |s| check!(hand, s))),
                sol::checked_ok(optional(check, |s| check!(sol, s))),
                |h, p| pair(u8::from(h), u8::from(p)))
        }
        "check_settled" => {
            let check = next(&mut f);
            lanes!(hand::check_settled(check!(hand, check)), sol::check_settled(check!(sol, check)),
                |h, p| pair(u8::from(h), u8::from(p)))
        }
        "create_fields_in_row" => {
            let branch = next(&mut f);
            let domain = flag(&mut f);
            let rename = flag(&mut f);
            let mode = next(&mut f);
            let stage = next(&mut f);
            lanes!(hand::create_fields_in_row(mode!(hand, branch), domain, rename,
                    optional(mode, |s| mode!(hand, s)), stage!(hand, stage)),
                sol::create_fields_in_row(mode!(sol, branch), domain, rename,
                    optional(mode, |s| mode!(sol, s)), stage!(sol, stage)),
                |h, p| pair(u8::from(h), u8::from(p)))
        }
        "run_line" => {
            let state = next(&mut f);
            let n = next(&mut f).parse().unwrap();
            lanes!(hand::run_line(state!(hand, state), n), sol::run_line(state!(sol, state), n),
                |h, p| pair(run_wire!(hand, h), run_wire!(abi, p)))
        }
        bad => panic!("unknown operation {bad}"),
    }
}

fn main() {
    let mut data = String::new();
    io::stdin().read_to_string(&mut data).unwrap();
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in data.lines() { println!("{}", row(line, Lane::Cases).0); }
        }
        "perf" => {
            let lane = match args[3].as_str() { "hand" => Lane::Hand, "pruv" => Lane::Port, _ => panic!("unknown lane") };
            let ns: u128 = data.lines().map(|line| {
                assert_eq!(line.split_whitespace().next(), Some(args[2].as_str()));
                row(line, lane).1
            }).sum();
            println!("{}", ns / REPEATS);
        }
        _ => panic!("expected cases or perf"),
    }
}
