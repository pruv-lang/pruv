// LMAP-DH hand Rust: Lair 125f84be src/backend/app-action-descriptions.ts — alwaysAskAction (with
// ALWAYS_ASK_APP_ACTIONS and openSecretStore), mayCloseByArgs (CLOSED_BY_ARGS), appActionEffect (closedByArgs,
// CLOSED_RULES, effectByArgs) and the tables READ_CORRECTIONS, LOW_CHANGES, PERMISSION_WIDENING, CARDLESS_ACTIONS,
// PLAN_ALONE_ACTIONS, NARROW_ONLY as member fns. The host flattens `args` into per-field params:
//   approval: 0 undefined, 1 'full', 2 'ask', 3 'workspace', 4 anything else (null included)
//   target:   0 undefined, 1 'mcp', 2 'host', 3 anything else
//   key:      Some(text) only when typeof key === 'string'
//   action:   0 undefined, 1 'decline', 2 anything else
//   seen:     0 other, 1 true, 2 'true', 3 the number 1 (raiseverdict)
//   consent is truthy(consent); refresh_true is refresh === true; dry_run is dryRun === true
// Effect codes: 0 read, 1 low, 2 change, 3 closed (base 'read' 0 / 'change' 2). Rule codes: CLOSED_RULES index 0..27,
// closedByArgs 100..104 in TS order, -1 none. The reason / place texts stay on the host, keyed by the rule code.
// valid_mcp_secret_key and its private fns are copied unchanged from bench/l3/secretkey (Lair 653ace14), the two
// raise fns from bench/l3/raiseverdict (Lair cabeafa5).

const READ: i64 = 0;
const LOW: i64 = 1;
const CHANGE: i64 = 2;
const CLOSED: i64 = 3;
const APPROVAL_FULL: i64 = 1;
const APPROVAL_ASK: i64 = 2;
const APPROVAL_WORKSPACE: i64 = 3;
const APPROVAL_UNDEFINED: i64 = 0;
const TARGET_UNDEFINED: i64 = 0;
const TARGET_MCP: i64 = 1;
const TARGET_HOST: i64 = 2;
const ACTION_UNDEFINED: i64 = 0;
const ACTION_DECLINE: i64 = 1;
const RULE_EXACT: i64 = 0;
const RULE_PREFIX: i64 = 1;
const RULE_ACCOUNT: i64 = 2;
const BY_ARGS: i64 = 100;

// ---------------------------------------------------------------- tables (l351-406)
// READ_CORRECTIONS.has (l351-362)
pub fn is_read_correction(name: &str) -> bool {
    let names: [&str; 20] = ["request.transfer-notes-inspect", "request.transfer-boards-inspect",
        "request.transfer-sessions-inspect", "request.transfer-pane-sets-inspect", "request.settings-compare",
        "request.transfer-folder-retarget", "request.transfer-preview", "request.transfer-candidates",
        "changes.git-settings-check", "changes.git-settings-ssh-key", "request.mcp-get", "request.mcp-calls",
        "request.share-list", "request.restore-plan", "request.skill-read", "request.skill-translate-plan",
        "request.schedule-precheck-get", "request.task-action-get", "bridge.searchSessions", "bridge.sessionTurns"];
    let mut k = 0;
    while k < 20 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// LOW_CHANGES.has (l364-370)
pub fn is_low_change(name: &str) -> bool {
    let names: [&str; 20] = ["request.rename-session", "request.set-session-pinned", "request.set-session-tag",
        "request.move-session-folder", "request.reorder-session-folders", "request.mark-seen", "request.mark-all-seen",
        "request.report-to-parent", "request.account-rename", "app.remote-device-rename", "request.create-tag",
        "request.update-tag", "request.delete-tag", "request.create-project-group", "request.update-project-group",
        "request.delete-project-group", "request.set-project-group", "request.create-project-filter",
        "request.update-project-filter", "request.delete-project-filter"];
    let mut k = 0;
    while k < 20 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// PERMISSION_WIDENING.has (l377-390)
pub fn is_permission_widening(name: &str) -> bool {
    let names: [&str; 19] = ["request.schedule-save", "request.schedule-link", "request.set-new-chat-approval",
        "request.set-tool-ask", "request.set-delegation", "request.set-role-policy", "request.set-app-actions",
        "request.mcp-set-policy", "request.set-session-mcp", "request.mcp-save", "request.mcp-import",
        "request.mcp-set-enabled", "request.set-claude-user-mcp", "request.set-codex-user-mcp", "request.mcp-login",
        "request.secret-store", "request.set-project-folders", "request.relocate-project", "request.rename-project"];
    let mut k = 0;
    while k < 19 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// CARDLESS_ACTIONS.has (l397-400)
pub fn is_cardless_action(name: &str) -> bool {
    let names: [&str; 10] = ["request.schedule-finish", "request.task-action-set", "request.task-dry-run",
        "request.task-run-retry", "request.task-resume", "request.task-handoff-show", "request.task-wait-answer",
        "request.task-export", "request.task-import", "request.task-webhook-info"];
    let mut k = 0;
    while k < 10 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// PLAN_ALONE_ACTIONS.has (l406)
pub fn is_plan_alone_action(name: &str) -> bool {
    let names: [&str; 1] = ["request.schedule-finish"];
    let mut k = 0;
    while k < 1 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- copied from bench/l3/secretkey (Lair 653ace14)
// [A-Za-z0-9_-]
fn is_id_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

// [\u0000-\u001f\u007f/\\]: a byte the name may not hold
fn is_name_bad(b: u8) -> bool {
    b < 32 || b == 127 || b == b'/' || b == b'\\'
}

// UTF-16 units a UTF-8 byte starts: 2 for a 4-byte lead, 0 for a continuation byte, else 1
fn units(b: u8) -> i64 {
    if b >= 240 {
        2
    } else if b < 128 || b >= 192 {
        1
    } else {
        0
    }
}

// the run of id bytes at the start, read up to 65 bytes (one more than the id may hold)
fn id_end(t: &[u8]) -> usize {
    let mut i = 0;
    while i < t.len() && i <= 64 && is_id_byte(t[i]) {
        i += 1;
    }
    i
}

// [^\u0000-\u001f\u007f/\\]{1,64}$ from lo: 1..64 UTF-16 units, no bad byte
fn valid_name(t: &[u8], lo: usize) -> bool {
    let mut u: i64 = 0;
    let mut i = lo;
    while i < t.len() {
        let b = t[i];
        if is_name_bad(b) {
            return false;
        }
        u += units(b);
        if u > 64 {
            return false;
        }
        i += 1;
    }
    u >= 1
}

// (?:token|client|client-secret)$ from lo
fn is_oauth_kind(t: &[u8], lo: usize) -> bool {
    let r = &t[lo..];
    r == b"token" || r == b"client" || r == b"client-secret"
}

// MCP_SECRET_KEY.test (l5)
pub fn valid_mcp_secret_key(key: &str) -> bool {
    let t = key.as_bytes();
    let n = t.len();
    if t == b"issue/linear/key" || t == b"issue/jira/token" {
        return true;
    }
    let e = id_end(t);
    if e == 0 || e > 64 || e >= n || t[e] != b'/' {
        return false;
    }
    let r = e + 1;
    if t[r..].starts_with(b"env/") {
        return valid_name(t, r + 4);
    }
    if t[r..].starts_with(b"header/") {
        return valid_name(t, r + 7);
    }
    if t[r..].starts_with(b"oauth/") {
        return is_oauth_kind(t, r + 6);
    }
    false
}

// ---------------------------------------------------------------- copied from bench/l3/raiseverdict (Lair cabeafa5)
// value?.kind === 'skills-list' && value.refresh === true (l5-8)
pub fn request_raised_to_change(kind_is_string: bool, kind: &str, refresh_true: bool) -> bool {
    kind_is_string && kind == "skills-list" && refresh_true
}

// value?.kind === 'read-github' && (seen === true || seen === 'true' || seen === 1) (l11-14)
pub fn changes_raised_to_change(kind_is_string: bool, kind: &str, seen: i64) -> bool {
    kind_is_string && kind == "read-github" && (seen == 1 || seen == 2 || seen == 3)
}

// ---------------------------------------------------------------- alwaysAskAction (l426-477)
// openSecretStore (l426-428) once the host has seen `typeof args.key === 'string'`
fn open_secret_store(target: i64, key: &str) -> bool {
    let t = key.as_bytes();
    let n = t.len();
    target == TARGET_MCP && valid_mcp_secret_key(key) && n >= 20 && &t[n - 20..] == b"/oauth/client-secret"
}

// ALWAYS_ASK_APP_ACTIONS.has (l431-449)
fn is_always_ask_app_action(name: &str) -> bool {
    let names: [&str; 41] = ["request.transfer-notes", "request.transfer-boards", "request.transfer-sessions",
        "request.transfer-pane-sets", "request.transfer-folder-inspect", "request.transfer-folder",
        "request.transfer-skills-inspect", "request.transfer-skills", "request.transfer-mcp-inspect",
        "request.transfer-mcp", "request.transfer-undo-copy", "request.settings-apply-from", "app.provider-key-clear",
        "app.mcp-secret-clear", "app.link-handler-set", "app.remote-disable", "app.browser-print",
        "app.records-import", "app.remote-enable", "request.set-default-account", "app.remote-ssh-enable",
        "app.remote-ssh-allow-network", "app.remote-ssh-key-add", "app.remote-ssh-key-remove",
        "app.remote-ssh-connect", "app.remote-ssh-key-create", "app.remote-cloudflare-install",
        "app.remote-cloudflare-login", "app.remote-cloudflare-create", "app.remote-cloudflare-start",
        "app.remote-cloudflare-stop", "app.remote-cloudflare-delete", "app.remote-tailscale-up",
        "app.dictation-model-delete", "app.remote-device-revoke-all", "app.remote-host-forget",
        "app.remote-secure-screen-off", "request.local-model-connect", "request.system-resources-cleanup",
        "request.local-model-unload", "request.set-save-locations"];
    let mut k = 0;
    while k < 41 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// the `name === ..` chain of the last line of alwaysAskAction (l472), account-credit-use apart
fn is_always_ask_tail(name: &str) -> bool {
    let names: [&str; 10] = ["app.remote-tailscale-serve", "app.board-record", "request.account-reset-credit",
        "request.engine-path", "request.migrate-undo-run", "request.migrate-rules-apply",
        "request.migrate-memory-apply", "request.migrate-archive-delete", "request.import-summary-start",
        "request.import-summary-decide"];
    let mut k = 0;
    while k < 10 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// alwaysAskAction (l456-473)
pub fn always_ask_action(name: &str, has_auth: bool, server_auth: bool, approval: i64, has_account: bool, target: i64,
                         key: &Option<String>, choice_extend: bool, on_not_false: bool) -> bool {
    let open = match key.as_deref() {
        None => false,
        Some(k) => open_secret_store(target, k),
    };
    if name == "request.mcp-save" && (has_auth || server_auth) {
        return true;
    }
    if name == "request.mcp-login" {
        return true;
    }
    if name == "request.set-new-chat-approval" && approval == APPROVAL_FULL {
        return true;
    }
    if name == "request.set-new-chat-default" && has_account {
        return true;
    }
    if name == "request.secret-store" && open {
        return true;
    }
    if is_always_ask_app_action(name) {
        return true;
    }
    if name == "request.budget-decide" && choice_extend {
        return true;
    }
    is_always_ask_tail(name) || (name == "request.account-credit-use" && on_not_false)
}

// NARROW_ONLY.has (l479)
pub fn is_narrow_only(name: &str) -> bool {
    let names: [&str; 2] = ["request.set-session-approval", "request.set-request-budget"];
    let mut k = 0;
    while k < 2 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- closed verdict (l481-562)
// the three account names the account rule keeps open (l495)
fn is_open_account(name: &str) -> bool {
    let names: [&str; 3] = ["request.account-rename", "request.account-credit-use", "request.account-reset-credit"];
    let mut k = 0;
    while k < 3 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// CLOSED_RULES.find (l488-525) as rows (rule, match kind, text) walked in order; the CLOSED_RULES index or -1
fn closed_rule_index(name: &str) -> i64 {
    let texts: [&str; 42] = ["request.transfer-export", "request.transfer-inspect", "request.transfer-apply",
        "request.transfer-discard", "request.transfer-export-cancel", "request.transfer-undo",
        "request.settings-read", "request.settings-write", "request.account-provider-update", "request.engine-login",
        "request.account-", "request.mcp-login-finish", "request.mcp-mentionable", "changes.pr-create",
        "request.share-create", "request.share-revoke", "request.sync-", "request.set-approval-consent",
        "request.respond-approval", "request.delegation-approval", "request.engine-install", "request.engine-update",
        "changes.git-settings-install", "changes.git-settings-gh-link", "changes.git-settings-gh",
        "request.participant-key", "request.multi-send", "request.multi-stage-add", "request.multi-stage-remove",
        "request.multi-stage-clear", "request.terminal-signal", "request.inspect-folder-scope",
        "request.release-notes-seen", "request.settings-topic-start", "request.settings-topics-close",
        "request.first-run", "request.migrate-suggest-add", "request.migrate-first-work", "request.mcp-import",
        "request.migrate-mcp-import", "request.migrate-rules-preview", "request.quick-setup"];
    let kinds: [i64; 42] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let rules: [i64; 42] = [0, 0, 0, 0, 0, 0, 1, 1, 2, 3, 4, 5, 6, 7, 8, 8, 9, 10, 11, 11, 12, 12, 13, 13, 13, 14, 15,
        15, 15, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27];
    let mut k = 0;
    while k < 42 {
        let t = texts[k];
        let kind = kinds[k];
        let hit = if kind == RULE_EXACT {
            name == t
        } else if kind == RULE_PREFIX {
            name.as_bytes().starts_with(t.as_bytes())
        } else {
            name.as_bytes().starts_with(t.as_bytes()) && !is_open_account(name)
        };
        if hit {
            return rules[k];
        }
        k += 1;
    }
    -1
}

// mayCloseByArgs (l531-536): CLOSED_BY_ARGS.has
pub fn may_close_by_args(name: &str) -> bool {
    let names: [&str; 6] = ["request.set-new-chat-approval", "request.set-session-approval",
        "request.settings-proposal", "request.set-request-budget", "request.secret-store", "request.set-notifications"];
    let mut k = 0;
    while k < 6 {
        if name == names[k] {
            return true;
        }
        k += 1;
    }
    false
}

// closedByArgs (l539-561): 100 + the branch in TS order, or -1 (open: openSecretStore(args) read on the key)
fn closed_by_args(name: &str, approval: i64, target: i64, open: bool, consent: bool, action: i64) -> i64 {
    if name == "request.set-new-chat-approval" && consent && approval != APPROVAL_FULL {
        return BY_ARGS;
    }
    if name == "request.settings-proposal" && action != ACTION_UNDEFINED && action != ACTION_DECLINE {
        return BY_ARGS + 1;
    }
    if name == "request.set-session-approval" && approval != APPROVAL_UNDEFINED && approval != APPROVAL_ASK
        && approval != APPROVAL_WORKSPACE && approval != APPROVAL_FULL {
        return BY_ARGS + 2;
    }
    if name == "request.secret-store" && target != TARGET_UNDEFINED && !open {
        return BY_ARGS + 3;
    }
    if name == "request.set-notifications" && target == TARGET_HOST {
        return BY_ARGS + 4;
    }
    -1
}

// closedByArgs(name, args) ?? CLOSED_RULES.find(..) (l577): the rule code or -1
fn closed_rule(name: &str, approval: i64, target: i64, open: bool, consent: bool, action: i64) -> i64 {
    let r = closed_by_args(name, approval, target, open, consent, action);
    if r >= 0 {
        return r;
    }
    closed_rule_index(name)
}

// effectByArgs (l564-570): the effect code or -1 (undefined)
fn effect_by_args(name: &str, seen: i64, refresh_true: bool, dry_run: bool) -> i64 {
    if name == "changes.read-github" && changes_raised_to_change(true, "read-github", seen) {
        return CHANGE;
    }
    if (name == "request.relocate-project" || name == "request.rename-project") && dry_run {
        return READ;
    }
    let t = name.as_bytes();
    if t.starts_with(b"request.") && request_raised_to_change(true, &name[8..], refresh_true) {
        return CHANGE;
    }
    -1
}

// ---------------------------------------------------------------- entries
// the rule appActionEffect closes on (the host's reason / place key): closed by args 100..104, CLOSED_RULES index, -1
pub fn app_action_closed_rule(name: &str, approval: i64, target: i64, key: &Option<String>, consent: bool, action: i64)
    -> i64 {
    let open = match key.as_deref() {
        None => false,
        Some(k) => open_secret_store(target, k),
    };
    closed_rule(name, approval, target, open, consent, action)
}

// appActionEffect (l576-584): the effect code (base 0 read / 2 change)
pub fn app_action_effect(name: &str, approval: i64, target: i64, key: &Option<String>, consent: bool, action: i64,
                         seen: i64, refresh_true: bool, dry_run: bool, base: i64) -> i64 {
    let open = match key.as_deref() {
        None => false,
        Some(k) => open_secret_store(target, k),
    };
    if closed_rule(name, approval, target, open, consent, action) >= 0 {
        return CLOSED;
    }
    let by_args = effect_by_args(name, seen, refresh_true, dry_run);
    if by_args >= 0 {
        return by_args;
    }
    if is_read_correction(name) {
        return READ;
    }
    if base == CHANGE && is_low_change(name) {
        return LOW;
    }
    base
}
