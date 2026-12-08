#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::{Debug, Write};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[cfg(llvm)]
mod lane {
    use super::sol::{self, pruv_elements as abi, pruv_owned::{PruvOwned, PruvText}};
    pub use abi::{TsState, UiIn};
    pub use sol::{off_guard, open_guard, port_address, resume_human, row_kind, ts_address,
        ts_is_on, ts_phase, ts_suggested_port, GateIn, TsPhase, Wait};

    pub fn phase(p: TsPhase) -> abi::TsPhase {
        match p {
            TsPhase::Missing => abi::TsPhase::Missing,
            TsPhase::Stopped => abi::TsPhase::Stopped,
            TsPhase::NeedsLogin => abi::TsPhase::NeedsLogin,
            TsPhase::NeedsMachineAuth => abi::TsPhase::NeedsMachineAuth,
            TsPhase::Ready => abi::TsPhase::Ready,
            TsPhase::On => abi::TsPhase::On,
            TsPhase::Conflict => abi::TsPhase::Conflict,
            TsPhase::NeedsApproval => abi::TsPhase::NeedsApproval,
            TsPhase::Denied => abi::TsPhase::Denied,
            TsPhase::Error => abi::TsPhase::Error,
        }
    }
    pub fn text(s: &str) -> PruvText { PruvOwned::from_str(s) }
    pub fn option<T>(value: Option<T>) -> abi::PruvOption<T> {
        match value {
            Some(value) => abi::PruvOption::Some(value),
            None => abi::PruvOption::None,
        }
    }
    pub fn copy_target(state: TsState) -> abi::CopyTarget { sol::copy_target(state) }
    pub fn copy_kind(copy: &abi::CopyTarget) -> &'static str {
        ["Nothing", "Command", "OffCommand", "Hint"][match copy.kind {
            abi::CopyKind::Nothing => 0, abi::CopyKind::Command => 1,
            abi::CopyKind::OffCommand => 2, abi::CopyKind::Hint => 3,
        }]
    }
    pub fn describe(ui: UiIn) -> PruvOwned<abi::Item> { sol::describe(&ui) }
    pub fn menu_groups(ui: UiIn, deps: bool, has: bool, wait: Wait, copy: bool) -> PruvOwned<abi::Item> {
        sol::menu_groups(&ui, deps, has, wait, copy)
    }
    pub fn refresh_item(reading: bool) -> abi::Item { sol::refresh_item(reading) }
    pub fn item(row: &abi::Item) -> String {
        use abi::ItemKind::*;
        let kind = match row.kind {
            Missing => "Missing",
            Stopped => "Stopped",
            NeedsLogin => "NeedsLogin",
            NeedsMachineAuth => "NeedsMachineAuth",
            Ready => "Ready",
            ReadyAddress => "ReadyAddress",
            On => "On",
            OnNoAddress => "OnNoAddress",
            NotOwned => "NotOwned",
            Detail => "Detail",
            Conflict => "Conflict",
            CommandBox => "CommandBox",
            NeedsApproval => "NeedsApproval",
            Denied => "Denied",
            DeniedNoHint => "DeniedNoHint",
            Error => "Error",
            ErrorDetail => "ErrorDetail",
            HumanBox => "HumanBox",
            Download => "Download",
            Start => "Start",
            SignIn => "SignIn",
            Admin => "Admin",
            TurnOn => "TurnOn",
            TurnOff => "TurnOff",
            OpenOnPort => "OpenOnPort",
            Approval => "Approval",
            Reopen => "Reopen",
            Quit => "Quit",
            Copy => "Copy",
            Reread => "Reread",
        };
        let why = match row.why {
            abi::Why::Free => "Free", abi::Why::Locked => "Locked",
            abi::Why::Waiting => "Waiting", abi::Why::Held => "Held",
        };
        format!("{kind}:{}:{why}", u8::from(row.disabled))
    }
}

macro_rules! native_lane {
    ($name:ident, $module:ident) => {
        mod $name {
            pub use super::$module::*;
            pub fn phase(p: TsPhase) -> TsPhase { p }
            pub fn text(s: &str) -> String { s.to_owned() }
            pub fn option<T>(value: Option<T>) -> Option<T> { value }
            pub fn copy_kind(copy: &CopyTarget) -> &'static str {
                match copy.kind {
                    CopyKind::Nothing => "Nothing", CopyKind::Command => "Command",
                    CopyKind::OffCommand => "OffCommand", CopyKind::Hint => "Hint",
                }
            }
            pub fn item(row: &Item) -> String {
                format!("{:?}:{}:{:?}", row.kind, u8::from(row.disabled), row.why)
            }
        }
    };
}
native_lane!(baseline, hand);
#[cfg(not(llvm))]
native_lane!(lane, sol);

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}
fn unhex(s: &str) -> String {
    let bytes = s.as_bytes().chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}
fn optional<T>(s: &str, parse: impl FnOnce(&str) -> T) -> Option<T> {
    (s != "-").then(|| parse(s))
}
fn flag(s: &str) -> bool { s == "1" }
fn integer(s: &str) -> i64 { s.parse().unwrap() }
fn phase_name(value: Option<impl Debug>) -> String {
    value.map_or_else(|| "-".into(), |phase| format!("{phase:?}"))
}

macro_rules! get_phase {
    ($lane:ident, $name:expr) => {
        match $name {
            "Missing" => $lane::TsPhase::Missing,
            "Stopped" => $lane::TsPhase::Stopped,
            "NeedsLogin" => $lane::TsPhase::NeedsLogin,
            "NeedsMachineAuth" => $lane::TsPhase::NeedsMachineAuth,
            "Ready" => $lane::TsPhase::Ready,
            "On" => $lane::TsPhase::On,
            "Conflict" => $lane::TsPhase::Conflict,
            "NeedsApproval" => $lane::TsPhase::NeedsApproval,
            "Denied" => $lane::TsPhase::Denied,
            "Error" => $lane::TsPhase::Error,
            other => panic!("unknown phase {other}"),
        }
    };
}

macro_rules! state {
    ($lane:ident, $phase:expr, $has:expr, $p:expr, $owned:expr, $suggested:expr,
        $https:expr, $address:expr, $cmd:expr, $off:expr, $proxy:expr, $approval:expr,
        $hint:expr, $detail:expr) => {
        $lane::TsState {
            has: $has, phase: $lane::phase($phase),
            serve_port: $lane::option($p), owned: $lane::option($owned),
            suggested_port: $lane::option($suggested), https_allowed: $lane::option($https),
            address: $lane::option($address.map($lane::text)),
            command: $lane::text($cmd), off_command: $lane::text($off),
            existing_proxy: $lane::option($proxy.map($lane::text)),
            approval_url: $lane::option($approval.map($lane::text)),
            hint: $lane::option($hint.map($lane::text)),
            detail: $lane::option($detail.map($lane::text)),
        }
    };
}
macro_rules! ui {
    ($lane:ident, $phase:expr, $mask:expr, $confirming:expr, $facts:expr) => {{
        let mask: usize = $mask;
        let [has_address, not_owned, has_detail, has_port, has_approval, has_hint, has_up_hint] = $facts;
        $lane::UiIn {
            phase: $lane::phase($phase), locked: mask & 1 != 0, flowing: mask & 2 != 0,
            busy: mask & 4 != 0, waiting: mask & 8 != 0, has_box: mask & 16 != 0,
            has_hint, reading: mask & 64 != 0, confirming: $confirming,
            has_address, not_owned, has_detail, has_port, has_approval, has_up_hint,
        }
    }};
}

macro_rules! evaluate {
    ($lane:ident, $buffer:ident, $f:expr) => {{
        let f = $f;
        if f[0] == "port" {
            let output = $lane::port_address(&unhex(f[1]), &unhex(f[2]), flag(f[3]),
                optional(f[4], integer), integer(f[5]));
            hex(output.$buffer())
        } else {
            assert_eq!(f[0], "ui");
            let phase = get_phase!($lane, f[1]);
            let mask: usize = f[2].parse().unwrap();
            let has = flag(f[3]);
            let deps = flag(f[4]);
            let confirming = flag(f[5]);
            let wait = || $lane::Wait {
                present: flag(f[7]), expired: flag(f[8]), can_reopen: flag(f[9]),
            };
            let owned = optional(f[12], flag);
            let suggested = optional(f[13], integer);
            let address = optional(f[15], unhex);
            let command = unhex(f[16]);
            let off = unhex(f[17]);
            let proxy = optional(f[18], unhex);
            let approval = optional(f[19], unhex);
            let hint = optional(f[20], unhex);
            let detail = optional(f[21], unhex);
            let make_state = || state!($lane, phase, has, optional(f[11], integer), owned,
                suggested, optional(f[14], flag), address.as_deref(), &command, &off,
                proxy.as_deref(), approval.as_deref(), hint.as_deref(), detail.as_deref());
            let nonempty = |s: &Option<String>| s.as_ref().is_some_and(|s| !s.is_empty());
            let make_ui = || ui!($lane, phase, mask, confirming, [
                nonempty(&address), owned == Some(false), nonempty(&detail), suggested.is_some(),
                nonempty(&approval), nonempty(&hint), f[10] != "-" && !f[10].is_empty(),
            ]);
            let gate = || $lane::GateIn { has_deps: deps, has_state: has, confirming,
                locked: mask & 1 != 0, flowing: mask & 2 != 0, busy: mask & 4 != 0 };
            let reading = mask & 64 != 0;
            let phase_out = phase_name($lane::ts_phase(&make_state()));
            let address_out = $lane::ts_address(make_state()).map_or_else(|| "-".into(), |s| hex(s.as_bytes()));
            let is_on = u8::from($lane::ts_is_on(&make_state()));
            let port = $lane::ts_suggested_port(&make_state()).map_or_else(|| "-".into(), |p| p.to_string());
            let open = $lane::open_guard(gate());
            let off = $lane::off_guard(gate(), owned);
            let resume = phase_name($lane::resume_human(has, phase, flag(f[6])));
            let copy = $lane::copy_target(make_state());
            let copy_bytes = copy.text.$buffer();
            let copy_out = format!("{}:{}", $lane::copy_kind(&copy), hex(copy_bytes));
            let row = $lane::row_kind(has, reading);
            let desc = if has {
                $lane::describe(make_ui()).as_slice().iter().map($lane::item).collect::<Vec<_>>().join(",")
            } else { String::new() };
            let refresh = $lane::item(&$lane::refresh_item(reading));
            let menu = $lane::menu_groups(make_ui(), deps, has, wait(), !copy_bytes.is_empty());
            let menu = menu.as_slice().iter().map($lane::item).collect::<Vec<_>>().join(",");
            format!("{phase_out};{address_out};{is_on};{port};{open:?};{off:?};{resume};{copy_out};{row:?};{desc};{refresh};{menu}")
        }
    }};
}

fn measure<I, O>(rounds: usize, mut setup: impl FnMut(usize) -> I, mut call: impl FnMut(I) -> O) {
    const BATCH: usize = 128;
    let mut times = Vec::with_capacity((rounds - 1) / BATCH + 1);
    let mut inputs = Vec::with_capacity(BATCH);
    let mut allocs = 0;
    for offset in (0..rounds).step_by(BATCH) {
        let size = BATCH.min(rounds - offset);
        inputs.extend((offset..offset + size).map(|i| black_box(setup(i))));
        let before = ALLOCS.load(Relaxed);
        let start = Instant::now();
        for input in inputs.drain(..) {
            drop(black_box(call(input)));
        }
        let elapsed = start.elapsed();
        allocs += ALLOCS.load(Relaxed) - before;
        times.push(elapsed.as_nanos() as f64 / size as f64);
    }
    times.sort_unstable_by(f64::total_cmp);
    println!(r#"{{"median_ns":{},"allocs_per_call":{}}}"#, times[times.len() / 2], allocs as f64 / rounds as f64);
}

macro_rules! smoke {
    ($lane:ident, $cell:expr, $rounds:expr) => {{
        let phases = [$lane::TsPhase::Missing, $lane::TsPhase::Stopped, $lane::TsPhase::NeedsLogin, $lane::TsPhase::NeedsMachineAuth, $lane::TsPhase::Ready, $lane::TsPhase::On, $lane::TsPhase::Conflict, $lane::TsPhase::NeedsApproval, $lane::TsPhase::Denied, $lane::TsPhase::Error];
        let origins: Vec<_> = (0..=256).map(|n| {
            if n < 9 { "x".repeat(n) } else { "https://".to_owned() + &"x".repeat(n - 8) }
        }).collect();
        let fixture = |i: usize| {
            let mask = i % 128;
            let phase = phases[i / 128 % phases.len()];
            ui!($lane, phase, mask, mask & 32 != 0, [
                mask & 1 != 0, mask & 2 != 0, mask & 4 != 0, mask & 8 != 0,
                mask & 16 != 0, mask & 32 != 0, mask & 64 != 0,
            ])
        };
        match $cell {
            "port_address" => measure($rounds, |i| {
                let input = &origins[i % origins.len()];
                let ports = [-1, 0, 1, 443, 65535, 65536];
                (input.as_str(), ports[i % ports.len()])
            }, |(input, port)| $lane::port_address(input, input, input.len() >= 9, Some(443), port)),
            "describe" => measure($rounds, fixture, $lane::describe),
            "menu_groups" => measure($rounds, |i| (fixture(i), i % 128), |(ui, mask)| {
                $lane::menu_groups(ui, true, mask & 1 == 0, $lane::Wait {
                    present: mask & 16 != 0, expired: mask & 32 != 0, can_reopen: mask & 64 != 0,
                }, mask & 8 != 0)
            }),
            "copy_target" => measure($rounds, |i| {
                let phase = phases[i / 128 % phases.len()];
                state!($lane, phase, true, Some(443), Some(false), Some(8443), None,
                    Some("https://machine.ts.net"), "tailscale serve --bg", "tailscale serve off",
                    None::<&str>, None::<&str>, (i & 1 == 0).then_some("operator hint"), None::<&str>)
            }, $lane::copy_target),
            other => panic!("unknown smoke cell {other}"),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
                let fields: Vec<_> = line.split('\t').collect();
                let hand = evaluate!(baseline, as_bytes, &fields);
                #[cfg(not(llvm))]
                let pruv = evaluate!(lane, as_bytes, &fields);
                #[cfg(llvm)]
                let pruv = evaluate!(lane, as_slice, &fields);
                println!("{hand}|{pruv}");
            }
        }
        "perf" => {
            let rounds = args[2].parse().unwrap();
            assert!(rounds > 0);
            match args[3].as_str() {
                "hand" => smoke!(baseline, args[4].as_str(), rounds),
                "pruv" => smoke!(lane, args[4].as_str(), rounds),
                other => panic!("unknown lane {other}"),
            }
        }
        other => panic!("unknown mode {other}"),
    }
}
