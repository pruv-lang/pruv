#![allow(dead_code)]
#[cfg(hand_lane)]
#[path = "@HAND@"]
mod api;
#[cfg(not(hand_lane))]
#[path = "@SOL@"]
mod api;

use api::*;
#[cfg(pruv_llvm)]
use api::{pruv_elements::{PairFacts, PairState, NetKind, NetRow, StepId, StepOut, StepRow, StepState, Tunnel, TunnelRow},
    pruv_owned::PruvOwned as Native};
#[cfg(not(pruv_llvm))]
type Native<T> = Vec<T>;
// The llvm back end bounds `PruvOwned::push` by `PruvElement`; the rust lane has no such bound.
#[cfg(pruv_llvm)]
use api::pruv_owned::PruvElement as Elem;
#[cfg(not(pruv_llvm))]
trait Elem {}
#[cfg(not(pruv_llvm))]
impl<T> Elem for T {}
#[cfg(pruv_llvm)]
type Text = Native<u8>;
#[cfg(not(pruv_llvm))]
type Text = String;

use std::{fmt::Write, hint::black_box, io::{self, BufRead}, time::Instant};

macro_rules! tokens {
    ($parse:ident, $name:ident, $ty:path, { $($token:literal => $variant:ident),+ $(,)? }) => {
        fn $parse(token: &str) -> $ty {
            use $ty as Kind;
            match token {
                $($token => Kind::$variant,)+
                _ => panic!("unexpected token {token}"),
            }
        }
        fn $name(value: &$ty) -> &'static str {
            use $ty as Kind;
            match value { $(Kind::$variant => $token,)+ }
        }
    };
}

tokens!(pair_state, pair_name, PairState, {"on" => On, "off" => Off, "other" => Other});
tokens!(ssh_state, ssh_name, SshState, {"on" => On, "off" => Off, "missing" => Missing, "unknown" => Unknown});
tokens!(firewall, firewall_name, Firewall, {"ok" => Passed, "blocked" => Blocked, "unknown" => Unknown});
tokens!(path, path_name, Path, {"tailscale" => Tailscale, "ssh" => Ssh, "cloudflare" => Cloudflare});
tokens!(tunnel, tunnel_name, Tunnel, {"tailscale" => Tailscale, "cloudflare" => Cloudflare, "-" => Neither});
tokens!(net_kind, net_name, NetKind, {"private" => Private, "domain" => Domain, "public" => Public});
tokens!(phase, phase_name, TsPhase, {
    "missing" => Missing, "stopped" => Stopped, "needs-login" => NeedsLogin, "conflict" => Conflict,
    "needs-machine-auth" => NeedsMachineAuth, "needs-approval" => NeedsApproval, "denied" => Denied,
    "ready" => Ready, "on" => On, "error" => Error,
});
tokens!(reason, reason_name, TsReason, {
    "missing" => Missing, "stopped" => Stopped, "needsLogin" => NeedsLogin, "conflict" => Conflict,
    "needsMachineAuth" => NeedsMachineAuth, "needsApproval" => NeedsApproval, "denied" => Denied,
    "notOpened" => NotOpened, "error" => Error,
});
tokens!(step_id, step_name, StepId, {
    "server" => Server, "door" => Door, "link" => Link, "ts-on" => TsOn, "ts-open" => TsOpen,
    "cf-bin" => CfBin, "cf-login" => CfLogin, "cf-create" => CfCreate, "cf-token" => CfToken,
    "cf-door" => CfDoor, "cf-run" => CfRun, "cf-check" => CfCheck,
});
tokens!(step_state, state_name, StepState, {"done" => Done, "now" => Now, "blocked" => Blocked, "todo" => Todo});

#[cfg(pruv_llvm)]
tokens!(abi_step_id, abi_step_name, api::StepId, {
    "server" => Server, "door" => Door, "link" => Link, "ts-on" => TsOn, "ts-open" => TsOpen,
    "cf-bin" => CfBin, "cf-login" => CfLogin, "cf-create" => CfCreate, "cf-token" => CfToken,
    "cf-door" => CfDoor, "cf-run" => CfRun, "cf-check" => CfCheck,
});
#[cfg(not(pruv_llvm))]
use step_id as abi_step_id;

fn hex(bytes: &[u8]) -> String {
    let mut out = String::from("s");
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

#[cfg(pruv_llvm)]
fn text_bytes(text: &Text) -> &[u8] { text.as_slice() }
#[cfg(not(pruv_llvm))]
fn text_bytes(text: &Text) -> &[u8] { text.as_bytes() }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Tokens<'a> {
    fn next(&mut self) -> &'a str { self.0.next().expect("missing token") }
    fn flag(&mut self) -> bool {
        match self.next() { "0" => false, "1" => true, token => panic!("invalid flag {token}") }
    }
    fn optional<T>(&mut self, decode: impl FnOnce(&str) -> T) -> Option<T> {
        let token = self.next();
        (token != "-").then(|| decode(token))
    }
    fn decode(token: &str) -> String {
        let data = token.strip_prefix('s').unwrap().as_bytes();
        assert_eq!(data.len() % 2, 0);
        String::from_utf8(data.chunks_exact(2).map(|pair|
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect()).unwrap()
    }
    fn string(&mut self) -> String { Self::decode(self.next()) }
    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> T) -> Vec<T> {
        let count: usize = self.next().parse().unwrap();
        (0..count).map(|_| item(self)).collect()
    }
    fn native<T: Elem>(&mut self, mut item: impl FnMut(&mut Self) -> T) -> Native<T> {
        let count: usize = self.next().parse().unwrap();
        let mut result = Native::with_capacity(count.max(1));
        for _ in 0..count { result.push(item(self)); }
        result
    }
}

enum Input {
    Pair(PairFacts, i64),
    Ssh(Option<SshStatus>),
    Networks(Vec<String>),
    Saved(bool, Path),
    Ready(bool, bool),
    Reason(Option<TsPhase>),
    Link(String, Path, Option<String>, Native<TunnelRow>),
    Usable(String, Path, Option<String>, bool, bool, bool),
    Steps(Native<StepRow>, Option<api::StepId>, bool),
    Origin(String),
}

impl Input {
    fn read(line: &str) -> Self {
        let mut t = Tokens(line.split_whitespace());
        let input = match t.next() {
            "auto_pair_needed" => Self::Pair(PairFacts {
                state: pair_state(t.next()), blocked: t.flag(), control_locked: t.flag(),
                pairing: t.flag(), ended: t.flag(),
            }, t.next().parse().unwrap()),
            "ssh" => {
                let state = t.optional(ssh_state);
                Self::Ssh(state.map(|state| SshStatus { state, listening: t.flag(), firewall: t.optional(firewall) }))
            }
            "blocked_networks" => Self::Networks(t.list(Tokens::string)),
            "ssh_route_saved" => Self::Saved(t.flag(), t.optional(path).unwrap_or(Path::Tailscale)),
            "link_ready" => Self::Ready(t.flag(), t.flag()),
            "tailscale_reason" => Self::Reason(t.optional(phase)),
            "wizard_link" => Self::Link(t.string(), path(t.next()), t.optional(Tokens::decode),
                t.native(|t| TunnelRow { kind: tunnel(t.next()) })),
            "link_usable" => Self::Usable(t.string(), path(t.next()), t.optional(Tokens::decode),
                t.flag(), t.flag(), t.flag()),
            "steps_of" => {
                let blocked = t.optional(abi_step_id);
                let running = t.flag();
                Self::Steps(t.native(|t| StepRow { id: step_id(t.next()), done: t.flag() }), blocked, running)
            }
            "channel_origin" => Self::Origin(t.string()),
            op => panic!("unknown packet operation {op}"),
        };
        assert!(t.0.next().is_none());
        input
    }

    fn call(&self) -> Output {
        match self {
            Self::Pair(facts, usable) => {
                #[cfg(not(pruv_llvm))]
                let facts = *facts;
                Output::Flag(auto_pair_needed(facts, *usable))
            }
            Self::Ssh(status) => Output::Ssh(ssh_on(*status), ssh_ready(*status), ssh_firewall_passed(*status)),
            Self::Networks(profiles) => Output::Networks(blocked_networks(profiles)),
            Self::Saved(enabled, via) => Output::Flag(ssh_route_saved(*enabled, *via)),
            Self::Ready(pairing, ended) => Output::Flag(link_ready(*pairing, *ended)),
            Self::Reason(value) => Output::Reason(tailscale_reason(*value)),
            Self::Link(link, route, known, tunnels) => Output::Text(wizard_link(link, *route, known, tunnels)),
            Self::Usable(link, route, known, pairing, ended, raw) => {
                let normalized;
                let known = if *raw {
                    normalized = known.as_deref().and_then(channel_origin);
                    &normalized
                } else { known };
                Output::Flag(link_usable(*pairing, *ended, *route, known, link))
            }
            Self::Steps(rows, blocked, running) => Output::Steps(steps_of(rows, *blocked, *running)),
            Self::Origin(address) => Output::Optional(channel_origin(address)),
        }
    }
}

enum Output {
    Flag(bool),
    Ssh(bool, bool, bool),
    Networks(Native<NetRow>),
    Reason(TsReason),
    Text(Text),
    Steps(Native<StepOut>),
    Optional(Option<String>),
}

impl Output {
    fn serialize(&self) -> String {
        match self {
            Self::Flag(value) => u8::from(*value).to_string(),
            Self::Ssh(on, ready, firewall) => format!("{} {} {}", u8::from(*on), u8::from(*ready), u8::from(*firewall)),
            Self::Networks(rows) => {
                let mut out = rows.len().to_string();
                for row in rows.as_slice() { write!(out, " {}", net_name(&row.kind)).unwrap(); }
                out
            }
            Self::Reason(reason) => reason_name(reason).to_owned(),
            Self::Text(text) => hex(text_bytes(text)),
            Self::Steps(rows) => {
                let mut out = rows.len().to_string();
                for row in rows.as_slice() { write!(out, " {} {}", step_name(&row.id), state_name(&row.state)).unwrap(); }
                out
            }
            Self::Optional(text) => text.as_ref().map_or_else(|| "-".to_owned(), |s| hex(s.as_bytes())),
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("expected cases or perf");
    let inputs: Vec<_> = io::stdin().lock().lines()
        .map(|line| Input::read(&line.unwrap())).collect();
    if mode == "cases" {
        for input in inputs { println!("{}", input.call().serialize()); }
    } else {
        assert_eq!(mode, "perf");
        let iterations: usize = args.next().unwrap().parse().unwrap();
        let start = Instant::now();
        for _ in 0..iterations {
            for input in &inputs { black_box(black_box(input).call()); }
        }
        println!("{}", start.elapsed().as_nanos() as f64 / (inputs.len() * iterations) as f64);
    }
}
