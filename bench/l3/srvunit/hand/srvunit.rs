// LMAP-UC hand Rust: src/server/service-unit.ts at Lair 5144fa1c7 (the pure parts).
// `has_control`, `push_escaped` and `serialize_exec_start` are bench/l3/textout's hand/unit.rs, copied unchanged (its README, LMAP-E piece 1).
// Strings are UTF-8; every cut point is an ASCII byte, so the TS's UTF-16 walks and these byte / char walks give the same words.

// ------------------------------------------------------------------ textout (copied unchanged)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitError {
    Control,
    TooLong,
}

pub const MAX_EXEC_START: usize = 536870888;

pub fn has_control(v: &str) -> bool {
    let b = v.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] < 32 || b[i] == 127 {
            return true;
        }
        i += 1;
    }
    false
}

// Append v with \ -> \\, " -> \", % -> %%, $ -> $$ (the TS replace chain in one pass).
pub fn push_escaped(out: &mut String, v: &str) {
    let b = v.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == 92 || c == 34 || c == 37 || c == 36 {
            out.push_str(&v[start..i]);
            if c == 92 {
                out.push_str("\\\\");
            } else if c == 34 {
                out.push_str("\\\"");
            } else if c == 37 {
                out.push_str("%%");
            } else {
                out.push_str("$$");
            }
            start = i + 1;
        }
        i += 1;
    }
    out.push_str(&v[start..]);
}

pub fn serialize_exec_start(words: &[String]) -> Result<String, UnitError> {
    let mut cap = 0;
    let mut k = 0;
    while k < words.len() {
        let w = words[k].len() + 3;
        if w > MAX_EXEC_START - cap {
            cap = MAX_EXEC_START;
        } else {
            cap += w;
        }
        k += 1;
    }
    let mut out = String::with_capacity(cap);
    let mut done = 0;
    let mut k = 0;
    while k < words.len() {
        let w = words[k].len() + 3;
        if w > MAX_EXEC_START - done {
            return Err(UnitError::TooLong);
        }
        done += w;
        if has_control(&words[k]) {
            return Err(UnitError::Control);
        }
        if k > 0 {
            out.push(' ');
        }
        out.push('"');
        push_escaped(&mut out, &words[k]);
        out.push('"');
        k += 1;
    }
    Ok(out)
}

// ------------------------------------------------------------------ JS whitespace (the `\s` class and `String.prototype.trim`)
fn js_space(c: char) -> bool {
    matches!(c as u32, 9..=13 | 32 | 160 | 5760 | 8192..=8202 | 8232 | 8233 | 8239 | 8287 | 12288 | 65279)
}

// ------------------------------------------------------------------ parseExecStart / serializeEnvironment
pub struct Parsed {
    pub ok: bool,
    pub words: Vec<String>,
}

/// parseExecStart: whitespace splits words, a double quote toggles quoting, inside quotes `\` takes the next character
/// literally, `%%` and `$$` collapse to one; an unterminated quote or a `\` at the end is not a valid text.
pub fn parse_exec_start(value: &str) -> Parsed {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut in_quote = false;
    let mut escaped = false;
    let mut skip: Option<char> = None;
    for c in value.chars() {
        if escaped {
            word.push(c);
            escaped = false;
            continue;
        }
        if skip == Some(c) {
            skip = None;
            continue;
        }
        skip = None;
        if !in_quote && js_space(c) {
            if in_word {
                words.push(std::mem::take(&mut word));
                in_word = false;
            }
            continue;
        }
        in_word = true;
        if c == '"' {
            in_quote = !in_quote;
        } else if c == '\\' && in_quote {
            escaped = true;
        } else {
            word.push(c);
            if c == '%' || c == '$' {
                skip = Some(c);
            }
        }
    }
    if in_quote {
        return Parsed { ok: false, words: Vec::new() };
    }
    if in_word {
        words.push(word);
    }
    Parsed { ok: true, words }
}

/// Append v with \ -> \\, " -> \", % -> %% (the `$` stays: Environment= values are not expanded the way ExecStart= is).
fn push_plain_escaped(out: &mut String, v: &str) {
    let b = v.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == 92 || c == 34 || c == 37 {
            out.push_str(&v[start..i]);
            if c == 92 {
                out.push_str("\\\\");
            } else if c == 34 {
                out.push_str("\\\"");
            } else {
                out.push_str("%%");
            }
            start = i + 1;
        }
        i += 1;
    }
    out.push_str(&v[start..]);
}

/// serializeEnvironment: `Environment="name=value"`; a control character in the name or the value gives None (the TS throws).
pub fn serialize_environment(name: &str, value: &str) -> Option<String> {
    if has_control(name) || has_control(value) {
        return None;
    }
    let mut out = String::with_capacity(name.len() + value.len() + 16);
    out.push_str("Environment=\"");
    push_plain_escaped(&mut out, name);
    out.push('=');
    push_plain_escaped(&mut out, value);
    out.push('"');
    Some(out)
}

// ------------------------------------------------------------------ servicePathValue
/// servicePathValue on a posix host (the service only exists under systemd): the PATH split on `:` plus the fallback folders,
/// absolute (`/...`) and first-seen only, joined by `:`.
pub fn service_path_value(path_env: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for item in path_env.split(':').chain(["/usr/local/bin", "/usr/bin", "/bin"]) {
        if item.starts_with('/') && !seen.contains(&item) {
            seen.push(item);
        }
    }
    seen.join(":")
}

// ------------------------------------------------------------------ renderUnit
/// renderUnit: the fixed lines, ExecStart from the serializer (the words, then `host serve --data-dir=<dir>`), the PATH line.
/// None when a text has a control character (the TS throws).
pub fn render_unit(exec_words: &[String], data_dir: &str, path_value: &str) -> Option<String> {
    let mut words: Vec<String> = exec_words.to_vec();
    words.push(String::from("host"));
    words.push(String::from("serve"));
    words.push(format!("--data-dir={data_dir}"));
    let exec = serialize_exec_start(&words).ok()?;
    let path_line = serialize_environment("PATH", path_value)?;
    let mut out = String::with_capacity(exec.len() + path_line.len() + 512);
    out.push_str("# lair host service install 이 만든 파일이야. 손으로 고치지 말고 다시 install --replace 해 줘.\n");
    out.push_str("[Unit]\nDescription=Lair host (사용자 서비스)\nAfter=network-online.target\nWants=network-online.target\n");
    out.push_str("StartLimitIntervalSec=300\nStartLimitBurst=5\n\n[Service]\nType=simple\nExecStart=");
    out.push_str(&exec);
    out.push_str("\nRestart=on-failure\nRestartSec=5\nRestartForceExitStatus=75\nRestartPreventExitStatus=78\nKillMode=mixed\nTimeoutStopSec=180\n");
    out.push_str(&path_line);
    out.push_str("\nEnvironment=LAIR_SERVICE=systemd\n\n[Install]\nWantedBy=default.target\n");
    Some(out)
}

// ------------------------------------------------------------------ readUnitFile (text part), readLinger, readServiceStatus
pub struct UnitFile {
    pub present: bool,
    pub data_dir: Option<String>,
    pub ok: bool,
    pub words: Vec<String>,
}

/// readUnitFile after the host read the file (so it exists: `present` is true): the first `ExecStart=` line, its words, the first `--data-dir=` word.
pub fn read_unit_text(text: &str) -> UnitFile {
    for line in text.split('\n') {
        if let Some(rest) = line.strip_prefix("ExecStart=") {
            let parsed = parse_exec_start(rest);
            let data_dir = if parsed.ok {
                parsed.words.iter().find_map(|w| w.strip_prefix("--data-dir=")).map(String::from)
            } else {
                None
            };
            return UnitFile { present: true, data_dir, ok: parsed.ok, words: parsed.words };
        }
    }
    UnitFile { present: true, data_dir: None, ok: false, words: Vec::new() }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Linger {
    Yes,
    No,
    Unknown,
}

/// readLinger after `loginctl show-user`: a failed run is unknown; else the first line that is exactly `Linger=yes` or `Linger=no`
/// (JS `m` flag: lines end at \n, \r, U+2028, U+2029).
pub fn read_linger(code: i64, stdout: &str) -> Linger {
    if code != 0 {
        return Linger::Unknown;
    }
    for line in stdout.split(['\n', '\r', '\u{2028}', '\u{2029}']) {
        if line == "Linger=yes" {
            return Linger::Yes;
        }
        if line == "Linger=no" {
            return Linger::No;
        }
    }
    Linger::Unknown
}

/// `Number.parseInt(stdout.trim(), 10)` kept when it is an integer; None past 2^53-1 (a double in the TS, KD-1).
pub fn restarts(stdout: &str) -> Option<i64> {
    let t = stdout.trim_matches(js_space).as_bytes();
    let mut i = 0;
    let mut negative = false;
    if i < t.len() && (t[i] == b'+' || t[i] == b'-') {
        negative = t[i] == b'-';
        i += 1;
    }
    let start = i;
    let mut n: i64 = 0;
    while i < t.len() && t[i].is_ascii_digit() {
        n = n * 10 + i64::from(t[i] - b'0');
        if n > 9007199254740991 {
            return None;
        }
        i += 1;
    }
    if i == start {
        return None;
    }
    Some(if negative { -n } else { n })
}

/// `stdout.trim() || 'unknown'`.
pub fn trimmed_or_unknown(stdout: &str) -> String {
    let t = stdout.trim_matches(js_space);
    if t.is_empty() { String::from("unknown") } else { String::from(t) }
}

/// lingerCommand.
pub fn linger_command(user: &str) -> String {
    format!("sudo loginctl enable-linger {user}")
}

// ------------------------------------------------------------------ describeSetupSteps
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Install,
    Service,
    Linger,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepState {
    Done,
    Todo,
    Unknown,
    Na,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepWhy {
    Repo,
    Package,
    OtherCurrent,
    Installed,
    NoSystemd,
    NoUnit,
    OtherFolder,
    NotEnabled,
    Running,
    LingerOff,
    LingerUnknown,
    LingerOn,
}
pub struct StepRow {
    pub step: Step,
    pub state: StepState,
    pub why: StepWhy,
}
pub struct InstallView {
    pub has_info: bool,
    pub installed: bool,
    pub current: Option<String>,
    pub running: String,
}
pub struct SvcView {
    pub supported: bool,
    pub present: bool,
    pub pointed: Option<String>,
    pub enabled: String,
    pub linger: Linger,
}

fn row(step: Step, state: StepState, why: StepWhy) -> StepRow {
    StepRow { step, state, why }
}

/// describeSetupSteps as a table: the install step, the service step (alone when systemd is missing), the linger step.
/// `pointed` is the resolved folder the unit points at (None: none or unresolvable); the texts and `next` lines are the host's.
pub fn setup_steps(install: &InstallView, svc: &SvcView, data_dir: &str) -> Vec<StepRow> {
    let mut rows: Vec<StepRow> = Vec::with_capacity(3);
    if !install.has_info {
        rows.push(row(Step::Install, StepState::Na, StepWhy::Repo));
    } else if !install.installed {
        rows.push(row(Step::Install, StepState::Todo, StepWhy::Package));
    } else if install.current.as_deref() != Some(install.running.as_str()) {
        rows.push(row(Step::Install, StepState::Todo, StepWhy::OtherCurrent));
    } else {
        rows.push(row(Step::Install, StepState::Done, StepWhy::Installed));
    }
    if !svc.supported {
        rows.push(row(Step::Service, StepState::Na, StepWhy::NoSystemd));
        return rows;
    }
    if !svc.present {
        rows.push(row(Step::Service, StepState::Todo, StepWhy::NoUnit));
    } else if svc.pointed.as_deref() != Some(data_dir) {
        rows.push(row(Step::Service, StepState::Todo, StepWhy::OtherFolder));
    } else if svc.enabled != "enabled" {
        rows.push(row(Step::Service, StepState::Todo, StepWhy::NotEnabled));
    } else {
        rows.push(row(Step::Service, StepState::Done, StepWhy::Running));
    }
    match svc.linger {
        Linger::No => rows.push(row(Step::Linger, StepState::Todo, StepWhy::LingerOff)),
        Linger::Unknown => rows.push(row(Step::Linger, StepState::Unknown, StepWhy::LingerUnknown)),
        Linger::Yes => rows.push(row(Step::Linger, StepState::Done, StepWhy::LingerOn)),
    }
    rows
}

// ------------------------------------------------------------------ installService / uninstallService / cmdService
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstallStop {
    Root,
    NotInstalled,
    NoSystemd,
    LiveOutside,
    OtherUnit,
    NoStartWhileActive,
    Go,
}
pub struct InstallPlan {
    pub stop: InstallStop,
    pub stop_old: bool,
    pub replaced: bool,
}

fn plan(stop: InstallStop) -> InstallPlan {
    InstallPlan { stop, stop_old: false, replaced: false }
}

/// installService's refusals in the order the TS throws them, from what the host already knows: not root, an installed build,
/// systemd usable, no server running outside the service (`live_running`: the status answer said running; `live_service`: its
/// `service` field), an existing unit pointing elsewhere needs `--replace`, an active old unit cannot go with `--no-start`.
/// `active` is the `systemctl is-active` output (trimmed here). The host reads it only when it matters; any text is fine otherwise.
pub fn install_plan(root: bool, replace: bool, no_start: bool, installed: bool, supported: bool, live_running: bool, live_service: Option<&str>,
                    present: bool, same_folder: bool, active: &str) -> InstallPlan {
    if root {
        return plan(InstallStop::Root);
    }
    if !installed {
        return plan(InstallStop::NotInstalled);
    }
    if !supported {
        return plan(InstallStop::NoSystemd);
    }
    if live_running && live_service != Some("systemd") {
        return plan(InstallStop::LiveOutside);
    }
    let replaced = present && !same_folder;
    let mut stop_old = false;
    if replaced {
        if !replace {
            return plan(InstallStop::OtherUnit);
        }
        let state = active.trim_matches(js_space);
        if state == "active" || state == "activating" {
            if no_start {
                return plan(InstallStop::NoStartWhileActive);
            }
            stop_old = true;
        }
    }
    InstallPlan { stop: InstallStop::Go, stop_old, replaced }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstallStep {
    StopFailed,
    ReloadFailed,
    EnableFailed,
    Done,
}

/// The systemctl results after the plan said go, in order: stop the old unit (only when `stop_old`), daemon-reload, enable.
/// Codes are the exit codes (a missing code is any non-zero number); the first non-zero one decides.
pub fn install_steps(stop_old: bool, stop_code: i64, reload_code: i64, enable_code: i64) -> InstallStep {
    if stop_old && stop_code != 0 {
        return InstallStep::StopFailed;
    }
    if reload_code != 0 {
        return InstallStep::ReloadFailed;
    }
    if enable_code != 0 {
        return InstallStep::EnableFailed;
    }
    InstallStep::Done
}

/// One poll of the start confirmation: the status answer says running and its pid is the unit's MainPID.
pub fn confirm_poll(running: bool, pid: Option<i64>, main_pid: Option<i64>) -> bool {
    match (pid, main_pid) {
        (Some(p), Some(m)) => running && p == m,
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UninstallPlan {
    NoSystemd,
    NoUnit,
    DisableFailed,
    ReloadFailed,
    Removed,
}

/// uninstallService's order: systemd usable, a unit exists, disable --now, (the host removes the file), daemon-reload.
pub fn uninstall_plan(supported: bool, present: bool, disable_code: i64, reload_code: i64) -> UninstallPlan {
    if !supported {
        return UninstallPlan::NoSystemd;
    }
    if !present {
        return UninstallPlan::NoUnit;
    }
    if disable_code != 0 {
        return UninstallPlan::DisableFailed;
    }
    if reload_code != 0 {
        return UninstallPlan::ReloadFailed;
    }
    UninstallPlan::Removed
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sub {
    Print,
    Install,
    Status,
    Uninstall,
    Usage,
}

/// cmdService: `--print` first, then the subcommand, else the usage line.
pub fn service_sub(print: bool, sub: Option<&str>) -> Sub {
    if print {
        return Sub::Print;
    }
    match sub {
        Some("install") => Sub::Install,
        Some("status") => Sub::Status,
        Some("uninstall") => Sub::Uninstall,
        _ => Sub::Usage,
    }
}
