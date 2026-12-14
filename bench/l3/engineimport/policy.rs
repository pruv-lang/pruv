use crate::{claudehead, data::*, json};
pub struct Policy {
    pub claude: String,
    pub qwen: String,
    pub global: String,
    pub runtime: String,
    pub data: String,
    pub folder: String,
    pub files: Vec<String>,
    pub skipped: i64,
    pub error: String,
    pub removed: bool,
}
fn allowed(s: &str) -> bool {
    matches!(
        s,
        "summary.json"
            | "chat_history.jsonl"
            | "events.jsonl"
            | "updates.jsonl"
            | "prompt_context.json"
            | "resources_state.json"
            | "rewind_points.jsonl"
            | "signals.json"
            | "usage.json"
            | "system_prompt.txt"
            | "tool_definitions.json"
            | "announcement_state.json"
            | "title_refresh_idx"
    )
}
fn folder_key(s: &str) -> String {
    let base = s.trim_end_matches('/');
    copy(if base.is_empty() { s } else { base })
}
pub fn policy(input: &[u8], home: &str) -> Policy {
    let mut out = Policy {
        claude: String::new(),
        qwen: String::new(),
        global: String::new(),
        runtime: String::new(),
        data: String::new(),
        folder: String::new(),
        files: vec![],
        skipped: 0,
        error: String::new(),
        removed: false,
    };
    let Some(d) = json::parse_json(input) else {
        return out;
    };
    let env = field(&d, 0, "env");
    let folder = get(&d, 0, "folder");
    out.folder = folder_key(&folder);
    out.claude = claudehead::project_name(&folder, &get(&d, env, "CLAUDE_CODE_PROJECT_DIR_NAME"));
    out.qwen = claudehead::project_name(&folder, "");
    out.global = copy(get(&d, env, "QWEN_HOME").trim());
    if out.global.is_empty() {
        out.global = format!("{home}/.qwen")
    }
    out.runtime = copy(get(&d, env, "QWEN_RUNTIME_DIR").trim());
    if out.runtime.is_empty() {
        out.runtime = copy(&out.global)
    }
    let xdg = get(&d, env, "XDG_DATA_HOME");
    out.data = if xdg.trim().starts_with('/') {
        format!("{}/opencode", xdg.trim().trim_end_matches('/'))
    } else {
        format!("{home}/.local/share/opencode")
    };
    if !valid(&get(&d, 0, "thread")) || matches!(folder.as_str(), "" | "." | "..") {
        out.error = copy("not-found");
        return out;
    }
    if flag(&d, 0, "exists") {
        out.error = copy("grok-exists");
        return out;
    }
    let dir = get(&d, 0, "directory");
    let mut files = Vec::new();
    let mut skipped = 0;
    let mut i = first(&d, field(&d, 0, "names"));
    while i >= 0 {
        let name = text(&d, i);
        if allowed(&name) && name != dir {
            files.push(name)
        } else {
            skipped += 1
        }
        i = next(&d, i)
    }
    if !flag(&d, 0, "canLoad") || flag(&d, 0, "rejectLoad") {
        out.error = copy("grok-load-failed");
        return out;
    }
    files.sort();
    out.files = files;
    out.skipped = skipped;
    let source = get(&d, 0, "sourceRoot");
    let target = get(&d, 0, "targetRoot");
    let prefix = source.clone() + "/";
    out.removed = target != source && !target.starts_with(&prefix);
    out
}
