// LMAP-ED hand Rust: Lair 38275d93 src/backend/session-relocation.ts, the decision half: sessionRelocatable,
// projectAfterMove, dispatchedTurn, folderLocked, sessionBusyReason, the refusal order of planMove (busyError and the
// other WireError throws as codes) and the record half of commitMove. The host keeps the fs checks (validateWorkspace,
// checkedProject, within, policyProject, noFolder), the records, the wire texts, the ids / times and the save.

// planMove refusal codes, in the TS order (0 = the plan goes ahead). 1..4 are the sessionBusyReason codes.
pub fn busy_terminal() -> i64 { 1 }
pub fn busy_delegation() -> i64 { 2 }
pub fn busy_apply() -> i64 { 3 }
pub fn busy_restore() -> i64 { 4 }
pub fn refuse_worktree() -> i64 { 5 }
pub fn refuse_path_required() -> i64 { 6 }
pub fn refuse_target_invalid() -> i64 { 7 }
pub fn refuse_same() -> i64 { 8 }
pub fn refuse_changed() -> i64 { 9 }
pub fn refuse_undo_mismatch() -> i64 { 10 }
pub fn refuse_outside() -> i64 { 11 }
pub fn refuse_checked() -> i64 { 12 }
pub fn refuse_no_project() -> i64 { 13 }

// projectAfterMove result codes: the request's projectId / none (undefined) / the found project / the current one
pub fn after_arg() -> i64 { 0 }
pub fn after_none() -> i64 { 1 }
pub fn after_found() -> i64 { 2 }
pub fn after_current() -> i64 { 3 }

// relocations kept by commitMove
fn relocation_limit() -> i64 { 20 }

// folderLocked: checkedProject(projectPath) threw a folder problem (folder_code 1); a no-folder session is never locked
fn folder_locked(no_folder: bool, folder_code: i64) -> bool {
    !no_folder && folder_code == 1
}

// sessionRelocatable: the composer button condition
pub fn relocatable(has_workspace: bool, restart_required: bool, active: bool, preparing: bool, no_folder: bool,
                   folder_code: i64) -> bool {
    if !has_workspace || restart_required || active || preparing {
        return false;
    }
    folder_locked(no_folder, folder_code)
}

// an admin write hold over the session folder (either path within the other); hold_within bit 1 = within(key, pp),
// bit 2 = within(pp, key)
fn hold_hit(hold_admin: &[i64], hold_within: &[i64]) -> bool {
    let mut k = 0;
    while k < hold_admin.len() {
        if hold_admin[k] == 1 && hold_within[k] != 0 {
            return true;
        }
        k += 1;
    }
    false
}

// sessionBusyReason: 0 none, else terminal -> delegation -> apply -> restore. term_state: 0 undefined, 1 'ended', 2 other
pub fn busy_reason(present: bool, term_state: i64, any_running: bool, has_run: bool, main_applying: bool, any_lock: bool,
                   any_scheduled: bool, hold_admin: &[i64], hold_within: &[i64]) -> i64 {
    if !present {
        return 0;
    }
    if term_state == 2 {
        return busy_terminal();
    }
    if any_running || has_run {
        return busy_delegation();
    }
    if main_applying || any_lock || any_scheduled {
        return busy_apply();
    }
    if hold_hit(hold_admin, hold_within) {
        return busy_restore();
    }
    0
}

// the plan's noFolder: the request asks for it, or its projectPath is a neutral folder
pub fn plan_no_folder(req_no_folder: bool, has_path: bool, path_is_no_folder: bool) -> bool {
    req_no_folder || (has_path && path_is_no_folder)
}

// the undoOf check passes: the last relocation has this id, the session is still at its `to`, and the target is its
// `from` (or both are neutral folders: the old shared no-folder path)
pub fn undo_matches(has_last: bool, last_id: &str, undo_of: &str, project_path: &str, last_to: &str, target: &str,
                    last_from: &str, no_folder: bool, last_from_no_folder: bool) -> bool {
    has_last && last_id == undo_of && project_path == last_to
        && (target == last_from || (no_folder && last_from_no_folder))
}

// planMove: 0 ok, else the first refusal code
pub fn plan_code(present: bool, term_state: i64, any_running: bool, has_run: bool, main_applying: bool, any_lock: bool,
                 any_scheduled: bool, hold_admin: &[i64], hold_within: &[i64], has_worktree: bool, sess_no_folder: bool,
                 folder_code: i64, req_no_folder: bool, has_path: bool, path_is_no_folder: bool, target_ok: bool,
                 target: &str, project_path: &str, has_expect: bool, expect_from: &str, has_undo: bool, undo_of: &str,
                 has_last: bool, last_id: &str, last_to: &str, last_from: &str, last_from_no_folder: bool,
                 root_within: bool, policy_found: bool, checked_code: i64, arg_kind: i64, arg_known: bool) -> i64 {
    let busy = busy_reason(present, term_state, any_running, has_run, main_applying, any_lock, any_scheduled,
                           hold_admin, hold_within);
    if busy != 0 {
        return busy;
    }
    if has_worktree && !folder_locked(sess_no_folder, folder_code) {
        return refuse_worktree();
    }
    let no_folder = plan_no_folder(req_no_folder, has_path, path_is_no_folder);
    if !no_folder && !has_path {
        return refuse_path_required();
    }
    if !no_folder && !target_ok {
        return refuse_target_invalid();
    }
    if target == project_path {
        return refuse_same();
    }
    if has_expect && expect_from != project_path {
        return refuse_changed();
    }
    if has_undo && !undo_matches(has_last, last_id, undo_of, project_path, last_to, target, last_from, no_folder,
                                 last_from_no_folder) {
        return refuse_undo_mismatch();
    }
    if !no_folder && !root_within && !policy_found {
        return refuse_outside();
    }
    if !no_folder && checked_code != 0 {
        return refuse_checked();
    }
    if arg_kind == 2 && !arg_known {
        return refuse_no_project();
    }
    0
}

// projectAfterMove: has_arg = projectId !== undefined; found = policyProject(target) found a project
pub fn project_after(has_arg: bool, arg_is_null: bool, found: bool, found_id: &str, current_present: bool,
                     current: &str) -> i64 {
    if has_arg {
        return if arg_is_null { after_none() } else { after_arg() };
    }
    if found && !(current_present && found_id == current) {
        return after_found();
    }
    if current_present { after_current() } else { after_none() }
}

// dispatchedTurn: the first turn with this id was sent (dispatch is not 'pending'); an empty id is no turn
pub fn dispatched(turn_ids: &[String], pending: &[i64], id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    let mut k = 0;
    while k < turn_ids.len() {
        if turn_ids[k] == id {
            return pending[k] != 1;
        }
        k += 1;
    }
    false
}

// commitMove `[...relocations, record].slice(-20)`: the start index into the n old records + the new one
pub fn relocations_keep(n: i64) -> i64 {
    let total = n + 1;
    if total > relocation_limit() { total - relocation_limit() } else { 0 }
}

// commitMove `afterTurnId`: the last turn's index, -1 when there is no turn
pub fn after_turn(n_turns: i64) -> i64 {
    n_turns - 1
}
