// LMAP-CV hand Rust: the app action arg label table (Lair src/backend/app-action-arg-labels.ts), the app tool names
// (src/backend/app-tool-names.ts) and the storage copy keys (src/desktop/targets/storage-copy-keys.ts), commit 17101ad5.
// The shape reference for root.pruv. Each table is one fixed `[&str; N]` local compared directly in one loop; no map is
// built (the TS builds ARG_LABEL_KEYS with fromEntries + spread at load). Text is built only on a hit, in one builder.

// LABEL (app-action-arg-labels.ts:4)
pub fn label_prefix() -> String {
    String::from("wireWork.appActionCard.label.")
}

// ARG (app-action-arg-labels.ts:5)
pub fn arg_prefix() -> String {
    String::from("wireWork.appActionCard.arg.")
}

// Object.keys(REUSED).length (app-action-arg-labels.ts:8-20)
pub fn reused_count() -> i64 {
    11
}

// OWN.length (app-action-arg-labels.ts:23-50)
pub fn own_count() -> i64 {
    329
}

// argLabelKey(name) (app-action-arg-labels.ts:52-60): REUSED wins over OWN (spread order); Object.hasOwn -> table
// compare, so inherited Object keys are not found
pub fn arg_label_key(name: &str) -> Option<String> {
    let reused: [&str; 11] = [
        "sessionId", "sessionIds", "chat", "turnId", "attachmentId", "captureId", "delegationId", "folder", "version",
        "versionId", "noteId",
    ];
    let reused_to: [&str; 11] = [
        "conversation", "conversation", "conversation", "turn", "attachmentId", "captureId", "delegationId", "folder",
        "version", "version", "noteId",
    ];
    let mut i = 0;
    while i < reused.len() {
        if name == reused[i] {
            let mut out = String::with_capacity(29 + reused_to[i].len());
            out.push_str("wireWork.appActionCard.label.");
            out.push_str(reused_to[i]);
            return Some(out);
        }
        i += 1;
    }
    let own: [&str; 329] = [
        "turnLimit", "known", "recordScope", "path", "engine", "account", "action", "code", "name", "provider",
        "accountId", "models", "needsKey", "setting", "prefix", "suffix", "generation", "baseUrl", "replacement",
        "step", "later", "route", "projectPath", "model", "effort", "effortStrict", "folderId", "terminal", "mode",
        "speed", "participant", "place", "web", "memoryOff", "temporary", "projectId", "isolation", "parentSessionId",
        "parentBy", "sourceRoot", "command", "hash", "worktreeId", "cwd", "after", "attemptId", "method", "message",
        "expectHead", "viewed", "discard", "deleteBranch", "expect", "applyTurnId", "opId", "apply", "requestId",
        "planHash", "overwrite", "results", "atTurnId", "branchKind", "startOp", "input", "whole", "from",
        "planTurnId", "signal", "expectFrom", "title", "pinned", "text", "attachmentIds", "draftRevision",
        "preparedRequestId", "planRevision", "budgetSize", "omitMissingFolders", "thumb", "itemId", "through", "stop",
        "s", "c", "excerpt", "target", "view", "expectSource", "off", "enabled", "value", "os", "percent", "tokens",
        "limit", "recovery", "by", "remoteDevice", "stageId", "paths", "targets", "id", "body", "query", "boardId",
        "cardId", "cardIds", "fromBoardId", "toBoardId", "offset", "forAi", "compactionId", "part", "attentionKind",
        "waiting", "scheduleId", "filter", "expectedRevision", "deviceId", "hostName", "on", "accelerator", "record",
        "forRecord", "destination", "uploads", "sections", "tabId", "key", "groupId", "move", "rule", "filterId",
        "color", "tagId", "items", "trust", "broad", "folders", "sourceId", "expiryDays", "mask", "confirmRaw",
        "draftId", "source", "jiraKind", "site", "email", "listId", "language", "fingerprint", "engines", "scope",
        "sourceFolder", "documents", "afterTurnId", "askId", "sendNext", "acceptCommandConsent", "shellScripts",
        "policy", "fromSessionId", "proposalId", "answers", "skip", "providers", "clientRequestId", "task", "role",
        "timeoutMinutes", "continue", "decision", "approvalId", "skipConflicts", "steerId", "jobId", "batchId",
        "schedule", "watch", "sampleId", "templateId", "eventKey", "note", "server", "tool", "defaultPolicy", "url",
        "change", "keys", "includeGlobal", "refresh", "dryRun", "planId", "rect", "strip", "displayId", "windowId",
        "kind", "consent", "approval", "fromMs", "toMs", "count", "cards", "root", "turnIds", "targetSessionId",
        "clear", "host", "op", "user", "undo", "number", "base", "draft", "runId", "search", "seen", "docId",
        "clientId", "anchor", "head", "changes", "commentId", "threadId", "confirmSensitive", "expiresAt", "rev",
        "to", "restoreOp", "clipId", "included", "origin", "risk", "budgetId", "choice", "size", "allowId",
        "requestIds", "thread", "targetAccount", "toAccount", "summarizer", "summarizerAccount", "conversationId",
        "rowId", "app", "commonEngines", "rows", "undoOf", "folderIds", "expectedContentHash", "remember", "allowFor",
        "handoff", "raiseToFull", "content", "limits", "serverId", "changeMarks", "emptyPaneOpen", "mentionHidden",
        "topic", "files", "passphrase", "deviceName", "current", "next", "open", "urlOffset", "forward", "collapsed",
        "who", "ids", "range", "large", "index", "permission", "hold", "height", "reset", "button", "tabKey",
        "direction", "caseSensitive", "regexp", "wholeWord", "bufferRev", "editorId", "steps", "viewerId", "leader",
        "hidden", "tab", "tabKeys", "line", "pane", "setKey", "paneKey", "axis", "voice", "rate", "voiceQuery",
        "style", "strength", "folderKey", "width", "resetWidth", "expanded", "cellId", "sourcePane", "targetPane",
        "shell", "terminalSessionId", "press", "enter", "lines", "theme", "fontSize", "itemKey", "file", "states",
        "activity", "groupIds", "oldText", "newText", "layout", "sideBySide", "context",
    ];
    let mut j = 0;
    while j < own.len() {
        if name == own[j] {
            let mut out = String::with_capacity(27 + name.len());
            out.push_str("wireWork.appActionCard.arg.");
            out.push_str(name);
            return Some(out);
        }
        j += 1;
    }
    None
}

// APP_MCP_SERVER (app-tool-names.ts:5)
pub fn app_mcp_server() -> String {
    String::from("lair_app")
}

// appToolName(engine, tool) (app-tool-names.ts:8-16). engine: -1 undefined, else EngineId order (core-types.ts:7,12):
// 0 codex, 1 claude, 2 grok, 3 agy, 4 opencode, 5 kiro, 6 qwen, 7 gemini, 8 copilot, 9 cursor.
// tool: 0 delegate, 1 apply_delegation, 2 work_card. APP_TOOL_PREFIX has claude and grok only.
pub fn app_tool_name(engine: i64, tool: i64) -> String {
    let tools: [&str; 3] = ["delegate", "apply_delegation", "work_card"];
    let mut prefix_len = 0;
    if engine == 1 {
        prefix_len = 15;
    } else if engine == 2 {
        prefix_len = 10;
    }
    let mut out = String::with_capacity(prefix_len + tools[tool as usize].len());
    if engine == 1 {
        out.push_str("mcp__lair_app__");
    } else if engine == 2 {
        out.push_str("lair_app__");
    }
    out.push_str(tools[tool as usize]);
    out
}

// hostSuffix(hostId) (storage-copy-keys.ts:8)
pub fn host_suffix(host_id: &str) -> String {
    let mut out = String::with_capacity(1 + host_id.len());
    out.push('@');
    out.push_str(host_id);
    out
}

// DEVICE_COPY_KEYS.length (storage-copy-keys.ts:14)
pub fn device_copy_key_count() -> i64 {
    2
}

// DEVICE_COPY_KEYS[i], 0 <= i < 2
pub fn device_copy_key_at(i: i64) -> String {
    let table: [&str; 2] = ["lair-next.read-aloud.v1", "lair-next.dictation-anywhere.v1"];
    String::from(table[i as usize])
}

// copiesToHost(key, hostId) (storage-copy-keys.ts:17-19): key.endsWith('@' + hostId) as a tail byte compare (no suffix
// string built), then DEVICE_COPY_KEYS.includes(key)
pub fn copies_to_host(key: &str, host_id: &str) -> bool {
    let k = key.as_bytes();
    let h = host_id.as_bytes();
    if k.len() > h.len() {
        let at = k.len() - h.len() - 1;
        if k[at] == b'@' {
            let mut i = 0;
            while i < h.len() && k[at + 1 + i] == h[i] {
                i += 1;
            }
            if i == h.len() {
                return true;
            }
        }
    }
    let table: [&str; 2] = ["lair-next.read-aloud.v1", "lair-next.dictation-anywhere.v1"];
    let mut j = 0;
    while j < table.len() {
        if key == table[j] {
            return true;
        }
        j += 1;
    }
    false
}

// COPY_MAX_KEYS (storage-copy-keys.ts:22)
pub fn copy_max_keys() -> i64 {
    400
}

// COPY_MAX_CHARS (storage-copy-keys.ts:23)
pub fn copy_max_chars() -> i64 {
    4 * 1024 * 1024
}
