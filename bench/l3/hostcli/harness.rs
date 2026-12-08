#![allow(dead_code, unused_imports, unused_macros)]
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
fn strs(p: &mut Words) -> Vec<String> { (0..num(p)).map(|_| s(p)).collect() }
fn int_opt(p: &mut Words) -> Option<i64> { word(p).parse().ok() }
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn hexlist(v: &[String]) -> String { if v.is_empty() { "_".into() } else { v.iter().map(|t| hex(t)).collect::<Vec<_>>().join(",") } }
fn opt_hex(o: &Option<String>) -> String { o.as_ref().map_or("-".to_string(), |t| hex(t)) }
fn tunnel_of(t: &str) -> hand::Tunnel { match t { "t" => hand::Tunnel::Tailscale, "c" => hand::Tunnel::Cloudflare, _ => hand::Tunnel::Neither } }
fn via_in(t: &str) -> Option<hand::CfVia> { match t { "c" => Some(hand::CfVia::Cloudflare), "p" => Some(hand::CfVia::Proxy), _ => None } }
fn via_out(v: Option<hand::CfVia>) -> &'static str { match v { None => "n", Some(hand::CfVia::Cloudflare) => "c", Some(hand::CfVia::Proxy) => "p" } }

// Host answer of tunnelOfAddress (not ported, wizardsteps README): channelOrigin, then hostname.endsWith('.ts.net').
fn host_tunnel(address: &str) -> hand::Tunnel {
    match hand::channel_origin(address) {
        None => hand::Tunnel::Neither,
        Some(o) => {
            let host = &o["https://".len()..];
            let host = host.split(':').next().unwrap();
            if host.ends_with(".ts.net") { hand::Tunnel::Tailscale } else { hand::Tunnel::Cloudflare }
        }
    }
}

macro_rules! conv {
    ($x:expr, $fm:ident, $tm:path, $E:ident, $($v:ident),*) => {{ use $tm as to; match $x { $($fm::$E::$v => to::$E::$v),* } }};
}

// One surface over hand Rust and the two Pruv back ends. Inputs are converted to each lane's own types before any timed
// call (`Flags`, `Tunnels`, ...); outputs come back as hand types for the answer text. `p_*` are the perf forms: the work and
// a checksum, with no conversion.
trait Lane {
    type Flags; type Tunnels; type Bindings; type Cur; type Engines;
    fn flags(r: &[hand::FlagRow]) -> Self::Flags;
    fn tunnels(t: &[hand::Tunnel]) -> Self::Tunnels;
    fn bindings(b: &[hand::BindingRow]) -> Self::Bindings;
    fn current(c: &hand::Current) -> Self::Cur;
    fn engines(e: &[hand::EngineIn]) -> Self::Engines;
    fn parse(argv: &Vec<String>) -> hand::Args;
    fn require(f: &Self::Flags, name: &str) -> Option<String>;
    fn addr(f: &Self::Flags) -> hand::AddrOut;
    fn via(f: &Self::Flags, t: &Self::Tunnels) -> hand::ViaOut;
    fn cf(t: &Self::Tunnels, b: &Self::Bindings) -> bool;
    fn plan(c: &Self::Cur, op: hand::Op, given: &Vec<String>, via: Option<hand::CfVia>, init: bool) -> hand::Plan;
    fn opened(before: &Vec<String>, resolved: &Vec<String>, rb: usize, left: usize) -> Vec<hand::Opened>;
    fn stop(origins: &Vec<String>) -> String;
    fn dropped(origins: &Vec<String>, has: bool, bindings: &Vec<String>) -> hand::Dropped;
    fn configured(stored: &str, t: &Self::Tunnels, ok: bool, b: &Self::Bindings) -> hand::Configured;
    fn cleanup(revoked: bool, credential: bool, id_text: bool, origin: &str, saved: Option<i64>, now: Option<i64>) -> Option<hand::Reason>;
    fn not_running(e: &str) -> bool;
    fn steps(have: bool, e: &Self::Engines, user: &str) -> Vec<hand::StepOut>;
    fn backup(folder: &str, st: hand::StatFact, m: hand::FileFact, c: hand::ContentFact, why: &str) -> hand::BackupOut;
    fn p_parse(argv: &Vec<String>) -> usize;
    fn p_plan(c: &Self::Cur, op: hand::Op, given: &Vec<String>, via: Option<hand::CfVia>) -> usize;
    fn p_opened(before: &Vec<String>, resolved: &Vec<String>) -> usize;
    fn p_steps(e: &Self::Engines, user: &str) -> usize;
    fn p_via(f: &Self::Flags, t: &Self::Tunnels) -> usize;
    fn p_cleanup(origin: &str, saved: Option<i64>, now: Option<i64>) -> usize;
    fn p_backup(folder: &str, why: &str) -> usize;
}

macro_rules! native_lane {
    ($lane:ident, $m:ident) => {
        struct $lane;
        impl Lane for $lane {
            type Flags = Vec<$m::FlagRow>; type Tunnels = Vec<$m::TunnelRow>; type Bindings = Vec<$m::BindingRow>; type Cur = $m::Current; type Engines = Vec<$m::EngineIn>;
            fn flags(r: &[hand::FlagRow]) -> Self::Flags {
                r.iter().map(|f| $m::FlagRow { key: f.key.clone(), value: match &f.value { hand::FlagVal::On => $m::FlagVal::On, hand::FlagVal::Text(v) => $m::FlagVal::Text(v.clone()) } }).collect()
            }
            fn tunnels(t: &[hand::Tunnel]) -> Self::Tunnels { t.iter().map(|&k| $m::TunnelRow { kind: conv!(k, hand, $m, Tunnel, Tailscale, Cloudflare, Neither) }).collect() }
            fn bindings(b: &[hand::BindingRow]) -> Self::Bindings {
                b.iter().map(|r| $m::BindingRow { origin: r.origin.clone(), tunnel: conv!(r.tunnel, hand, $m, Tunnel, Tailscale, Cloudflare, Neither) }).collect()
            }
            fn current(c: &hand::Current) -> Self::Cur {
                $m::Current { addresses: c.addresses.clone(), via: c.via.map(|v| conv!(v, hand, $m, CfVia, Cloudflare, Proxy)), enabled: c.enabled, binding_origins: c.binding_origins.clone(), cf_origin: c.cf_origin }
            }
            fn engines(e: &[hand::EngineIn]) -> Self::Engines {
                e.iter().map(|r| $m::EngineIn { engine: r.engine.clone(), state: r.state.clone(), available: r.available, version: r.version.clone(), detail: r.detail.clone() }).collect()
            }
            fn parse(argv: &Vec<String>) -> hand::Args {
                let a = $m::parse_args(argv);
                hand::Args { positional: a.positional, flags: a.flags.into_iter().map(|f| hand::FlagRow { key: f.key, value: match f.value { $m::FlagVal::On => hand::FlagVal::On, $m::FlagVal::Text(v) => hand::FlagVal::Text(v) } }).collect() }
            }
            fn require(f: &Self::Flags, name: &str) -> Option<String> { $m::require_flag(f, name) }
            fn addr(f: &Self::Flags) -> hand::AddrOut {
                let r = $m::address_list(f);
                hand::AddrOut { err: conv!(r.err, $m, hand, AddrErr, Fine, Usage, BadItem, TooMany), item: r.item, origins: r.origins }
            }
            fn via(f: &Self::Flags, t: &Self::Tunnels) -> hand::ViaOut {
                let r = $m::check_via(f, t);
                hand::ViaOut { err: conv!(r.err, $m, hand, ViaErr, Fine, Missing, Bad, NotExternal), via: r.via.map(|v| conv!(v, $m, hand, CfVia, Cloudflare, Proxy)) }
            }
            fn cf(t: &Self::Tunnels, b: &Self::Bindings) -> bool { $m::has_cloudflare_tunnel_origin(t, b) }
            fn plan(c: &Self::Cur, op: hand::Op, given: &Vec<String>, via: Option<hand::CfVia>, init: bool) -> hand::Plan {
                let r = $m::plan_addresses(c, conv!(op, hand, $m, Op, Add, Remove, Via), given, via.map(|v| conv!(v, hand, $m, CfVia, Cloudflare, Proxy)), init);
                hand::Plan {
                    err: conv!(r.err, $m, hand, PlanErr, Fine, ViaUsage, ViaBlocked, TooMany, ViaMismatch), addresses: r.addresses,
                    removed_addresses: r.removed_addresses, removed_bindings: r.removed_bindings, kept_bindings: r.kept_bindings,
                    via: r.via.map(|v| conv!(v, $m, hand, CfVia, Cloudflare, Proxy)), enabled: r.enabled, changed: r.changed, notice: r.notice,
                }
            }
            fn opened(before: &Vec<String>, resolved: &Vec<String>, rb: usize, left: usize) -> Vec<hand::Opened> {
                $m::newly_opened(before, resolved, rb, left).into_iter().map(|o| hand::Opened { origin: o.origin, reason: conv!(o.reason, $m, hand, OpenReason, LastBinding, Recomputed) }).collect()
            }
            fn stop(origins: &Vec<String>) -> String { $m::newly_opened_stop(origins) }
            fn dropped(origins: &Vec<String>, has: bool, bindings: &Vec<String>) -> hand::Dropped {
                let r = $m::drop_bindings(origins, has, bindings);
                hand::Dropped { action: conv!(r.action, $m, hand, DropAction, Untouched, Kept, Removed), kept: r.kept }
            }
            fn configured(stored: &str, t: &Self::Tunnels, ok: bool, b: &Self::Bindings) -> hand::Configured {
                let r = $m::configured(stored, t, ok, b);
                hand::Configured { via: r.via.map(|v| conv!(v, $m, hand, CfVia, Cloudflare, Proxy)), origins: r.origins }
            }
            fn cleanup(revoked: bool, credential: bool, id_text: bool, origin: &str, saved: Option<i64>, now: Option<i64>) -> Option<hand::Reason> {
                $m::cleanup_reason(revoked, credential, id_text, origin, saved, now).map(|r| conv!(r, $m, hand, Reason, NoRecord, NotValid, IdChanged))
            }
            fn not_running(e: &str) -> bool { $m::is_host_not_running(e) }
            fn steps(have: bool, e: &Self::Engines, user: &str) -> Vec<hand::StepOut> {
                $m::describe_engine_steps(have, e, user).into_iter().map(|r| hand::StepOut { engine: r.engine, ready: r.ready, state: r.state, line: r.line }).collect()
            }
            fn backup(folder: &str, st: hand::StatFact, m: hand::FileFact, c: hand::ContentFact, why: &str) -> hand::BackupOut {
                let r = $m::backup_verdict(folder, conv!(st, hand, $m, StatFact, Dir, NotDir, Absent, Failed), conv!(m, hand, $m, FileFact, Present, Absent, Failed), conv!(c, hand, $m, ContentFact, Good, Bad, Failed), why);
                hand::BackupOut { kind: conv!(r.kind, $m, hand, BackupKind, Done, Failed, Unknown), error: r.error, detail: r.detail }
            }
            fn p_parse(argv: &Vec<String>) -> usize { let a = $m::parse_args(argv); a.positional.len() * 1000 + a.flags.len() }
            fn p_plan(c: &Self::Cur, op: hand::Op, given: &Vec<String>, via: Option<hand::CfVia>) -> usize {
                let r = $m::plan_addresses(c, conv!(op, hand, $m, Op, Add, Remove, Via), given, via.map(|v| conv!(v, hand, $m, CfVia, Cloudflare, Proxy)), false);
                r.addresses.len() + r.removed_bindings.len() * 100 + r.kept_bindings.len() * 10000 + r.changed as usize + r.notice.map_or(0, |t| t.len())
            }
            fn p_opened(before: &Vec<String>, resolved: &Vec<String>) -> usize { $m::newly_opened(before, resolved, 1, 0).len() }
            fn p_steps(e: &Self::Engines, user: &str) -> usize { $m::describe_engine_steps(true, e, user).iter().map(|r| r.line.len()).sum() }
            fn p_via(f: &Self::Flags, t: &Self::Tunnels) -> usize { $m::check_via(f, t).via.is_some() as usize }
            fn p_cleanup(origin: &str, saved: Option<i64>, now: Option<i64>) -> usize { $m::cleanup_reason(false, true, true, origin, saved, now).is_some() as usize }
            fn p_backup(folder: &str, why: &str) -> usize {
                $m::backup_verdict(folder, $m::StatFact::Dir, $m::FileFact::Present, $m::ContentFact::Failed, why).error.map_or(0, |t| t.len())
            }
        }
    };
}
native_lane!(HandLane, hand);
#[cfg(not(llvm))]
native_lane!(SolLane, sol);

#[cfg(llvm)]
struct SolLane;
#[cfg(llvm)]
mod llvm_lane {
    use super::*;
    use crate::sol::{self, pruv_elements as pe, pruv_owned::PruvOwned};
    fn own(t: &PruvOwned<u8>) -> String { String::from_utf8(t.as_slice().to_vec()).unwrap() }
    fn pown(o: &pe::PruvOption<PruvOwned<u8>>) -> Option<String> { match o { pe::PruvOption::None => None, pe::PruvOption::Some(t) => Some(own(t)) } }
    fn list(w: &PruvOwned<PruvOwned<u8>>) -> Vec<String> { w.as_slice().iter().map(own).collect() }
    fn plist(v: &[String]) -> PruvOwned<PruvOwned<u8>> { let mut o = PruvOwned::with_capacity(v.len()); for t in v { o.push(PruvOwned::from_str(t)); } o }
    fn text(t: PruvOwned<u8>) -> String { t.into_string().unwrap() }
    fn tun(k: hand::Tunnel) -> pe::Tunnel { conv!(k, hand, pe, Tunnel, Tailscale, Cloudflare, Neither) }
    fn pvia(v: &pe::PruvOption<pe::CfVia>) -> Option<hand::CfVia> { match v { pe::PruvOption::None => None, pe::PruvOption::Some(x) => Some(conv!(*x, pe, hand, CfVia, Cloudflare, Proxy)) } }
    fn svia(v: Option<hand::CfVia>) -> Option<sol::CfVia> { v.map(|x| conv!(x, hand, sol, CfVia, Cloudflare, Proxy)) }
    fn sop(op: hand::Op) -> sol::Op { conv!(op, hand, sol, Op, Add, Remove, Via) }
    impl Lane for SolLane {
        type Flags = PruvOwned<pe::FlagRow>; type Tunnels = PruvOwned<pe::TunnelRow>; type Bindings = PruvOwned<pe::BindingRow>; type Cur = pe::Current; type Engines = PruvOwned<pe::EngineIn>;
        fn flags(r: &[hand::FlagRow]) -> Self::Flags {
            let mut o = PruvOwned::with_capacity(r.len());
            for f in r { o.push(pe::FlagRow { key: PruvOwned::from_str(&f.key), value: match &f.value { hand::FlagVal::On => pe::FlagVal::On, hand::FlagVal::Text(v) => pe::FlagVal::Text(PruvOwned::from_str(v)) } }); }
            o
        }
        fn tunnels(t: &[hand::Tunnel]) -> Self::Tunnels { let mut o = PruvOwned::with_capacity(t.len()); for &k in t { o.push(pe::TunnelRow { kind: tun(k) }); } o }
        fn bindings(b: &[hand::BindingRow]) -> Self::Bindings {
            let mut o = PruvOwned::with_capacity(b.len());
            for r in b { o.push(pe::BindingRow { origin: PruvOwned::from_str(&r.origin), tunnel: tun(r.tunnel) }); }
            o
        }
        fn current(c: &hand::Current) -> Self::Cur {
            let via = match c.via { None => pe::PruvOption::None, Some(v) => pe::PruvOption::Some(conv!(v, hand, pe, CfVia, Cloudflare, Proxy)) };
            pe::Current { addresses: plist(&c.addresses), via, enabled: c.enabled, binding_origins: plist(&c.binding_origins), cf_origin: c.cf_origin }
        }
        fn engines(e: &[hand::EngineIn]) -> Self::Engines {
            let mut o = PruvOwned::with_capacity(e.len());
            for r in e {
                let version = match &r.version { None => pe::PruvOption::None, Some(v) => pe::PruvOption::Some(PruvOwned::from_str(v)) };
                o.push(pe::EngineIn { engine: PruvOwned::from_str(&r.engine), state: PruvOwned::from_str(&r.state), available: r.available, version, detail: PruvOwned::from_str(&r.detail) });
            }
            o
        }
        fn parse(argv: &Vec<String>) -> hand::Args {
            let a = sol::parse_args(argv);
            let flags = a.flags.as_slice().iter().map(|f| hand::FlagRow { key: own(&f.key), value: match &f.value { pe::FlagVal::On => hand::FlagVal::On, pe::FlagVal::Text(v) => hand::FlagVal::Text(own(v)) } }).collect();
            hand::Args { positional: list(&a.positional), flags }
        }
        fn require(f: &Self::Flags, name: &str) -> Option<String> { sol::require_flag(f, name) }
        fn addr(f: &Self::Flags) -> hand::AddrOut {
            let r = sol::address_list(f);
            hand::AddrOut { err: conv!(r.err, pe, hand, AddrErr, Fine, Usage, BadItem, TooMany), item: pown(&r.item), origins: list(&r.origins) }
        }
        fn via(f: &Self::Flags, t: &Self::Tunnels) -> hand::ViaOut {
            let r = sol::check_via(f, t);
            hand::ViaOut { err: conv!(r.err, sol, hand, ViaErr, Fine, Missing, Bad, NotExternal), via: r.via.map(|v| conv!(v, sol, hand, CfVia, Cloudflare, Proxy)) }
        }
        fn cf(t: &Self::Tunnels, b: &Self::Bindings) -> bool { sol::has_cloudflare_tunnel_origin(t, b) }
        fn plan(c: &Self::Cur, op: hand::Op, given: &Vec<String>, via: Option<hand::CfVia>, init: bool) -> hand::Plan {
            let r = sol::plan_addresses(c, sop(op), given, svia(via), init);
            hand::Plan {
                err: conv!(r.err, pe, hand, PlanErr, Fine, ViaUsage, ViaBlocked, TooMany, ViaMismatch), addresses: list(&r.addresses),
                removed_addresses: list(&r.removed_addresses), removed_bindings: list(&r.removed_bindings), kept_bindings: list(&r.kept_bindings),
                via: pvia(&r.via), enabled: r.enabled, changed: r.changed, notice: pown(&r.notice),
            }
        }
        fn opened(before: &Vec<String>, resolved: &Vec<String>, rb: usize, left: usize) -> Vec<hand::Opened> {
            sol::newly_opened(before, resolved, rb, left).as_slice().iter().map(|o| hand::Opened { origin: own(&o.origin), reason: conv!(o.reason, pe, hand, OpenReason, LastBinding, Recomputed) }).collect()
        }
        fn stop(origins: &Vec<String>) -> String { text(sol::newly_opened_stop(origins)) }
        fn dropped(origins: &Vec<String>, has: bool, bindings: &Vec<String>) -> hand::Dropped {
            let r = sol::drop_bindings(origins, has, bindings);
            hand::Dropped { action: conv!(r.action, pe, hand, DropAction, Untouched, Kept, Removed), kept: list(&r.kept) }
        }
        fn configured(stored: &str, t: &Self::Tunnels, ok: bool, b: &Self::Bindings) -> hand::Configured {
            let r = sol::configured(stored, t, ok, b);
            hand::Configured { via: pvia(&r.via), origins: list(&r.origins) }
        }
        fn cleanup(revoked: bool, credential: bool, id_text: bool, origin: &str, saved: Option<i64>, now: Option<i64>) -> Option<hand::Reason> {
            sol::cleanup_reason(revoked, credential, id_text, origin, saved, now).map(|r| conv!(r, sol, hand, Reason, NoRecord, NotValid, IdChanged))
        }
        fn not_running(e: &str) -> bool { sol::is_host_not_running(e) }
        fn steps(have: bool, e: &Self::Engines, user: &str) -> Vec<hand::StepOut> {
            sol::describe_engine_steps(have, e, user).as_slice().iter().map(|r| hand::StepOut { engine: own(&r.engine), ready: r.ready, state: own(&r.state), line: own(&r.line) }).collect()
        }
        fn backup(folder: &str, st: hand::StatFact, m: hand::FileFact, c: hand::ContentFact, why: &str) -> hand::BackupOut {
            let r = sol::backup_verdict(folder, conv!(st, hand, sol, StatFact, Dir, NotDir, Absent, Failed), conv!(m, hand, sol, FileFact, Present, Absent, Failed), conv!(c, hand, sol, ContentFact, Good, Bad, Failed), why);
            hand::BackupOut { kind: conv!(r.kind, pe, hand, BackupKind, Done, Failed, Unknown), error: pown(&r.error), detail: pown(&r.detail) }
        }
        fn p_parse(argv: &Vec<String>) -> usize { let a = sol::parse_args(argv); a.positional.len() * 1000 + a.flags.len() }
        fn p_plan(c: &Self::Cur, op: hand::Op, given: &Vec<String>, via: Option<hand::CfVia>) -> usize {
            let r = sol::plan_addresses(c, sop(op), given, svia(via), false);
            r.addresses.len() + r.removed_bindings.len() * 100 + r.kept_bindings.len() * 10000 + r.changed as usize + match &r.notice { pe::PruvOption::None => 0, pe::PruvOption::Some(t) => t.len() }
        }
        fn p_opened(before: &Vec<String>, resolved: &Vec<String>) -> usize { sol::newly_opened(before, resolved, 1, 0).len() }
        fn p_steps(e: &Self::Engines, user: &str) -> usize { sol::describe_engine_steps(true, e, user).as_slice().iter().map(|r| r.line.len()).sum() }
        fn p_via(f: &Self::Flags, t: &Self::Tunnels) -> usize { sol::check_via(f, t).via.is_some() as usize }
        fn p_cleanup(origin: &str, saved: Option<i64>, now: Option<i64>) -> usize { sol::cleanup_reason(false, true, true, origin, saved, now).is_some() as usize }
        fn p_backup(folder: &str, why: &str) -> usize {
            match sol::backup_verdict(folder, sol::StatFact::Dir, sol::FileFact::Present, sol::ContentFact::Failed, why).error { pe::PruvOption::None => 0, pe::PruvOption::Some(t) => t.len() }
        }
    }
}

macro_rules! run {
    ($n:expr, $body:expr) => {{ let (v, t, a, pk) = measure($n, || $body); (v.to_string(), t, a, pk) }};
}

fn flags_text(f: &[hand::FlagRow]) -> String {
    if f.is_empty() { return "_".into(); }
    f.iter().map(|r| format!("{}={}", hex(&r.key), match &r.value { hand::FlagVal::On => "T".to_string(), hand::FlagVal::Text(v) => hex(v) })).collect::<Vec<_>>().join(",")
}

fn case<L: Lane>(line: &str, n: usize) -> (String, u128, usize, usize) {
    let mut p = line.split_whitespace();
    let p = &mut p;
    match word(p) {
        // parseArgs, then requireFlag(name), parseAddressFlag, and checkVia on its list (host tunnelOfAddress answers)
        "A" => {
            let argv = strs(p);
            let name = s(p);
            let args = L::parse(&argv);
            let flags = L::flags(&args.flags);
            let req = L::require(&flags, &name);
            let a = L::addr(&flags);
            let (addr, via) = match a.err {
                hand::AddrErr::Usage => ("U".to_string(), "-".to_string()),
                hand::AddrErr::BadItem => (format!("B{}", opt_hex(&a.item)), "-".to_string()),
                hand::AddrErr::TooMany => ("M".to_string(), "-".to_string()),
                hand::AddrErr::Fine => {
                    let t: Vec<hand::Tunnel> = a.origins.iter().map(|o| host_tunnel(o)).collect();
                    let v = L::via(&flags, &L::tunnels(&t));
                    let vt = match v.err { hand::ViaErr::Fine => via_out(v.via).to_string(), hand::ViaErr::Missing => "EM".into(), hand::ViaErr::Bad => "EB".into(), hand::ViaErr::NotExternal => "EX".into() };
                    (format!("F{}", hexlist(&a.origins)), vt)
                }
            };
            (format!("pos={};flags={};req={};addr={};via={}", hexlist(&args.positional), flags_text(&args.flags), opt_hex(&req), addr, via), 0, 0, 0)
        }
        // planAddresses (+ newlyOpened, newlyOpenedStop, dropBindingsTransform for remove)
        "P" => {
            let addresses = strs(p);
            let cur_via = via_in(word(p));
            let enabled = flag(p);
            let has_web = flag(p);
            let nb = num(p);
            let bindings: Vec<hand::BindingRow> = (0..nb).map(|_| { let origin = s(p); hand::BindingRow { origin, tunnel: tunnel_of(word(p)) } }).collect();
            let op = match word(p) { "a" => hand::Op::Add, "r" => hand::Op::Remove, _ => hand::Op::Via };
            let given = strs(p);
            let via = via_in(word(p));
            let init = flag(p);
            let before = strs(p);
            let resolved = strs(p);
            let t: Vec<hand::Tunnel> = addresses.iter().map(|a| host_tunnel(a)).collect();
            let cf = L::cf(&L::tunnels(&t), &L::bindings(&bindings));
            let origins: Vec<String> = bindings.iter().map(|b| b.origin.clone()).collect();
            let cur = hand::Current { addresses, via: cur_via, enabled, binding_origins: origins.clone(), cf_origin: cf };
            let r = L::plan(&L::current(&cur), op, &given, via, init);
            let code = match r.err { hand::PlanErr::Fine => "", hand::PlanErr::ViaUsage => "U", hand::PlanErr::ViaBlocked => "K", hand::PlanErr::TooMany => "M", hand::PlanErr::ViaMismatch => "V" };
            if !code.is_empty() { return (format!("E{code}"), 0, 0, 0); }
            let mut out = format!("F;a={};ra={};rb={};v={};e={};ch={};no={}", hexlist(&r.addresses), hexlist(&r.removed_addresses), hexlist(&r.removed_bindings), via_out(r.via), r.enabled as u8, r.changed as u8, opt_hex(&r.notice));
            if op == hand::Op::Remove {
                let opened = L::opened(&before, &resolved, r.removed_bindings.len(), r.kept_bindings.len());
                let ot = if opened.is_empty() { "_".to_string() } else { opened.iter().map(|o| format!("{}/{}", hex(&o.origin), match o.reason { hand::OpenReason::LastBinding => "L", hand::OpenReason::Recomputed => "R" })).collect::<Vec<_>>().join(",") };
                let ol: Vec<String> = opened.iter().map(|o| o.origin.clone()).collect();
                let st = if opened.is_empty() { "-".to_string() } else { hex(&L::stop(&ol)) };
                let d = L::dropped(&r.removed_bindings, has_web, &origins);
                let dr = match d.action { hand::DropAction::Untouched => if has_web { hexlist(&origins) } else { "none".into() }, hand::DropAction::Kept => hexlist(&d.kept), hand::DropAction::Removed => "none".into() };
                out.push_str(&format!(";op={};st={};kb={};dr={}", ot, st, hexlist(&r.kept_bindings), dr));
            }
            (out, 0, 0, 0)
        }
        // dropBindingsTransform on the settings read at save time: n = no web, w = web without bindings, b = bindings list
        "D" => {
            let origins = strs(p);
            let shape = word(p).to_string();
            let binds = strs(p);
            let d = L::dropped(&origins, shape == "b", &binds);
            let out = match d.action {
                hand::DropAction::Untouched => match shape.as_str() { "n" => "none".to_string(), "w" => "w".to_string(), _ => hexlist(&binds) },
                hand::DropAction::Kept => hexlist(&d.kept),
                hand::DropAction::Removed => "w".to_string(),
            };
            (out, 0, 0, 0)
        }
        // readConfiguredAddresses tail
        "C" => {
            let stored = s(p);
            let addresses = strs(p);
            let ok = flag(p);
            let nb = num(p);
            let bindings: Vec<hand::BindingRow> = (0..nb).map(|_| { let origin = s(p); hand::BindingRow { origin, tunnel: tunnel_of(word(p)) } }).collect();
            let t: Vec<hand::Tunnel> = addresses.iter().map(|a| host_tunnel(a)).collect();
            let r = L::configured(&stored, &L::tunnels(&t), ok, &L::bindings(&bindings));
            (format!("v={};u={}", via_out(r.via), hexlist(&r.origins)), 0, 0, 0)
        }
        // offlineCleanupView: one line per pending device
        "R" => {
            let nd = num(p);
            let mut rows = Vec::new();
            for _ in 0..nd {
                let (revoked, credential, id_text) = (flag(p), flag(p), flag(p));
                let (id, name, origin) = (s(p), s(p), s(p));
                let (saved, now) = (int_opt(p), int_opt(p));
                if let Some(r) = L::cleanup(revoked, credential, id_text, &origin, saved, now) {
                    rows.push(format!("{}/{}/{}", hex(&id), hex(&name), match r { hand::Reason::NoRecord => "N", hand::Reason::NotValid => "V", hand::Reason::IdChanged => "I" }));
                }
            }
            (if rows.is_empty() { "_".into() } else { rows.join(",") }, 0, 0, 0)
        }
        "H" => ((L::not_running(&s(p)) as u8).to_string(), 0, 0, 0),
        "S" => {
            let have = flag(p);
            let user = s(p);
            let ne = num(p);
            let rows: Vec<hand::EngineIn> = (0..ne).map(|_| {
                let (engine, state, available) = (s(p), s(p), flag(p));
                let version = match word(p) { "-" => None, w => Some(unhex(&w[1..])) };
                hand::EngineIn { engine, state, available, version, detail: s(p) }
            }).collect();
            let out = L::steps(have, &L::engines(&rows), &user);
            (out.iter().map(|r| format!("{}/{}/{}/{}", hex(&r.engine), r.ready as u8, hex(&r.state), hex(&r.line))).collect::<Vec<_>>().join(","), 0, 0, 0)
        }
        "B" => {
            let folder = s(p);
            let st = match word(p) { "d" => hand::StatFact::Dir, "n" => hand::StatFact::NotDir, "a" => hand::StatFact::Absent, _ => hand::StatFact::Failed };
            let m = match word(p) { "p" => hand::FileFact::Present, "a" => hand::FileFact::Absent, _ => hand::FileFact::Failed };
            let c = match word(p) { "g" => hand::ContentFact::Good, "b" => hand::ContentFact::Bad, _ => hand::ContentFact::Failed };
            let r = L::backup(&folder, st, m, c, &s(p));
            let kind = match r.kind { hand::BackupKind::Done => "done", hand::BackupKind::Failed => "failed", hand::BackupKind::Unknown => "unknown" };
            (format!("{}/{}/{}", kind, opt_hex(&r.error), opt_hex(&r.detail)), 0, 0, 0)
        }
        // ---- smoke cells
        "QA" => {
            let m = num(p) as usize;
            // half flags, keys repeating (97 / 31 / 1 distinct)
            let argv: Vec<String> = (0..m).map(|i| {
                if i % 2 == 0 { format!("positional-{i:06}") }
                else if i % 6 == 1 { format!("--key{}=v-value-{i:06}", i % 97) }
                else if i % 6 == 3 { format!("--flag{}", i % 31) }
                else { format!("--address=https://host-{i:06}.example.com,https://b.ts.net") }
            }).collect();
            run!(n, L::p_parse(black_box(&argv)))
        }
        "QL" => {
            // plan remove: 8 addresses, 200 binding origins, remove 100
            let addresses: Vec<String> = (0..8).map(|i| format!("https://addr-{i}.example.com")).collect();
            let origins: Vec<String> = (0..200).map(|i| format!("https://bind-{i:04}.example.com")).collect();
            let given: Vec<String> = (0..100).map(|i| format!("https://bind-{:04}.example.com", i * 2)).collect();
            let cur = L::current(&hand::Current { addresses, via: Some(hand::CfVia::Cloudflare), enabled: true, binding_origins: origins, cf_origin: true });
            run!(n, L::p_plan(black_box(&cur), hand::Op::Remove, black_box(&given), None))
        }
        "QT" => {
            // tiny add / via plans, alternating
            let addresses: Vec<String> = (0..3).map(|i| format!("https://addr-{i}.example.com")).collect();
            let cur = L::current(&hand::Current { addresses, via: None, enabled: false, binding_origins: Vec::new(), cf_origin: false });
            let given = vec!["https://addr-1.example.com".to_string(), "https://new.example.com".to_string()];
            let mut k = 0usize;
            run!(n, { k += 1; if k % 2 == 0 { L::p_plan(black_box(&cur), hand::Op::Add, black_box(&given), Some(hand::CfVia::Cloudflare)) } else { L::p_plan(black_box(&cur), hand::Op::Via, black_box(&given), Some(hand::CfVia::Proxy)) } })
        }
        "QO" => {
            let before: Vec<String> = (0..1000).map(|i| format!("https://o-{:05}.example.com", i * 2)).collect();
            let resolved: Vec<String> = (0..2000).map(|i| format!("https://o-{:05}.example.com", i)).collect();
            run!(n, L::p_opened(black_box(&before), black_box(&resolved)))
        }
        "QS" => {
            let states = ["ready", "missing", "login-required", "unsupported-version", "checking", "weird"];
            let names = ["codex", "claude", "grok", "gemini", "kiro", "mystery"];
            let rows: Vec<hand::EngineIn> = (0..6).map(|i| hand::EngineIn { engine: names[i].into(), state: states[i].into(), available: true, version: Some("1.2.3".into()), detail: "detail text".into() }).collect();
            let e = L::engines(&rows);
            run!(n, L::p_steps(black_box(&e), black_box("lair")))
        }
        "QV" => {
            let rows = vec![hand::FlagRow { key: "address".into(), value: hand::FlagVal::Text("https://a.example.com".into()) }, hand::FlagRow { key: "via".into(), value: hand::FlagVal::Text("proxy".into()) }];
            let f = L::flags(&rows);
            let t = L::tunnels(&[hand::Tunnel::Cloudflare]);
            run!(n, L::p_via(black_box(&f), black_box(&t)))
        }
        "QC" => run!(n, L::p_cleanup(black_box("https://a.example.com"), black_box(Some(3)), black_box(Some(4)))),
        "QB" => run!(n, L::p_backup(black_box("/data/lair/backups/2026-12-08"), black_box("EIO"))),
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
