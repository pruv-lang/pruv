// LMAP-DF hand Rust (written first): Lair 0db0d8f2 src/logic/records.ts (copiedTurn, threadSlot, summarizesThread) and
// src/backend/engine-names.ts (MODE_BLOCK_KEYS, the key choice half of modeBlockTitle, originLabel), with the
// src/shared/contracts.ts tables (ENGINE_IDS, RETIRED_ENGINE_IDS, RETIRED_ENGINE_LABELS, ENGINE_LABELS, LAIR_ORIGIN) as
// fns (LMAPAL-G2) and src/logic/engines.ts isRetiredEngine copied unchanged from bench/l3/mcpusable (LMAP-CB).
// Codes: engine = the ENGINE_IDS position (codex 0 .. cursor 9); language 0 = 'ko', 1 = 'en'; mode 0 = research,
// 1 = plan; kind -1 = undefined, else the ModeBlockKind position (checkDelegation 0, writeDelegation 1,
// commandDelegation 2, fileChange 3, commandRun 4, mcpTool 5); a mode block key = mode * 7 + slot (tool 0, kind + 1).
#![allow(dead_code)]

const RETIRED: usize = 0;

// ---------------------------------------------------------------- contracts.ts tables (engine_id .. retired_index
// copied unchanged from bench/l3/mcpusable/hand/mcpusable.rs)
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

// ENGINE_LABELS[ENGINE_IDS[k]]
pub fn engine_label(k: i64) -> String {
    let labels: [&str; 10] = ["Codex", "Claude", "Antigravity", "Grok", "OpenCode", "Kiro", "Qwen Code", "Gemini CLI",
                              "GitHub Copilot", "Cursor"];
    String::from(labels[k as usize])
}

// ---------------------------------------------------------------- records.ts
// Boolean(turn.copiedFrom || turn.imported): the host passes the JS truthiness of each `unknown` field
pub fn copied_turn(has_copied_from: bool, has_imported: bool) -> bool {
    has_copied_from || has_imported
}

// `account ? `${engine}:${account}` : engine` (an empty account is falsy and adds no suffix)
pub fn thread_slot(engine: i64, account: &Option<String>) -> String {
    let mut s = engine_id(engine);
    if let Some(a) = account {
        if !a.is_empty() {
            s.push(':');
            s.push_str(a);
        }
    }
    s
}

// engine === 'claude'
pub fn summarizes_thread(engine: i64) -> bool {
    engine == 1
}

// ---------------------------------------------------------------- engine-names.ts
// MODE_BLOCK_KEYS[mode][slot] as one code-indexed table: key = mode * 7 + slot (tool 0, kind + 1)
pub fn mode_block_key_name(key: i64) -> String {
    let keys: [&str; 14] = [
        "wireWork.activity.modeBlocked.research",
        "wireWork.activity.modeBlocked.research.checkDelegation",
        "wireWork.activity.modeBlocked.research.writeDelegation",
        "wireWork.activity.modeBlocked.research.commandDelegation",
        "wireWork.activity.modeBlocked.research.fileChange",
        "wireWork.activity.modeBlocked.research.commandRun",
        "wireWork.activity.modeBlocked.research.mcpTool",
        "wireWork.activity.modeBlocked.plan",
        "wireWork.activity.modeBlocked.plan.checkDelegation",
        "wireWork.activity.modeBlocked.plan.writeDelegation",
        "wireWork.activity.modeBlocked.plan.commandDelegation",
        "wireWork.activity.modeBlocked.plan.fileChange",
        "wireWork.activity.modeBlocked.plan.commandRun",
        "wireWork.activity.modeBlocked.plan.mcpTool",
    ];
    String::from(keys[key as usize])
}

// the key choice of modeBlockTitle: a non-empty tool -> the tool key (the host fills { tool: redact(tool) }); else a
// present kind -> that kind's key; else the tool key (the host fills { tool: '' }). README: how the host reads it.
pub fn mode_block_key(mode: i64, tool: &Option<String>, kind: i64) -> i64 {
    let base = mode * 7;
    if let Some(t) = tool {
        if !t.is_empty() {
            return base;
        }
    }
    if kind >= 0 {
        return base + 1 + kind;
    }
    base
}

// N.retired(name) of src/shared/engine-text.ts 1229-1230 per language
pub fn retired_label(name: &str, language: i64) -> String {
    let mut s = String::from(name);
    if language == 0 {
        s.push_str("(지원 끝)");
    } else {
        s.push_str(" (retired)");
    }
    s
}

// an ENGINE_IDS member -> its ENGINE_LABELS text; a retired id -> N.retired(its label); LAIR_ORIGIN -> N.lairOrigin;
// anything else unchanged
pub fn origin_label(id: &str, language: i64) -> String {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    let mut k = 0;
    while k < 10 {
        if id == names[k] {
            return engine_label(k as i64);
        }
        k += 1;
    }
    let r = retired_index(true, id);
    if r >= 0 {
        // RETIRED_ENGINE_LABELS in RETIRED_ENGINE_IDS order (the placeholder 'none' -> '')
        let retired_labels: [&str; 1] = [""];
        return retired_label(retired_labels[r as usize], language);
    }
    if id == "lair" {
        if language == 0 {
            return String::from("운영 Lair");
        }
        return String::from("Lair (production)");
    }
    String::from(id)
}
