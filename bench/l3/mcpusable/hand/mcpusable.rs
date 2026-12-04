// LMAP-CB hand Rust (written first): Lair 653ace14 src/logic/session-mcp-servers.ts (engineIdOf, usableMcpServers,
// sessionMcpServersOf, sessionMcpLocked) with src/logic/engines.ts isRetiredEngine and the src/shared/contracts.ts
// tables ENGINE_IDS / RETIRED_ENGINE_IDS as fns (LMAPAL-G2). Servers come as per-field columns (LMAPAM-P1), never a
// Vec of records; `engine_on[i]` is `server.engines[engine]` read on the host (LG-16, a string-keyed record). Results
// are server indices in order; the host rebuilds the McpServerSummary objects from them.
// Codes: engine = the ENGINE_IDS position (codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6, gemini 7,
// copilot 8, cursor 9), a retired id = 10 + its RETIRED_ENGINE_IDS position (none today). README.md has the rows.
#![allow(dead_code)]

const RETIRED: usize = 0;

// ---------------------------------------------------------------- contracts.ts tables
// ENGINE_IDS[k]
pub fn engine_id(k: i64) -> String {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    String::from(names[k as usize])
}

// ENGINE_IDS.length
pub fn engine_count() -> i64 {
    10
}

// RETIRED_ENGINE_IDS.length (the list is empty today; the walk in retired_index stays)
pub fn retired_engine_count() -> i64 {
    0
}

// ---------------------------------------------------------------- engines.ts isRetiredEngine
// the RETIRED_ENGINE_IDS position of value, -1 when not retired (isRetiredEngine is `retired_index(..) >= 0`)
pub fn retired_index(is_string: bool, value: &str) -> i64 {
    // the table holds the RetiredEngineId placeholder 'none' and the walk covers the first RETIRED (0) entries
    let names: [&str; 1] = ["none"];
    if !is_string {
        return -1;
    }
    let mut k = 0;
    while k < RETIRED {
        if value == names[k] {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// ---------------------------------------------------------------- engineIdOf
// value: the record's `engine` (is_string: typeof value === 'string'; value is '' otherwise)
pub fn engine_id_of(is_string: bool, value: &str) -> i64 {
    let r = retired_index(is_string, value);
    if r >= 0 {
        return 10 + r;
    }
    if !is_string {
        return 0;
    }
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    let mut k = 0;
    while k < 10 {
        if value == names[k] {
            return k as i64;
        }
        k += 1;
    }
    0
}

// ---------------------------------------------------------------- usableMcpServers
// server i: enabled[i], engine_on[i] (server.engines[engine]), scope_all[i] (scope.kind === 'all'), scope_project[i]
// (scope.projectId when the kind is 'project'); projectId as (has_project, project); Boolean(projectId) is has and
// non-empty. Result: the usable indices in order.
pub fn usable_mcp_servers(enabled: &[i64], engine_on: &[i64], scope_all: &[i64], scope_project: &[String], engine: i64,
                          has_project: bool, project: &str) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    if engine == 2 {
        return out;
    }
    let with_project = has_project && !project.is_empty();
    let mut i = 0;
    while i < enabled.len() {
        if enabled[i] != 0 && engine_on[i] != 0 && (scope_all[i] != 0 || (with_project && scope_project[i] == project)) {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- sessionMcpServersOf
// session: has_session (not null), temporary (`temporary === true`), the engine value as (is_string, value), projectId
// as (has_project, project). engine_on[i] is server.engines[engine_id_of(..)] read on the host.
pub fn session_mcp_servers_of(enabled: &[i64], engine_on: &[i64], scope_all: &[i64], scope_project: &[String],
                              has_session: bool, temporary: bool, is_string: bool, value: &str, has_project: bool,
                              project: &str) -> Vec<i64> {
    if !has_session || temporary {
        return Vec::new();
    }
    usable_mcp_servers(enabled, engine_on, scope_all, scope_project, engine_id_of(is_string, value), has_project, project)
}

// ---------------------------------------------------------------- sessionMcpLocked
// has_last: the last turn's status is defined (session, turns and the last turn exist and status is a string)
pub fn session_mcp_locked(has_last: bool, status: &str, has_mode: bool, mode: &str) -> bool {
    let replying = has_last && (status == "running" || status == "waiting-approval" || status == "stopping");
    (has_mode && (mode == "research" || mode == "plan")) || replying
}
