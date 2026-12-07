#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EnvKeyKind {
    Other,
    SessionMarker,
    AccountEnv,
    AutoCompact,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HandshakeReply {
    Ignore,
    ReadBody,
    RejectWithMessage,
    RejectWithDefaultMessage,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VersionCheck {
    Unreadable,
    BelowMinimum,
    Ready,
    InitNeeded,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountProvider {
    FirstParty,
    Bedrock,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountState {
    ApiKey,
    ClaudeProfile,
    Bedrock,
    OtherProvider,
    SignedOut,
    ExtraAccountLogin,
    DefaultAccountLogin,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UsageReply {
    Usage,
    LoginNeeded,
    RunFailed,
    NoReply,
    BadFormat,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LabelStyle {
    Plain,
    DefaultNamed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathObservation {
    NoGit,
    GitOnly,
    GitAndBash,
}

pub fn older(a:i64, b:i64, c:i64, x:i64, y:i64, z:i64) -> bool {
    a < x || (a == x && (b < y || (b == y && c < z)))
}

pub fn silent_turn_use(empty:bool) -> bool {
    !empty
}

pub fn env_drop(kind: EnvKeyKind, account: bool, local: bool) -> bool {
    match kind {
        EnvKeyKind::Other => false,
        EnvKeyKind::SessionMarker => true,
        EnvKeyKind::AccountEnv => account,
        EnvKeyKind::AutoCompact => account && local,
    }
}

pub fn powershell_override(windows:bool, user_set:bool, bash:bool) -> bool {
    windows && !user_set && bash
}

pub fn handshake_reply(control: bool, request: bool, error: bool, error_text: bool) -> HandshakeReply {
    if !control || !request { return HandshakeReply::Ignore; }
    if !error { return HandshakeReply::ReadBody; }
    if error_text { return HandshakeReply::RejectWithMessage; }
    HandshakeReply::RejectWithDefaultMessage
}

pub fn handshake_keep(units:i64) -> bool {
    1 <= units && units <= 120
}

pub fn handshake_effort(units:i64) -> bool {
    1 <= units && units <= 40
}

pub fn inspect_version(
    parsed: bool,
    outdated: bool,
    provider: bool,
    api: bool,
    version_only: bool,
) -> VersionCheck {
    if !parsed { return VersionCheck::Unreadable; }
    if outdated { return VersionCheck::BelowMinimum; }
    if provider && (!api || version_only) { return VersionCheck::Ready; }
    VersionCheck::InitNeeded
}

pub fn inspect_account(
    connected: bool,
    profile: bool,
    signed_out: bool,
    provider: AccountProvider,
    extra: bool,
    key: bool,
) -> AccountState {
    if connected { return AccountState::ApiKey; }
    if profile && signed_out { return AccountState::SignedOut; }
    if profile { return AccountState::ClaudeProfile; }
    match provider {
        AccountProvider::Bedrock => return AccountState::Bedrock,
        AccountProvider::Other => return AccountState::OtherProvider,
        AccountProvider::FirstParty => {}
    }
    if extra { return AccountState::ExtraAccountLogin; }
    if key { return AccountState::ApiKey; }
    AccountState::DefaultAccountLogin
}

pub fn usage_reply(windows: bool, login: bool, failed: bool, text: bool) -> UsageReply {
    if windows { return UsageReply::Usage; }
    if login { return UsageReply::LoginNeeded; }
    if failed { return UsageReply::RunFailed; }
    if !text { return UsageReply::NoReply; }
    UsageReply::BadFormat
}

pub struct Version {
    pub a: i64,
    pub b: i64,
    pub c: i64,
    pub start: usize,
    pub end: usize,
}

fn full_end(s: &[u8], core_end: usize) -> usize {
    if core_end == s.len() || s[core_end] != b'-' { return core_end; }
    let mut i = core_end + 1;
    while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'.' || s[i] == b'-') {
        i += 1;
    }
    if i == core_end + 1 { core_end } else { i }
}

pub struct Span {
    pub start: usize,
    pub end: usize,
}

fn digits(s: &[u8], mut i: usize, end: usize) -> usize {
    while i < end && s[i].is_ascii_digit() { i += 1; }
    i
}

fn number(s: &[u8], mut i: usize, end: usize) -> Option<i64> {
    let mut n = 0;
    while i < end {
        if n > 99999999999999 { return None; }
        n = n * 10 + i64::from(s[i] - b'0');
        i += 1;
    }
    Some(n)
}

pub fn parse_version(text: &str) -> Option<Version> {
    let s = text.as_bytes();
    if s.len() < 5 { return None; }
    if s.len() == 5 && s[0].is_ascii_digit() && s[1] == b'.' && s[2].is_ascii_digit() && s[3] == b'.' && s[4].is_ascii_digit() {
        return Some(Version { a: i64::from(s[0] - b'0'), b: i64::from(s[2] - b'0'), c: i64::from(s[4] - b'0'), start: 0, end: 5 });
    }
    let mut i = 0;
    while i < s.len() {
        let a = digits(s, i, s.len());
        if i < a && a < s.len() && s[a] == b'.' {
            let b = digits(s, a + 1, s.len());
            if a + 1 < b && b < s.len() && s[b] == b'.' {
                let c = digits(s, b + 1, s.len());
                if b + 1 < c {
                    let x = number(s, i, a)?;
                    let y = number(s, a + 1, b)?;
                    let z = number(s, b + 1, c)?;
                    return Some(Version { a: x, b: y, c: z, start: i, end: full_end(s, c) });
                }
            }
        }
        i = if a == i { i + 1 } else { a };
    }
    None
}

fn space(c: u8) -> bool { c == 32 || (9..=13).contains(&c) }
fn word(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' }

fn trim(s: &[u8], end: usize) -> Span {
    let mut lo = 0;
    let mut hi = end;
    while lo < hi && space(s[lo]) { lo += 1; }
    while hi > lo && space(s[hi - 1]) { hi -= 1; }
    Span { start: lo, end: hi }
}

fn first(s: &[u8]) -> Span {
    let mut i = 0;
    while i + 3 < s.len() {
        if s[i] == 32 && s[i+1] == 194 && s[i+2] == 183 && s[i+3] == 32 {
            return trim(s, i);
        }
        i += 1;
    }
    trim(s, s.len())
}

fn family_end(s: &[u8], mut i: usize, end: usize) -> usize {
    while i < end && s[i].is_ascii_alphabetic() { i += 1; }
    i
}

// A dot can terminate the earlier run when a later run fails the suffix test.
fn version_end(s: &[u8], start: usize, end: usize, boundary: bool) -> usize {
    let mut i = start;
    let mut last = start;
    while i < end && s[i].is_ascii_digit() {
        let stop = digits(s, i, end);
        if stop == end || (boundary && !word(s[stop]))
            || (!boundary && (space(s[stop]) || s[stop] == b')')) { last = stop; }
        if stop == end || s[stop] != b'.' { break; }
        i = stop + 1;
    }
    last
}

fn named(s: &[u8], head: Span, fallback: bool) -> Option<Span> {
    let mut i = head.start;
    while i < head.end {
        if s[i].is_ascii_uppercase() && (i == head.start || !word(s[i - 1])) {
            let family = family_end(s, i, head.end);
            if family > i + 1 && family < head.end && s[family] == b' ' {
                let end = version_end(s, family + 1, head.end, true);
                if end > family + 1 { return Some(Span { start: i, end }); }
            }
        }
        if !fallback { break; }
        i += 1;
    }
    None
}

pub fn default_name(desc: &str) -> Option<Span> {
    let s = desc.as_bytes();
    if s.len() < 4 { return None; }
    if s.len() == 4 && s[0].is_ascii_uppercase() && s[1].is_ascii_alphabetic() && s[2] == b' ' && s[3].is_ascii_digit() {
        return Some(Span { start: 0, end: 4 });
    }
    named(s, first(s), true)
}

pub fn label_code(id: &str, desc: &str) -> LabelStyle {
    if id == "default" && default_name(desc).is_some() {
        LabelStyle::DefaultNamed
    } else {
        LabelStyle::Plain
    }
}

fn has_version(s: &[u8]) -> bool {
    let mut i = 0;
    while i + 1 < s.len() {
        if s[i].is_ascii_alphabetic() && s[i + 1] == b' '
            && version_end(s, i + 2, s.len(), false) > i + 2 { return true; }
        i += 1;
    }
    false
}

fn family_at(s: &[u8], family: &[u8]) -> Option<usize> {
    s.windows(family.len())
        .position(|candidate| candidate.eq_ignore_ascii_case(family))
        .map(|start| start + family.len())
}

pub fn model_label(id: &str, display: &str, desc: &str) -> String {
    let span = trim(display.as_bytes(), display.len());
    let name = if span.start == span.end || !display.is_char_boundary(span.start)
        || !display.is_char_boundary(span.end) { id } else { &display[span.start..span.end] };
    let d = desc.as_bytes();
    if id == "default" {
        return name.to_owned();
    }
    let Some(lead) = named(d, first(d), false) else {
        return name.to_owned();
    };
    if has_version(name.as_bytes()) {
        return name.to_owned();
    }
    let family = family_end(d, lead.start, lead.end);
    let Some(at) = family_at(name.as_bytes(), &d[lead.start..family]) else {
        return name.to_owned();
    };
    if family >= lead.end || !name.is_char_boundary(at)
        || !desc.is_char_boundary(family) || !desc.is_char_boundary(lead.end) { return name.to_owned(); }
    let mut out = String::with_capacity(name.len() + lead.end - family);
    out.push_str(&name[..at]);
    out.push_str(&desc[family..lead.end]);
    out.push_str(&name[at..]);
    out
}

fn account_index(id: &str, home: &str, ids: &[String], homes: &[String]) -> Option<usize> {
    ids.iter()
        .zip(homes)
        .position(|(row_id, row_home)| id == row_id && home == row_home)
}

pub fn run_model(model: &str, id: &str, home: &str, ids: &[String], homes: &[String]) -> Option<usize> {
    if model == "default" {
        account_index(id, home, ids, homes)
    } else {
        None
    }
}

pub fn default_value(matches: &[bool]) -> Option<usize> {
    matches.iter().position(|&matched| matched)
}

pub struct DefaultUpdate {
    /// Existing row to remove, either a matching account or the oldest row at capacity.
    pub remove: Option<usize>,
    pub append: bool,
}

pub fn remember_default(
    id: &str,
    home: &str,
    ids: &[String],
    homes: &[String],
    has_value: bool,
) -> DefaultUpdate {
    let mut remove = account_index(id, home, ids, homes);
    if has_value && remove.is_none() && ids.len() == 16 {
        remove = Some(0);
    }
    DefaultUpdate { remove, append: has_value }
}

pub fn git_bash(memo: Option<bool>, configured: Option<bool>, folders: &[PathObservation]) -> bool {
    if let Some(found) = memo.or(configured) {
        return found;
    }
    for folder in folders {
        match folder {
            PathObservation::NoGit => {}
            PathObservation::GitOnly => return false,
            PathObservation::GitAndBash => return true,
        }
    }
    false
}

pub fn env_configure(account: bool) -> bool { account }
pub fn env_provider(account: bool, provider: bool) -> bool { account && provider }
pub fn env_provider_model(account: bool, provider: bool, model: bool) -> bool { account && provider && model }
pub fn handshake_note(is_text: bool, nonempty: bool) -> bool { is_text && nonempty }
pub fn handshake_levels(supports: bool, is_array: bool) -> bool { supports && is_array }
pub fn handshake_fast(supports: bool) -> bool { supports }
