// LMAP-CI hand Rust: Lair cabeafa5 src/logic/request-raise.ts (requestRaisedToChange, changesRaisedToChange) and
// src/logic/approval-raise-offer.ts (raiseToFullAllowed). The `unknown` request / action is read on the host: it passes
// whether `kind` is a string, the kind text and the `refresh === true` flag or a `seen` code (0 other, 1 `true`, 2 the
// string 'true', 3 the number 1). `raiseToFullAllowed` takes the union texts and the two session fields' truthiness.

// value?.kind === 'skills-list' && value.refresh === true (l5-8)
pub fn request_raised_to_change(kind_is_string: bool, kind: &str, refresh_true: bool) -> bool {
    kind_is_string && kind == "skills-list" && refresh_true
}

// value?.kind === 'read-github' && (seen === true || seen === 'true' || seen === 1) (l11-14)
pub fn changes_raised_to_change(kind_is_string: bool, kind: &str, seen: i64) -> bool {
    kind_is_string && kind == "read-github" && (seen == 1 || seen == 2 || seen == 3)
}

// (kind === 'command' || kind === 'file-change') && executionApproval !== 'full' && !settingsAssistant && !runAs (l11-13)
pub fn raise_to_full_allowed(kind: &str, settings_assistant: bool, run_as: bool, execution_approval: &str) -> bool {
    (kind == "command" || kind == "file-change") && execution_approval != "full" && !settings_assistant && !run_as
}
