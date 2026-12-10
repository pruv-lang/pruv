// Byte predicates follow bench/l3/viewinput.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action { Pause, Resume, Run, Delete, Seen }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Chats { Absent, Delete, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScheduleArg { NotObject, Invalid, Valid }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextField { EventKey, Command, Session, Prefix, ShotName, NeedName, WaitValue, Label, ExportedAt }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field { Absent, Null, Value, Wrong }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kept { Omitted, Null, Value }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Offset { Absent, NotInteger, Negative, NonNegative }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TaskKind { ActionGet, ActionSet, StateGet, StateDetailGet, DryRun, DryRunGet, RunRetry, Resume, HandoffShow, ShotGet, WaitAnswer, Export, Import, WebhookInfo }

pub fn digit(c: u8) -> bool { c >= 48 && c <= 57 }
pub fn lower_hex(c: u8) -> bool { digit(c) || (c >= 97 && c <= 102) }
pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    lower_hex(c) || (c >= 65 && c <= 70)
}

pub fn id_ok(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 { return false; }
    let mut i = 0;
    while i < 36 {
        if !id_byte(i, bytes[i]) { return false; }
        i += 1;
    }
    true
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    1
}

pub fn utf16_fits(s: &str, max: usize) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() <= max { return true; }
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let w = width(bytes[i]);
        if w > max - units { return false; }
        units += w;
        i += 1;
    }
    true
}

pub fn ref_byte(i: usize, c: u8) -> bool {
    lower_hex(c) || (c >= 65 && c <= 70) || (i > 0 && c == 45)
}

pub fn schedule_ref_ok(s: &str) -> bool {
    // Every full identifier also matches the second arm of the Lair union.
    let bytes = s.as_bytes();
    let n = bytes.len();
    if n < 8 || n > 36 { return false; }
    let mut i = 0;
    while i < n {
        if !ref_byte(i, bytes[i]) { return false; }
        i += 1;
    }
    true
}

pub fn action_of(s: &str) -> Option<Action> {
    if s == "pause" { return Some(Action::Pause); }
    if s == "resume" { return Some(Action::Resume); }
    if s == "run" { return Some(Action::Run); }
    if s == "delete" { return Some(Action::Delete); }
    if s == "seen" { return Some(Action::Seen); }
    None
}

// schedules.ts text limits.
pub fn text_max(field: TextField) -> usize {
    match field {
        TextField::EventKey => 300,
        TextField::Command => 2200,
        TextField::Session => 200,
        TextField::Prefix => 4200,
        TextField::ShotName => 100,
        TextField::NeedName => 64,
        TextField::WaitValue => 4000,
        TextField::Label => 200,
        TextField::ExportedAt => 64,
    }
}

pub fn text_ok(field: TextField, s: &str, nonempty: bool) -> bool {
    (!nonempty || !s.is_empty()) && utf16_fits(s, text_max(field))
}

// State of a request field: absent, null, the expected type, or another type.
pub fn optional_ok(state: Field, valid: bool) -> bool { state == Field::Absent || (state == Field::Value && valid) }
pub fn nullable_ok(state: Field, valid: bool) -> bool { state == Field::Null || (state == Field::Value && valid) }
pub fn keep(state: Field) -> bool { state != Field::Absent }

pub fn offset_ok(offset: Offset) -> bool { offset == Offset::Absent || offset == Offset::NonNegative }

pub fn schedule_save_verdict(request: bool, id: bool, editing: bool, form: bool, command: bool,
                             schedule: ScheduleArg) -> bool {
    if !(request && id && form && command) { return false; }
    if editing { return schedule != ScheduleArg::NotObject; }
    schedule == ScheduleArg::Valid
}
pub fn schedule_link_verdict(id: bool, chat: bool) -> bool { id && chat }
pub fn schedule_precheck_verdict(id: bool) -> bool { id }
pub fn schedule_log_verdict(id: bool, offset: bool) -> bool { id && offset }
pub fn schedule_action_verdict(id: bool, action: Option<Action>, request: bool, event: bool, chats: Chats) -> bool {
    if !(id && request && event) { return false; }
    match action {
        None => false,
        Some(a) => match chats {
            Chats::Absent => true,
            Chats::Delete => a == Action::Delete,
            Chats::Other => false,
        },
    }
}
pub fn schedule_list_verdict() -> bool { true }
pub fn schedule_finish_verdict(id: bool, note: bool) -> bool { id && note }

pub fn deliver_verdict(object: bool, session: bool, prefix: bool) -> bool { object && session && prefix }
pub fn chain_verdict(object: bool, depth: bool, root: bool, hour: bool) -> bool {
    object && depth && root && hour
}
pub fn settings_verdict(object: bool, command: bool, idle: bool, retry: bool, delay: bool,
                        daily: bool, deliver: bool, chain: bool) -> bool {
    object && command && idle && retry && delay && daily && deliver && chain
}
pub fn settings_keep(state: Field) -> Kept {
    match state {
        Field::Null => Kept::Null,
        Field::Value => Kept::Value,
        Field::Absent => Kept::Omitted,
        Field::Wrong => Kept::Omitted,
    }
}
pub fn dry_run_get_verdict(id: bool, run: bool) -> bool { id && run }
pub fn shot_get_verdict(id: bool, name: bool) -> bool { id && name }
pub fn retry_verdict(id: bool, event: bool) -> bool { id && event }
pub fn wait_field_verdict(key: bool, value: bool) -> bool { key && value }
pub fn wait_answer_verdict(id: bool, event: bool, record: bool, count: usize, entries: bool) -> bool {
    id && event && record && count <= 20 && entries
}

pub fn transfer_count(count: usize) -> bool { count >= 1 && count <= 100 }
pub struct IdRows {
    ids: Vec<String>,
}

pub fn id_rows_new(ids: Vec<String>) -> IdRows {
    IdRows { ids }
}

pub fn export_verdict(array: bool, strings: bool, rows: &IdRows) -> bool {
    let ids = &rows.ids;
    let n = ids.len();
    if !array || !strings || !transfer_count(n) { return false; }
    let mut i = 0;
    while i < n {
        if !id_ok(&ids[i]) { return false; }
        i += 1;
    }
    true
}

pub fn need_verdict(object: bool, name: bool, label: bool) -> bool { object && name && label }
pub fn needs_verdict(array: bool, count: usize, entries: bool) -> bool {
    array && count <= 20 && entries
}
pub fn export_deliver_verdict(object: bool, prefix: bool) -> bool { object && prefix }
pub fn export_action_verdict(object: bool, command: bool, idle: bool, retry: bool, delay: bool,
                             daily: bool, deliver: bool, chain: bool) -> bool {
    object && command && idle && retry && delay && daily && deliver && chain
}
pub fn export_item_verdict(object: bool, reference: bool, name: bool, definition: bool,
                           action: bool, needs: bool) -> bool {
    object && reference && name && definition && action && needs
}
pub fn bundle_header_verdict(object: bool, format: &str, version: Option<i64>, exported_at: bool) -> bool {
    if !(object && format == "lair-task-export") { return false; }
    match version {
        Some(v) => v == 1 && exported_at,
        None => false,
    }
}
pub fn import_verdict(header: bool, array: bool, count: usize, entries: bool) -> bool {
    header && array && transfer_count(count) && entries
}
// The one-based task number of the first issue; None when the issue is not inside a task.
pub fn import_item_index(tasks: bool, index: Option<usize>) -> Option<usize> {
    match index {
        Some(i) => {
            if tasks && i < 4294967295 { return Some(i + 1); }
            None
        }
        None => None,
    }
}

// Task readers in the order of SCHEDULES_INPUTS; None is an unknown kind.
pub fn task_verdict(kind: Option<TaskKind>, id: bool, details: bool) -> bool {
    match kind {
        None => false,
        Some(k) => match k {
            TaskKind::ActionGet => id,
            TaskKind::ActionSet => id && details,
            TaskKind::StateGet => id,
            TaskKind::StateDetailGet => id,
            TaskKind::DryRun => id,
            TaskKind::DryRunGet => id && details,
            TaskKind::RunRetry => id && details,
            TaskKind::Resume => id,
            TaskKind::HandoffShow => id,
            TaskKind::ShotGet => id && details,
            TaskKind::WaitAnswer => id && details,
            TaskKind::Export => details,
            TaskKind::Import => details,
            TaskKind::WebhookInfo => id,
        },
    }
}
