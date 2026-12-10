// Pure browser input checks with borrowed host fields; the result names the first failing field.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind { Missing, Str, Bool, Int, Array, Object, Other }

pub struct Text { pub kind: Kind, pub text: String }

pub struct Num { pub kind: Kind, pub value: i64 }

pub struct CodeInput { pub source: String, pub text: Text, pub tab_id: Text, pub item_id: Text, pub username: Text, pub origin: Text }

pub struct ProfileFill { pub section: Num, pub on: Kind }

pub struct ProfileInput { pub values: Kind, pub value_kinds: Vec<Kind>, pub values_text: Vec<String>, pub label: Text, pub id: Text, pub rev: Kind }

pub struct ImportInput { pub kind: String, pub browser_id: Text, pub profile_id: Text, pub token: Text, pub passwords: Kind, pub cookies: Kind, pub conflict: String, pub primary: Text }

pub struct HistoryQuery { pub object: Kind, pub viewer: Text, pub query: Text, pub who: Text, pub offset: Num, pub limit: Num, pub id: Text }

pub struct HistoryTarget { pub object: Kind, pub ids: Kind, pub range: String, pub who: String }

pub struct BookmarkAction { pub object: Kind, pub action: String, pub id: Text, pub title: Text, pub url: Text }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StringsError { Shape, Item }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CodeInputError { Source, Text, TabId, ItemId, Username, Origin }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProfileFillError { Section, On }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProfileInputError { Values, Value, Label, Id, Rev }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImportInputError { SourceKind, BrowserId, ProfileId, Token, Passwords, Cookies, Conflict, PrimaryPassword }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HistoryQueryError { Object, Viewer, Query, Who, Offset, Limit, Id }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HistoryTargetError { Object, Ids, IdItem, Range, Who }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BookmarkActionError { Object, Action, Url, Title, Id }

fn fill_fields() -> i64 {
    30
}

fn fill_count() -> usize {
    30
}

fn page_limit() -> i64 {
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

fn is_missing(k: Kind) -> bool {
    match k {
        Kind::Missing => true,
        _ => false,
    }
}

fn is_str(k: Kind) -> bool {
    match k {
        Kind::Str => true,
        _ => false,
    }
}

fn is_bool(k: Kind) -> bool {
    match k {
        Kind::Bool => true,
        _ => false,
    }
}

fn is_int(k: Kind) -> bool {
    match k {
        Kind::Int => true,
        _ => false,
    }
}

fn is_array(k: Kind) -> bool {
    match k {
        Kind::Array => true,
        _ => false,
    }
}

fn is_object(k: Kind) -> bool {
    match k {
        Kind::Object => true,
        _ => false,
    }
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

fn bounded(t: &Text, limit: usize, empty: bool) -> bool {
    is_str(t.kind) && (empty || !t.text.is_empty()) && within(&t.text, limit)
}

fn absent_or(t: &Text, limit: usize, empty: bool) -> bool {
    is_missing(t.kind) || bounded(t, limit, empty)
}

fn fill_item(item: &Num, limit: i64) -> bool {
    is_int(item.kind) && 0 <= item.value && item.value < limit
}

fn nonempty_id(s: &str) -> bool {
    !s.is_empty() && within(s, 200)
}

pub fn strings_code(array: Kind, items: &[Kind]) -> Option<StringsError> {
    if !is_array(array) || items.len() > strings_limit() {
        return Some(StringsError::Shape);
    }
    let mut i: usize = 0;
    while i < items.len() {
        if !is_str(items[i]) {
            return Some(StringsError::Item);
        }
        i += 1;
    }
    None
}

pub fn code_input_code(input: &CodeInput) -> Option<CodeInputError> {
    if !code_source_ok(&input.source) {
        return Some(CodeInputError::Source);
    }
    if !absent_or(&input.text, 4096, true) {
        return Some(CodeInputError::Text);
    }
    if !absent_or(&input.tab_id, 200, true) {
        return Some(CodeInputError::TabId);
    }
    if !absent_or(&input.item_id, 200, true) {
        return Some(CodeInputError::ItemId);
    }
    if !absent_or(&input.username, 256, true) {
        return Some(CodeInputError::Username);
    }
    if !absent_or(&input.origin, 2048, true) {
        return Some(CodeInputError::Origin);
    }
    None
}

pub fn profile_fill_code(fill: &ProfileFill, items: &[Num]) -> Option<ProfileFillError> {
    if !is_int(fill.section.kind) || fill.section.value < 0 || fill.section.value > fill_fields() {
        return Some(ProfileFillError::Section);
    }
    if !is_array(fill.on) || items.len() > fill_count() {
        return Some(ProfileFillError::On);
    }
    let mut i: usize = 0;
    while i < items.len() {
        if !fill_item(&items[i], fill_fields()) {
            return Some(ProfileFillError::On);
        }
        i += 1;
    }
    None
}

pub fn profile_input_code(input: &ProfileInput) -> Option<ProfileInputError> {
    if !is_object(input.values) || input.values_text.len() > profile_keys_limit() {
        return Some(ProfileInputError::Values);
    }
    if input.value_kinds.len() != input.values_text.len() {
        return Some(ProfileInputError::Value);
    }
    let mut i: usize = 0;
    while i < input.values_text.len() {
        if !is_str(input.value_kinds[i]) || !within(&input.values_text[i], 1000) {
            return Some(ProfileInputError::Value);
        }
        i += 1;
    }
    if !bounded(&input.label, 400, true) {
        return Some(ProfileInputError::Label);
    }
    if !absent_or(&input.id, 200, true) {
        return Some(ProfileInputError::Id);
    }
    if !is_missing(input.rev) && !is_int(input.rev) {
        return Some(ProfileInputError::Rev);
    }
    None
}

pub fn import_input_code(input: &ImportInput) -> Option<ImportInputError> {
    let import_browser_choice = import_browser();
    let import_file_choice = import_file();
    if input.kind == import_browser_choice {
        if !bounded(&input.browser_id, 2000, true) {
            return Some(ImportInputError::BrowserId);
        }
        if !bounded(&input.profile_id, 2000, true) {
            return Some(ImportInputError::ProfileId);
        }
    } else {
        if input.kind != import_file_choice {
            return Some(ImportInputError::SourceKind);
        }
        if !bounded(&input.token, 200, true) {
            return Some(ImportInputError::Token);
        }
    }
    if !is_bool(input.passwords) {
        return Some(ImportInputError::Passwords);
    }
    if !is_bool(input.cookies) {
        return Some(ImportInputError::Cookies);
    }
    if !conflict_ok(&input.conflict) {
        return Some(ImportInputError::Conflict);
    }
    if !absent_or(&input.primary, 1024, true) {
        return Some(ImportInputError::PrimaryPassword);
    }
    None
}

pub fn history_query_code(q: &HistoryQuery) -> Option<HistoryQueryError> {
    if !is_object(q.object) {
        return Some(HistoryQueryError::Object);
    }
    if !is_missing(q.viewer.kind) && (!is_str(q.viewer.kind) || !session_id_ok(&q.viewer.text)) {
        return Some(HistoryQueryError::Viewer);
    }
    if !absent_or(&q.query, 4096, true) {
        return Some(HistoryQueryError::Query);
    }
    if !is_missing(q.who.kind) && !who_ok(&q.who.text) {
        return Some(HistoryQueryError::Who);
    }
    if !is_missing(q.offset.kind) && (!is_int(q.offset.kind) || q.offset.value < 0) {
        return Some(HistoryQueryError::Offset);
    }
    if !is_missing(q.limit.kind) && (!is_int(q.limit.kind) || q.limit.value < 0 || q.limit.value > page_limit()) {
        return Some(HistoryQueryError::Limit);
    }
    if !absent_or(&q.id, 200, true) {
        return Some(HistoryQueryError::Id);
    }
    None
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

pub fn history_target_code(target: &HistoryTarget, ids: &[String]) -> Option<HistoryTargetError> {
    if !is_object(target.object) {
        return Some(HistoryTargetError::Object);
    }
    if !is_missing(target.ids) {
        if !is_array(target.ids) || ids.len() > row_limit() {
            return Some(HistoryTargetError::Ids);
        }
        if !history_ids_ok(ids) {
            return Some(HistoryTargetError::IdItem);
        }
        return None;
    }
    if !range_ok(&target.range) {
        return Some(HistoryTargetError::Range);
    }
    if !who_ok(&target.who) {
        return Some(HistoryTargetError::Who);
    }
    None
}

pub fn bookmark_action_code(b: &BookmarkAction) -> Option<BookmarkActionError> {
    let action_add_choice = action_add();
    let action_update_choice = action_update();
    let action_remove_choice = action_remove();
    if !is_object(b.object) {
        return Some(BookmarkActionError::Object);
    }
    if b.action == action_add_choice {
        if !bounded(&b.url, bookmark_url_limit(), false) {
            return Some(BookmarkActionError::Url);
        }
        if !bounded(&b.title, bookmark_title_limit(), true) {
            return Some(BookmarkActionError::Title);
        }
        return None;
    }
    if b.action != action_update_choice && b.action != action_remove_choice {
        return Some(BookmarkActionError::Action);
    }
    if !bounded(&b.id, 200, false) {
        return Some(BookmarkActionError::Id);
    }
    if b.action == action_update_choice {
        if !absent_or(&b.title, bookmark_title_limit(), true) {
            return Some(BookmarkActionError::Title);
        }
        if !absent_or(&b.url, bookmark_url_limit(), false) {
            return Some(BookmarkActionError::Url);
        }
    }
    None
}
