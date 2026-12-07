//! Hand Rust for the Cloudflare run port: the tunnel code map, the want check, the next screen info and the side effects.
//! The shape is idiomatic Rust: enums for kinds, structs, Option, u32 counts. Ports are u32 here; the Pruv entries take
//! i64 with a `requires` for the judged range (usize/u32 entry params are not accepted on rs/llvm, LMAP*/R-6p-21).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {

  MissingBinary, UnsupportedPlatform, DownloadFailed, DigestMismatch, BinaryBroken, LoginRunning,
  LoginTimeout, LoginCancelled, LoginFailed, LoginNeeded, CertInvalid, NoZone, ZoneUnknown, NameInvalid,
  NameTaken, DnsConflict, Permission, Network, ApiFailed, CreateFailed, RouteFailed, TokenInvalid,
  TokenStorageUnavailable, TokenLocked, EdgeDown, DoorOff, PublicUnreachable, PublicProtected, DeleteBusy,
  DeleteFailed, DnsCleanupFailed, TargetChanged, Busy, GuestMode, Failed
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TunnelCode {

  MissingBinary, UnsupportedPlatform, DownloadFailed, DigestMismatch, BinaryBroken, LoginRunning,
  LoginTimeout, LoginCancelled, LoginFailed, LoginNeeded, CertInvalid, NoZone, ZoneUnknown, NameInvalid,
  NameTaken, DnsConflict, Permission, Network, ApiFailed, CreateFailed, RouteFailed, TokenInvalid,
  TokenStorageUnavailable, TokenLocked, EdgeDown, DoorOff, PublicUnreachable, PublicProtected, DeleteBusy,
  DeleteFailed, DnsCleanupFailed, TargetChanged, Busy, GuestMode, Failed, Spawn, NotReady, Exited, Auth,
  Hostkey, Refused, Timeout, Forward, Negotiate, Other
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState { Stopped, Starting, Ready, Retrying, Failed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicCheck { Unknown, Checking, Good, Protected, Unreachable }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TunnelStateName { Starting, Ready, Retrying, Failed, Closed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Named, Token }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Fresh, Created, Routed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via { Cloudflare, Proxy, Ssh }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WantKind { Run, Stop }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info { pub state: RunState, pub connections: u32, pub code: Option<Code>, pub public_check: PublicCheck }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event { pub state: TunnelStateName, pub code: Option<TunnelCode> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub stop_poll: bool, pub start_poll: bool, pub reset_tries: bool, pub read_count: bool, pub check_public: bool, pub block: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WantFacts {
    pub desired_running: bool, pub has_tunnel: bool, pub mode: Option<Mode>, pub stage: Stage, pub cleanup_failed: bool,
    pub has_snapshot: bool, pub door_on: bool, pub enabled: bool, pub via: Option<Via>, pub port: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want { pub kind: WantKind, pub port: u32, pub mode: Option<Mode>, pub code: Option<Code> }

pub fn to_run_code(code: Option<TunnelCode>) -> Option<Code> {
    let code = code?;
    Some(match code {
        TunnelCode::NotReady => Code::EdgeDown,
        TunnelCode::Spawn => Code::BinaryBroken,
        TunnelCode::Exited | TunnelCode::Auth | TunnelCode::Hostkey | TunnelCode::Refused | TunnelCode::Timeout
        | TunnelCode::Forward | TunnelCode::Negotiate | TunnelCode::Other => Code::Failed,
        TunnelCode::MissingBinary => Code::MissingBinary,
        TunnelCode::UnsupportedPlatform => Code::UnsupportedPlatform,
        TunnelCode::DownloadFailed => Code::DownloadFailed,
        TunnelCode::DigestMismatch => Code::DigestMismatch,
        TunnelCode::BinaryBroken => Code::BinaryBroken,
        TunnelCode::LoginRunning => Code::LoginRunning,
        TunnelCode::LoginTimeout => Code::LoginTimeout,
        TunnelCode::LoginCancelled => Code::LoginCancelled,
        TunnelCode::LoginFailed => Code::LoginFailed,
        TunnelCode::LoginNeeded => Code::LoginNeeded,
        TunnelCode::CertInvalid => Code::CertInvalid,
        TunnelCode::NoZone => Code::NoZone,
        TunnelCode::ZoneUnknown => Code::ZoneUnknown,
        TunnelCode::NameInvalid => Code::NameInvalid,
        TunnelCode::NameTaken => Code::NameTaken,
        TunnelCode::DnsConflict => Code::DnsConflict,
        TunnelCode::Permission => Code::Permission,
        TunnelCode::Network => Code::Network,
        TunnelCode::ApiFailed => Code::ApiFailed,
        TunnelCode::CreateFailed => Code::CreateFailed,
        TunnelCode::RouteFailed => Code::RouteFailed,
        TunnelCode::TokenInvalid => Code::TokenInvalid,
        TunnelCode::TokenStorageUnavailable => Code::TokenStorageUnavailable,
        TunnelCode::TokenLocked => Code::TokenLocked,
        TunnelCode::EdgeDown => Code::EdgeDown,
        TunnelCode::DoorOff => Code::DoorOff,
        TunnelCode::PublicUnreachable => Code::PublicUnreachable,
        TunnelCode::PublicProtected => Code::PublicProtected,
        TunnelCode::DeleteBusy => Code::DeleteBusy,
        TunnelCode::DeleteFailed => Code::DeleteFailed,
        TunnelCode::DnsCleanupFailed => Code::DnsCleanupFailed,
        TunnelCode::TargetChanged => Code::TargetChanged,
        TunnelCode::Busy => Code::Busy,
        TunnelCode::GuestMode => Code::GuestMode,
        TunnelCode::Failed => Code::Failed,
    })
}

pub fn same_info(a: Info, b: Info) -> bool {
    a.state == b.state && a.connections == b.connections && a.code == b.code && a.public_check == b.public_check
}

pub fn wanted(f: WantFacts) -> Want {
    let stop = |code| Want { kind: WantKind::Stop, port: 0, mode: None, code };
    if !f.desired_running || !f.has_tunnel { return stop(None); }
    let named = f.mode == Some(Mode::Named) && f.stage == Stage::Routed && !f.cleanup_failed;
    if !(named || f.mode == Some(Mode::Token)) { return stop(None); }
    if !f.has_snapshot || !f.door_on || !f.enabled || !matches!(f.via, None | Some(Via::Cloudflare)) {
        return stop(Some(Code::DoorOff));
    }
    Want { kind: WantKind::Run, port: f.port, mode: f.mode, code: None }
}

pub fn next_info(cur: Info, ev: Event) -> Info {
    match ev.state {
        TunnelStateName::Starting => Info { state: RunState::Starting, connections: 0, code: None, public_check: PublicCheck::Unknown },
        TunnelStateName::Ready => Info { state: RunState::Ready, connections: cur.connections, code: None, public_check: cur.public_check },
        TunnelStateName::Retrying => Info { state: RunState::Retrying, connections: 0, code: to_run_code(ev.code), public_check: PublicCheck::Unknown },
        TunnelStateName::Failed => Info {
            state: RunState::Failed, connections: 0, code: Some(to_run_code(ev.code).unwrap_or(Code::Failed)),
            public_check: PublicCheck::Unknown,
        },
        TunnelStateName::Closed if cur.state == RunState::Failed => cur,
        TunnelStateName::Closed => Info { state: RunState::Stopped, connections: 0, code: cur.code, public_check: PublicCheck::Unknown },
    }
}

pub fn event_effects(state: TunnelStateName) -> Effects {
    let ready = state == TunnelStateName::Ready;
    Effects {
        stop_poll: !ready, start_poll: ready, reset_tries: ready, read_count: ready, check_public: ready,
        block: state == TunnelStateName::Failed,
    }
}
