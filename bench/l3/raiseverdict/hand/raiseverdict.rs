// LMAP-CI / LMAP-YZ hand Rust: Lair dc75b4738 src/logic/request-raise.ts (requestRaisedToChange, changesRaisedToChange)
// and src/logic/approval-raise-offer.ts (raiseToFullAllowed). The `unknown` request / action is read on the host: `kind`
// is None unless the value is an object whose `kind` is a string; `seen` arrives as `Seen`. The union texts arrive as
// enums (`Other` for any text outside the union) and the two session fields as their truthiness.

// how `seen` was written: `true`, the string 'true', the number 1, or anything else
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Seen { Other, True, TrueText, One }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ApprovalKind {
    Command, FileChange, Question, Elicitation, BrowserOrigin, BrowserHandoff, BrowserAction, McpTool, AppAction, Other,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ApprovalMode { Ask, Workspace, Full, Other }

// value?.kind === 'skills-list' && value.refresh === true (l5-8)
pub fn request_raised_to_change(kind: Option<&str>, refresh_true: bool) -> bool {
    match kind {
        Some(k) => refresh_true && k == "skills-list",
        None => false,
    }
}

// value?.kind === 'read-github' && (seen === true || seen === 'true' || seen === 1) (l11-14)
pub fn changes_raised_to_change(kind: Option<&str>, seen: Seen) -> bool {
    match kind {
        Some(k) => k == "read-github" && (seen == Seen::True || seen == Seen::TrueText || seen == Seen::One),
        None => false,
    }
}

// (kind === 'command' || kind === 'file-change') && executionApproval !== 'full' && !settingsAssistant && !runAs (l11-13)
pub fn raise_to_full_allowed(kind: ApprovalKind, settings_assistant: bool, run_as: bool, execution_approval: ApprovalMode) -> bool {
    (kind == ApprovalKind::Command || kind == ApprovalKind::FileChange) && execution_approval != ApprovalMode::Full
        && !settings_assistant && !run_as
}
