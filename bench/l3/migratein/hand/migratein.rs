// Lair dc75b4738, the migration input readers. Identifier and UTF-16 byte walks from ../viewinput.
#![allow(dead_code)]

#[derive(Clone, Debug, PartialEq)]
pub enum TextField { Absent, Text(String), Null, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumField { Absent, Int(i64), Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlagField { Absent, True, False, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListShape { Absent, NotArray, Array }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CommonEngine { Claude, Codex }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PasteApp { Chatgpt, Claude, Gemini, Copilot, Perplexity, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope { Global, Project }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decision { Confirm, Cancel, Discard }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SourceKind { Row, Paste }
#[derive(Clone, Debug, PartialEq)]
pub enum MemorySource { Row(TextField, TextField), Paste(Option<PasteApp>, TextField), Other }
#[derive(Clone, Debug, PartialEq)]
pub enum CommonEngines { Absent, Listed(Vec<CommonEngine>), Other }
#[derive(Clone, Debug, PartialEq)]
pub struct Thread { pub source: TextField, pub thread: TextField }
#[derive(Clone, Debug, PartialEq)]
pub enum RowThreads { Absent, Listed(Vec<Thread>), Other }
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub row_id: TextField, pub threads: RowThreads }
#[derive(Clone, Debug, PartialEq)]
pub struct MemoryItem { pub key: TextField, pub scope: Option<Scope>, pub project: TextField, pub text: TextField, pub confirm: FlagField }
#[derive(Clone, Debug, PartialEq)]
pub struct PathItem { pub value: TextField, pub absolute: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DecideRead { Cancel, Discard, Confirm, ConfirmWithAccount }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScanFail { Id, RowId, Key, Offset }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum McpFail { Id, RowId, Keys }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RulesFail { Id, RowId, Key, Keys, Engines }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MemoryFail { App, Text, Offset, Source, Items, Item }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArchiveFail { Offset, SourceId, Conversation, From, Paths }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RunFail { Id, Rows, Row }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecordFail { RunId, Offset }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImportFail { Session, Request, To, ToAccount, Summarizer, SummarizerAccount, Compaction, Decision }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffsetKeep { pub offset: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConversationsKeep { pub offset: bool, pub source_id: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadKeep { pub offset: bool, pub from: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulesKeep { pub common_engines: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartKeep { pub to_account: bool, pub summarizer_account: bool }

fn byte(s: &str, i: usize) -> u8
{ return s.as_bytes()[i]; }

pub fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }

pub fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

pub fn account_ok(s: &str) -> bool {
    if s.len() != 20 { return false; }
    if byte(s, 0) != 97 || byte(s, 1) != 99 || byte(s, 2) != 99 || byte(s, 3) != 95 { return false; }
    let mut i: usize = 4;
    while i < 20 {
        if !lower_hex(byte(s, i)) { return false; }
        i = i + 1;
    }
    return true;
}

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
        let w: usize = width(byte(s, i));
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
        if byte(s, i) == 0 { return false; }
        i = i + 1;
    }
    return true;
}

fn text_ok(s: &str, min: usize, max: usize) -> bool {
    return s.len() >= min && utf16_fits(s, max);
}

fn text_field(field: &TextField, min: usize, max: usize) -> bool {
    match field {
        TextField::Text(value) => { return text_ok(value, min, max); }
        _ => { return false; }
    }
}

fn optional_text(field: &TextField, min: usize, max: usize) -> bool {
    match field {
        TextField::Absent => { return true; }
        _ => { return text_field(field, min, max); }
    }
}

fn text_present(field: &TextField) -> bool {
    match field {
        TextField::Absent => { return false; }
        _ => { return true; }
    }
}

pub fn scan_id_ok(field: &TextField) -> bool {
    return text_field(field, 1, 64);
}

pub fn row_id_ok(field: &TextField) -> bool {
    return text_field(field, 1, 32);
}

pub fn rule_key_ok(field: &TextField) -> bool {
    return text_field(field, 1, 1200);
}

pub fn archive_source_id_ok(field: &TextField) -> bool {
    return text_field(field, 1, 64);
}

pub fn thread_ok(source: &TextField, thread: &TextField) -> bool {
    return text_field(source, 1, 128) && text_field(thread, 1, 256);
}

fn memory_text_ok(field: &TextField) -> bool {
    return text_field(field, 0, 262144);
}

pub fn offset_ok(field: NumField) -> bool {
    match field {
        NumField::Int(value) => { return value >= 0; }
        _ => { return false; }
    }
}

fn optional_offset(field: NumField) -> bool {
    match field {
        NumField::Absent => { return true; }
        _ => { return offset_ok(field); }
    }
}

fn num_present(field: NumField) -> bool {
    match field {
        NumField::Absent => { return false; }
        _ => { return true; }
    }
}

fn id_field(field: &TextField) -> bool {
    match field {
        TextField::Text(value) => { return id_ok(value); }
        _ => { return false; }
    }
}

fn optional_account(field: &TextField) -> bool {
    match field {
        TextField::Absent => { return true; }
        TextField::Text(value) => { return account_ok(value); }
        _ => { return false; }
    }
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

fn engine_field(field: &TextField) -> bool {
    match field {
        TextField::Text(value) => {
            match engine_of(value) {
                Some(_engine) => { return true; }
                None => { return false; }
            }
        }
        _ => { return false; }
    }
}

pub fn common_engine_of(s: &str) -> Option<CommonEngine> {
    if s == "claude" { return Some(CommonEngine::Claude); }
    if s == "codex" { return Some(CommonEngine::Codex); }
    return None;
}

pub fn paste_app_of(s: &str) -> Option<PasteApp> {
    if s == "chatgpt" { return Some(PasteApp::Chatgpt); }
    if s == "claude" { return Some(PasteApp::Claude); }
    if s == "gemini" { return Some(PasteApp::Gemini); }
    if s == "copilot" { return Some(PasteApp::Copilot); }
    if s == "perplexity" { return Some(PasteApp::Perplexity); }
    if s == "other" { return Some(PasteApp::Other); }
    return None;
}

fn paste_app_field(field: &TextField) -> bool {
    match field {
        TextField::Text(value) => {
            match paste_app_of(value) {
                Some(_app) => { return true; }
                None => { return false; }
            }
        }
        _ => { return false; }
    }
}

pub fn scope_of(s: &str) -> Option<Scope> {
    if s == "global" { return Some(Scope::Global); }
    if s == "project" { return Some(Scope::Project); }
    return None;
}

pub fn decision_of(s: &str) -> Option<Decision> {
    if s == "confirm" { return Some(Decision::Confirm); }
    if s == "cancel" { return Some(Decision::Cancel); }
    if s == "discard" { return Some(Decision::Discard); }
    return None;
}

pub fn source_kind_of(s: &str) -> Option<SourceKind> {
    if s == "row" { return Some(SourceKind::Row); }
    if s == "paste" { return Some(SourceKind::Paste); }
    return None;
}

pub fn mcp_keys_ok(keys: &[String]) -> bool {
    let n: usize = keys.len();
    if n < 1 || n > 64 { return false; }
    let mut i: usize = 0;
    while i < n {
        let key: &str = &keys[i];
        if !text_ok(key, 1, 1200) { return false; }
        i = i + 1;
    }
    return true;
}

fn rule_keys_ok(keys: &[String]) -> bool {
    let n: usize = keys.len();
    if n < 1 || n > 60 { return false; }
    let mut i: usize = 0;
    while i < n {
        let key: &str = &keys[i];
        if !text_ok(key, 1, 1200) { return false; }
        i = i + 1;
    }
    return true;
}

fn paths_ok(shape: ListShape, paths: &[PathItem], max: usize) -> bool {
    match shape {
        ListShape::Array => {}
        _ => { return false; }
    }
    let n: usize = paths.len();
    if n < 1 || n > max { return false; }
    let mut i: usize = 0;
    while i < n {
        let item: &PathItem = &paths[i];
        if !item.absolute { return false; }
        match &item.value {
            TextField::Text(value) => { if !utf16_fits(value, 8192) || !no_nul(value) { return false; } }
            _ => { return false; }
        }
        i = i + 1;
    }
    return true;
}

fn id_only_schema(id: &TextField) -> Result<(), ScanFail> {
    if !scan_id_ok(id) { return Err(ScanFail::Id); }
    return Ok(());
}

fn read_schema(id: &TextField, offset: NumField) -> Result<(), ScanFail> {
    if !scan_id_ok(id) { return Err(ScanFail::Id); }
    if !offset_ok(offset) { return Err(ScanFail::Offset); }
    return Ok(());
}

fn first_work_schema(id: &TextField, row_id: &TextField) -> Result<(), ScanFail> {
    if !scan_id_ok(id) { return Err(ScanFail::Id); }
    if !row_id_ok(row_id) { return Err(ScanFail::RowId); }
    return Ok(());
}

fn threads_schema(id: &TextField, row_id: &TextField, offset: NumField) -> Result<OffsetKeep, ScanFail> {
    if !scan_id_ok(id) { return Err(ScanFail::Id); }
    if !row_id_ok(row_id) { return Err(ScanFail::RowId); }
    if !optional_offset(offset) { return Err(ScanFail::Offset); }
    return Ok(OffsetKeep { offset: num_present(offset) });
}

fn run_id_schema(run_id: &TextField) -> Result<(), RecordFail> {
    if !scan_id_ok(run_id) { return Err(RecordFail::RunId); }
    return Ok(());
}

fn run_read_schema(run_id: &TextField, offset: NumField) -> Result<(), RecordFail> {
    if !scan_id_ok(run_id) { return Err(RecordFail::RunId); }
    if !offset_ok(offset) { return Err(RecordFail::Offset); }
    return Ok(());
}

fn archive_source_schema(source_id: &TextField) -> Result<(), ArchiveFail> {
    if !archive_source_id_ok(source_id) { return Err(ArchiveFail::SourceId); }
    return Ok(());
}

fn session_schema(session: &TextField) -> Result<(), ImportFail> {
    if !id_field(session) { return Err(ImportFail::Session); }
    return Ok(());
}

pub fn scan_start() -> Result<(), ScanFail> {
    return Ok(());
}

pub fn scan_read(id: &TextField, offset: NumField) -> Result<(), ScanFail> {
    return read_schema(id, offset);
}

pub fn scan_continue(id: &TextField) -> Result<(), ScanFail> {
    return id_only_schema(id);
}

pub fn scan_cancel(id: &TextField) -> Result<(), ScanFail> {
    return id_only_schema(id);
}

pub fn scan_main(id: &TextField, offset: NumField) -> Result<(), ScanFail> {
    return read_schema(id, offset);
}

pub fn work_threads(id: &TextField, row_id: &TextField, offset: NumField) -> Result<OffsetKeep, ScanFail> {
    return threads_schema(id, row_id, offset);
}

pub fn work_checkup(id: &TextField, row_id: &TextField) -> Result<(), ScanFail> {
    return first_work_schema(id, row_id);
}

pub fn work_rule(id: &TextField, row_id: &TextField, key: &TextField, offset: NumField) -> Result<OffsetKeep, ScanFail> {
    if !scan_id_ok(id) { return Err(ScanFail::Id); }
    if !row_id_ok(row_id) { return Err(ScanFail::RowId); }
    if !text_field(key, 1, 64) { return Err(ScanFail::Key); }
    if !optional_offset(offset) { return Err(ScanFail::Offset); }
    return Ok(OffsetKeep { offset: num_present(offset) });
}

pub fn mcp_scan(id: &TextField, row_id: &TextField) -> Result<(), ScanFail> {
    return first_work_schema(id, row_id);
}

pub fn mcp_import(id: &TextField, row_id: &TextField, keys_shape: ListShape, keys: &[String]) -> Result<(), McpFail> {
    if !scan_id_ok(id) { return Err(McpFail::Id); }
    if !row_id_ok(row_id) { return Err(McpFail::RowId); }
    match keys_shape {
        ListShape::Array => {}
        _ => { return Err(McpFail::Keys); }
    }
    if !mcp_keys_ok(keys) { return Err(McpFail::Keys); }
    return Ok(());
}

pub fn rules_scan(id: &TextField, row_id: &TextField) -> Result<(), ScanFail> {
    return first_work_schema(id, row_id);
}

pub fn rules_preview(id: &TextField, row_id: &TextField, key: &TextField) -> Result<(), RulesFail> {
    if !scan_id_ok(id) { return Err(RulesFail::Id); }
    if !row_id_ok(row_id) { return Err(RulesFail::RowId); }
    if !rule_key_ok(key) { return Err(RulesFail::Key); }
    return Ok(());
}

pub fn rules_apply(id: &TextField, row_id: &TextField, keys_shape: ListShape, keys: &[String], engines: &CommonEngines) -> Result<RulesKeep, RulesFail> {
    if !scan_id_ok(id) { return Err(RulesFail::Id); }
    if !row_id_ok(row_id) { return Err(RulesFail::RowId); }
    match keys_shape {
        ListShape::Array => {}
        _ => { return Err(RulesFail::Keys); }
    }
    if !rule_keys_ok(keys) { return Err(RulesFail::Keys); }
    let mut kept: bool = false;
    match engines {
        CommonEngines::Absent => {}
        CommonEngines::Listed(list) => {
            if list.len() > 2 { return Err(RulesFail::Engines); }
            kept = true;
        }
        CommonEngines::Other => { return Err(RulesFail::Engines); }
    }
    return Ok(RulesKeep { common_engines: kept });
}

pub fn memory_scan(id: &TextField, row_id: &TextField, offset: NumField) -> Result<OffsetKeep, ScanFail> {
    return threads_schema(id, row_id, offset);
}

pub fn memory_paste(app: &TextField, text: &TextField, offset: NumField) -> Result<OffsetKeep, MemoryFail> {
    if !paste_app_field(app) { return Err(MemoryFail::App); }
    if !memory_text_ok(text) { return Err(MemoryFail::Text); }
    if !optional_offset(offset) { return Err(MemoryFail::Offset); }
    return Ok(OffsetKeep { offset: num_present(offset) });
}

pub fn memory_apply(source: &MemorySource, items_shape: ListShape, items: &[MemoryItem]) -> Result<SourceKind, MemoryFail> {
    let mut kind: SourceKind = SourceKind::Row;
    match source {
        MemorySource::Row(id, row_id) => {
            if !scan_id_ok(id) { return Err(MemoryFail::Source); }
            if !row_id_ok(row_id) { return Err(MemoryFail::Source); }
        }
        MemorySource::Paste(app, text) => {
            match app {
                None => { return Err(MemoryFail::Source); }
                Some(_app) => {}
            }
            if !memory_text_ok(text) { return Err(MemoryFail::Source); }
            kind = SourceKind::Paste;
        }
        MemorySource::Other => { return Err(MemoryFail::Source); }
    }
    match items_shape {
        ListShape::Array => {}
        _ => { return Err(MemoryFail::Items); }
    }
    let n: usize = items.len();
    if n < 1 || n > 60 { return Err(MemoryFail::Items); }
    let mut i: usize = 0;
    while i < n {
        let item: &MemoryItem = &items[i];
        if !text_field(&item.key, 1, 1200) { return Err(MemoryFail::Item); }
        match item.scope {
            None => { return Err(MemoryFail::Item); }
            Some(_scope) => {}
        }
        if !optional_text(&item.project, 1, 80) { return Err(MemoryFail::Item); }
        if !optional_text(&item.text, 0, 20000) { return Err(MemoryFail::Item); }
        match item.confirm {
            FlagField::Other => { return Err(MemoryFail::Item); }
            _ => {}
        }
        i = i + 1;
    }
    return Ok(kind);
}

pub fn archive_sources(offset: NumField) -> Result<OffsetKeep, ArchiveFail> {
    if !optional_offset(offset) { return Err(ArchiveFail::Offset); }
    return Ok(OffsetKeep { offset: num_present(offset) });
}

pub fn archive_conversations(offset: NumField, source_id: &TextField) -> Result<ConversationsKeep, ArchiveFail> {
    if !optional_offset(offset) { return Err(ArchiveFail::Offset); }
    if !optional_text(source_id, 1, 64) { return Err(ArchiveFail::SourceId); }
    return Ok(ConversationsKeep { offset: num_present(offset), source_id: text_present(source_id) });
}

fn conversation_ok(field: NumField) -> bool {
    match field {
        NumField::Int(value) => { return value >= 1; }
        _ => { return false; }
    }
}

pub fn archive_read(conversation: NumField, offset: NumField, from: NumField) -> Result<ReadKeep, ArchiveFail> {
    if !conversation_ok(conversation) { return Err(ArchiveFail::Conversation); }
    if !optional_offset(offset) { return Err(ArchiveFail::Offset); }
    if !optional_offset(from) { return Err(ArchiveFail::From); }
    return Ok(ReadKeep { offset: num_present(offset), from: num_present(from) });
}

pub fn archive_import(shape: ListShape, paths: &[PathItem]) -> Result<(), ArchiveFail> {
    if !paths_ok(shape, paths, 1000) { return Err(ArchiveFail::Paths); }
    return Ok(());
}

pub fn archive_resume(source_id: &TextField) -> Result<(), ArchiveFail> {
    return archive_source_schema(source_id);
}

pub fn archive_delete(source_id: &TextField) -> Result<(), ArchiveFail> {
    return archive_source_schema(source_id);
}

pub fn archive_stop() -> Result<(), ArchiveFail> {
    return Ok(());
}

pub fn work_run(id: &TextField, rows_shape: ListShape, rows: &[Row]) -> Result<(), RunFail> {
    if !scan_id_ok(id) { return Err(RunFail::Id); }
    match rows_shape {
        ListShape::Array => {}
        _ => { return Err(RunFail::Rows); }
    }
    let n: usize = rows.len();
    if n < 1 || n > 200 { return Err(RunFail::Rows); }
    let mut i: usize = 0;
    while i < n {
        let row: &Row = &rows[i];
        if !text_field(&row.row_id, 1, 32) { return Err(RunFail::Row); }
        match &row.threads {
            RowThreads::Absent => {}
            RowThreads::Other => { return Err(RunFail::Row); }
            RowThreads::Listed(threads) => {
                let m: usize = threads.len();
                if m > 100 { return Err(RunFail::Row); }
                let mut at: usize = 0;
                while at < m {
                    let t: &Thread = &threads[at];
                    if !thread_ok(&t.source, &t.thread) { return Err(RunFail::Row); }
                    at = at + 1;
                }
            }
        }
        i = i + 1;
    }
    return Ok(());
}

pub fn first_work(id: &TextField, row_id: &TextField) -> Result<(), ScanFail> {
    return first_work_schema(id, row_id);
}

pub fn suggest_add(shape: ListShape, folders: &[PathItem]) -> Result<(), ArchiveFail> {
    if !paths_ok(shape, folders, 10) { return Err(ArchiveFail::Paths); }
    return Ok(());
}

pub fn run_read(run_id: &TextField, offset: NumField) -> Result<(), RecordFail> {
    return run_read_schema(run_id, offset);
}

pub fn run_cancel(run_id: &TextField) -> Result<(), RecordFail> {
    return run_id_schema(run_id);
}

pub fn undo_preview(run_id: &TextField, offset: NumField) -> Result<(), RecordFail> {
    return run_read_schema(run_id, offset);
}

pub fn undo_run(run_id: &TextField) -> Result<(), RecordFail> {
    return run_id_schema(run_id);
}

pub fn history(offset: NumField) -> Result<(), RecordFail> {
    if !offset_ok(offset) { return Err(RecordFail::Offset); }
    return Ok(());
}

pub fn import_summary_preview(session: &TextField) -> Result<(), ImportFail> {
    return session_schema(session);
}

pub fn import_summary_start(session: &TextField, request: &TextField, to: &TextField, to_account: &TextField, summarizer: &TextField, summarizer_account: &TextField) -> Result<StartKeep, ImportFail> {
    if !id_field(session) { return Err(ImportFail::Session); }
    if !id_field(request) { return Err(ImportFail::Request); }
    if !engine_field(to) { return Err(ImportFail::To); }
    if !optional_account(to_account) { return Err(ImportFail::ToAccount); }
    if !engine_field(summarizer) { return Err(ImportFail::Summarizer); }
    if !optional_account(summarizer_account) { return Err(ImportFail::SummarizerAccount); }
    return Ok(StartKeep { to_account: text_present(to_account), summarizer_account: text_present(summarizer_account) });
}

pub fn import_summary_decide(session: &TextField, compaction: &TextField, decision: &TextField, to: &TextField, to_account: &TextField) -> Result<DecideRead, ImportFail> {
    if !id_field(session) { return Err(ImportFail::Session); }
    if !id_field(compaction) { return Err(ImportFail::Compaction); }
    let mut choice: Option<Decision> = None;
    match decision {
        TextField::Text(value) => { choice = decision_of(value); }
        _ => {}
    }
    match choice {
        None => { return Err(ImportFail::Decision); }
        Some(chosen) => {
            match chosen {
                Decision::Cancel => { return Ok(DecideRead::Cancel); }
                Decision::Discard => { return Ok(DecideRead::Discard); }
                Decision::Confirm => {}
            }
        }
    }
    if !engine_field(to) { return Err(ImportFail::To); }
    if !optional_account(to_account) { return Err(ImportFail::ToAccount); }
    if text_present(to_account) { return Ok(DecideRead::ConfirmWithAccount); }
    return Ok(DecideRead::Confirm);
}

pub fn import_card_folder(session: &TextField) -> Result<(), ImportFail> {
    return session_schema(session);
}
