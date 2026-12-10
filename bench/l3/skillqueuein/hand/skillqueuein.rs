// Lair dc75b4738. UUID and UTF-16 walks follow bench/l3/viewinput.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language { Ko, En }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillEngine { Claude, Codex, Grok }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomEngine { Claude, Codex }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope { Global, Project }
#[derive(Clone, Debug)]
pub enum TextField { Absent, Text(String), Null, Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagField { Absent, True, False, Other }
#[derive(Clone, Copy, Debug)]
pub enum TurnLimit { Absent, Int(i64), Other }
#[derive(Clone, Debug)]
pub enum ThroughField { Absent, Date(String, bool), Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListShape { Absent, NotArray, Array }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetShape { Absent, Object, Other }
#[derive(Clone, Debug)]
pub struct TranslateTarget { pub engine: TextField, pub model: TextField, pub effort: TextField, pub account: TextField }
#[derive(Clone, Copy, Debug)]
pub struct TranslateKeep { pub stop: bool, pub target: bool, pub fingerprint: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterScope { Omitted, Global, Project }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListFail { Object, Language, Project, Refresh }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TranslateFail { Object, ListId, Language, Stop }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomListFail { Object, Project, IncludeGlobal, Nothing }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterFail { Scope, Folder, Project, Engines }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CustomFail { Project, Id, Enabled }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreFail { Engine, Key }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillFail { ListId, Id, Engine, Off, Language }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotFail { Object, Session, TurnLimit }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueFail { Session, Item, Text }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionFail { Session, Through, Stop }

pub fn language_of(s: &str) -> Option<Language> {
    if s == "ko" { return Some(Language::Ko); }
    if s == "en" { return Some(Language::En); }
    return None;
}

pub fn skill_engine_of(s: &str) -> Option<SkillEngine> {
    if s == "claude" { return Some(SkillEngine::Claude); }
    if s == "codex" { return Some(SkillEngine::Codex); }
    if s == "grok" { return Some(SkillEngine::Grok); }
    return None;
}

pub fn custom_engine_of(s: &str) -> Option<CustomEngine> {
    if s == "claude" { return Some(CustomEngine::Claude); }
    if s == "codex" { return Some(CustomEngine::Codex); }
    return None;
}

pub fn engine_of(s: &str) -> Option<Engine> {
    if s == "codex" { return Some(Engine::Codex); }
    if s == "claude" { return Some(Engine::Claude); }
    if s == "agy" { return Some(Engine::Agy); }
    if s == "grok" { return Some(Engine::Grok); }
    if s == "opencode" { return Some(Engine::Opencode); }
    if s == "kiro" { return Some(Engine::Kiro); }
    if s == "qwen" { return Some(Engine::Qwen); }
    if s == "gemini" { return Some(Engine::Gemini); }
    if s == "copilot" { return Some(Engine::Copilot); }
    if s == "cursor" { return Some(Engine::Cursor); }
    return None;
}

pub fn scope_of(s: &str) -> Option<Scope> {
    if s == "global" { return Some(Scope::Global); }
    if s == "project" { return Some(Scope::Project); }
    return None;
}

fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }

pub fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn skill_byte(c: u8) -> bool {
    return digit(c) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 45 || c == 95;
}

pub fn custom_byte(c: u8) -> bool { return lower_hex(c) || (c >= 65 && c <= 70) || c == 45; }

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn skill_id_ok(s: &str) -> bool {
    let n: usize = s.len();
    if n == 0 || n > 64 { return false; }
    let mut i: usize = 0;
    while i < n {
        if !skill_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn custom_skill_id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !custom_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

fn utf16_fits(s: &str, max: usize) -> bool {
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

// An absent project id passes.
fn project_ok(project: &TextField) -> bool {
    match project {
        TextField::Absent => { return true; }
        TextField::Text(v) => { return id_ok(v); }
        TextField::Null => { return false; }
        TextField::Other => { return false; }
    }
}

fn optional_language(language: &TextField) -> bool {
    match language {
        TextField::Absent => { return true; }
        TextField::Text(v) => {
            match language_of(v) { Some(_l) => { return true; } None => { return false; } }
        }
        TextField::Null => { return false; }
        TextField::Other => { return false; }
    }
}

fn required_language(language: &TextField) -> bool {
    match language {
        TextField::Absent => { return false; }
        TextField::Text(v) => {
            match language_of(v) { Some(_l) => { return true; } None => { return false; } }
        }
        TextField::Null => { return false; }
        TextField::Other => { return false; }
    }
}

// original_len counts holes, which Array.every skips; engines holds the real items.
pub fn engines_list_ok(shape: ListShape, original_len: usize, engines: &[String]) -> bool {
    if shape != ListShape::Array || original_len < 1 || original_len > 2 { return false; }
    let n: usize = engines.len();
    let mut i: usize = 0;
    while i < n {
        match custom_engine_of(&engines[i]) { None => { return false; } Some(_e) => {} }
        i = i + 1;
    }
    return true;
}

fn engine_field_ok(engine: &TextField) -> bool {
    match engine {
        TextField::Text(v) => {
            match engine_of(v) { Some(_e) => { return true; } None => { return false; } }
        }
        TextField::Absent => { return false; }
        TextField::Null => { return false; }
        TextField::Other => { return false; }
    }
}

fn model_field_ok(model: &TextField) -> bool {
    match model {
        TextField::Text(v) => { return utf16_fits(v, 200); }
        TextField::Absent => { return false; }
        TextField::Null => { return false; }
        TextField::Other => { return false; }
    }
}

fn extra_field_ok(field: &TextField) -> bool {
    match field {
        TextField::Absent => { return true; }
        TextField::Text(v) => { return utf16_fits(v, 200); }
        TextField::Null => { return false; }
        TextField::Other => { return false; }
    }
}

pub fn target_keep(target_shape: TargetShape, target: &TranslateTarget) -> bool {
    if target_shape != TargetShape::Object { return false; }
    return engine_field_ok(&target.engine) && model_field_ok(&target.model) && extra_field_ok(&target.effort) && extra_field_ok(&target.account);
}

pub fn fingerprint_keep(fingerprint: &TextField) -> bool {
    match fingerprint {
        TextField::Text(v) => { return utf16_fits(v, 800); }
        TextField::Absent => { return false; }
        TextField::Null => { return false; }
        TextField::Other => { return false; }
    }
}

pub fn turn_limit_ok(turns: TurnLimit) -> bool {
    match turns {
        TurnLimit::Absent => { return true; }
        TurnLimit::Int(v) => { return v >= 1 && v <= 100000; }
        TurnLimit::Other => { return false; }
    }
}

// finite: the host parsed the date.
pub fn through_ok(through: &ThroughField) -> bool {
    match through {
        ThroughField::Date(v, finite) => { return *finite && utf16_fits(v, 40); }
        ThroughField::Absent => { return false; }
        ThroughField::Other => { return false; }
    }
}

pub fn skills_list(object: bool, language: &TextField, project: &TextField, refresh: FlagField) -> Result<(), ListFail> {
    if !object { return Err(ListFail::Object); }
    if !optional_language(language) { return Err(ListFail::Language); }
    if !project_ok(project) { return Err(ListFail::Project); }
    if refresh == FlagField::Other { return Err(ListFail::Refresh); }
    return Ok(());
}

pub fn skill_translate_plan(list_id: &str, language: &TextField, stop: FlagField) -> Result<(), TranslateFail> {
    if !skill_id_ok(list_id) { return Err(TranslateFail::ListId); }
    if !required_language(language) { return Err(TranslateFail::Language); }
    if stop == FlagField::Other { return Err(TranslateFail::Stop); }
    return Ok(());
}

// A wrong target or fingerprint is dropped, not refused.
pub fn skill_translate_run(object: bool, list_id: &str, language: &TextField, stop: FlagField, target_shape: TargetShape, target: &TranslateTarget, fingerprint: &TextField) -> Result<TranslateKeep, TranslateFail> {
    if !object { return Err(TranslateFail::Object); }
    if !skill_id_ok(list_id) { return Err(TranslateFail::ListId); }
    if !required_language(language) { return Err(TranslateFail::Language); }
    if stop == FlagField::Other { return Err(TranslateFail::Stop); }
    let keep_target: bool = target_keep(target_shape, target);
    let keep_fingerprint: bool = fingerprint_keep(fingerprint);
    return Ok(TranslateKeep { stop: stop == FlagField::True, target: keep_target, fingerprint: keep_fingerprint });
}

pub fn lair_custom_skills_list(object: bool, project: &TextField, include_global: FlagField) -> Result<(), CustomListFail> {
    if !object { return Err(CustomListFail::Object); }
    if !project_ok(project) { return Err(CustomListFail::Project); }
    if include_global == FlagField::Other { return Err(CustomListFail::IncludeGlobal); }
    match project {
        TextField::Absent => {
            if include_global != FlagField::True { return Err(CustomListFail::Nothing); }
            return Ok(());
        }
        TextField::Text(_v) => { return Ok(()); }
        TextField::Null => { return Err(CustomListFail::Project); }
        TextField::Other => { return Err(CustomListFail::Project); }
    }
}

fn register_scope(scope: &TextField) -> Option<RegisterScope> {
    match scope {
        TextField::Absent => { return Some(RegisterScope::Omitted); }
        TextField::Text(v) => {
            match scope_of(v) {
                Some(s) => {
                    if s == Scope::Global { return Some(RegisterScope::Global); }
                    return Some(RegisterScope::Project);
                }
                None => { return None; }
            }
        }
        TextField::Null => { return None; }
        TextField::Other => { return None; }
    }
}

fn required_project(project: &TextField) -> bool {
    match project {
        TextField::Text(v) => { return id_ok(v); }
        TextField::Absent => { return false; }
        TextField::Null => { return false; }
        TextField::Other => { return false; }
    }
}

// A global registration ignores the project id.
pub fn lair_custom_skill_register(scope: &TextField, project: &TextField, folder: &str, shape: ListShape, original_len: usize, engines: &[String]) -> Result<RegisterScope, RegisterFail> {
    match register_scope(scope) {
        None => { return Err(RegisterFail::Scope); }
        Some(s) => {
            if folder.len() == 0 { return Err(RegisterFail::Folder); }
            if s != RegisterScope::Global && !required_project(project) { return Err(RegisterFail::Project); }
            if !utf16_fits(folder, 4096) { return Err(RegisterFail::Folder); }
            if !engines_list_ok(shape, original_len, engines) { return Err(RegisterFail::Engines); }
            return Ok(s);
        }
    }
}

pub fn lair_custom_skill_set_enabled(project: &TextField, skill_id: &str, enabled: FlagField) -> Result<(), CustomFail> {
    if !project_ok(project) { return Err(CustomFail::Project); }
    if !custom_skill_id_ok(skill_id) { return Err(CustomFail::Id); }
    if enabled != FlagField::True && enabled != FlagField::False { return Err(CustomFail::Enabled); }
    return Ok(());
}

pub fn lair_custom_skill_delete(project: &TextField, skill_id: &str) -> Result<(), CustomFail> {
    if !project_ok(project) { return Err(CustomFail::Project); }
    if !custom_skill_id_ok(skill_id) { return Err(CustomFail::Id); }
    return Ok(());
}

pub fn skills_off_restore(engine: &str, key: &str) -> Result<SkillEngine, RestoreFail> {
    match skill_engine_of(engine) {
        None => { return Err(RestoreFail::Engine); }
        Some(e) => {
            if key.len() == 0 || !utf16_fits(key, 4096) { return Err(RestoreFail::Key); }
            return Ok(e);
        }
    }
}

pub fn skill_read(list_id: &str, skill_id: &str) -> Result<(), SkillFail> {
    if !skill_id_ok(list_id) { return Err(SkillFail::ListId); }
    if !skill_id_ok(skill_id) { return Err(SkillFail::Id); }
    return Ok(());
}

pub fn skill_set_off(list_id: &str, skill_id: &str, engine: &str, off: FlagField, language: &TextField) -> Result<SkillEngine, SkillFail> {
    if !skill_id_ok(list_id) { return Err(SkillFail::ListId); }
    if !skill_id_ok(skill_id) { return Err(SkillFail::Id); }
    match skill_engine_of(engine) {
        None => { return Err(SkillFail::Engine); }
        Some(e) => {
            if off != FlagField::True && off != FlagField::False { return Err(SkillFail::Off); }
            if !optional_language(language) { return Err(SkillFail::Language); }
            return Ok(e);
        }
    }
}

// Ok(true) keeps `recordScope`; the host reads it.
pub fn snapshot(object: bool, session: &TextField, turns: TurnLimit, record_scope: bool) -> Result<bool, SnapshotFail> {
    if !object { return Err(SnapshotFail::Object); }
    if !project_ok(session) { return Err(SnapshotFail::Session); }
    if !turn_limit_ok(turns) { return Err(SnapshotFail::TurnLimit); }
    return Ok(record_scope);
}

pub fn queue_edit(session: &str, item: &str, text: &TextField) -> Result<(), QueueFail> {
    if !id_ok(session) { return Err(QueueFail::Session); }
    if !id_ok(item) { return Err(QueueFail::Item); }
    match text {
        TextField::Text(v) => {
            if !utf16_fits(v, 50000) { return Err(QueueFail::Text); }
            return Ok(());
        }
        TextField::Absent => { return Err(QueueFail::Text); }
        TextField::Null => { return Err(QueueFail::Text); }
        TextField::Other => { return Err(QueueFail::Text); }
    }
}

pub fn queue_cancel(session: &str, item: &str) -> Result<(), QueueFail> {
    if !id_ok(session) { return Err(QueueFail::Session); }
    if !id_ok(item) { return Err(QueueFail::Item); }
    return Ok(());
}

pub fn queue_send(session: &str, item: &str) -> Result<(), QueueFail> {
    if !id_ok(session) { return Err(QueueFail::Session); }
    if !id_ok(item) { return Err(QueueFail::Item); }
    return Ok(());
}

pub fn queue_resume(session: &str) -> Result<(), SessionFail> {
    if !id_ok(session) { return Err(SessionFail::Session); }
    return Ok(());
}

pub fn queue_clear(session: &str) -> Result<(), SessionFail> {
    if !id_ok(session) { return Err(SessionFail::Session); }
    return Ok(());
}

pub fn delete_session(session: &str) -> Result<(), SessionFail> {
    if !id_ok(session) { return Err(SessionFail::Session); }
    return Ok(());
}

pub fn undo_delete_session(session: &str) -> Result<(), SessionFail> {
    if !id_ok(session) { return Err(SessionFail::Session); }
    return Ok(());
}

pub fn mark_seen(session: &str, through: &ThroughField) -> Result<(), SessionFail> {
    if !id_ok(session) { return Err(SessionFail::Session); }
    if !through_ok(through) { return Err(SessionFail::Through); }
    return Ok(());
}

// Ok(true) keeps `stop`.
pub fn end_temporary(session: &str, stop: FlagField) -> Result<bool, SessionFail> {
    if !id_ok(session) { return Err(SessionFail::Session); }
    if stop != FlagField::Absent && stop != FlagField::True { return Err(SessionFail::Stop); }
    return Ok(stop == FlagField::True);
}
