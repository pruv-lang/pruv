// Hand Rust for the readers of seven small Lair input files at Lair dc75b4738. root.pruv follows it function by
// function. ID and UTF-16 checks mirror bench/l3/viewinput; bytes are u8 and lengths / positions usize.

#[derive(Clone, Copy)]
pub enum ParentKind { SetParent, DetachParent, Children, ReportToParent, LocalHandoffDraft }
#[derive(Clone, Copy)]
pub enum AllowKind { List, Remove }
#[derive(Clone, Copy)]
pub enum ClipKind { ClipRemove, SceneSet }
#[derive(Clone, Copy)]
pub enum SettingsKind { Read, Write }
pub enum ParentFail { Kind, Object, SessionId, ParentSessionId, TurnId }
pub enum AllowFail { Kind, Object, SessionId, Offset, AllowId }
pub enum ClipFail { Kind, Object, SessionId, ClipId, AttachmentId, Included }
pub enum CliFail { Object, NotNumber, NotInteger, BelowMin, AboveMax }
pub enum SettingsFail { Kind, Object, Changes, Entry, KeyType, KeyLength, Value, ListLength, Confirmed }
pub enum BudgetFail { Object, SessionId, BudgetId, Choice, Size }
pub enum ApprovalFail { Object, SessionId, Approval }
pub enum BudgetChoice { Extend, End }
#[derive(Clone, Copy)]
pub enum BudgetSize { One, Two, Four, Eight, Unlimited }
#[derive(Clone, Copy)]
pub enum SizeField { Absent, Size(BudgetSize), Other }
pub enum ApprovalMode { Ask, Workspace, Full }
pub enum ApprovalField { Null, Text(String), Other }
#[derive(Clone, Copy)]
pub enum NumberField { Absent, Number(i64, bool), Other }
pub enum EntryShape { Object, NotObject }
pub struct ChangeEntry { pub shape: EntryShape, pub key: Option<String>, pub has_value: bool }

pub fn digit(c: u8) -> bool {
    return c >= 48 && c <= 57;
}

pub fn lower_hex(c: u8) -> bool {
    return digit(c) || (c >= 97 && c <= 102);
}

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn id_ok(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, bytes[i]) { return false; }
        i += 1;
    }
    return true;
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

fn utf16_fits(s: &str, max: usize) -> bool {
    let bytes = s.as_bytes();
    let n = bytes.len();
    if n <= max { return true; }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let w = width(bytes[i]);
        if w > max - units { return false; }
        units += w;
        i += 1;
    }
    return true;
}

pub fn safe_max() -> i64 {
    return 9_007_199_254_740_991;
}

pub fn cli_max() -> i64 {
    return 200;
}

pub fn key_max() -> usize {
    return 100;
}

pub fn changes_max() -> usize {
    return 64;
}

pub fn parent_kind_of(s: &str) -> Option<ParentKind> {
    if s == "session-set-parent" { return Some(ParentKind::SetParent); }
    if s == "session-detach-parent" { return Some(ParentKind::DetachParent); }
    if s == "session-children" { return Some(ParentKind::Children); }
    if s == "report-to-parent" { return Some(ParentKind::ReportToParent); }
    if s == "local-handoff-draft" { return Some(ParentKind::LocalHandoffDraft); }
    return None;
}

pub fn allow_kind_of(s: &str) -> Option<AllowKind> {
    if s == "command-allows-list" { return Some(AllowKind::List); }
    if s == "command-allow-remove" { return Some(AllowKind::Remove); }
    return None;
}

pub fn clip_kind_of(s: &str) -> Option<ClipKind> {
    if s == "attachment-clip-remove" { return Some(ClipKind::ClipRemove); }
    if s == "attachment-scene-set" { return Some(ClipKind::SceneSet); }
    return None;
}

pub fn settings_kind_of(s: &str) -> Option<SettingsKind> {
    if s == "settings-read" { return Some(SettingsKind::Read); }
    if s == "settings-write" { return Some(SettingsKind::Write); }
    return None;
}

pub fn choice_of(s: &str) -> Option<BudgetChoice> {
    if s == "extend" { return Some(BudgetChoice::Extend); }
    if s == "end" { return Some(BudgetChoice::End); }
    return None;
}

pub fn approval_of(s: &str) -> Option<ApprovalMode> {
    if s == "ask" { return Some(ApprovalMode::Ask); }
    if s == "workspace" { return Some(ApprovalMode::Workspace); }
    if s == "full" { return Some(ApprovalMode::Full); }
    return None;
}

pub fn session_parent(kind: Option<ParentKind>, object: bool, session: &str, other: &str) -> Result<(), ParentFail> {
    match kind {
        None => { return Err(ParentFail::Kind); }
        Some(k) => {
            if !object { return Err(ParentFail::Object); }
            if !id_ok(session) { return Err(ParentFail::SessionId); }
            match k {
                ParentKind::SetParent => {
                    if !id_ok(other) { return Err(ParentFail::ParentSessionId); }
                }
                ParentKind::LocalHandoffDraft => {
                    if !id_ok(other) { return Err(ParentFail::TurnId); }
                }
                ParentKind::DetachParent => {}
                ParentKind::Children => {}
                ParentKind::ReportToParent => {}
            }
            return Ok(());
        }
    }
}

pub fn command_allows(kind: Option<AllowKind>, object: bool, session: &str, allow: &str, offset: NumberField) -> Result<(), AllowFail> {
    match kind {
        None => { return Err(AllowFail::Kind); }
        Some(k) => {
            if !object { return Err(AllowFail::Object); }
            if !id_ok(session) { return Err(AllowFail::SessionId); }
            match k {
                AllowKind::List => {
                    match offset {
                        NumberField::Absent => {}
                        NumberField::Other => { return Err(AllowFail::Offset); }
                        NumberField::Number(value, integer) => {
                            if !integer || value < 0 || value > safe_max() { return Err(AllowFail::Offset); }
                        }
                    }
                }
                AllowKind::Remove => {
                    if !id_ok(allow) { return Err(AllowFail::AllowId); }
                }
            }
            return Ok(());
        }
    }
}

pub fn attachment_clips(kind: Option<ClipKind>, object: bool, session: &str, target: &str, included: Option<bool>) -> Result<(), ClipFail> {
    match kind {
        None => { return Err(ClipFail::Kind); }
        Some(k) => {
            if !object { return Err(ClipFail::Object); }
            if !id_ok(session) { return Err(ClipFail::SessionId); }
            match k {
                ClipKind::ClipRemove => {
                    if !id_ok(target) { return Err(ClipFail::ClipId); }
                }
                ClipKind::SceneSet => {
                    if !id_ok(target) { return Err(ClipFail::AttachmentId); }
                    match included {
                        None => { return Err(ClipFail::Included); }
                        Some(_v) => {}
                    }
                }
            }
            return Ok(());
        }
    }
}

pub fn cli(object: bool, limit: NumberField) -> Result<(), CliFail> {
    if !object { return Err(CliFail::Object); }
    match limit {
        NumberField::Absent => { return Ok(()); }
        NumberField::Other => { return Err(CliFail::NotNumber); }
        NumberField::Number(value, integer) => {
            if !integer { return Err(CliFail::NotInteger); }
            if value < 1 { return Err(CliFail::BelowMin); }
            if value > cli_max() { return Err(CliFail::AboveMax); }
            return Ok(());
        }
    }
}

pub fn settings_compare(kind: Option<SettingsKind>, object: bool, array: bool, changes: &[ChangeEntry], confirmed: bool) -> Result<(), SettingsFail> {
    match kind {
        None => { return Err(SettingsFail::Kind); }
        Some(SettingsKind::Read) => { return Ok(()); }
        Some(SettingsKind::Write) => {}
    }
    if !object { return Err(SettingsFail::Object); }
    if !array { return Err(SettingsFail::Changes); }
    let n = changes.len();
    let mut i: usize = 0;
    while i < n {
        let change = &changes[i];
        match change.shape {
            EntryShape::NotObject => { return Err(SettingsFail::Entry); }
            EntryShape::Object => {}
        }
        match &change.key {
            None => { return Err(SettingsFail::KeyType); }
            Some(key) => {
                if !utf16_fits(key, key_max()) { return Err(SettingsFail::KeyLength); }
            }
        }
        if !change.has_value { return Err(SettingsFail::Value); }
        i += 1;
    }
    if n > changes_max() { return Err(SettingsFail::ListLength); }
    if !confirmed { return Err(SettingsFail::Confirmed); }
    return Ok(());
}

pub fn budget(object: bool, session: &str, budget_id: &str, choice: &str, size: SizeField) -> Result<(), BudgetFail> {
    if !object { return Err(BudgetFail::Object); }
    if !id_ok(session) { return Err(BudgetFail::SessionId); }
    if !id_ok(budget_id) { return Err(BudgetFail::BudgetId); }
    match choice_of(choice) {
        None => { return Err(BudgetFail::Choice); }
        Some(_c) => {}
    }
    match size {
        SizeField::Absent => { return Ok(()); }
        SizeField::Size(_s) => { return Ok(()); }
        SizeField::Other => { return Err(BudgetFail::Size); }
    }
}

pub fn session_approval(object: bool, session: &str, approval: &ApprovalField) -> Result<(), ApprovalFail> {
    if !object { return Err(ApprovalFail::Object); }
    if !id_ok(session) { return Err(ApprovalFail::SessionId); }
    match approval {
        ApprovalField::Null => { return Ok(()); }
        ApprovalField::Other => { return Err(ApprovalFail::Approval); }
        ApprovalField::Text(value) => {
            match approval_of(value) {
                None => { return Err(ApprovalFail::Approval); }
                Some(_m) => { return Ok(()); }
            }
        }
    }
}
