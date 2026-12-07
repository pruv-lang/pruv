use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TsPhase { Missing, Stopped, NeedsLogin, NeedsMachineAuth, NeedsApproval, Conflict, Denied, Ready, On, Error }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Approval, Login, MachineAuth, App, Missing }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal { Approval, Running }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner { Serve, Wizard, Connect, Again }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reopen { ApprovalReopen, ApprovalOpen, LoginReopen, LoginOpen, OpenAdmin, Download, Nothing }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ServeState { pub phase: TsPhase, pub https_allowed: Option<bool> }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WaitKey { pub job: i64, pub owner: Owner, pub kind: Kind, pub expired: bool, pub opened: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SshErr { Register, Auth, Hostkey, Refused, Timeout, Forward, Negotiate, NoPort, ForbiddenPort, Invalid, Unavailable, Cancelled, KeyInstall, MissingSsh, Busy, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SshLine { Ready, Starting, Retrying, Closed, Failed(SshErr) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinkState { Ready, Starting, Retrying, Closed, Failed, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase { Idle, Password, Hostkey }

pub fn is_ts_human(phase: Option<TsPhase>) -> bool {
    return phase == Some(TsPhase::Missing) || phase == Some(TsPhase::Stopped) ||
        phase == Some(TsPhase::NeedsLogin) || phase == Some(TsPhase::NeedsMachineAuth);
}

fn fold_ascii(byte: u8) -> u8 {
    if byte >= 65 && byte <= 90 { return byte + 32; }
    return byte;
}

fn ascii_at(text: &[u8], start: usize, lower: &[u8]) -> bool {
    let mut i: usize = 0;
    while i < lower.len()
    {
        if fold_ascii(text[start + i]) != lower[i] { return false; }
        i = i + 1;
    }
    return true;
}

pub fn is_ts_net(host: &str) -> bool {
    let n: usize = host.len();
    return n >= 7 && ascii_at(host.as_bytes(), n - 7, b".ts.net");
}

fn owner_text(owner: Owner) -> &'static str {
    match owner {
        Owner::Serve => ":serve:",
        Owner::Wizard => ":wizard:",
        Owner::Connect => ":connect:",
        Owner::Again => ":again:",
    }
}

fn kind_text(kind: Kind) -> &'static str {
    match kind {
        Kind::Approval => "approval:",
        Kind::Login => "login:",
        Kind::MachineAuth => "machine-auth:",
        Kind::App => "app:",
        Kind::Missing => "missing:",
    }
}

pub fn kind_of_phase(phase: TsPhase) -> Option<Kind> {
    match phase {
        TsPhase::NeedsLogin => Some(Kind::Login),
        TsPhase::NeedsMachineAuth => Some(Kind::MachineAuth),
        TsPhase::Missing => Some(Kind::Missing),
        _ => None,
    }
}

pub fn settled_by(goal: Goal, state: ServeState) -> bool {
    if goal == Goal::Approval {
        return state.https_allowed == Some(true) || state.phase == TsPhase::On;
    }
    return state.phase == TsPhase::Ready || state.phase == TsPhase::On ||
        state.phase == TsPhase::Conflict || state.phase == TsPhase::NeedsApproval ||
        state.phase == TsPhase::Denied;
}

pub fn reopen_of(kind: Kind, opened: bool) -> Reopen {
    match kind {
        Kind::Approval => {
            if opened { return Reopen::ApprovalReopen; }
            return Reopen::ApprovalOpen;
        }
        Kind::Login => {
            if opened { return Reopen::LoginReopen; }
            return Reopen::LoginOpen;
        }
        Kind::MachineAuth => Reopen::OpenAdmin,
        Kind::Missing => Reopen::Download,
        Kind::App => Reopen::Nothing,
    }
}

fn error_code(value: &str) -> SshErr {
    if value.starts_with("register:") { return SshErr::Register; }
    if value == "auth" { return SshErr::Auth; }
    if value == "hostkey" { return SshErr::Hostkey; }
    if value == "refused" { return SshErr::Refused; }
    if value == "timeout" { return SshErr::Timeout; }
    if value == "forward" { return SshErr::Forward; }
    if value == "negotiate" { return SshErr::Negotiate; }
    if value == "no-port" { return SshErr::NoPort; }
    if value == "forbidden-remote-port" { return SshErr::ForbiddenPort; }
    if value == "invalid" { return SshErr::Invalid; }
    if value == "unavailable" { return SshErr::Unavailable; }
    if value == "cancelled" { return SshErr::Cancelled; }
    if value == "key-install-failed" { return SshErr::KeyInstall; }
    if value == "missing-ssh" { return SshErr::MissingSsh; }
    if value == "busy" { return SshErr::Busy; }
    return SshErr::Other;
}

fn unreachable_code(value: &str) -> bool {
    return value == "refused" || value == "timeout" ||
        value == "exited" || value == "hostkey-scan";
}

// Width of an ECMAScript trim character starting at pos, in UTF-8 bytes.
fn space_width(text: &[u8], pos: usize) -> usize {
    let n: usize = text.len() - pos;
    let a: u8 = text[pos];
    if a == 32 || (a >= 9 && a <= 13) { return 1; }
    if n >= 2 && a == 194 && text[pos + 1] == 160 { return 2; }
    if n >= 3 {
        let b: u8 = text[pos + 1];
        let c: u8 = text[pos + 2];
        if (a == 225 && b == 154 && c == 128) ||
            (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175)) ||
            (a == 226 && b == 129 && c == 159) || (a == 227 && b == 128 && c == 128) ||
            (a == 239 && b == 187 && c == 191) { return 3; }
    }
    return 0;
}

fn skip_spaces(text: &[u8]) -> usize {
    let mut i: usize = 0;
    while i < text.len()
    {
        let width = space_width(text, i);
        if width == 0 { return i; }
        i = i + width;
    }
    return i;
}

fn trim_end(text: &[u8], start: usize) -> usize {
    let mut end: usize = text.len();
    while end > start
    {
        if end - start >= 3 && space_width(text, end - 3) == 3 { end = end - 3; }
        else if end - start >= 2 && space_width(text, end - 2) == 2 { end = end - 2; }
        else if space_width(text, end - 1) == 1 { end = end - 1; }
        else { return end; }
    }
    return end;
}

fn query_has_s(text: &[u8], lo: usize, hi: usize) -> bool {
    let mut i = lo;
    while i < hi
    {
        let start = i;
        while i < hi && text[i] != 61 && text[i] != 38
        { i = i + 1; }
        // Form decoding can yield the one-byte key "s" from only these two spellings.
        if (i - start == 1 && text[start] == 115) ||
            (i - start == 3 && &text[start..i] == b"%73") { return true; }
        while i < hi && text[i] != 38
        { i = i + 1; }
        if i < hi { i = i + 1; }
    }
    return false;
}

pub fn ssh_link_ok(value: &str) -> bool {
    let value = value.as_bytes();
    let lo = skip_spaces(value);
    let hi = trim_end(value, lo);
    if hi - lo < 12 || !ascii_at(value, lo, b"lair://pair?") { return false; }
    let mut query = lo + 12;
    // URLSearchParams removes one leading '?' from its string input.
    if query < hi && value[query] == 63 { query = query + 1; }
    return query_has_s(value, query, hi);
}

pub fn ssh_wanted(link: &str, manual_open: bool, supported: bool, host: &str, user: &str) -> bool {
    return link.len() > 0 || (manual_open && supported &&
        (skip_spaces(host.as_bytes()) < host.len() || skip_spaces(user.as_bytes()) < user.len()));
}

pub fn ssh_dirty(link: &str, password: &str, host: &str, user: &str, code: &str, phase: Phase) -> bool {
    return link.len() > 0 || password.len() > 0 || host.len() > 0 ||
        user.len() > 0 || code.len() > 0 || phase != Phase::Idle;
}

pub fn ssh_line(state: LinkState, code: &Option<String>) -> Option<SshLine> {
    match state {
        LinkState::Ready => Some(SshLine::Ready),
        LinkState::Starting => Some(SshLine::Starting),
        LinkState::Retrying => Some(SshLine::Retrying),
        LinkState::Closed => Some(SshLine::Closed),
        LinkState::Failed => Some(SshLine::Failed(ssh_err(code))),
        LinkState::Other => None,
    }
}

pub fn wait_key(wait: Option<WaitKey>) -> String {
    match wait {
        None => String::new(),
        Some(w) => {
            let mut out = String::new();
            write!(out, "{}", w.job).unwrap();
            out.push_str(owner_text(w.owner));
            out.push_str(kind_text(w.kind));
            if w.expired { out.push_str("x:"); }
            else { out.push_str("w:"); }
            if w.opened { out.push_str("o"); }
            else { out.push_str("c"); }
            out
        }
    }
}

pub fn ssh_err(code: &Option<String>) -> SshErr {
    match code {
        Some(value) => error_code(value),
        None => SshErr::Other,
    }
}

pub fn unreachable(code: &Option<String>) -> bool {
    match code {
        Some(value) => unreachable_code(value),
        None => false,
    }
}
