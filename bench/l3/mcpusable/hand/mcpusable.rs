// LMAP-CB hand Rust (written first), re-pinned and re-shaped by LMAP-AAM: Lair dc75b4738
// src/logic/session-mcp-servers.ts (engineIdOf, usableMcpServers, sessionMcpServersOf, sessionMcpLocked) with
// src/logic/engines.ts isRetiredEngine and the src/shared/contracts.ts tables ENGINE_IDS / RETIRED_ENGINE_IDS as fns
// (LMAPAL-G2). engine_id, retired_position, retired_index and engine_of are copied from ../threadslot. A value that is
// not a string is None. Results are server indices in order; the host rebuilds the McpServerSummary objects.
#![allow(dead_code)]

// ENGINE_IDS, in its order
#[derive(Clone, Copy, PartialEq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, PartialEq)]
pub enum RecordEngine { Live(Engine), Retired(usize) }

// McpServerSummary.engines: one flag per ENGINE_IDS member
pub struct EngineFlags {
    pub codex: bool,
    pub claude: bool,
    pub agy: bool,
    pub grok: bool,
    pub opencode: bool,
    pub kiro: bool,
    pub qwen: bool,
    pub gemini: bool,
    pub copilot: bool,
    pub cursor: bool,
}

// McpServerSummary.scope: kind 'all', or kind 'project' with its projectId
pub enum Scope { All, Project(String) }

pub struct McpServer {
    pub enabled: bool,
    pub engines: EngineFlags,
    pub scope: Scope,
}

// temporary: `temporary === true`; engine: None when the record's `engine` is not a string
pub struct Session {
    pub engine: Option<String>,
    pub project_id: Option<String>,
    pub temporary: bool,
}

// ---------------------------------------------------------------- contracts.ts tables
pub fn engine_id(e: Engine) -> &'static str {
    match e {
        Engine::Codex => "codex",
        Engine::Claude => "claude",
        Engine::Agy => "agy",
        Engine::Grok => "grok",
        Engine::Opencode => "opencode",
        Engine::Kiro => "kiro",
        Engine::Qwen => "qwen",
        Engine::Gemini => "gemini",
        Engine::Copilot => "copilot",
        Engine::Cursor => "cursor",
    }
}

// ---------------------------------------------------------------- engines.ts isRetiredEngine
// the RETIRED_ENGINE_IDS position of value (the list is empty today; the walk stays)
fn retired_position(value: &str) -> Option<usize> {
    let names: [&str; 0] = [""; 0];
    let mut k: usize = 0;
    while k < names.len() {
        if value == names[k] {
            return Some(k);
        }
        k += 1;
    }
    None
}

// isRetiredEngine(id); None = `id` is not a string
pub fn retired_index(id: &Option<String>) -> Option<usize> {
    match id {
        Some(value) => retired_position(value),
        None => None,
    }
}

// the ENGINE_IDS member that `id` spells
fn engine_of(id: &str) -> Option<Engine> {
    match id {
        "codex" => Some(Engine::Codex),
        "claude" => Some(Engine::Claude),
        "agy" => Some(Engine::Agy),
        "grok" => Some(Engine::Grok),
        "opencode" => Some(Engine::Opencode),
        "kiro" => Some(Engine::Kiro),
        "qwen" => Some(Engine::Qwen),
        "gemini" => Some(Engine::Gemini),
        "copilot" => Some(Engine::Copilot),
        "cursor" => Some(Engine::Cursor),
        _ => None,
    }
}

// ---------------------------------------------------------------- engineIdOf
pub fn engine_id_of(value: Option<&str>) -> RecordEngine {
    match value {
        Some(v) => {
            if let Some(position) = retired_position(v) {
                return RecordEngine::Retired(position);
            }
            match engine_of(v) {
                Some(engine) => RecordEngine::Live(engine),
                None => RecordEngine::Live(Engine::Codex),
            }
        }
        None => RecordEngine::Live(Engine::Codex),
    }
}

// ---------------------------------------------------------------- usableMcpServers
// server.engines[engine]; a retired id has no slot
fn engine_on(flags: &EngineFlags, engine: RecordEngine) -> bool {
    match engine {
        RecordEngine::Live(e) => match e {
            Engine::Codex => flags.codex,
            Engine::Claude => flags.claude,
            Engine::Agy => flags.agy,
            Engine::Grok => flags.grok,
            Engine::Opencode => flags.opencode,
            Engine::Kiro => flags.kiro,
            Engine::Qwen => flags.qwen,
            Engine::Gemini => flags.gemini,
            Engine::Copilot => flags.copilot,
            Engine::Cursor => flags.cursor,
        },
        RecordEngine::Retired(_) => false,
    }
}

// Boolean(projectId) is Some and non-empty. Result: the usable indices in order.
pub fn usable_mcp_servers(servers: &[McpServer], engine: RecordEngine, project: Option<&str>) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    if engine == RecordEngine::Live(Engine::Agy) {
        return out;
    }
    let n: usize = servers.len();
    let mut i: usize = 0;
    while i < n {
        let s: &McpServer = &servers[i];
        if s.enabled && engine_on(&s.engines, engine) {
            let mut ok: bool = false;
            match &s.scope {
                Scope::All => ok = true,
                Scope::Project(q) => {
                    if let Some(p) = project {
                        if !p.is_empty() && q == p {
                            ok = true;
                        }
                    }
                }
            }
            if ok {
                out.push(i);
            }
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- sessionMcpServersOf
pub fn session_mcp_servers_of(servers: &[McpServer], session: Option<&Session>) -> Vec<usize> {
    match session {
        Some(s) => {
            if s.temporary {
                return Vec::new();
            }
            usable_mcp_servers(servers, engine_id_of(s.engine.as_deref()), s.project_id.as_deref())
        }
        None => Vec::new(),
    }
}

// ---------------------------------------------------------------- sessionMcpLocked
// status: the last turn's status when the session, its turns, the last turn and a string status exist
pub fn session_mcp_locked(status: Option<&str>, mode: Option<&str>) -> bool {
    let mut replying: bool = false;
    if let Some(s) = status {
        replying = s == "running" || s == "waiting-approval" || s == "stopping";
    }
    if let Some(m) = mode {
        if m == "research" || m == "plan" {
            return true;
        }
    }
    replying
}
