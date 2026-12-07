#![allow(dead_code)]
#[cfg(hand_lane)]
#[path = "@HAND@"]
mod api;
#[cfg(not(hand_lane))]
#[path = "@SOL@"]
mod api;

use api::*;
use std::{fmt::Write, hint::black_box, io::{self, BufRead, Write as _}, time::Instant};

#[cfg(pruv_llvm)]
type Text = api::pruv_owned::PruvOwned<u8>;
#[cfg(not(pruv_llvm))]
type Text = String;

#[cfg(pruv_llvm)]
fn bytes(value: &Text) -> &[u8] { value.as_slice() }
#[cfg(not(pruv_llvm))]
fn bytes(value: &Text) -> &[u8] { value.as_bytes() }

fn hex(data: &[u8]) -> String {
    let mut out = String::from("s");
    for byte in data { write!(out, "{byte:02x}").unwrap(); }
    out
}

macro_rules! tags {
    ($name:ident, $ty:ident, $($key:literal => $variant:ident),+ $(,)?) => {
        fn $name(token: &str) -> $ty {
            match token {
                $($key => $ty::$variant,)+
                _ => panic!("unexpected {} value {token}", stringify!($ty)),
            }
        }
    };
}

tags!(ts_phase, TsPhase, "missing" => Missing, "stopped" => Stopped,
    "needs-login" => NeedsLogin, "needs-machine-auth" => NeedsMachineAuth,
    "needs-approval" => NeedsApproval, "conflict" => Conflict, "denied" => Denied,
    "ready" => Ready, "on" => On, "error" => Error);
tags!(kind, Kind, "approval" => Approval, "login" => Login, "machine-auth" => MachineAuth,
    "app" => App, "missing" => Missing);
tags!(goal, Goal, "approval" => Approval, "running" => Running);
tags!(owner, Owner, "serve" => Serve, "wizard" => Wizard, "connect" => Connect, "again" => Again);
tags!(phase, Phase, "idle" => Idle, "password" => Password, "hostkey" => Hostkey);
tags!(link_state, LinkState, "ready" => Ready, "starting" => Starting, "retrying" => Retrying,
    "closed" => Closed, "failed" => Failed, "-" => Other, "other" => Other);

fn kind_tag(kind: Kind) -> &'static str {
    match kind {
        Kind::Approval => "approval",
        Kind::Login => "login",
        Kind::MachineAuth => "machine-auth",
        Kind::App => "app",
        Kind::Missing => "missing",
    }
}

fn reopen_tag(kind: Reopen) -> &'static str {
    match kind {
        Reopen::ApprovalReopen => "ApprovalReopen",
        Reopen::ApprovalOpen => "ApprovalOpen",
        Reopen::LoginReopen => "LoginReopen",
        Reopen::LoginOpen => "LoginOpen",
        Reopen::OpenAdmin => "OpenAdmin",
        Reopen::Download => "Download",
        Reopen::Nothing => "Nothing",
    }
}

fn error_tag(error: SshErr) -> &'static str {
    match error {
        SshErr::Register => "register",
        SshErr::Auth => "auth",
        SshErr::Hostkey => "hostkey",
        SshErr::Refused => "refused",
        SshErr::Timeout => "timeout",
        SshErr::Forward => "forward",
        SshErr::Negotiate => "negotiate",
        SshErr::NoPort => "noPort",
        SshErr::ForbiddenPort => "forbiddenPort",
        SshErr::Invalid => "invalid",
        SshErr::Unavailable => "unavailable",
        SshErr::Cancelled => "cancelled",
        SshErr::KeyInstall => "keyInstall",
        SshErr::MissingSsh => "missingSsh",
        SshErr::Busy => "busy",
        SshErr::Other => "other",
    }
}

fn line_tag(line: SshLine) -> String {
    match line {
        SshLine::Ready => "ready".into(),
        SshLine::Starting => "starting".into(),
        SshLine::Retrying => "retrying".into(),
        SshLine::Closed => "closed".into(),

        SshLine::Failed(reason) => format!("failed {}", error_tag(reason)),
    }
}

fn flag(token: &str) -> bool {
    match token { "0" => false, "1" => true, _ => panic!("invalid flag") }
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Tokens<'a> {
    fn next(&mut self) -> &'a str { self.0.next().unwrap() }

    fn flag(&mut self) -> bool { flag(self.next()) }

    fn decode(token: &str) -> String {
        let data = token.strip_prefix('s').unwrap().as_bytes();
        assert_eq!(data.len() % 2, 0);
        String::from_utf8(data.chunks_exact(2).map(|pair|
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect()).unwrap()
    }

    fn string(&mut self) -> String { Self::decode(self.next()) }

    fn opt<T>(&mut self, decode: impl FnOnce(&str) -> T) -> Option<T> {
        let token = self.next();
        (token != "-").then(|| decode(token))
    }
}

#[cfg(pruv_llvm)]
type Served = api::pruv_elements::ServeState;
#[cfg(not(pruv_llvm))]
type Served = ServeState;

fn served(phase: TsPhase, allowed: Option<bool>) -> Served {
    #[cfg(pruv_llvm)]
    {
        use api::pruv_elements::PruvOption;
        let https_allowed = match allowed {
            Some(allowed) => PruvOption::Some(allowed),
            None => PruvOption::None,
        };
        let phase = match phase {
            TsPhase::Missing => api::pruv_elements::TsPhase::Missing,
            TsPhase::Stopped => api::pruv_elements::TsPhase::Stopped,
            TsPhase::NeedsLogin => api::pruv_elements::TsPhase::NeedsLogin,
            TsPhase::NeedsMachineAuth => api::pruv_elements::TsPhase::NeedsMachineAuth,
            TsPhase::NeedsApproval => api::pruv_elements::TsPhase::NeedsApproval,
            TsPhase::Conflict => api::pruv_elements::TsPhase::Conflict,
            TsPhase::Denied => api::pruv_elements::TsPhase::Denied,
            TsPhase::Ready => api::pruv_elements::TsPhase::Ready,
            TsPhase::On => api::pruv_elements::TsPhase::On,
            TsPhase::Error => api::pruv_elements::TsPhase::Error,
        };
        Served { phase, https_allowed }
    }
    #[cfg(not(pruv_llvm))]
    Served { phase, https_allowed: allowed }
}

enum Case {
    Human(Option<TsPhase>),
    Net(String),
    Wait(Option<WaitKey>),
    Kind(TsPhase),
    Settled(Goal, Served),
    Reopen(Kind, bool),
    Err(Option<String>),
    Unreachable(Option<String>),
    Link(String),
    Wanted(String, bool, bool, String, String),
    Dirty(String, String, String, String, String, Phase),
    Line(LinkState, Option<String>),
}

enum Output {
    Flag(bool),
    Key(Text),
    Kind(Option<Kind>),
    Reopen(Reopen),
    Err(SshErr),
    Line(Option<SshLine>),
}

impl Case {
    fn parse(line: &str) -> Self {
        let mut p = Tokens(line.split_whitespace());
        let case = match p.next() {
            "is_ts_human" => Self::Human(p.opt(ts_phase)),
            "is_ts_net" => Self::Net(p.string()),
            "wait_key" => Self::Wait(p.opt(|job| job.parse().unwrap()).map(|job| WaitKey {
                job, owner: owner(p.next()), kind: kind(p.next()), expired: p.flag(), opened: p.flag(),
            })),
            "kind_of_phase" => Self::Kind(ts_phase(p.next())),
            "settled_by" => Self::Settled(goal(p.next()), served(ts_phase(p.next()), p.opt(flag))),
            "reopen_of" => Self::Reopen(kind(p.next()), p.flag()),
            "ssh_err" => Self::Err(p.opt(Tokens::decode)),
            "unreachable" => Self::Unreachable(p.opt(Tokens::decode)),
            "ssh_link_ok" => Self::Link(p.string()),
            "ssh_wanted" => Self::Wanted(p.string(), p.flag(), p.flag(), p.string(), p.string()),
            "ssh_dirty" => Self::Dirty(p.string(), p.string(), p.string(), p.string(), p.string(), phase(p.next())),
            "ssh_line" => Self::Line(link_state(p.next()), p.opt(Tokens::decode)),
            op => panic!("unknown entry {op}"),
        };
        assert!(p.0.next().is_none());
        case
    }

    fn eval(&self) -> Output {
        match self {
            Self::Human(phase) => Output::Flag(api::is_ts_human(*phase)),
            Self::Net(host) => Output::Flag(api::is_ts_net(host)),
            Self::Wait(wait) => Output::Key(api::wait_key(*wait)),
            Self::Kind(phase) => Output::Kind(api::kind_of_phase(*phase)),
            #[cfg(pruv_llvm)]
            Self::Settled(goal, state) => Output::Flag(api::settled_by(*goal, state)),
            #[cfg(not(pruv_llvm))]
            Self::Settled(goal, state) => Output::Flag(api::settled_by(*goal, *state)),
            Self::Reopen(kind, opened) => Output::Reopen(api::reopen_of(*kind, *opened)),
            Self::Err(code) => Output::Err(api::ssh_err(code)),
            Self::Unreachable(code) => Output::Flag(api::unreachable(code)),
            Self::Link(value) => Output::Flag(api::ssh_link_ok(value)),
            Self::Wanted(link, open, supported, host, user) =>
                Output::Flag(api::ssh_wanted(link, *open, *supported, host, user)),
            Self::Dirty(link, password, host, user, code, phase) =>
                Output::Flag(api::ssh_dirty(link, password, host, user, code, *phase)),
            Self::Line(state, code) => Output::Line(api::ssh_line(*state, code)),
        }
    }
}

impl Output {
    fn packet(self) -> String {
        match self {
            Self::Flag(flag) => u8::from(flag).to_string(),
            Self::Key(text) => hex(bytes(&text)),
            Self::Kind(kind) => kind.map_or("-", kind_tag).into(),
            Self::Reopen(kind) => reopen_tag(kind).into(),
            Self::Err(error) => error_tag(error).into(),
            Self::Line(line) => line.map_or_else(|| "-".into(), line_tag),
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let lines = io::stdin().lock().lines();
    match args[1].as_str() {
        "cases" => {
            let mut out = io::BufWriter::new(io::stdout().lock());
            for line in lines {
                writeln!(out, "{}", Case::parse(&line.unwrap()).eval().packet()).unwrap();
            }
        }
        "perf" => {
            let cases: Vec<_> = lines.map(|line| Case::parse(&line.unwrap())).collect();
            let repeats: usize = args[2].parse().unwrap();
            let start = Instant::now();
            for _ in 0..repeats {
                for case in &cases {
                    black_box(black_box(case).eval());
                }
            }
            println!("{:.6}", start.elapsed().as_nanos() as f64 / (cases.len() * repeats) as f64);
        }
        mode => panic!("unknown mode {mode}"),
    }
}
