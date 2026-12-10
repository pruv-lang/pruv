// Input checks of Lair dc75b4738 (multi-send, conversation tags, reply summary, browser origins).

pub enum TagName { Clean(usize, usize), Rejected }
#[derive(Clone, Copy)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy)]
pub enum Risk { Payment, Delete, Send, Account, Submit, Unknown, Credential, Upload }
#[derive(Clone, Copy)]
pub enum BrowserAction { AllowBlocked, List, Remove, RemoveGrant }
#[derive(Clone, Copy)]
pub enum SummaryScope { Reply, Selection }
#[derive(Clone, Copy)]
pub enum AllowScope { Once, Project }
#[derive(Clone, Copy)]
pub enum BudgetSize { One, Two, Four, Eight, Unlimited }
pub enum TextField { Absent, Text(String), Null, Other }
#[derive(Clone, Copy)]
pub enum FlagField { Absent, True, False, Other }
#[derive(Clone, Copy)]
pub enum ColorField { Absent, Normalized, Other }
#[derive(Clone, Copy)]
pub enum SizeField { Absent, Size(BudgetSize), Other }
pub struct PathItem { pub value: Option<String>, pub absolute: bool }
pub struct Target { pub object: bool, pub session: Option<String>, pub request: Option<String>, pub budget: SizeField, pub terminal: FlagField }
pub struct ModelEntry { pub engine: String, pub model: Option<String> }
#[derive(Clone, Copy)]
pub enum PathsFail { Array, Count, Item }
#[derive(Clone, Copy)]
pub enum TargetsFail { Array, Count, Object, SessionId, RequestId, BudgetSize, Terminal, DuplicateSession, DuplicateRequest }
#[derive(Clone, Copy)]
pub enum ModelsFail { Object, Engine, Model }
#[derive(Clone, Copy)]
pub enum MultiFail { Object, StageId, AttachmentId, Text, Paths(PathsFail), Targets(TargetsFail) }
#[derive(Clone, Copy)]
pub enum TagFail { Object, NameType, Color, SessionId, NameContent, TagId, NothingToChange }
#[derive(Clone, Copy)]
pub enum SummaryFail { Object, SessionId, TurnId, Scope, TextType, Refresh, SelectionText, ReplyText, Id, Models(ModelsFail) }
#[derive(Clone, Copy)]
pub enum BrowserFail { Object, Folder, Origin, Scope, SessionId, TurnId, AttemptId, Risk, Unsupported }

fn str_len(s: &str) -> i64 { s.len() as i64 }
fn byte(s: &str, i: usize) -> u8 { s.as_bytes()[i] }

pub fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }
pub fn lower_hex(c: u8) -> bool { return digit(c) || (c >= 97 && c <= 102); }
pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return lower_hex(c) || (c >= 65 && c <= 70);
}
pub fn id_ok(s: &str) -> bool {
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

pub fn utf16_fits(s: &str, max: i64) -> bool {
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

fn string_eq(a: &str, b: &str) -> bool { return a == b; }

fn path_cap() -> i64 { return 4096; }
fn attachments_cap() -> i64 { return 16; }
fn panes_cap() -> i64 { return 16; }
fn tag_cap() -> i64 { return 24; }
fn origin_cap() -> i64 { return 300; }
fn opaque_cap() -> i64 { return 200; }
fn model_cap() -> usize { return 128; }

pub fn engine_of(s: &str) -> Option<Engine> {
    if string_eq(s, "codex") { return Some(Engine::Codex); }
    if string_eq(s, "claude") { return Some(Engine::Claude); }
    if string_eq(s, "agy") { return Some(Engine::Agy); }
    if string_eq(s, "grok") { return Some(Engine::Grok); }
    if string_eq(s, "opencode") { return Some(Engine::Opencode); }
    if string_eq(s, "kiro") { return Some(Engine::Kiro); }
    if string_eq(s, "qwen") { return Some(Engine::Qwen); }
    if string_eq(s, "gemini") { return Some(Engine::Gemini); }
    if string_eq(s, "copilot") { return Some(Engine::Copilot); }
    if string_eq(s, "cursor") { return Some(Engine::Cursor); }
    return None;
}

pub fn risk_of(s: &str) -> Option<Risk> {
    if string_eq(s, "payment") { return Some(Risk::Payment); }
    if string_eq(s, "delete") { return Some(Risk::Delete); }
    if string_eq(s, "send") { return Some(Risk::Send); }
    if string_eq(s, "account") { return Some(Risk::Account); }
    if string_eq(s, "submit") { return Some(Risk::Submit); }
    if string_eq(s, "unknown") { return Some(Risk::Unknown); }
    if string_eq(s, "credential") { return Some(Risk::Credential); }
    if string_eq(s, "upload") { return Some(Risk::Upload); }
    return None;
}

pub fn action_of(s: &str) -> Option<BrowserAction> {
    if string_eq(s, "allow-blocked") { return Some(BrowserAction::AllowBlocked); }
    if string_eq(s, "list") { return Some(BrowserAction::List); }
    if string_eq(s, "remove") { return Some(BrowserAction::Remove); }
    if string_eq(s, "remove-grant") { return Some(BrowserAction::RemoveGrant); }
    return None;
}

pub fn scope_of(s: &str) -> Option<SummaryScope> {
    if string_eq(s, "reply") { return Some(SummaryScope::Reply); }
    if string_eq(s, "selection") { return Some(SummaryScope::Selection); }
    return None;
}

pub fn allow_scope_of(s: &str) -> Option<AllowScope> {
    if string_eq(s, "once") { return Some(AllowScope::Once); }
    if string_eq(s, "project") { return Some(AllowScope::Project); }
    return None;
}

fn path_ok(s: &str, absolute: bool) -> bool {
    return absolute && utf16_fits(s, path_cap());
}
fn id_present(value: &Option<String>) -> bool {
    match value {
        Some(s) => { return id_ok(s); }
        None => { return false; }
    }
}
fn optional_id(value: &TextField) -> bool {
    match value {
        TextField::Absent => { return true; }
        TextField::Text(s) => { return id_ok(s); }
        _ => { return false; }
    }
}
fn opaque_present(value: &Option<String>) -> bool {
    match value {
        Some(s) => { return s.len() > 0 && utf16_fits(s, opaque_cap()); }
        None => { return false; }
    }
}

// Look ahead only within the borrowed string. Zero is not a UTF-8 continuation byte.
fn peek(s: &str, i: usize, offset: usize) -> u8 {
    if i < s.len() && offset < s.len() - i { return s.as_bytes()[i + offset]; }
    return 0;
}

fn js_space(s: &str, i: usize) -> usize {
    let a: u8 = peek(s, i, 0);
    if (a >= 9 && a <= 13) || a == 32 { return 1; }
    let b: u8 = peek(s, i, 1);
    if a == 194 && b == 160 { return 2; }
    let c: u8 = peek(s, i, 2);
    if (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191) { return 3; }
    return 0;
}

fn control(s: &str, i: usize, a: u8) -> bool {
    let b: u8 = peek(s, i, 1);
    return a < 32 || a == 127 || (a == 194 && b >= 128 && b <= 159)
        || (a == 226 && b == 128 && (peek(s, i, 2) == 168 || peek(s, i, 2) == 169));
}

pub fn tag_name_clean(s: &str) -> TagName {
    let n: usize = s.len();
    let mut i: usize = 0;
    let mut start: usize = 0;
    let mut end: usize = 0;
    let mut span: i64 = 0;
    let mut pending: i64 = 0;
    let mut skip: usize = 0;
    while i < n {
        if skip > 0 {
            skip = skip - 1;
        } else {
            let a: u8 = s.as_bytes()[i];
            if control(s, i, a) { return TagName::Rejected; }
            let space: usize = js_space(s, i);
            if space > 0 {
                skip = space - 1;
                if end > 0 && pending <= tag_cap() { pending = pending + 1; }
            } else {
                if end == 0 { start = i; }
                let units: i64 = width(a);
                span = span + pending + units;
                if span > tag_cap() { return TagName::Rejected; }
                pending = 0;
                end = i + 1;
            }
        }
        i = i + 1;
    }
    if end == 0 { return TagName::Rejected; }
    return TagName::Clean(start, end);
}

fn letter(a: u8, lower: u8, upper: u8) -> bool {
    return a == lower || a == upper;
}
pub fn origin_ok(s: &str) -> bool {
    if s.len() < 8 || !utf16_fits(s, origin_cap()) { return false; }
    if !letter(s.as_bytes()[0], 104, 72) || !letter(s.as_bytes()[1], 116, 84)
        || !letter(s.as_bytes()[2], 116, 84) || !letter(s.as_bytes()[3], 112, 80) { return false; }
    let mut prefix: usize = 4;
    if letter(s.as_bytes()[4], 115, 83) { prefix = 5; }
    if s.len() <= prefix + 3 || s.as_bytes()[prefix] != 58
        || s.as_bytes()[prefix + 1] != 47 || s.as_bytes()[prefix + 2] != 47 { return false; }
    let mut i: usize = prefix + 3;
    while i < s.len() {
        let a: u8 = s.as_bytes()[i];
        if a == 47 || a == 63 || a == 35 || a == 64 || a == 92 || js_space(s, i) > 0 { return false; }
        i = i + 1;
    }
    return true;
}

fn alnum(a: u8) -> bool {
    return (a >= 48 && a <= 57) || (a >= 65 && a <= 90) || (a >= 97 && a <= 122);
}
fn model_ok(s: &str) -> bool {
    if s.len() == 0 || s.len() > model_cap() || !alnum(s.as_bytes()[0]) { return false; }
    let mut i: usize = 1;
    while i < s.len() {
        let a: u8 = s.as_bytes()[i];
        if !alnum(a) && a != 46 && a != 95 && a != 58 && a != 47 && a != 91 && a != 93 && a != 45 { return false; }
        i = i + 1;
    }
    return true;
}

fn origin_present(value: &Option<String>) -> bool {
    match value {
        Some(s) => { return origin_ok(s); }
        None => { return false; }
    }
}

pub fn paths_check(array: bool, paths: &Vec<PathItem>) -> Result<(), PathsFail> {
    if !array { return Err(PathsFail::Array); }
    let n: usize = paths.len();
    if n < 1 || n > attachments_cap() as usize { return Err(PathsFail::Count); }
    let mut i: usize = 0;
    while i < n {
        let p: &PathItem = &paths[i];
        match &p.value {
            None => { return Err(PathsFail::Item); }
            Some(s) => { if !path_ok(s, p.absolute) { return Err(PathsFail::Item); } }
        }
        i = i + 1;
    }
    return Ok(());
}

fn duplicate_session(targets: &Vec<Target>) -> bool {
    let n: usize = targets.len();
    let mut i: usize = 0;
    while i < n {
        let mut j: usize = 0;
        while j < i {
            let a: &Target = &targets[i];
            let b: &Target = &targets[j];
            match &a.session {
                Some(x) => {
                    match &b.session {
                        Some(y) => { if string_eq(x, y) { return true; } }
                        None => {}
                    }
                }
                None => {}
            }
            j = j + 1;
        }
        i = i + 1;
    }
    return false;
}

fn duplicate_request(targets: &Vec<Target>) -> bool {
    let n: usize = targets.len();
    let mut i: usize = 0;
    while i < n {
        let mut j: usize = 0;
        while j < i {
            let a: &Target = &targets[i];
            let b: &Target = &targets[j];
            match &a.request {
                Some(x) => {
                    match &b.request {
                        Some(y) => { if string_eq(x, y) { return true; } }
                        None => {}
                    }
                }
                None => {}
            }
            j = j + 1;
        }
        i = i + 1;
    }
    return false;
}

pub fn targets_check(array: bool, targets: &Vec<Target>) -> Result<(), TargetsFail> {
    if !array { return Err(TargetsFail::Array); }
    let n: usize = targets.len();
    if n < 1 || n > panes_cap() as usize { return Err(TargetsFail::Count); }
    let mut i: usize = 0;
    while i < n {
        let t: &Target = &targets[i];
        if !t.object { return Err(TargetsFail::Object); }
        if !id_present(&t.session) { return Err(TargetsFail::SessionId); }
        if !id_present(&t.request) { return Err(TargetsFail::RequestId); }
        match t.budget {
            SizeField::Other => { return Err(TargetsFail::BudgetSize); }
            _ => {}
        }
        match t.terminal {
            FlagField::Absent => {}
            FlagField::True => {}
            _ => { return Err(TargetsFail::Terminal); }
        }
        i = i + 1;
    }
    if duplicate_session(targets) { return Err(TargetsFail::DuplicateSession); }
    if duplicate_request(targets) { return Err(TargetsFail::DuplicateRequest); }
    return Ok(());
}

pub fn models_check(object: bool, models: &Vec<ModelEntry>) -> Result<(), ModelsFail> {
    if !object { return Err(ModelsFail::Object); }
    let n: usize = models.len();
    let mut i: usize = 0;
    while i < n {
        let m: &ModelEntry = &models[i];
        match engine_of(&m.engine) {
            None => { return Err(ModelsFail::Engine); }
            Some(_e) => {}
        }
        match &m.model {
            None => { return Err(ModelsFail::Model); }
            Some(s) => { if !model_ok(s) { return Err(ModelsFail::Model); } }
        }
        i = i + 1;
    }
    return Ok(());
}

pub fn multi_stage_add(object: bool, stage: &Option<String>, array: bool, paths: &Vec<PathItem>) -> Result<(), MultiFail> {
    if !object { return Err(MultiFail::Object); }
    if !id_present(stage) { return Err(MultiFail::StageId); }
    match paths_check(array, paths) {
        Err(fail) => { return Err(MultiFail::Paths(fail)); }
        Ok(()) => {}
    }
    return Ok(());
}

pub fn multi_stage_remove(object: bool, stage: &Option<String>, attachment: &Option<String>) -> Result<(), MultiFail> {
    if !object { return Err(MultiFail::Object); }
    if !id_present(stage) { return Err(MultiFail::StageId); }
    if !id_present(attachment) { return Err(MultiFail::AttachmentId); }
    return Ok(());
}

pub fn multi_stage_clear(object: bool, stage: &Option<String>) -> Result<(), MultiFail> {
    if !object { return Err(MultiFail::Object); }
    if !id_present(stage) { return Err(MultiFail::StageId); }
    return Ok(());
}

pub fn multi_send(object: bool, stage: &TextField, text: &TextField, array: bool, targets: &Vec<Target>) -> Result<(), MultiFail> {
    if !object { return Err(MultiFail::Object); }
    if !optional_id(stage) { return Err(MultiFail::StageId); }
    match text {
        TextField::Text(_s) => {}
        _ => { return Err(MultiFail::Text); }
    }
    match targets_check(array, targets) {
        Err(fail) => { return Err(MultiFail::Targets(fail)); }
        Ok(()) => {}
    }
    return Ok(());
}

pub fn create_tag(object: bool, name: &TextField, color: ColorField, session: &TextField) -> Result<(), TagFail> {
    if !object { return Err(TagFail::Object); }
    let mut clean: bool = false;
    match name {
        TextField::Text(s) => {
            match tag_name_clean(s) {
                TagName::Clean(_a, _b) => { clean = true; }
                TagName::Rejected => {}
            }
        }
        _ => { return Err(TagFail::NameType); }
    }
    match color {
        ColorField::Normalized => {}
        _ => { return Err(TagFail::Color); }
    }
    if !optional_id(session) { return Err(TagFail::SessionId); }
    if !clean { return Err(TagFail::NameContent); }
    return Ok(());
}

pub fn update_tag(object: bool, tag: &Option<String>, name: &TextField, color: ColorField) -> Result<(), TagFail> {
    if !object { return Err(TagFail::Object); }
    if !id_present(tag) { return Err(TagFail::TagId); }
    let mut named: bool = false;
    let mut clean: bool = true;
    match name {
        TextField::Absent => {}
        TextField::Null => { named = true; }
        TextField::Text(s) => {
            named = true;
            match tag_name_clean(s) {
                TagName::Clean(_a, _b) => {}
                TagName::Rejected => { clean = false; }
            }
        }
        TextField::Other => { return Err(TagFail::NameType); }
    }
    let mut colored: bool = false;
    match color {
        ColorField::Absent => {}
        ColorField::Normalized => { colored = true; }
        ColorField::Other => { return Err(TagFail::Color); }
    }
    if !named && !colored { return Err(TagFail::NothingToChange); }
    if !clean { return Err(TagFail::NameContent); }
    return Ok(());
}

pub fn delete_tag(object: bool, tag: &Option<String>) -> Result<(), TagFail> {
    if !object { return Err(TagFail::Object); }
    if !id_present(tag) { return Err(TagFail::TagId); }
    return Ok(());
}

pub fn set_session_tag(object: bool, session: &Option<String>, tag: &TextField) -> Result<(), TagFail> {
    if !object { return Err(TagFail::Object); }
    if !id_present(session) { return Err(TagFail::SessionId); }
    match tag {
        TextField::Null => {}
        TextField::Text(s) => { if !id_ok(s) { return Err(TagFail::TagId); } }
        _ => { return Err(TagFail::TagId); }
    }
    return Ok(());
}

pub fn reply_summary_list(object: bool, session: &Option<String>) -> Result<(), SummaryFail> {
    if !object { return Err(SummaryFail::Object); }
    if !id_present(session) { return Err(SummaryFail::SessionId); }
    return Ok(());
}

pub fn reply_summary_get(object: bool, session: &Option<String>, turn: &Option<String>) -> Result<(), SummaryFail> {
    if !object { return Err(SummaryFail::Object); }
    if !id_present(session) { return Err(SummaryFail::SessionId); }
    if !id_present(turn) { return Err(SummaryFail::TurnId); }
    return Ok(());
}

pub fn reply_summary_run(object: bool, session: &Option<String>, turn: &TextField, scope: &TextField, text: &TextField,
                         refresh: FlagField) -> Result<(), SummaryFail> {
    if !object { return Err(SummaryFail::Object); }
    if !id_present(session) { return Err(SummaryFail::SessionId); }
    if !optional_id(turn) { return Err(SummaryFail::TurnId); }
    let mut chosen: SummaryScope = SummaryScope::Reply;
    match scope {
        TextField::Absent => {}
        TextField::Text(s) => {
            match scope_of(s) {
                Some(named) => { chosen = named; }
                None => { return Err(SummaryFail::Scope); }
            }
        }
        _ => { return Err(SummaryFail::Scope); }
    }
    let mut has_text: bool = false;
    match text {
        TextField::Absent => {}
        TextField::Text(_s) => { has_text = true; }
        _ => { return Err(SummaryFail::TextType); }
    }
    match refresh {
        FlagField::Other => { return Err(SummaryFail::Refresh); }
        _ => {}
    }
    match chosen {
        SummaryScope::Selection => { if !has_text { return Err(SummaryFail::SelectionText); } }
        SummaryScope::Reply => { if has_text { return Err(SummaryFail::ReplyText); } }
    }
    return Ok(());
}

pub fn reply_summary_delete(object: bool, session: &Option<String>, turn: &Option<String>, id: &Option<String>) -> Result<(), SummaryFail> {
    if !object { return Err(SummaryFail::Object); }
    if !id_present(session) { return Err(SummaryFail::SessionId); }
    if !id_present(turn) { return Err(SummaryFail::TurnId); }
    if !id_present(id) { return Err(SummaryFail::Id); }
    return Ok(());
}

pub fn reply_summary_settings_set(object: bool, plain: bool, models: &Vec<ModelEntry>) -> Result<(), SummaryFail> {
    if !object { return Err(SummaryFail::Object); }
    match models_check(plain, models) {
        Err(fail) => { return Err(SummaryFail::Models(fail)); }
        Ok(()) => {}
    }
    return Ok(());
}

pub fn browser_origins(object: bool, action: Option<BrowserAction>, folder: &Option<String>, folder_absolute: bool,
                       origin: &Option<String>, scope: Option<AllowScope>, session: &Option<String>,
                       turn: &Option<String>, attempt: &Option<String>, risk: Option<Risk>) -> Result<(), BrowserFail> {
    if !object { return Err(BrowserFail::Object); }
    match action {
        None => { return Err(BrowserFail::Unsupported); }
        Some(kind) => {
            match folder {
                None => { return Err(BrowserFail::Folder); }
                Some(f) => { if !path_ok(f, folder_absolute) { return Err(BrowserFail::Folder); } }
            }
            match kind {
                BrowserAction::List => { return Ok(()); }
                BrowserAction::Remove => {
                    if !origin_present(origin) { return Err(BrowserFail::Origin); }
                    return Ok(());
                }
                BrowserAction::RemoveGrant => {
                    if !origin_present(origin) { return Err(BrowserFail::Origin); }
                    match risk {
                        None => { return Err(BrowserFail::Risk); }
                        Some(_r) => {}
                    }
                    return Ok(());
                }
                BrowserAction::AllowBlocked => {
                    if !origin_present(origin) { return Err(BrowserFail::Origin); }
                    match scope {
                        None => { return Err(BrowserFail::Scope); }
                        Some(_s) => {}
                    }
                    if !opaque_present(session) { return Err(BrowserFail::SessionId); }
                    if !opaque_present(turn) { return Err(BrowserFail::TurnId); }
                    if !opaque_present(attempt) { return Err(BrowserFail::AttemptId); }
                    return Ok(());
                }
            }
        }
    }
}
