// LMAP-ABS hand Rust: Lair dc75b4738 src/backend/session-relocation.ts 9-168, the decision half: sessionRelocatable,
// projectAfterMove, dispatchedTurn, folderLocked, sessionBusyReason, the refusal order of planMove and the record half
// of commitMove. The host keeps the fs checks (validateWorkspace, checkedProject, within, policyProject, noFolder), the
// records, the wire texts, the ids / times and the save.

// sessionBusyReason, in the order it checks
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Busy { Terminal, Delegation, Apply, Restore }

// session.terminal.state: 'ended' or any other state (no terminal or no state is None)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TermState { Ended, Live }

// checkedProject(path): returned / threw a folder problem / threw something else
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FolderCheck { Ok, FolderProblem, Other }

// request.projectPath: absent / a neutral folder / validateWorkspace threw / validateWorkspace returned
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathArg { Absent, NoFolder, Invalid, Valid }

// request.projectId: undefined / null / the id of a registered project / an id no project has
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjectArg { Absent, Null, Known, Unknown }

// projectAfterMove: the request's projectId / undefined / the found project / the current one
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjectAfter { Request, Clear, Found, Current }

// the last relocation record of the session
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Last { Missing, Move(String, String, String, bool) }

// planMove refusals, in the order it checks
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal { Busy(Busy), Worktree, PathRequired, TargetInvalid, Same, Changed, UndoMismatch, Outside, Checked, NoProject }

// what sessionBusyReason reads of the session, its delegations and the main apply
#[derive(Clone, Copy, Default)]
pub struct SessionState { pub present: bool, pub term: Option<TermState>, pub any_running: bool, pub has_run: bool, pub main_applying: bool, pub any_lock: bool, pub any_scheduled: bool }

// one file-restore write hold: its kind and the host's two `within` answers against the session folder
#[derive(Clone, Copy)]
pub struct Hold { pub admin: bool, pub key_holds_path: bool, pub path_holds_key: bool }

#[derive(Clone)]
pub struct Turn { pub id: String, pub pending: bool }

// relocations kept by commitMove
fn relocation_limit() -> usize {
    20
}

// folderLocked: a no-folder session is never locked
fn folder_locked(no_folder: bool, folder: FolderCheck) -> bool {
    !no_folder && folder == FolderCheck::FolderProblem
}

// sessionRelocatable: the composer button condition
pub fn relocatable(has_workspace: bool, restart_required: bool, active: bool, preparing: bool, no_folder: bool, folder: FolderCheck) -> bool {
    if !has_workspace || restart_required || active || preparing {
        return false;
    }
    folder_locked(no_folder, folder)
}

// an admin write hold over the session folder (either path within the other)
fn hold_hit(holds: &[Hold]) -> bool {
    let n = holds.len();
    let mut k = 0;
    while k < n {
        let h = &holds[k];
        if h.admin && (h.key_holds_path || h.path_holds_key) {
            return true;
        }
        k += 1;
    }
    false
}

// sessionBusyReason: terminal -> delegation -> apply -> restore
pub fn busy_reason(s: SessionState, holds: &[Hold]) -> Option<Busy> {
    if !s.present {
        return None;
    }
    if s.term == Some(TermState::Live) {
        return Some(Busy::Terminal);
    }
    if s.any_running || s.has_run {
        return Some(Busy::Delegation);
    }
    if s.main_applying || s.any_lock || s.any_scheduled {
        return Some(Busy::Apply);
    }
    if hold_hit(holds) {
        return Some(Busy::Restore);
    }
    None
}

// the plan's noFolder: the request asks for it, or its projectPath is a neutral folder
pub fn plan_no_folder(req_no_folder: bool, path: PathArg) -> bool {
    req_no_folder || path == PathArg::NoFolder
}

// the undoOf check passes: the last relocation has this id, the session is still at its `to`, and the target is its
// `from` (or both are neutral folders: the old shared no-folder path)
pub fn undo_matches(last: &Last, undo_of: &str, project_path: &str, target: &str, no_folder: bool) -> bool {
    match last {
        Last::Missing => {
            false
        }
        Last::Move(id, to, from, from_no_folder) => {
            id == undo_of && project_path == to && (target == from || (no_folder && *from_no_folder))
        }
    }
}

// planMove: Ok, else the first refusal
pub fn plan_move(s: SessionState, holds: &[Hold], has_worktree: bool, sess_no_folder: bool, folder: FolderCheck, req_no_folder: bool, path: PathArg, target: &str, project_path: &str, expect_from: &Option<String>, undo_of: &Option<String>, last: &Last, root_within: bool, policy_found: bool, checked: FolderCheck, project: ProjectArg) -> Result<(), Refusal> {
    match busy_reason(s, holds) {
        Some(reason) => {
            return Err(Refusal::Busy(reason));
        }
        None => {}
    }
    if has_worktree && !folder_locked(sess_no_folder, folder) {
        return Err(Refusal::Worktree);
    }
    let no_folder = plan_no_folder(req_no_folder, path);
    if !no_folder && path == PathArg::Absent {
        return Err(Refusal::PathRequired);
    }
    if !no_folder && path == PathArg::Invalid {
        return Err(Refusal::TargetInvalid);
    }
    if target == project_path {
        return Err(Refusal::Same);
    }
    match expect_from {
        Some(expected) => {
            if expected != project_path {
                return Err(Refusal::Changed);
            }
        }
        None => {}
    }
    match undo_of {
        Some(undo) => {
            if !undo_matches(last, undo, project_path, target, no_folder) {
                return Err(Refusal::UndoMismatch);
            }
        }
        None => {}
    }
    if !no_folder && !root_within && !policy_found {
        return Err(Refusal::Outside);
    }
    if !no_folder && checked != FolderCheck::Ok {
        return Err(Refusal::Checked);
    }
    if project == ProjectArg::Unknown {
        return Err(Refusal::NoProject);
    }
    Ok(())
}

// projectAfterMove: found = the id of the project policyProject(target) found; current = session.projectId
pub fn project_after(project: ProjectArg, found: &Option<String>, current: &Option<String>) -> ProjectAfter {
    if project == ProjectArg::Null {
        return ProjectAfter::Clear;
    }
    if project != ProjectArg::Absent {
        return ProjectAfter::Request;
    }
    match found {
        Some(id) => {
            match current {
                Some(now) => {
                    if id == now {
                        return ProjectAfter::Current;
                    }
                }
                None => {}
            }
            return ProjectAfter::Found;
        }
        None => {}
    }
    match current {
        Some(_now) => {
            ProjectAfter::Current
        }
        None => {
            ProjectAfter::Clear
        }
    }
}

// dispatchedTurn: the first turn with this id was sent (not still pending); an empty id is no turn
pub fn dispatched(turns: &[Turn], id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    let n = turns.len();
    let mut k = 0;
    while k < n {
        let t = &turns[k];
        if t.id == id {
            return !t.pending;
        }
        k += 1;
    }
    false
}

// commitMove `[...relocations, record].slice(-20)`: the start index into the n old records + the new one
pub fn relocations_keep(n: usize) -> usize {
    let total = n + 1;
    if total > relocation_limit() {
        return total - relocation_limit();
    }
    0
}

// commitMove `afterTurnId`: the last turn's index
pub fn after_turn(n_turns: usize) -> Option<usize> {
    if n_turns == 0 {
        return None;
    }
    Some(n_turns - 1)
}
