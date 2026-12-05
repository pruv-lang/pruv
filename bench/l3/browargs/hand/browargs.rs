// Pure browser input checks with borrowed host fields and first-error codes.

fn fill_fields() -> i64 {
    30
}

fn page_limit() -> usize {
    100
}

fn row_limit() -> usize {
    10000
}

fn bookmark_url_limit() -> usize {
    8192
}

fn bookmark_title_limit() -> usize {
    300
}

fn strings_limit() -> usize {
    500
}

fn profile_keys_limit() -> usize {
    32
}

fn code_text() -> &'static str {
    "text"
}

fn code_tab() -> &'static str {
    "tab"
}

fn code_file() -> &'static str {
    "file"
}

fn import_browser() -> &'static str {
    "browser"
}

fn import_file() -> &'static str {
    "file"
}

fn conflict_skip() -> &'static str {
    "skip"
}

fn conflict_overwrite() -> &'static str {
    "overwrite"
}

fn who_all() -> &'static str {
    "all"
}

fn who_user() -> &'static str {
    "user"
}

fn who_agent() -> &'static str {
    "agent"
}

fn range_hour() -> &'static str {
    "hour"
}

fn range_day() -> &'static str {
    "day"
}

fn range_week() -> &'static str {
    "week"
}

fn range_month() -> &'static str {
    "month"
}

fn action_add() -> &'static str {
    "add"
}

fn action_update() -> &'static str {
    "update"
}

fn action_remove() -> &'static str {
    "remove"
}

fn code_source_ok(s: &str) -> bool {
    let code_text_choice = code_text();
    let code_tab_choice = code_tab();
    let code_file_choice = code_file();
    s == code_text_choice || s == code_tab_choice || s == code_file_choice
}

fn conflict_ok(s: &str) -> bool {
    let conflict_skip_choice = conflict_skip();
    let conflict_overwrite_choice = conflict_overwrite();
    s == conflict_skip_choice || s == conflict_overwrite_choice
}

fn who_ok(s: &str) -> bool {
    let who_all_choice = who_all();
    let who_user_choice = who_user();
    let who_agent_choice = who_agent();
    s == who_all_choice || s == who_user_choice || s == who_agent_choice
}

fn range_ok(s: &str) -> bool {
    let range_hour_choice = range_hour();
    let range_day_choice = range_day();
    let range_week_choice = range_week();
    let range_month_choice = range_month();
    let who_all_choice = who_all();
    s == range_hour_choice || s == range_day_choice || s == range_week_choice || s == range_month_choice || s == who_all_choice
}

fn is_hex(b: u8) -> bool {
    (48 <= b && b <= 57) || (65 <= b && b <= 70) || (97 <= b && b <= 102)
}

pub fn uuid_byte(b: u8, i: usize) -> bool {
    let dash = i == 8 || i == 13 || i == 18 || i == 23;
    (dash && b == 45) || (!dash && is_hex(b))
}

pub fn session_id_ok(s: &str) -> bool {
    if s.len() != 36 {
        return false;
    }
    let mut i: usize = 0;
    while i < s.len() {
        if !uuid_byte(s.as_bytes()[i], i) {
            return false;
        }
        i += 1;
    }
    true
}

fn unit_width(b: u8) -> usize {
    if b < 128 || b >= 192 {
        if b >= 240 {
            return 2;
        }
        return 1;
    }
    0
}

fn within(s: &str, limit: usize) -> bool {
    if s.len() <= limit {
        return true;
    }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < s.len() {
        units += unit_width(s.as_bytes()[i]);
        i += 1;
    }
    units <= limit
}

fn bounded(tag: i64, s: &str, limit: usize, empty: bool) -> bool {
    tag == 1 && (empty || !s.is_empty()) && within(s, limit)
}

fn fill_item(item: i64, limit: i64) -> bool {
    0 <= item && item < limit
}

fn nonempty_id(s: &str) -> bool {
    !s.is_empty() && within(s, 200)
}

pub fn strings_code(array_tag: i64, tags: &[i64]) -> i64 {
    if array_tag != 4 || tags.len() > strings_limit() {
        return 1;
    }
    let mut i: usize = 0;
    while i < tags.len() {
        if tags[i] != 1 {
            return 2;
        }
        i += 1;
    }
    0
}

pub fn code_input_code(
    source: &str,
    text_tag: i64,
    text: &str,
    tab_id_tag: i64,
    tab_id: &str,
    item_id_tag: i64,
    item_id: &str,
    username_tag: i64,
    username: &str,
    origin_tag: i64,
    origin: &str,
) -> i64 {
    if !code_source_ok(source) {
        return 1;
    }
    if text_tag != 0 && !bounded(text_tag, text, 4096, true) {
        return 2;
    }
    if tab_id_tag != 0 && !bounded(tab_id_tag, tab_id, 200, true) {
        return 3;
    }
    if item_id_tag != 0 && !bounded(item_id_tag, item_id, 200, true) {
        return 4;
    }
    if username_tag != 0 && !bounded(username_tag, username, 256, true) {
        return 5;
    }
    if origin_tag != 0 && !bounded(origin_tag, origin, 2048, true) {
        return 6;
    }
    0
}

pub fn profile_fill_code(section_tag: i64, section: i64, on_tag: i64, on: &[i64]) -> i64 {
    if section_tag != 3 || section < 0 || section > fill_fields() {
        return 1;
    }
    if on_tag != 4 || on.len() > fill_fields() as usize {
        return 2;
    }
    let mut i: usize = 0;
    while i < on.len() {
        if !fill_item(on[i], fill_fields()) {
            return 2;
        }
        i += 1;
    }
    0
}

pub fn profile_input_code(
    values_tag: i64,
    tags: &[i64],
    values: &[String],
    label_tag: i64,
    label: &str,
    id_tag: i64,
    id: &str,
    rev_tag: i64,
) -> i64 {
    if values_tag != 5 || values.len() > profile_keys_limit() {
        return 1;
    }
    if tags.len() != values.len() {
        return 2;
    }
    let mut i: usize = 0;
    while i < values.len() {
        if !bounded(tags[i], &values[i], 1000, true) {
            return 2;
        }
        i += 1;
    }
    if !bounded(label_tag, label, 400, true) {
        return 3;
    }
    if id_tag != 0 && !bounded(id_tag, id, 200, true) {
        return 4;
    }
    if rev_tag != 0 && rev_tag != 3 {
        return 5;
    }
    0
}

pub fn import_input_code(
    kind: &str,
    browser_id_tag: i64,
    browser_id: &str,
    profile_id_tag: i64,
    profile_id: &str,
    token_tag: i64,
    token: &str,
    passwords: i64,
    cookies: i64,
    conflict: &str,
    primary_tag: i64,
    primary: &str,
) -> i64 {
    let import_browser_choice = import_browser();
    let import_file_choice = import_file();
    if kind == import_browser_choice {
        if !bounded(browser_id_tag, browser_id, 2000, true) {
            return 2;
        }
        if !bounded(profile_id_tag, profile_id, 2000, true) {
            return 3;
        }
    } else {
        if kind != import_file_choice {
            return 1;
        }
        if !bounded(token_tag, token, 200, true) {
            return 4;
        }
    }
    if passwords != 2 {
        return 5;
    }
    if cookies != 2 {
        return 6;
    }
    if !conflict_ok(conflict) {
        return 7;
    }
    if primary_tag != 0 && !bounded(primary_tag, primary, 1024, true) {
        return 8;
    }
    0
}

pub fn history_query_code(
    object_tag: i64,
    viewer_tag: i64,
    viewer: &str,
    query_tag: i64,
    query: &str,
    who_tag: i64,
    who: &str,
    offset_tag: i64,
    offset: i64,
    limit_tag: i64,
    limit: i64,
    id_tag: i64,
    id: &str,
) -> i64 {
    if object_tag != 5 {
        return 1;
    }
    if viewer_tag != 0 && (viewer_tag != 1 || !session_id_ok(viewer)) {
        return 2;
    }
    if query_tag != 0 && !bounded(query_tag, query, 4096, true) {
        return 3;
    }
    if who_tag != 0 && !who_ok(who) {
        return 4;
    }
    if offset_tag != 0 && (offset_tag != 3 || offset < 0) {
        return 5;
    }
    if limit_tag != 0 && (limit_tag != 3 || limit < 0 || limit > page_limit() as i64) {
        return 6;
    }
    if id_tag != 0 && !bounded(id_tag, id, 200, true) {
        return 7;
    }
    0
}

pub fn history_ids_ok(ids: &[String]) -> bool {
    if ids.len() > row_limit() {
        return false;
    }
    let mut i: usize = 0;
    while i < ids.len() {
        if !nonempty_id(&ids[i]) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn history_target_code(object_tag: i64, ids_tag: i64, ids: &[String], range: &str, who: &str) -> i64 {
    if object_tag != 5 {
        return 1;
    }
    if ids_tag != 0 {
        if ids_tag != 4 || ids.len() > row_limit() {
            return 2;
        }
        if !history_ids_ok(ids) {
            return 3;
        }
        return 0;
    }
    if !range_ok(range) {
        return 4;
    }
    if !who_ok(who) {
        return 5;
    }
    0
}

pub fn bookmark_action_code(
    object_tag: i64,
    action: &str,
    id_tag: i64,
    id: &str,
    title_tag: i64,
    title: &str,
    url_tag: i64,
    url: &str,
) -> i64 {
    let action_add_choice = action_add();
    let action_update_choice = action_update();
    let action_remove_choice = action_remove();
    if object_tag != 5 {
        return 1;
    }
    if action == action_add_choice {
        if !bounded(url_tag, url, bookmark_url_limit(), false) {
            return 3;
        }
        if !bounded(title_tag, title, bookmark_title_limit(), true) {
            return 4;
        }
        return 0;
    }
    if action != action_update_choice && action != action_remove_choice {
        return 2;
    }
    if !bounded(id_tag, id, 200, false) {
        return 5;
    }
    if action == action_update_choice {
        if title_tag != 0 && !bounded(title_tag, title, bookmark_title_limit(), true) {
            return 4;
        }
        if url_tag != 0 && !bounded(url_tag, url, bookmark_url_limit(), false) {
            return 3;
        }
    }
    0
}
