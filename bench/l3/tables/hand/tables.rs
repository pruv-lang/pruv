// LMAP-D hand Rust: const tables and enum decisions of four Lair pieces (Lair commit 657ef63e), written first, as a
// Rust programmer writes the job. root.pruv ports this file with the same structure (README.md, structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- shared: byte equality against a table entry
fn same_text(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    if x.len() != y.len() {
        return false;
    }
    let mut k = 0;
    while k < x.len() {
        if x[k] != y[k] {
            return false;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- shared/contracts.ts ENGINE_IDS (order kept)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    Codex,
    Claude,
    Agy,
    Grok,
    Opencode,
    Kiro,
    Qwen,
    Gemini,
    Copilot,
    Cursor,
}

// The position in ENGINE_IDS (`ENGINE_IDS.includes(name)` with the index kept).
fn engine_position(name: &str) -> Option<i64> {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    let mut i = 0;
    while i < names.len() {
        if same_text(name, names[i]) {
            return Some(i as i64);
        }
        i += 1;
    }
    None
}

// Entry i of the table (the last arm takes the last entry). A Rust programmer would keep a `[Engine; 10]` next to
// the names; Pruv has no fixed arrays of enums (NOTES LMAPD-G1), so both sides match on the index.
fn engine_at(i: i64) -> Engine {
    match i {
        0 => Engine::Codex,
        1 => Engine::Claude,
        2 => Engine::Agy,
        3 => Engine::Grok,
        4 => Engine::Opencode,
        5 => Engine::Kiro,
        6 => Engine::Qwen,
        7 => Engine::Gemini,
        8 => Engine::Copilot,
        _ => Engine::Cursor,
    }
}

pub fn engine_of(name: &str) -> Option<Engine> {
    match engine_position(name) {
        Some(i) => Some(engine_at(i)),
        None => None,
    }
}

// ---------------------------------------------------------------- backend/delegation/capabilities.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Research,
    Generate,
    Write,
    Check,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Files {
    Scope,
    Copy,
    No,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shell {
    No,
    ReadOnly,
    Approval,
    Copy,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Write {
    No,
    Copy,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Web {
    Policy,
    No,
}

// appTools, priorResults and followup are false for every worker, so they are not fields.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Caps {
    pub files: Files,
    pub shell: Shell,
    pub write: Write,
    pub web: Web,
    pub output_limit: Option<i64>,
}

pub const CLAUDE_OUTPUT_LIMIT: i64 = 30_000;
pub const CODEX_OUTPUT_LIMIT: i64 = 40_000;

fn caps(files: Files, shell: Shell, write: Write, web: Web, limit: Option<i64>) -> Caps {
    Caps { files, shell, write, web, output_limit: limit }
}

// `engine` is None for an engine id outside the list (the TS `default:` arm).
pub fn effective_capabilities(engine: Option<Engine>, mode: Mode) -> Caps {
    match engine {
        Some(Engine::Claude) => match mode {
            Mode::Research => caps(Files::Scope, Shell::ReadOnly, Write::No, Web::Policy, Some(CLAUDE_OUTPUT_LIMIT)),
            Mode::Check => caps(Files::Scope, Shell::Approval, Write::No, Web::No, Some(CLAUDE_OUTPUT_LIMIT)),
            Mode::Write => caps(Files::Copy, Shell::No, Write::Copy, Web::No, None),
            Mode::Generate => caps(Files::No, Shell::No, Write::No, Web::No, None),
        },
        Some(Engine::Codex) => match mode {
            Mode::Research => caps(Files::Scope, Shell::ReadOnly, Write::No, Web::Policy, Some(CODEX_OUTPUT_LIMIT)),
            Mode::Check => caps(Files::Scope, Shell::Approval, Write::No, Web::No, Some(CODEX_OUTPUT_LIMIT)),
            Mode::Write => caps(Files::Copy, Shell::Copy, Write::Copy, Web::No, Some(CODEX_OUTPUT_LIMIT)),
            Mode::Generate => caps(Files::No, Shell::No, Write::No, Web::No, None),
        },
        Some(Engine::Grok) | Some(Engine::Agy) => match mode {
            Mode::Research => caps(Files::Scope, Shell::No, Write::No, Web::Policy, None),
            Mode::Check => caps(Files::Scope, Shell::Approval, Write::No, Web::No, None),
            Mode::Write => caps(Files::Copy, Shell::No, Write::Copy, Web::No, None),
            Mode::Generate => caps(Files::No, Shell::No, Write::No, Web::No, None),
        },
        Some(Engine::Opencode) | Some(Engine::Kiro) | Some(Engine::Qwen) => match mode {
            Mode::Research => caps(Files::Scope, Shell::No, Write::No, Web::No, None),
            Mode::Check => caps(Files::Scope, Shell::Approval, Write::No, Web::No, None),
            Mode::Write => caps(Files::Copy, Shell::No, Write::Copy, Web::No, None),
            Mode::Generate => caps(Files::No, Shell::No, Write::No, Web::No, None),
        },
        _ => caps(Files::No, Shell::No, Write::No, Web::No, None),
    }
}

// ---------------------------------------------------------------- backend/settings-compare/keys.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Notifications,
    Chat,
    Run,
    Recovery,
    App,
    NewChat,
}

// SETTING_KEYS in line order (the order is the screen and response order).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingKey {
    OsNotifications,
    AnswerLanguage,
    AnswerDetail,
    ChangeMarks,
    EmptyPaneOpen,
    SubSessionRunning,
    AutoCompactTokens,
    AutoRestart,
    OutputFolderOff,
    RequestBudget,
    RecoveryAutoResume,
    RecoveryOnLimit,
    RecoveryOverloadFallback,
    ReleaseNotesShowAfterUpdate,
    CommonMemoryAutoSave,
    AppActionsEnabled,
    NewChatEngine,
    NewChatModels,
    NewChatEfforts,
}

// Entry i of the table (the last arm takes the last entry). A Rust programmer would keep a `[SettingKey; 19]` next to
// the names; Pruv has no fixed arrays of enums (NOTES LMAPD-G1), so both sides match on the index.
fn setting_key_at(i: i64) -> SettingKey {
    match i {
        0 => SettingKey::OsNotifications,
        1 => SettingKey::AnswerLanguage,
        2 => SettingKey::AnswerDetail,
        3 => SettingKey::ChangeMarks,
        4 => SettingKey::EmptyPaneOpen,
        5 => SettingKey::SubSessionRunning,
        6 => SettingKey::AutoCompactTokens,
        7 => SettingKey::AutoRestart,
        8 => SettingKey::OutputFolderOff,
        9 => SettingKey::RequestBudget,
        10 => SettingKey::RecoveryAutoResume,
        11 => SettingKey::RecoveryOnLimit,
        12 => SettingKey::RecoveryOverloadFallback,
        13 => SettingKey::ReleaseNotesShowAfterUpdate,
        14 => SettingKey::CommonMemoryAutoSave,
        15 => SettingKey::AppActionsEnabled,
        16 => SettingKey::NewChatEngine,
        17 => SettingKey::NewChatModels,
        _ => SettingKey::NewChatEfforts,
    }
}

// `Object.hasOwn(SETTING_KEYS, name) ? SETTING_KEYS[name] : undefined` (settings-compare/requests.ts:52).
pub fn setting_key_of(name: &str) -> Option<SettingKey> {
    let names: [&str; 19] = [
        "osNotifications", "answerLanguage", "answerDetail", "changeMarks", "emptyPaneOpen", "subSessionRunning",
        "autoCompactTokens", "autoRestart", "outputFolderOff", "requestBudget", "recovery.autoResume", "recovery.onLimit",
        "recovery.overloadFallback", "releaseNotes.showAfterUpdate", "commonMemoryAutoSave", "appActionsEnabled",
        "newChat.engine", "newChat.models", "newChat.efforts",
    ];
    let mut i = 0;
    while i < names.len() {
        if same_text(name, names[i]) {
            return Some(setting_key_at(i as i64));
        }
        i += 1;
    }
    None
}

pub fn group_of(key: SettingKey) -> Group {
    match key {
        SettingKey::OsNotifications => Group::Notifications,
        SettingKey::AnswerLanguage | SettingKey::AnswerDetail | SettingKey::ChangeMarks | SettingKey::EmptyPaneOpen => Group::Chat,
        SettingKey::SubSessionRunning | SettingKey::AutoCompactTokens | SettingKey::AutoRestart | SettingKey::OutputFolderOff
        | SettingKey::RequestBudget => Group::Run,
        SettingKey::RecoveryAutoResume | SettingKey::RecoveryOnLimit | SettingKey::RecoveryOverloadFallback => Group::Recovery,
        SettingKey::ReleaseNotesShowAfterUpdate | SettingKey::CommonMemoryAutoSave | SettingKey::AppActionsEnabled => Group::App,
        SettingKey::NewChatEngine | SettingKey::NewChatModels | SettingKey::NewChatEfforts => Group::NewChat,
    }
}

// The JSON layer: `Int(n)` for a number that is an exact integer in i64 range (-0 is 0), `Num` for any other number,
// `Text` for a string (its text is the separate `text` argument), `Object` for a plain object, `Other` for the rest
// (array, undefined).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Num,
    Text,
    Object,
    Other,
}

// The normalized value of `parse`: `Choice(i)` is entry i of the key's list; `Object` hands an object over to the
// object parsers (`parse_budget`; the engine maps are not ported, NOTES LMAPD-G2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Parsed {
    Invalid,
    Null,
    Bool(bool),
    Int(i64),
    Choice(i64),
    Object,
}

pub const RUNNING_MIN: i64 = 1;
pub const RUNNING_MAX: i64 = 8;

fn choice<const N: usize>(list: [&str; N], value: Value, text: &str) -> Parsed {
    if value != Value::Text {
        return Parsed::Invalid;
    }
    let mut i = 0;
    while i < list.len() {
        if same_text(text, list[i]) {
            return Parsed::Choice(i as i64);
        }
        i += 1;
    }
    Parsed::Invalid
}

pub fn parse_value(key: SettingKey, value: Value, text: &str) -> Parsed {
    match key {
        SettingKey::OsNotifications | SettingKey::ChangeMarks | SettingKey::AutoRestart | SettingKey::OutputFolderOff
        | SettingKey::RecoveryAutoResume | SettingKey::RecoveryOverloadFallback | SettingKey::ReleaseNotesShowAfterUpdate
        | SettingKey::CommonMemoryAutoSave | SettingKey::AppActionsEnabled => match value {
            Value::Bool(b) => Parsed::Bool(b),
            _ => Parsed::Invalid,
        },
        SettingKey::AnswerLanguage => choice(["screen", "written", "ko", "en", "ja", "zh"], value, text),
        SettingKey::AnswerDetail => choice(["simple", "standard", "full"], value, text),
        SettingKey::EmptyPaneOpen => choice(["grow", "sidebar", "new-set"], value, text),
        SettingKey::RecoveryOnLimit => choice(["stop", "wait", "fallback"], value, text),
        SettingKey::SubSessionRunning => match value {
            Value::Int(n) if n >= RUNNING_MIN && n <= RUNNING_MAX => Parsed::Int(n),
            _ => Parsed::Invalid,
        },
        SettingKey::AutoCompactTokens => match value {
            Value::Null => Parsed::Null,
            Value::Int(n) if n == 150_000 || n == 250_000 => Parsed::Int(n),
            _ => Parsed::Invalid,
        },
        SettingKey::NewChatEngine => match value {
            Value::Null => Parsed::Null,
            Value::Text => match engine_position(text) {
                Some(i) => Parsed::Choice(i),
                None => Parsed::Invalid,
            },
            _ => Parsed::Invalid,
        },
        SettingKey::RequestBudget => match value {
            Value::Null => Parsed::Null,
            Value::Object => Parsed::Object,
            _ => Parsed::Invalid,
        },
        SettingKey::NewChatModels | SettingKey::NewChatEfforts => match value {
            Value::Object => Parsed::Object,
            _ => Parsed::Invalid,
        },
    }
}

// parseBudget on an object: `key_count` is Object.keys(value).length, and for each BUDGET_UNIT_RANGE key in table
// order (timeMinutes, delegations, commands, reviews, checks) `ints[i]` says the value is an integer number in i64
// range and `items[i]` holds it. The accepted object is the five items as they are.
pub fn parse_budget(key_count: i64, items: &[i64], ints: &[bool]) -> bool {
    let min: [i64; 5] = [10, 1, 1, 1, 1];
    let max: [i64; 5] = [1440, 999, 99, 99, 99];
    if key_count != 5 {
        return false;
    }
    let mut i = 0;
    while i < 5 {
        if !ints[i] || items[i] < min[i] || items[i] > max[i] {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- desktop/update/asset-keys.ts
// [...DESKTOP_ASSET_KEYS, ...LINK_ASSET_KEYS] in that order (the feed.ts:87 walk).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AssetKey {
    DarwinArm64,
    Win32X64,
    LinuxX64,
    LinuxArm64,
    LinuxX64Deb,
    LinuxArm64Deb,
}

// Entry i of the table (the last arm takes the last entry). A Rust programmer would keep a `[AssetKey; 6]` next to
// the names; Pruv has no fixed arrays of enums (NOTES LMAPD-G1), so both sides match on the index.
fn asset_key_at(i: i64) -> AssetKey {
    match i {
        0 => AssetKey::DarwinArm64,
        1 => AssetKey::Win32X64,
        2 => AssetKey::LinuxX64,
        3 => AssetKey::LinuxArm64,
        4 => AssetKey::LinuxX64Deb,
        _ => AssetKey::LinuxArm64Deb,
    }
}

pub fn asset_key_of(name: &str) -> Option<AssetKey> {
    let names: [&str; 6] = ["darwin-arm64", "win32-x64", "linux-x64", "linux-arm64", "linux-x64-deb", "linux-arm64-deb"];
    let mut i = 0;
    while i < names.len() {
        if same_text(name, names[i]) {
            return Some(asset_key_at(i as i64));
        }
        i += 1;
    }
    None
}

// DESKTOP_ASSET_KEYS (UpdatePlatform): swapped in by the app; LINK_ASSET_KEYS are download links only.
pub fn is_desktop_asset(key: AssetKey) -> bool {
    match key {
        AssetKey::DarwinArm64 | AssetKey::Win32X64 | AssetKey::LinuxX64 | AssetKey::LinuxArm64 => true,
        AssetKey::LinuxX64Deb | AssetKey::LinuxArm64Deb => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Platform {
    Darwin,
    Win32,
    Linux,
    Other,
}

// UPDATE_EXECUTABLE_NAMES[platform].includes(name) (verify.ts:81; empty for other platforms). Exact compare, also on
// Windows (the case fold is targetExecutable's same-name rule, not this table).
pub fn executable_allowed(platform: Platform, name: &str) -> bool {
    let darwin: [&str; 2] = ["Lair Preview", "Lair"];
    let win32: [&str; 2] = ["LairPreview.exe", "Lair.exe"];
    let linux: [&str; 2] = ["lair-preview", "lair"];
    match platform {
        Platform::Darwin => same_text(name, darwin[0]) || same_text(name, darwin[1]),
        Platform::Win32 => same_text(name, win32[0]) || same_text(name, win32[1]),
        Platform::Linux => same_text(name, linux[0]) || same_text(name, linux[1]),
        Platform::Other => false,
    }
}

// ---------------------------------------------------------------- desktop/remote-routes/tunnels.ts (retry decision)
// TunnelCode = SshFailureCode | RemoteCloudflareCode | 'spawn' | 'not-ready' | 'exited', in the order of the TS types.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TunnelCode {
    Auth, Hostkey, Refused, Timeout, Forward, Negotiate, Other,
    MissingBinary, UnsupportedPlatform, DownloadFailed, DigestMismatch, BinaryBroken,
    LoginRunning, LoginTimeout, LoginCancelled, LoginFailed, LoginNeeded, CertInvalid,
    NoZone, ZoneUnknown, NameInvalid, NameTaken, DnsConflict, Permission, Network, ApiFailed,
    CreateFailed, RouteFailed,
    TokenInvalid, TokenStorageUnavailable, TokenLocked,
    EdgeDown, DoorOff, PublicUnreachable, PublicProtected,
    DeleteBusy, DeleteFailed, DnsCleanupFailed, TargetChanged,
    Busy, GuestMode, Failed,
    Spawn, NotReady, Exited,
}

// After a run ends: `Failed` stops with the retry count unchanged; `Retrying` waits `delay_ms` and runs again with
// the count raised by one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Failed(i64),
    Retrying(i64, i64),
}

// BACKOFF_MS[min(retries, 4)]; `retries` counts runs since the last ready (ready resets it to 0).
pub fn backoff_ms(retries: i64) -> i64 {
    let table: [i64; 5] = [2000, 4000, 8000, 16000, 30000];
    if retries < 4 { table[retries as usize] } else { table[4] }
}

// `permanent` is the spec.permanent?.(code) answer (false when the spec has none); `terminal` is runOnce's flag.
pub fn after_run(code: TunnelCode, terminal: bool, permanent: bool, retries: i64) -> Step {
    match code {
        TunnelCode::Auth | TunnelCode::Hostkey | TunnelCode::Negotiate => Step::Failed(retries),
        _ if terminal || permanent => Step::Failed(retries),
        _ => Step::Retrying(backoff_ms(retries), retries + 1),
    }
}
