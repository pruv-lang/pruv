// Byte walks use Rust u8 values and usize indexes.
pub struct Verdict {
    pub code: i64,
    pub keep_step: bool,
    pub keep_turn: bool,
    pub keep_from: bool,
}

pub fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }

pub fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn id_ok(s: &str) -> bool
{
    if s.len() != 36 { return false; }
    let mut i = 0;
    while i < 36
    {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn sha256_ok(s: &str) -> bool
{
    if s.len() != 64 { return false; }
    let mut i = 0;
    while i < 64
    {
        if !lower_hex(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: u8) -> usize
{
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: i64) -> bool
{
    let n = s.len();
    if max >= 0 && n <= max as usize { return true; }
    if max < 0 { return false; }
    let max = max as usize;
    let mut units = 0;
    let mut i = 0;
    while i < n
    {
        let w = width(s.as_bytes()[i]);
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

pub fn no_nul(s: &str) -> bool
{
    let n = s.len();
    let mut i = 0;
    while i < n
    {
        if s.as_bytes()[i] == 0 { return false; }
        i = i + 1;
    }
    return true;
}

pub fn path_max() -> i64 {
    return 8192;
}

pub fn path_ok(s: &str) -> bool {
    return !s.is_empty() && utf16_fits(s, path_max()) && no_nul(s);
}

pub fn file_path_max() -> i64 {
    return 4096;
}

pub fn file_path_ok(s: &str) -> bool {
    return !s.is_empty() && utf16_fits(s, file_path_max());
}

pub fn branch_name_max() -> i64 {
    return 300;
}

pub fn branch_name_ok(s: &str) -> bool {
    return utf16_fits(s, branch_name_max());
}

pub fn command_max() -> i64 {
    return 10000;
}

pub fn command_ok(s: &str) -> bool {
    return utf16_fits(s, command_max()) && no_nul(s);
}

pub fn message_max() -> i64 {
    return 4000;
}

pub fn message_ok(s: &str) -> bool {
    return utf16_fits(s, message_max()) && no_nul(s);
}

pub fn head_min() -> i64 {
    return 40;
}

pub fn head_max() -> i64 {
    return 64;
}

pub fn step_token_len() -> i64 {
    return 36;
}

pub fn hex_byte(c: u8) -> bool {
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn token_byte(c: u8) -> bool {
    return hex_byte(c) || c == 45;
}

pub fn head_ok(s: &str) -> bool {
    let n = s.len();
    if n < head_min() as usize || n > head_max() as usize { return false; }
    let mut i = 0;
    while i < n
    {
        if !hex_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn step_token_ok(s: &str) -> bool {
    let n = s.len();
    if n != step_token_len() as usize { return false; }
    let mut i = 0;
    while i < n
    {
        if !token_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn action_code(s: &str) -> i64 {
    if s == "settings" { return 1; }
    if s == "preview" { return 2; }
    if s == "output" { return 3; }
    if s == "env" { return 4; }
    if s == "save-command" { return 5; }
    if s == "approve" { return 6; }
    if s == "rerun" { return 7; }
    if s == "skip" { return 8; }
    if s == "apply" { return 9; }
    if s == "clean" { return 10; }
    if s == "merge" { return 11; }
    if s == "sync-base" { return 12; }
    if s == "recheck" { return 13; }
    if s == "list" { return 14; }
    if s == "base-files" { return 15; }
    if s == "base-file" { return 16; }
    if s == "compare-files" { return 17; }
    if s == "compare-file" { return 18; }
    if s == "delegation-files" { return 19; }
    if s == "delegation-file" { return 20; }
    if s == "create" { return 21; }
    if s == "switch" { return 22; }
    if s == "rename" { return 23; }
    return 0;
}

pub fn method_code(s: &str) -> i64 {
    if s == "squash" { return 1; }
    if s == "merge" { return 2; }
    return 0;
}

fn verdict(code: i64, keep_step: bool, keep_turn: bool, keep_from: bool) -> Verdict {
    return Verdict { code: code, keep_step: keep_step, keep_turn: keep_turn, keep_from: keep_from };
}

pub fn worktree_status_verdict(id: &str) -> Verdict {
    if id_ok(id) { return verdict(1, false, false, false); }
    return verdict(0, false, false, false);
}

pub fn worktree_prep_view_verdict(action: i64, source: &str, id: &str, cwd: &str) -> Verdict {
    if (action == 1 || action == 2) && path_ok(source) { return verdict(1, false, false, false); }
    if action == 3 && id_ok(id) { return verdict(2, false, false, false); }
    if action == 4 && path_ok(cwd) { return verdict(3, false, false, false); }
    return verdict(0, false, false, false);
}

pub fn worktree_prep_verdict(action: i64, source: &str, command: &str, command_string: bool, hash: &str, id: &str) -> Verdict {
    if action == 5 && path_ok(source) && command_string && command_ok(command) { return verdict(1, false, false, false); }
    if action == 6 && path_ok(source) && sha256_ok(hash) { return verdict(2, false, false, false); }
    if (action == 7 || action == 8) && id_ok(id) { return verdict(3, false, false, false); }
    return verdict(0, false, false, false);
}

pub fn worktree_merge_view_verdict(action: i64, id: &str) -> Verdict {
    if (action == 11 || action == 10) && id_ok(id) { return verdict(1, false, false, false); }
    return verdict(0, false, false, false);
}

pub fn worktree_merge_verdict(action: i64, id: &str, method: i64, message: &str, message_string: bool, head: &str, discard: i64, delete_branch: i64, step: &str) -> Verdict {
    if !(id_ok(id)) { return verdict(0, false, false, false); }
    if action == 11 && (method == 1 || method == 2) && message_string && message_ok(message) && head_ok(head) { return verdict(1, step_token_ok(step), false, false); }
    if action == 12 || action == 13 { return verdict(2, step_token_ok(step), false, false); }
    if action == 10 && discard == 1 && delete_branch == 1 { return verdict(3, step_token_ok(step), false, false); }
    return verdict(0, false, false, false);
}

pub fn copy_view_verdict(action: i64, id: &str) -> Verdict {
    if (action == 9 || action == 10) && id_ok(id) { return verdict(1, false, false, false); }
    return verdict(0, false, false, false);
}

pub fn copy_change_verdict(action: i64, id: &str, expect: &str, discard: i64) -> Verdict {
    if !(id_ok(id)) { return verdict(0, false, false, false); }
    if action == 9 && sha256_ok(expect) { return verdict(1, false, false, false); }
    if action == 10 && discard == 1 { return verdict(2, false, false, false); }
    return verdict(0, false, false, false);
}

pub fn branch_view_verdict(action: i64, folder: &str, id: &str, file: &str, session: &str, turn: &str, turn_type: i64, after: &str, delegation: &str, attempt: &str) -> Verdict {
    if action == 14 && path_ok(folder) { return verdict(1, false, false, false); }
    if action == 15 && id_ok(id) { return verdict(2, false, false, false); }
    if action == 16 && id_ok(id) && file_path_ok(file) { return verdict(3, false, false, false); }
    if action == 17 && id_ok(session) && (turn_type == 0 || (turn_type == 1 && id_ok(turn))) { return verdict(4, false, turn_type == 1, false); }
    if action == 18 && id_ok(session) && id_ok(after) && file_path_ok(file) { return verdict(5, false, false, false); }
    if action == 19 && id_ok(session) && id_ok(delegation) && id_ok(attempt) { return verdict(6, false, false, false); }
    if action == 20 && id_ok(session) && id_ok(delegation) && id_ok(attempt) && file_path_ok(file) { return verdict(7, false, false, false); }
    return verdict(0, false, false, false);
}

pub fn branch_change_verdict(action: i64, folder: &str, name: &str, name_string: bool, from_name: &str, from_type: i64) -> Verdict {
    if !(path_ok(folder) && name_string && branch_name_ok(name)) { return verdict(0, false, false, false); }
    if action == 21 || action == 22 { return verdict(1, false, false, false); }
    if action == 23 && (from_type == 0 || (from_type == 1 && branch_name_ok(from_name))) { return verdict(2, false, false, from_type == 1); }
    return verdict(0, false, false, false);
}

