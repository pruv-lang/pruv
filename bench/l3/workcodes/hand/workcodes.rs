// LMAP-PS. See README.md for source ranges and result codes.

fn string_eq(a: &str, b: &str) -> bool
{
    a.as_bytes() == b.as_bytes()
}

fn table_count(table: i64) -> usize
{
    if table == 0 { return 4; }
    if table == 1 { return 15; }
    if table == 2 { return 7; }
    return 0;
}

fn table_name(table: i64, i: usize) -> &'static str
{
    if table == 0 {
        match i {
            0 => { return "no-workspace"; },
            1 => { return "broad-scope-consent"; },
            2 => { return "broad-scope-ai"; },
            _ => { return "folder-missing"; },
        }
    }
    if table == 1 {
        match i {
            0 => { return "wireWork.folder.trustRequired"; },
            1 => { return "wireWork.folder.broadConsent"; },
            2 => { return "wireWork.folder.broadAi"; },
            3 => { return "wireWork.workspace.noneChosen"; },
            4 => { return "wireRequests.service.projectLimit"; },
            5 => { return "wireWork.engineImport.notFound"; },
            6 => { return "wireWork.engineImport.sourceUnknown"; },
            7 => { return "wireWork.engineImport.codexUnsupported"; },
            8 => { return "wireWork.engineImport.grokExists"; },
            9 => { return "wireWork.engineImport.grokLoadFailed"; },
            10 => { return "wireWork.engineImport.timeout"; },
            11 => { return "wireWork.engineImport.engineMissing"; },
            12 => { return "wireWork.engineImport.readFailed"; },
            13 => { return "wireWork.engineImport.busy"; },
            _ => { return "wireWork.engineImport.folder"; },
        }
    }
    if table == 2 {
        match i {
            0 => { return "not-found"; },
            1 => { return "codex-unsupported"; },
            2 => { return "grok-exists"; },
            3 => { return "grok-load-failed"; },
            4 => { return "timeout"; },
            5 => { return "engine-missing"; },
            _ => { return "read-failed"; },
        }
    }
    return "";
}

fn table_code(table: i64, i: usize) -> i64
{
    if table == 0 {
        match i {
            0 => { return 1; },
            1 => { return 2; },
            2 => { return 2; },
            _ => { return 3; },
        }
    }
    if table == 1 {
        match i {
            0 => { return 4; },
            1 => { return 2; },
            2 => { return 2; },
            3 => { return 1; },
            4 => { return 5; },
            5 => { return 6; },
            6 => { return 6; },
            7 => { return 7; },
            8 => { return 8; },
            9 => { return 9; },
            10 => { return 10; },
            11 => { return 11; },
            12 => { return 12; },
            13 => { return 13; },
            _ => { return 14; },
        }
    }
    if table == 2 {
        match i {
            0 => { return 6; },
            1 => { return 7; },
            2 => { return 8; },
            3 => { return 9; },
            4 => { return 10; },
            5 => { return 11; },
            _ => { return 12; },
        }
    }
    return 0;
}

pub fn code_of(table: i64, name: &str) -> i64
{
    if name.len() == 0 { return 0; }
    let count: usize = table_count(table);
    let mut i: usize = 0;
    while i < count
    {
        let candidate: &str = table_name(table, i);
        if string_eq(name, candidate) { return table_code(table, i); }
        i = i + 1;
    }
    return 0;
}

pub fn error_code_of(is_abort: bool, is_engine_error: bool, engine_code: &str, error_code: &str, key: &str, problem: &str, fallback: i64) -> i64
{
    if is_abort { return 10; }
    if is_engine_error {
        let code: i64 = code_of(2, engine_code);
        if code != 0 { return code; }
        return fallback;
    }
    let code: i64 = code_of(0, error_code);
    if code != 0 { return code; }
    let wire_code: i64 = code_of(1, key);
    if wire_code != 0 { return wire_code; }
    if string_eq(problem, "missing") { return 3; }
    return fallback;
}

pub fn outcome_of(code: &str) -> i64
{
    if string_eq(code, "engine-missing") { return 1; }
    if string_eq(code, "codex-unsupported") { return 1; }
    if string_eq(code, "folder-outside") { return 1; }
    if string_eq(code, "folder-broad") { return 1; }
    if string_eq(code, "project-limit") { return 1; }
    if string_eq(code, "no-workspace") { return 1; }
    return 0;
}

pub fn item_kind_of(kind: &str) -> i64
{
    if string_eq(kind, "thread") { return 1; }
    if string_eq(kind, "mcp") { return 2; }
    if string_eq(kind, "rule-file") { return 3; }
    if string_eq(kind, "common-rule") { return 4; }
    if string_eq(kind, "memory") { return 5; }
    return 0;
}

pub fn memory_tool_code(tool: &str) -> i64
{
    if string_eq(tool, "claude") { return 1; }
    if string_eq(tool, "codex") { return 2; }
    if string_eq(tool, "qwen") { return 3; }
    if string_eq(tool, "gemini") { return 4; }
    if string_eq(tool, "grok") { return 5; }
    if string_eq(tool, "windsurf") { return 6; }
    return 0;
}

pub fn memory_app_code(app: &str) -> i64
{
    if string_eq(app, "chatgpt") { return 1; }
    if string_eq(app, "claude") { return 2; }
    if string_eq(app, "gemini") { return 3; }
    if string_eq(app, "copilot") { return 4; }
    if string_eq(app, "perplexity") { return 5; }
    if string_eq(app, "other") { return 6; }
    return 0;
}

pub fn memory_origin_of(is_object: bool, tool: &str, app: &str, has_display: bool, has_section: bool) -> i64
{
    if !is_object { return 0; }
    let mut mask: i64 = 0;
    if memory_tool_code(tool) != 0 { mask = mask + 1; }
    if memory_app_code(app) != 0 { mask = mask + 2; }
    if has_display { mask = mask + 4; }
    if has_section { mask = mask + 8; }
    return mask;
}

pub fn rule_action_known(name: &str) -> bool
{
    if name.len() == 0 { return false; }
    let i: usize = 0;
    let first: u8 = name.as_bytes()[i];
    match first {
        97 => { return string_eq(name, "append"); },
        99 => { return string_eq(name, "create"); },
        108 => { return string_eq(name, "link-create") || string_eq(name, "link-append"); },
        114 => { return string_eq(name, "replace-link"); },
        115 => { return string_eq(name, "strip"); },
        _ => { return false; },
    }
}

pub fn rule_tool_known(name: &str) -> bool
{
    if name.len() == 0 { return false; }
    let i: usize = 0;
    let first: u8 = name.as_bytes()[i];
    match first {
        97 => { return string_eq(name, "aider"); },
        99 => { return string_eq(name, "cursor") || string_eq(name, "copilot") || string_eq(name, "cline"); },
        100 => { return string_eq(name, "devin"); },
        103 => { return string_eq(name, "gemini"); },
        114 => { return string_eq(name, "roo"); },
        119 => { return string_eq(name, "windsurf"); },
        _ => { return false; },
    }
}
