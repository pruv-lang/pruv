// LMAP-DF hand Rust (written first), re-pinned and re-shaped by LMAP-AAF: Lair dc75b4738 src/logic/records.ts
// (copiedTurn, threadSlot, summarizesThread) and src/backend/engine-names.ts (MODE_BLOCK_KEYS, the key choice half of
// modeBlockTitle, originLabel), with the src/shared/contracts.ts tables as fns and src/logic/engines.ts isRetiredEngine.
// An absent `kind` / `account` / `tool` is None.
#![allow(dead_code)]

// ENGINE_IDS, in its order
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
pub enum Language { Ko, En }
pub enum Mode { Research, Plan }
pub enum BlockKind { CheckDelegation, WriteDelegation, CommandDelegation, FileChange, CommandRun, McpTool }
// MODE_BLOCK_KEYS: per mode the tool key and the six kind keys
pub enum ModeBlockKey {
    ResearchTool, ResearchCheckDelegation, ResearchWriteDelegation, ResearchCommandDelegation, ResearchFileChange,
    ResearchCommandRun, ResearchMcpTool,
    PlanTool, PlanCheckDelegation, PlanWriteDelegation, PlanCommandDelegation, PlanFileChange, PlanCommandRun,
    PlanMcpTool,
}

// ---------------------------------------------------------------- contracts.ts tables
fn engine_id(e: Engine) -> &'static str {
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

// ENGINE_LABELS[e]
fn engine_label(e: Engine) -> &'static str {
    match e {
        Engine::Codex => "Codex",
        Engine::Claude => "Claude",
        Engine::Agy => "Antigravity",
        Engine::Grok => "Grok",
        Engine::Opencode => "OpenCode",
        Engine::Kiro => "Kiro",
        Engine::Qwen => "Qwen Code",
        Engine::Gemini => "Gemini CLI",
        Engine::Copilot => "GitHub Copilot",
        Engine::Cursor => "Cursor",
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

// ---------------------------------------------------------------- records.ts
// Boolean(turn.copiedFrom || turn.imported): the host passes the JS truthiness of each `unknown` field
pub fn copied_turn(has_copied_from: bool, has_imported: bool) -> bool {
    has_copied_from || has_imported
}

// `account ? `${engine}:${account}` : engine` (an empty account is falsy and adds no suffix)
pub fn thread_slot(engine: Engine, account: &Option<String>) -> String {
    let mut s = String::from(engine_id(engine));
    if let Some(a) = account {
        if !a.is_empty() {
            s.push(':');
            s.push_str(a);
        }
    }
    s
}

// engine === 'claude'
pub fn summarizes_thread(engine: Engine) -> bool {
    matches!(engine, Engine::Claude)
}

// ---------------------------------------------------------------- engine-names.ts
// the MODE_BLOCK_KEYS text of a key
pub fn mode_block_key_name(key: ModeBlockKey) -> &'static str {
    match key {
        ModeBlockKey::ResearchTool => "wireWork.activity.modeBlocked.research",
        ModeBlockKey::ResearchCheckDelegation => "wireWork.activity.modeBlocked.research.checkDelegation",
        ModeBlockKey::ResearchWriteDelegation => "wireWork.activity.modeBlocked.research.writeDelegation",
        ModeBlockKey::ResearchCommandDelegation => "wireWork.activity.modeBlocked.research.commandDelegation",
        ModeBlockKey::ResearchFileChange => "wireWork.activity.modeBlocked.research.fileChange",
        ModeBlockKey::ResearchCommandRun => "wireWork.activity.modeBlocked.research.commandRun",
        ModeBlockKey::ResearchMcpTool => "wireWork.activity.modeBlocked.research.mcpTool",
        ModeBlockKey::PlanTool => "wireWork.activity.modeBlocked.plan",
        ModeBlockKey::PlanCheckDelegation => "wireWork.activity.modeBlocked.plan.checkDelegation",
        ModeBlockKey::PlanWriteDelegation => "wireWork.activity.modeBlocked.plan.writeDelegation",
        ModeBlockKey::PlanCommandDelegation => "wireWork.activity.modeBlocked.plan.commandDelegation",
        ModeBlockKey::PlanFileChange => "wireWork.activity.modeBlocked.plan.fileChange",
        ModeBlockKey::PlanCommandRun => "wireWork.activity.modeBlocked.plan.commandRun",
        ModeBlockKey::PlanMcpTool => "wireWork.activity.modeBlocked.plan.mcpTool",
    }
}

// the key choice of modeBlockTitle: a non-empty tool -> the tool key (the host fills { tool: redact(tool) }); else a
// present kind -> that kind's key; else the tool key (the host fills { tool: '' }). README: how the host reads it.
pub fn mode_block_key(mode: Mode, tool: &Option<String>, kind: Option<BlockKind>) -> ModeBlockKey {
    let mut picked = kind;
    if let Some(t) = tool {
        if !t.is_empty() {
            picked = None;
        }
    }
    match mode {
        Mode::Research => match picked {
            None => ModeBlockKey::ResearchTool,
            Some(BlockKind::CheckDelegation) => ModeBlockKey::ResearchCheckDelegation,
            Some(BlockKind::WriteDelegation) => ModeBlockKey::ResearchWriteDelegation,
            Some(BlockKind::CommandDelegation) => ModeBlockKey::ResearchCommandDelegation,
            Some(BlockKind::FileChange) => ModeBlockKey::ResearchFileChange,
            Some(BlockKind::CommandRun) => ModeBlockKey::ResearchCommandRun,
            Some(BlockKind::McpTool) => ModeBlockKey::ResearchMcpTool,
        },
        Mode::Plan => match picked {
            None => ModeBlockKey::PlanTool,
            Some(BlockKind::CheckDelegation) => ModeBlockKey::PlanCheckDelegation,
            Some(BlockKind::WriteDelegation) => ModeBlockKey::PlanWriteDelegation,
            Some(BlockKind::CommandDelegation) => ModeBlockKey::PlanCommandDelegation,
            Some(BlockKind::FileChange) => ModeBlockKey::PlanFileChange,
            Some(BlockKind::CommandRun) => ModeBlockKey::PlanCommandRun,
            Some(BlockKind::McpTool) => ModeBlockKey::PlanMcpTool,
        },
    }
}

// N.retired(name) of src/shared/engine-text.ts 1368-1369 per language
pub fn retired_label(name: &str, language: Language) -> String {
    let mut s = String::from(name);
    match language {
        Language::Ko => s.push_str("(지원 끝)"),
        Language::En => s.push_str(" (retired)"),
    }
    s
}

// an ENGINE_IDS member -> its ENGINE_LABELS text; a retired id -> N.retired(its label); LAIR_ORIGIN -> N.lairOrigin;
// anything else unchanged
pub fn origin_label(id: &str, language: Language) -> String {
    if let Some(e) = engine_of(id) {
        return String::from(engine_label(e));
    }
    if let Some(r) = retired_position(id) {
        // RETIRED_ENGINE_LABELS in RETIRED_ENGINE_IDS order (empty today)
        let retired_labels: [&str; 0] = [""; 0];
        return retired_label(retired_labels[r], language);
    }
    if id == "lair" {
        match language {
            Language::Ko => return String::from("운영 Lair"),
            Language::En => return String::from("Lair (production)"),
        }
    }
    String::from(id)
}
