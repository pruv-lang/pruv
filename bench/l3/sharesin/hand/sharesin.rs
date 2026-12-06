fn str_len(s: &str) -> i64 { s.len() as i64 }
fn byte(s: &str, i: usize) -> u8 { s.as_bytes()[i] }

fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }
fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }
fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}
fn id_ok(s: &str) -> bool {
    if str_len(s) != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

fn utf16_fits(s: &str, max: i64) -> bool {
    let n: i64 = str_len(s);
    if n <= max { return true; }
    if max < 0 { return false; }
    let mut units: i64 = 0;
    let mut i: usize = 0;
    while i < n as usize {
        let w: i64 = width(byte(s, i));
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

pub fn turn_max() -> i64
{
    return 100;
}

pub fn files_max() -> i64
{
    return 20;
}

pub fn pane_max() -> i64
{
    return 64;
}

pub fn choice_max() -> i64
{
    return 500000;
}

pub fn path_max() -> i64
{
    return 8192;
}

fn ascii_ok(s: &str, low: i64, high: i64, audit: bool) -> bool
{
    let n: i64 = s.len() as i64;
    if n < low || n > high { return false; }
    let mut i: usize = 0;
    while i < s.len() {
        let c: u8 = byte(s, i);
        if !(digit(c) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) ||
            c == 45 || c == 95 || (audit && (c == 46 || c == 58))) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn audit_id_ok(s: &str) -> bool
{
    return ascii_ok(s, 1, 120, true);
}

fn text_ok(s: &str, min: i64, max: i64) -> bool
{
    return s.len() as i64 >= min && utf16_fits(s, max);
}

fn text_list_code(count: i64, items: &[String], min: i64, max: i64, mode: i64) -> i64
{
    if count < 0 { return 1; }
    let mut i: usize = 0;
    while i < items.len() {
        if mode == 0 && !id_ok(&items[i]) { return 2; }
        if mode == 1 && !ascii_ok(&items[i], 1, 200, false) { return 2; }
        if mode == 2 && !text_ok(&items[i], 1, 200) { return 2; }
        if mode == 3 && !text_ok(&items[i], 1, 1024) { return 2; }
        if mode == 4 && !text_ok(&items[i], 1, 8192) { return 2; }
        i = i + 1;
    }
    if count < min || count > max { return 3; }
    return 0;
}

pub fn share_preview(object: bool, session: &str, turn_count: i64, turns: &[String], file_count: i64, file_turns: &[String], paths: &[String], objects: &[i64], now: &[i64]) -> i64
{
    if !object { return 1; }
    if !id_ok(session) { return 2; }
    if turn_count < 0 || turn_count > turn_max() { return 3; }
    if text_list_code(turn_count, turns, 0, turn_max(), 0) != 0 { return 4; }
    if file_count < 0 || file_count > files_max() { return 5; }
    let n: i64 = file_turns.len() as i64;
    if paths.len() as i64 != n || objects.len() as i64 != n || now.len() as i64 != n { return 6; }
    let mut i: usize = 0;
    while i < file_turns.len() {
        if objects[i] != 1 { return 6; }
        if !id_ok(&file_turns[i]) { return 7; }
        if !text_ok(&paths[i], 1, 4096) { return 8; }
        if now[i] != 1 { return 9; }
        i = i + 1;
    }
    return 0;
}

pub fn share_create(object: bool, draft: &str, days: i64, mask: bool, confirm: bool) -> i64
{
    if !object { return 1; }
    if !ascii_ok(draft, 8, 64, false) { return 2; }
    if days != 1 && days != 7 && days != 30 { return 3; }
    if !mask { return 4; }
    if !confirm { return 5; }
    return 0;
}

pub fn share_list(object: bool, present: bool, session: &str) -> i64
{
    if !object { return 1; }
    if present && !id_ok(session) { return 2; }
    return 0;
}

pub fn share_revoke(object: bool, id: &str) -> i64
{
    if !object { return 1; }
    if !ascii_ok(id, 22, 22, false) { return 2; }
    return 0;
}

pub fn pane_sets_read() -> i64
{
    return 0;
}

pub fn pane_copy(object: bool, base: i64, depth: bool) -> i64
{
    if !object { return 1; }
    if base != 1 && base != 2 { return 2; }
    if !depth { return 3; }
    return 0;
}

fn pane_records_code(count: i64, ids: &[String], objects: &[i64], names: &[i64], layouts: &[i64], autos: &[i64], copies: &[i64], bases: &[i64], depths: &[i64]) -> i64
{
    if count < 0 { return 1; }
    let n: i64 = ids.len() as i64;
    if objects.len() as i64 != n || names.len() as i64 != n || layouts.len() as i64 != n || autos.len() as i64 != n ||
        copies.len() as i64 != n || bases.len() as i64 != n || depths.len() as i64 != n { return 2; }
    let mut i: usize = 0;
    while i < ids.len() {
        if objects[i] != 1 { return 2; }
        if !text_ok(&ids[i], 1, 200) { return 3; }
        if names[i] != 1 { return 4; }
        if layouts[i] != 1 { return 5; }
        if autos[i] != 1 { return 6; }
        if copies[i] != 0 {
            let copy: i64 = pane_copy(copies[i] == 1, bases[i], depths[i] == 1);
            if copy == 1 { return 7; }
            if copy == 2 { return 8; }
            if copy == 3 { return 9; }
        }
        i = i + 1;
    }
    if count > pane_max() { return 10; }
    return 0;
}

pub fn pane_sets_import(object: bool, count: i64, ids: &[String], objects: &[i64], names: &[i64], layouts: &[i64], autos: &[i64], copies: &[i64], bases: &[i64], depths: &[i64]) -> i64
{
    if !object { return 1; }
    let records: i64 = pane_records_code(count, ids, objects, names, layouts, autos, copies, bases, depths);
    if records != 0 { return records + 1; }
    return 0;
}

pub fn pane_sets_save(object: bool, count: i64, ids: &[String], objects: &[i64], names: &[i64], layouts: &[i64], autos: &[i64], copies: &[i64], bases: &[i64], depths: &[i64], removed_count: i64, removed: &[String], order_count: i64, order: &[String], revision: bool) -> i64
{
    if !object { return 1; }
    if count != -1 {
        let records: i64 = pane_records_code(count, ids, objects, names, layouts, autos, copies, bases, depths);
        if records != 0 { return records + 1; }
    }
    if removed_count != -1 {
        let removed_code: i64 = text_list_code(removed_count, removed, 0, pane_max(), 2);
        if removed_code != 0 { return removed_code + 11; }
    }
    if order_count != -1 {
        let order_code: i64 = text_list_code(order_count, order, 0, pane_max(), 2);
        if order_code != 0 { return order_code + 14; }
    }
    if !revision { return 18; }
    return 0;
}

pub fn transfer_export(object: bool, selection: i64, all: bool, count: i64, items: &[String], primary: &str, git: bool, export_present: bool, export_id: &str, children: bool) -> i64
{
    if !object { return 1; }
    if selection == 1 {
        if !all && text_list_code(count, items, 0, 10000, 1) != 0 { return 3; }
        return 0;
    }
    if selection == 2 {
        if !ascii_ok(primary, 1, 200, false) { return 4; }
        if count != -1 && text_list_code(count, items, 0, 10000, 1) != 0 { return 5; }
        return 0;
    }
    if selection == 3 {
        if !text_ok(primary, 1, path_max()) { return 6; }
        if count != -1 && text_list_code(count, items, 0, 10000, 3) != 0 { return 7; }
        if !git { return 8; }
        if export_present && !ascii_ok(export_id, 1, 200, false) { return 9; }
        return 0;
    }
    if selection == 4 {
        if text_list_code(count, items, 1, 10000, 1) != 0 { return 10; }
        if !children { return 11; }
        return 0;
    }
    if selection == 5 {
        if text_list_code(count, items, 1, 64, 4) != 0 { return 12; }
        return 0;
    }
    if selection == 6 {
        if text_list_code(count, items, 1, 32, 1) != 0 { return 13; }
        return 0;
    }
    if selection == 7 {
        if text_list_code(count, items, 1, 9, 1) != 0 { return 14; }
        return 0;
    }
    return 2;
}

pub fn transfer_inspect(object: bool, package: &str, target_present: bool, target: &str) -> i64
{
    if !object { return 1; }
    if !ascii_ok(package, 1, 200, false) { return 2; }
    if target_present && !text_ok(target, 1, path_max()) { return 3; }
    return 0;
}

pub fn transfer_discard(object: bool, package: &str, side: i64) -> i64
{
    if !object { return 1; }
    if !ascii_ok(package, 1, 200, false) { return 2; }
    if side != 1 && side != 2 { return 3; }
    return 0;
}

pub fn transfer_export_cancel(object: bool, id: &str) -> i64
{
    if !object { return 1; }
    if !ascii_ok(id, 1, 200, false) { return 2; }
    return 0;
}

pub fn transfer_undo(object: bool, id: &str) -> i64
{
    if !object { return 1; }
    if !ascii_ok(id, 1, 200, false) { return 2; }
    return 0;
}

pub fn transfer_skill_candidates(object: bool, query_type: i64, query: &str) -> i64
{
    if !object { return 1; }
    if query_type != 0 && (query_type != 1 || !utf16_fits(query, path_max())) { return 2; }
    return 0;
}

pub fn choices_code(count: i64, keys: &[String], objects: &[i64], types: &[i64], picks: &[i64]) -> i64
{
    if count < 0 { return 1; }
    let n: i64 = keys.len() as i64;
    if objects.len() as i64 != n || types.len() as i64 != n || picks.len() as i64 != n { return 2; }
    let mut i: usize = 0;
    while i < keys.len() {
        if objects[i] != 1 { return 2; }
        if types[i] != 1 || !utf16_fits(&keys[i], 500) { return 3; }
        if picks[i] < 1 || picks[i] > 5 { return 4; }
        i = i + 1;
    }
    if count > choice_max() { return 5; }
    return 0;
}

pub fn transfer_apply(object: bool, package: &str, count: i64, keys: &[String], objects: &[i64], types: &[i64], picks: &[i64], confirmed: bool, board_present: bool, board: &str, project_present: bool, project: &str, target_present: bool, target: &str) -> i64
{
    if !object { return 1; }
    if !ascii_ok(package, 1, 200, false) { return 2; }
    let choices: i64 = choices_code(count, keys, objects, types, picks);
    if choices != 0 { return choices + 2; }
    if !confirmed { return 8; }
    if board_present && !ascii_ok(board, 1, 200, false) { return 9; }
    if project_present && !ascii_ok(project, 1, 200, false) { return 10; }
    if target_present && !text_ok(target, 1, path_max()) { return 11; }
    return 0;
}
