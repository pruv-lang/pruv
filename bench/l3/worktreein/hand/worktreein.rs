// Hand Rust twin of ../root.pruv: shape verdicts of Lair's nine worktree / branch / copy input readers.
// Byte walks use u8 values and usize indexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Settings, Preview, Output, Env, SaveCommand, Approve, Rerun, Skip, Apply, Clean, Merge, SyncBase, Recheck, List, BaseFiles, BaseFile, CompareFiles, CompareFile, DelegationFiles, DelegationFile, Create, Switch, Rename }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeMethod { Squash, Merge }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextField { Absent, Text(String), Other }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepView { Source, Output, Env }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepRead { SaveCommand, Approve, Rerun }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeRead { Merge(bool), Sync(bool), Clean(bool) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyRead { Apply, Clean }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchView { List, BaseFiles, BaseFile, CompareFiles(bool), CompareFile, DelegationFiles, DelegationFile }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchChange { Switch, Rename(bool) }

pub fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }

pub fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }

pub fn hex_byte(c: u8) -> bool { return lower_hex(c) || (c >= 65 && c <= 70); }

pub fn token_byte(c: u8) -> bool { return hex_byte(c) || c == 45; }

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return hex_byte(c);
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn sha256_ok(s: &str) -> bool {
    if s.len() != 64 { return false; }
    let mut i: usize = 0;
    while i < 64 {
        if !lower_hex(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

// UTF-16 code units that one UTF-8 byte stands for.
fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: usize) -> bool {
    let n: usize = s.len();
    if n <= max { return true; }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let w: usize = width(s.as_bytes()[i]);
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

pub fn no_nul(s: &str) -> bool {
    let n: usize = s.len();
    let mut i: usize = 0;
    while i < n {
        if s.as_bytes()[i] == 0 { return false; }
        i = i + 1;
    }
    return true;
}

pub fn path_max() -> usize {
    return 8192;
}

pub fn path_ok(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, path_max()) && no_nul(s);
}

pub fn file_path_max() -> usize {
    return 4096;
}

pub fn file_path_ok(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, file_path_max());
}

pub fn branch_name_max() -> usize {
    return 300;
}

pub fn branch_name_ok(s: &str) -> bool {
    return utf16_fits(s, branch_name_max());
}

pub fn command_max() -> usize {
    return 10000;
}

pub fn command_ok(s: &str) -> bool {
    return utf16_fits(s, command_max()) && no_nul(s);
}

pub fn message_max() -> usize {
    return 4000;
}

pub fn message_ok(s: &str) -> bool {
    return utf16_fits(s, message_max()) && no_nul(s);
}

pub fn head_min() -> usize {
    return 40;
}

pub fn head_max() -> usize {
    return 64;
}

pub fn step_token_len() -> usize {
    return 36;
}

pub fn head_ok(s: &str) -> bool {
    let n: usize = s.len();
    if n < head_min() || n > head_max() { return false; }
    let mut i: usize = 0;
    while i < n {
        if !hex_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn step_token_ok(s: &str) -> bool {
    let n: usize = s.len();
    if n != step_token_len() { return false; }
    let mut i: usize = 0;
    while i < n {
        if !token_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn action_of(s: &str) -> Option<Action> {
    if s == "settings" { return Some(Action::Settings); }
    if s == "preview" { return Some(Action::Preview); }
    if s == "output" { return Some(Action::Output); }
    if s == "env" { return Some(Action::Env); }
    if s == "save-command" { return Some(Action::SaveCommand); }
    if s == "approve" { return Some(Action::Approve); }
    if s == "rerun" { return Some(Action::Rerun); }
    if s == "skip" { return Some(Action::Skip); }
    if s == "apply" { return Some(Action::Apply); }
    if s == "clean" { return Some(Action::Clean); }
    if s == "merge" { return Some(Action::Merge); }
    if s == "sync-base" { return Some(Action::SyncBase); }
    if s == "recheck" { return Some(Action::Recheck); }
    if s == "list" { return Some(Action::List); }
    if s == "base-files" { return Some(Action::BaseFiles); }
    if s == "base-file" { return Some(Action::BaseFile); }
    if s == "compare-files" { return Some(Action::CompareFiles); }
    if s == "compare-file" { return Some(Action::CompareFile); }
    if s == "delegation-files" { return Some(Action::DelegationFiles); }
    if s == "delegation-file" { return Some(Action::DelegationFile); }
    if s == "create" { return Some(Action::Create); }
    if s == "switch" { return Some(Action::Switch); }
    if s == "rename" { return Some(Action::Rename); }
    return None;
}

pub fn method_of(s: &str) -> Option<MergeMethod> {
    if s == "squash" { return Some(MergeMethod::Squash); }
    if s == "merge" { return Some(MergeMethod::Merge); }
    return None;
}

pub fn worktree_status(id: &str) -> bool {
    return id_ok(id);
}

pub fn worktree_prep_view(action: &str, source: &str, id: &str, cwd: &str) -> Option<PrepView> {
    match action_of(action) {
        Some(Action::Settings) => { if path_ok(source) { return Some(PrepView::Source); } }
        Some(Action::Preview) => { if path_ok(source) { return Some(PrepView::Source); } }
        Some(Action::Output) => { if id_ok(id) { return Some(PrepView::Output); } }
        Some(Action::Env) => { if path_ok(cwd) { return Some(PrepView::Env); } }
        _ => {}
    }
    return None;
}

pub fn worktree_prep(action: &str, source: &str, command: &Option<String>, hash: &str, id: &str) -> Option<PrepRead> {
    match action_of(action) {
        Some(Action::SaveCommand) => {
            if path_ok(source) {
                match command {
                    Some(text) => { if command_ok(text) { return Some(PrepRead::SaveCommand); } }
                    None => {}
                }
            }
        }
        Some(Action::Approve) => { if path_ok(source) && sha256_ok(hash) { return Some(PrepRead::Approve); } }
        Some(Action::Rerun) => { if id_ok(id) { return Some(PrepRead::Rerun); } }
        Some(Action::Skip) => { if id_ok(id) { return Some(PrepRead::Rerun); } }
        _ => {}
    }
    return None;
}

pub fn worktree_merge_view(action: &str, id: &str) -> bool {
    match action_of(action) {
        Some(Action::Merge) => { return id_ok(id); }
        Some(Action::Clean) => { return id_ok(id); }
        _ => {}
    }
    return false;
}

pub fn step_kept(step: &Option<String>) -> bool {
    match step {
        Some(text) => { return step_token_ok(text); }
        None => { return false; }
    }
}

pub fn worktree_merge(action: &str, id: &str, method: &str, message: &Option<String>, head: &str, discard: Option<bool>, delete_branch: Option<bool>, step: &Option<String>) -> Option<MergeRead> {
    if !id_ok(id) { return None; }
    match action_of(action) {
        Some(Action::Merge) => {
            match method_of(method) {
                Some(_found) => {
                    match message {
                        Some(text) => { if message_ok(text) && head_ok(head) { return Some(MergeRead::Merge(step_kept(step))); } }
                        None => {}
                    }
                }
                None => {}
            }
        }
        Some(Action::SyncBase) => { return Some(MergeRead::Sync(step_kept(step))); }
        Some(Action::Recheck) => { return Some(MergeRead::Sync(step_kept(step))); }
        Some(Action::Clean) => {
            match discard {
                Some(_discard) => {
                    match delete_branch {
                        Some(_delete) => { return Some(MergeRead::Clean(step_kept(step))); }
                        None => {}
                    }
                }
                None => {}
            }
        }
        _ => {}
    }
    return None;
}

pub fn copy_view(action: &str, id: &str) -> bool {
    match action_of(action) {
        Some(Action::Apply) => { return id_ok(id); }
        Some(Action::Clean) => { return id_ok(id); }
        _ => {}
    }
    return false;
}

pub fn copy_change(action: &str, id: &str, expect: &str, discard: Option<bool>) -> Option<CopyRead> {
    if !id_ok(id) { return None; }
    match action_of(action) {
        Some(Action::Apply) => { if sha256_ok(expect) { return Some(CopyRead::Apply); } }
        Some(Action::Clean) => {
            match discard {
                Some(_discard) => { return Some(CopyRead::Clean); }
                None => {}
            }
        }
        _ => {}
    }
    return None;
}

pub fn turn_ok(turn: &TextField) -> Option<bool> {
    match turn {
        TextField::Absent => { return Some(false); }
        TextField::Text(text) => { if id_ok(text) { return Some(true); } }
        TextField::Other => {}
    }
    return None;
}

pub fn branch_view(action: &str, folder: &str, id: &str, file: &str, session: &str, turn: &TextField, after: &str, delegation: &str, attempt: &str) -> Option<BranchView> {
    match action_of(action) {
        Some(Action::List) => { if path_ok(folder) { return Some(BranchView::List); } }
        Some(Action::BaseFiles) => { if id_ok(id) { return Some(BranchView::BaseFiles); } }
        Some(Action::BaseFile) => { if id_ok(id) && file_path_ok(file) { return Some(BranchView::BaseFile); } }
        Some(Action::CompareFiles) => {
            if id_ok(session) {
                match turn_ok(turn) {
                    Some(keep) => { return Some(BranchView::CompareFiles(keep)); }
                    None => {}
                }
            }
        }
        Some(Action::CompareFile) => { if id_ok(session) && id_ok(after) && file_path_ok(file) { return Some(BranchView::CompareFile); } }
        Some(Action::DelegationFiles) => { if id_ok(session) && id_ok(delegation) && id_ok(attempt) { return Some(BranchView::DelegationFiles); } }
        Some(Action::DelegationFile) => { if id_ok(session) && id_ok(delegation) && id_ok(attempt) && file_path_ok(file) { return Some(BranchView::DelegationFile); } }
        _ => {}
    }
    return None;
}

pub fn from_ok(from_name: &TextField) -> Option<bool> {
    match from_name {
        TextField::Absent => { return Some(false); }
        TextField::Text(text) => { if branch_name_ok(text) { return Some(true); } }
        TextField::Other => {}
    }
    return None;
}

pub fn branch_change(action: &str, folder: &str, name: &Option<String>, from_name: &TextField) -> Option<BranchChange> {
    if !path_ok(folder) { return None; }
    match name {
        Some(text) => { if !branch_name_ok(text) { return None; } }
        None => { return None; }
    }
    match action_of(action) {
        Some(Action::Create) => { return Some(BranchChange::Switch); }
        Some(Action::Switch) => { return Some(BranchChange::Switch); }
        Some(Action::Rename) => {
            match from_ok(from_name) {
                Some(keep) => { return Some(BranchChange::Rename(keep)); }
                None => {}
            }
        }
        _ => {}
    }
    return None;
}
