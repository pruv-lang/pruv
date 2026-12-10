// Hand Rust for the 20 readers of `MCP_INPUTS` at Lair dc75b4738. root.pruv follows it function by function.
// Byte predicates mirror bench/l3/viewinput; bytes are u8 and lengths / positions usize (LMAPHE-S1).

pub enum McpPolicy { Allow, Ask, Deny }
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
pub enum RequestMode { Research, Plan, Execute }
pub enum UiLanguage { Ko, En }
pub enum IssueSource { Linear, Jira }
pub enum JiraKind { Cloud, Datacenter }
/// An optional string field: absent and a wrong type are judged differently.
pub enum TextField { Absent, Text(String), Other }
/// The nullable optional `policy` field.
pub enum PolicyField { Absent, Null, Text(String), Other }
/// `limit` (i64: the Lair number can be negative).
#[derive(Clone, Copy)]
pub enum LimitField { Absent, Number(i64, bool), Other }
/// The optional boolean `change`.
#[derive(Clone, Copy)]
pub enum BoolField { Absent, Bool, Other }
pub enum CallsRead { All, Limited }
pub enum PortRead { Keep, Change }
pub enum LoginRead { Default, Language }
pub enum Mentionable { Session, Scope(bool, bool) }
pub enum IssueSave { Linear, Jira(bool) }
pub enum ScanRead { All, Project }
pub enum KeptPolicy { Absent, Null, Set }
pub struct PolicyKeep { pub keep_default: bool, pub keep_tool: bool, pub policy: KeptPolicy }

pub fn digit(c: u8) -> bool {
    return c >= 48 && c <= 57;
}

pub fn lower_hex(c: u8) -> bool {
    return digit(c) || (c >= 97 && c <= 102);
}

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn id_ok(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, bytes[i]) { return false; }
        i += 1;
    }
    return true;
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

fn utf16_fits(s: &str, max: usize) -> bool {
    let bytes = s.as_bytes();
    let n = bytes.len();
    if n <= max { return true; }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let w = width(bytes[i]);
        if w > max - units { return false; }
        units += w;
        i += 1;
    }
    return true;
}

pub fn mcp_id_max() -> usize {
    return 64;
}

pub fn mcp_id_ok(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, mcp_id_max());
}

pub fn url_max() -> usize {
    return 8192;
}

pub fn url_ok(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, url_max());
}

pub fn tool_max() -> usize {
    return 128;
}

pub fn tool_ok(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, tool_max());
}

pub fn site_max() -> usize {
    return 300;
}

pub fn site_ok(s: &str) -> bool {
    return utf16_fits(s, site_max());
}

pub fn email_max() -> usize {
    return 320;
}

pub fn email_ok(s: &str) -> bool {
    return utf16_fits(s, email_max());
}

pub fn key_max() -> usize {
    return 1200;
}

fn key_ok(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, key_max());
}

pub fn policy_of(s: &str) -> Option<McpPolicy> {
    if s == "allow" { return Some(McpPolicy::Allow); }
    if s == "ask" { return Some(McpPolicy::Ask); }
    if s == "deny" { return Some(McpPolicy::Deny); }
    return None;
}

pub fn engine_of(s: &str) -> Option<Engine> {
    if s == "codex" { return Some(Engine::Codex); }
    if s == "claude" { return Some(Engine::Claude); }
    if s == "agy" { return Some(Engine::Agy); }
    if s == "grok" { return Some(Engine::Grok); }
    if s == "opencode" { return Some(Engine::Opencode); }
    if s == "kiro" { return Some(Engine::Kiro); }
    if s == "qwen" { return Some(Engine::Qwen); }
    if s == "gemini" { return Some(Engine::Gemini); }
    if s == "copilot" { return Some(Engine::Copilot); }
    if s == "cursor" { return Some(Engine::Cursor); }
    return None;
}

pub fn mode_of(s: &str) -> Option<RequestMode> {
    if s == "research" { return Some(RequestMode::Research); }
    if s == "plan" { return Some(RequestMode::Plan); }
    if s == "execute" { return Some(RequestMode::Execute); }
    return None;
}

pub fn language_of(s: &str) -> Option<UiLanguage> {
    if s == "ko" { return Some(UiLanguage::Ko); }
    if s == "en" { return Some(UiLanguage::En); }
    return None;
}

pub fn source_of(s: &str) -> Option<IssueSource> {
    if s == "linear" { return Some(IssueSource::Linear); }
    if s == "jira" { return Some(IssueSource::Jira); }
    return None;
}

pub fn jira_kind_of(s: &str) -> Option<JiraKind> {
    if s == "cloud" { return Some(JiraKind::Cloud); }
    if s == "datacenter" { return Some(JiraKind::Datacenter); }
    return None;
}

pub fn limit_ok(integer: bool, v: i64) -> bool {
    return integer && v >= 1 && v <= 100;
}

pub fn import_count_max() -> usize {
    return 64;
}

pub fn import_keys_ok(keys: &[String], original_len: usize) -> bool {
    let n = keys.len();
    if original_len < 1 || original_len > import_count_max() || n > original_len { return false; }
    let mut i: usize = 0;
    while i < n {
        let key: &str = &keys[i];
        if !key_ok(key) { return false; }
        i += 1;
    }
    return true;
}

/// An optional `projectId`: `None` when it is present and not an id, else whether it is kept.
fn project_keep(project: &TextField) -> Option<bool> {
    match project {
        TextField::Absent => { return Some(false); }
        TextField::Other => { return None; }
        TextField::Text(p) => {
            if !id_ok(p) { return None; }
            return Some(true);
        }
    }
}

pub fn set_claude_user_mcp(enabled: Option<bool>) -> bool {
    match enabled {
        None => { return false; }
        Some(_v) => { return true; }
    }
}

pub fn set_codex_user_mcp(enabled: Option<bool>) -> bool {
    match enabled {
        None => { return false; }
        Some(_v) => { return true; }
    }
}

pub fn mcp_save(server_is_object: bool) -> bool {
    return server_is_object;
}

pub fn set_session_mcp(session: &str, server: &str, off: Option<bool>) -> bool {
    if !id_ok(session) || !mcp_id_ok(server) { return false; }
    match off {
        None => { return false; }
        Some(_v) => { return true; }
    }
}

pub fn mcp_calls(id: &str, limit: LimitField) -> Option<CallsRead> {
    if !mcp_id_ok(id) { return None; }
    match limit {
        LimitField::Absent => { return Some(CallsRead::All); }
        LimitField::Other => { return None; }
        LimitField::Number(v, integer) => {
            if limit_ok(integer, v) { return Some(CallsRead::Limited); }
            return None;
        }
    }
}

pub fn mcp_login_finish(id: &str, url: &str) -> bool {
    return mcp_id_ok(id) && url_ok(url);
}

pub fn mcp_oauth_port(change: BoolField) -> Option<PortRead> {
    match change {
        BoolField::Absent => { return Some(PortRead::Keep); }
        BoolField::Bool => { return Some(PortRead::Change); }
        BoolField::Other => { return None; }
    }
}

pub fn mcp_delete(id: &str) -> bool {
    return mcp_id_ok(id);
}

pub fn mcp_get(id: &str) -> bool {
    return mcp_id_ok(id);
}

pub fn mcp_mentionable(session: &str, engine: &str, mode: &TextField, project: &TextField) -> Option<Mentionable> {
    if id_ok(session) { return Some(Mentionable::Session); }
    match engine_of(engine) {
        None => { return None; }
        Some(_e) => {}
    }
    let mut keep_mode = false;
    match mode {
        TextField::Absent => {}
        TextField::Other => { return None; }
        TextField::Text(m) => {
            match mode_of(m) {
                None => { return None; }
                Some(_r) => { keep_mode = true; }
            }
        }
    }
    match project_keep(project) {
        None => { return None; }
        Some(keep_project) => { return Some(Mentionable::Scope(keep_mode, keep_project)); }
    }
}

pub fn mcp_test(id: &str) -> bool {
    return mcp_id_ok(id);
}

pub fn mcp_login(id: &str, language: &TextField) -> Option<LoginRead> {
    if !mcp_id_ok(id) { return None; }
    match language {
        TextField::Absent => { return Some(LoginRead::Default); }
        TextField::Other => { return None; }
        TextField::Text(l) => {
            match language_of(l) {
                None => { return None; }
                Some(_u) => { return Some(LoginRead::Language); }
            }
        }
    }
}

pub fn mcp_login_cancel(id: &str) -> bool {
    return mcp_id_ok(id);
}

pub fn mcp_logout(id: &str) -> bool {
    return mcp_id_ok(id);
}

pub fn issue_source_save(source: &str, jira_kind: &str, site: &Option<String>, email: &TextField) -> Option<IssueSave> {
    match source_of(source) {
        None => { return None; }
        Some(IssueSource::Linear) => { return Some(IssueSave::Linear); }
        Some(IssueSource::Jira) => {}
    }
    match jira_kind_of(jira_kind) {
        None => { return None; }
        Some(_k) => {}
    }
    match site {
        None => { return None; }
        Some(s) => {
            if !site_ok(s) { return None; }
        }
    }
    match email {
        TextField::Absent => { return Some(IssueSave::Jira(false)); }
        TextField::Other => { return None; }
        TextField::Text(e) => {
            if !email_ok(e) { return None; }
            return Some(IssueSave::Jira(true));
        }
    }
}

pub fn issue_source_remove(source: &str) -> bool {
    match source_of(source) {
        None => { return false; }
        Some(_s) => { return true; }
    }
}

pub fn mcp_set_enabled(id: &str, enabled: Option<bool>) -> bool {
    if !mcp_id_ok(id) { return false; }
    match enabled {
        None => { return false; }
        Some(_v) => { return true; }
    }
}

pub fn mcp_set_policy(id: &str, default_policy: &TextField, tool: &TextField, policy: &PolicyField) -> Option<PolicyKeep> {
    if !mcp_id_ok(id) { return None; }
    let mut keep_default = false;
    match default_policy {
        TextField::Absent => {}
        TextField::Other => { return None; }
        TextField::Text(d) => {
            match policy_of(d) {
                None => { return None; }
                Some(_p) => { keep_default = true; }
            }
        }
    }
    let mut keep_tool = false;
    match tool {
        TextField::Absent => {}
        TextField::Other => { return None; }
        TextField::Text(t) => {
            if !tool_ok(t) { return None; }
            keep_tool = true;
        }
    }
    let mut kept = KeptPolicy::Absent;
    match policy {
        PolicyField::Absent => {}
        PolicyField::Null => { kept = KeptPolicy::Null; }
        PolicyField::Other => { return None; }
        PolicyField::Text(p) => {
            match policy_of(p) {
                None => { return None; }
                Some(_q) => { kept = KeptPolicy::Set; }
            }
        }
    }
    return Some(PolicyKeep { keep_default, keep_tool, policy: kept });
}

pub fn mcp_import_scan(project: &TextField) -> Option<ScanRead> {
    match project_keep(project) {
        None => { return None; }
        Some(keep) => {
            if keep { return Some(ScanRead::Project); }
            return Some(ScanRead::All);
        }
    }
}

pub fn mcp_import(keys_ok: bool, project: &TextField) -> Option<ScanRead> {
    if !keys_ok { return None; }
    return mcp_import_scan(project);
}
