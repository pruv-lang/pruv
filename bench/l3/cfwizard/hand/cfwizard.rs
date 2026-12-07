#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CfCode {
    MissingBinary,
    UnsupportedPlatform,
    DownloadFailed,
    DigestMismatch,
    BinaryBroken,
    LoginRunning,
    LoginTimeout,
    LoginCancelled,
    LoginFailed,
    LoginNeeded,
    CertInvalid,
    NoZone,
    ZoneUnknown,
    NameInvalid,
    NameTaken,
    DnsConflict,
    Permission,
    Network,
    ApiFailed,
    CreateFailed,
    RouteFailed,
    TokenInvalid,
    TokenStorageUnavailable,
    TokenLocked,
    EdgeDown,
    DoorOff,
    PublicUnreachable,
    PublicProtected,
    DeleteBusy,
    DeleteFailed,
    DnsCleanupFailed,
    TargetChanged,
    Busy,
    GuestMode,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryKind {
    Plain,
    Login,
    Rename,
    Check,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Token,
    Named,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Unset,
    Created,
    Routed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Stopped,
    Starting,
    Ready,
    Retrying,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Unknown,
    Checking,
    Passed,
    Protected,
    Unreachable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepId {
    Bin,
    Token,
    Door,
    Run,
    Check,
    Login,
    Create,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunLine {
    Ready(i64),
    Starting,
    Retrying,
    Failed,
    Stopped,
}

#[derive(Clone, Copy)]
pub struct BlockFlags {
    pub blocked: Option<CfCode>,
    pub force_login: bool,
    pub domain_needed: bool,
    pub rename_needed: bool,
}

#[derive(Clone, Copy)]
pub struct CfState {
    pub found: bool,
    pub mode: Option<Mode>,
    pub logged_in: bool,
    pub stage: Stage,
    pub run: RunState,
    pub connections: i64,
    pub check: Check,
    pub token_saved: bool,
}

#[derive(Clone, Copy)]
pub struct StepDef {
    pub id: StepId,
    pub done: bool,
}

pub fn code_of(raw: &str) -> CfCode {
    match raw {
        "missing-binary" => CfCode::MissingBinary,
        "unsupported-platform" => CfCode::UnsupportedPlatform,
        "download-failed" => CfCode::DownloadFailed,
        "digest-mismatch" => CfCode::DigestMismatch,
        "binary-broken" => CfCode::BinaryBroken,
        "login-running" => CfCode::LoginRunning,
        "login-timeout" => CfCode::LoginTimeout,
        "login-cancelled" => CfCode::LoginCancelled,
        "login-failed" => CfCode::LoginFailed,
        "login-needed" => CfCode::LoginNeeded,
        "cert-invalid" => CfCode::CertInvalid,
        "no-zone" => CfCode::NoZone,
        "zone-unknown" => CfCode::ZoneUnknown,
        "name-invalid" => CfCode::NameInvalid,
        "name-taken" => CfCode::NameTaken,
        "dns-conflict" => CfCode::DnsConflict,
        "permission" => CfCode::Permission,
        "network" => CfCode::Network,
        "api-failed" => CfCode::ApiFailed,
        "create-failed" => CfCode::CreateFailed,
        "route-failed" => CfCode::RouteFailed,
        "token-invalid" => CfCode::TokenInvalid,
        "token-storage-unavailable" => CfCode::TokenStorageUnavailable,
        "token-locked" => CfCode::TokenLocked,
        "edge-down" => CfCode::EdgeDown,
        "door-off" => CfCode::DoorOff,
        "public-unreachable" => CfCode::PublicUnreachable,
        "public-protected" => CfCode::PublicProtected,
        "delete-busy" => CfCode::DeleteBusy,
        "delete-failed" => CfCode::DeleteFailed,
        "dns-cleanup-failed" => CfCode::DnsCleanupFailed,
        "target-changed" => CfCode::TargetChanged,
        "busy" => CfCode::Busy,
        "guest-mode" => CfCode::GuestMode,
        _ => CfCode::Failed,
    }
}

fn login_code(code: CfCode) -> bool {
    matches!(code, CfCode::LoginTimeout | CfCode::LoginCancelled | CfCode::LoginFailed
        | CfCode::LoginNeeded | CfCode::CertInvalid | CfCode::NoZone | CfCode::Permission)
}

fn rename_code(code: CfCode) -> bool {
    matches!(code, CfCode::NameInvalid | CfCode::NameTaken | CfCode::DnsConflict)
}

pub fn retry_kind(blocked: Option<CfCode>) -> RetryKind {
    if let Some(code) = blocked {
        if login_code(code) { return RetryKind::Login; }
        if rename_code(code) { return RetryKind::Rename; }
        if code == CfCode::PublicProtected { return RetryKind::Check; }
    }
    RetryKind::Plain
}

pub fn block_flags(flags: BlockFlags, code: CfCode) -> BlockFlags {
    BlockFlags {
        blocked: Some(code),
        force_login: flags.force_login || login_code(code),
        domain_needed: flags.domain_needed || code == CfCode::ZoneUnknown,
        rename_needed: flags.rename_needed || rename_code(code),
    }
}

// [a-z0-9]
pub fn is_low_alnum(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 97 && b <= 122)
}
pub fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 {
        return b + 32;
    }
    b
}

fn label_in(s: &str, lo: usize, hi: usize) -> bool {
    if hi - lo < 1 || hi - lo > 63 {
        return false;
    }
    if !is_low_alnum(s.as_bytes()[lo]) || !is_low_alnum(s.as_bytes()[hi - 1]) {
        return false;
    }
    let mut k = lo + 1;
    while k < hi - 1 {
        if !is_low_alnum(s.as_bytes()[k]) && s.as_bytes()[k] != 45 {
            return false;
        }
        k += 1;
    }
    true
}

pub fn is_subdomain_label(name: &str) -> bool {
    label_in(name, 0, name.len())
}

pub fn is_domain_name(value: &str) -> bool {
    let n = value.len();
    if n < 3 || n > 253 {
        return false;
    }
    let mut labels = 1;
    let mut lo = 0;
    let mut k = 0;
    while k < n {
        if value.as_bytes()[k] == 46 {
            if !label_in(value, lo, k) {
                return false;
            }
            labels += 1;
            lo = k + 1;
        }
        k += 1;
    }
    labels >= 2 && label_in(value, lo, n)
}

fn prefix_at(value: &str, at: usize, prefix: &str, fold: bool) -> bool {
    if at > value.len() || prefix.len() > value.len() - at { return false; }
    let mut j = 0;
    while j < prefix.len() {
        let byte = value.as_bytes()[at + j];
        let actual = if fold { lower(byte) } else { byte };
        if actual != prefix.as_bytes()[j] { return false; }
        j += 1;
    }
    true
}

pub fn route_saved(enabled: bool, via_cloudflare: bool, addresses: &[String], host: &str) -> bool {
    if !enabled || !via_cloudflare { return false; }
    let mut i = 0;
    while i < addresses.len() {
        let address = &addresses[i];
        if address.len() >= 8 && address.len() - 8 == host.len()
            && prefix_at(address, 0, "https://", false) && prefix_at(address, 8, host, false)
        { return true; }
        i += 1;
    }
    false
}

pub fn other_mode(cf_mode: Option<Mode>, branch: Mode) -> Option<Mode> {
    if let Some(mode) = cf_mode {
        if mode != branch { return Some(mode); }
    }
    None
}

pub fn checked_ok(check: Option<Check>) -> bool {
    check == Some(Check::Passed)
}

pub fn step_defs(cf: Option<CfState>, hostname: Option<&str>, addresses: &[String],
                 door_off: bool, cf_enabled: bool, via_cloudflare: bool,
                 branch: Mode, login_waiting: bool) -> Vec<StepDef> {
    let state = cf.unwrap_or(CfState {
        found: false, mode: None, logged_in: false, stage: Stage::Unset,
        run: RunState::Stopped, connections: 0, check: Check::Unknown, token_saved: false,
    });
    let mine = other_mode(state.mode, branch).is_none();
    let run = mine && state.run == RunState::Ready;
    let mut door = false;
    if cf.is_some() && mine && !door_off {
        if let Some(host) = hostname {
            door = !host.is_empty() && route_saved(cf_enabled, via_cloudflare, addresses, host);
        }
    }
    let check = mine && checked_ok(Some(state.check));
    let mut out = Vec::new();
    out.push(StepDef { id: StepId::Bin, done: state.found });
    if branch == Mode::Token {
        let token = mine && state.mode == Some(Mode::Token) && state.token_saved;
        out.push(StepDef { id: StepId::Token, done: token });
    } else {
        let routed = mine && state.mode == Some(Mode::Named) && state.stage == Stage::Routed;
        let login = !login_waiting && (state.logged_in || routed);
        out.push(StepDef { id: StepId::Login, done: login });
        out.push(StepDef { id: StepId::Create, done: routed });
    }
    out.push(StepDef { id: StepId::Door, done: door });
    out.push(StepDef { id: StepId::Run, done: run });
    out.push(StepDef { id: StepId::Check, done: check });
    out
}

// UTF-8 byte lengths of the ECMAScript whitespace and line terminators.
fn space_at(t: &str, k: usize, hi: usize) -> usize {
    let bytes = t.as_bytes();
    let c = bytes[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < hi && bytes[k + 1] == 160 {
        return 2;
    }
    if k + 2 < hi {
        let d = bytes[k + 1];
        let e = bytes[k + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((e >= 128 && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

pub fn public_host(host: &str) -> bool {
    is_domain_name(host)
}

pub fn normalize_host(value: &str) -> String {
    let n = value.len();
    let mut i = 0;
    while i < n {
        let space = space_at(value, i, n);
        if space == 0 { break; }
        i += space;
    }
    if prefix_at(value, i, "https://", true) {
        i += 8;
    } else if prefix_at(value, i, "http://", true) {
        i += 7;
    }
    let mut out = String::new();
    let mut trailing = false;
    while i < n {
        let byte = lower(value.as_bytes()[i]);
        let space = space_at(value, i, n);
        if space != 0 {
            trailing = true;
            i += space;
        } else {
            if trailing { return String::new(); }
            if byte == 47 || byte == 63 || byte == 35 { break; }
            if !is_low_alnum(byte) && byte != 45 && byte != 46 { return String::new(); }
            if out.len() >= 253 { return String::new(); }
            out.push(char::from(byte));
            i += 1;
        }
    }
    if !public_host(&out) { return String::new(); }
    out
}

pub fn token_inputs_ready(mode: Option<Mode>, token_saved: bool, token_present: bool, host_draft: &str) -> bool {
    (mode == Some(Mode::Token) && token_saved) || (token_present && !normalize_host(host_draft).is_empty())
}

pub fn check_settled(check: Check) -> bool {
    check == Check::Passed || check == Check::Protected
}

pub fn create_fields_in_row(branch: Mode, domain_needed: bool, rename_needed: bool,
                            mode: Option<Mode>, stage: Stage) -> bool {
    branch == Mode::Named && (domain_needed || rename_needed)
        && !(mode == Some(Mode::Named) && stage == Stage::Routed)
}

pub fn run_line(state: RunState, connections: i64) -> RunLine {
    match state {
        RunState::Ready => RunLine::Ready(connections),
        RunState::Starting => RunLine::Starting,
        RunState::Retrying => RunLine::Retrying,
        RunState::Failed => RunLine::Failed,
        RunState::Stopped => RunLine::Stopped,
    }
}
