fn is_hex(byte: u8) -> bool
{
    return (48 <= byte && byte <= 57) || (65 <= byte && byte <= 70) || (97 <= byte && byte <= 102);
}

pub fn id_ok(text: &str) -> bool
{
    let bytes: &[u8] = text.as_bytes();
    if bytes.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36
    {
        let byte: u8 = bytes[i];
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if byte != 45 { return false; }
        } else if !is_hex(byte) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

fn units(byte: u8) -> usize
{
    if byte >= 240 { return 2; }
    if byte >= 128 && byte < 192 { return 0; }
    return 1;
}

fn path_units(text: &str) -> i64
{
    let bytes: &[u8] = text.as_bytes();
    let mut i: usize = 0;
    let mut count: usize = 0;
    while i < bytes.len()
    {
        let byte: u8 = bytes[i];
        if byte == 0 { return -1; }
        count = count + units(byte);
        i = i + 1;
    }
    return count as i64;
}

pub fn path_ok(text: &str, absolute: bool) -> bool
{
    if !absolute { return false; }
    let count: i64 = path_units(text);
    return count >= 0 && count <= 32768;
}

pub fn pool_find(pool: &str, id: &str) -> i64
{
    let bytes: &[u8] = pool.as_bytes();
    let needle: &[u8] = id.as_bytes();
    let size: usize = bytes.len();
    let width: usize = needle.len();
    if size == 0 { return -1; }
    let mut i: usize = 0;
    let mut start: usize = 0;
    let mut line: usize = 0;
    let mut equal: bool = true;
    while i < size
    {
        let byte: u8 = bytes[i];
        if byte == 10 {
            if equal && i - start == width { return line as i64; }
            start = i + 1;
            line = line + 1;
            equal = true;
        } else if equal {
            let offset: usize = i - start;
            if offset >= width || byte != needle[offset] { equal = false; }
        }
        i = i + 1;
    }
    if equal && size - start == width && start < size { return line as i64; }
    return -1;
}

pub fn target_head(obj: bool, transfer_ok: bool, has_wp: bool, wp_ok: bool,
    has_workspace: bool, sid_ok: bool, tid_state: i64, session_found: bool) -> i64
{
    if !obj { return 1; }
    if transfer_ok { return 2; }
    if has_wp && !wp_ok { return 3; }
    if has_wp && !has_workspace { return 4; }
    if has_wp { return 5; }
    if !sid_ok || tid_state == 2 { return 6; }
    if session_found { return 20; }
    return 21;
}

pub fn target_orphan(kept_found: bool, tid_state: i64, has_att: bool, att_ok: bool, file_found: bool) -> i64
{
    if !kept_found || tid_state != 0 || !has_att { return 7; }
    if !att_ok { return 8; }
    if !file_found { return 9; }
    return 10;
}

pub fn target_session(tid_state: i64, turn_found: bool, has_rp: bool, has_deleg: bool, has_att: bool, att_ok: bool, pool_found: bool, foreign: bool,
    has_gen: bool, gen_found: bool, root_ok: bool, has_img: bool, view_or_copy: bool, reply_exists: bool, result_found: bool) -> i64
{
    if tid_state != 0 && !turn_found && !(has_rp && has_deleg) { return 11; }
    if has_att && !att_ok { return 8; }
    if has_att && !pool_found { return 12; }
    if has_att { return 13; }
    if foreign { return 14; }
    if has_gen && (!turn_found || !gen_found) { return 15; }
    if has_gen && !root_ok { return 16; }
    if has_gen { return 17; }
    if has_img && !view_or_copy { return 18; }
    if has_img && !turn_found { return 11; }
    if has_img { return 19; }
    if has_rp && !view_or_copy { return 24; }
    if has_rp && !turn_found && !has_deleg { return 11; }
    if has_rp && !reply_exists { return 25; }
    if has_rp { return 26; }
    if !turn_found || !result_found { return 27; }
    return 28;
}
