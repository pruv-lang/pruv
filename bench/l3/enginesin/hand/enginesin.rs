// Lair dc75b4738. UUID checks and UTF-16 counting follow bench/l3/viewinput.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenMode { Fork, Same }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListShape { Absent, NotArray, Array }
#[derive(Clone, Debug)]
pub enum TextField { Absent, Text(String), Other }
#[derive(Clone, Debug)]
pub enum PathField { Absent, Null, Text(String), Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailField { Absent, True, Other }
#[derive(Clone, Debug)]
pub struct FolderPath { pub text: String, pub absolute: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineFail { Object, Engine }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathFail { Object, Engine, Path }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobFail { Engine, Job }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListFail { Object, Shape, Count, Engine }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchFail { Empty, Long }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFail { Source, Folder, Thread, Mode, Account }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeOverFail { Session, Request, Path }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailFail { Object, Detail }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnloadFail { Provider, Model, Url }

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

pub fn mode_of(s: &str) -> Option<OpenMode> {
    if s == "fork" { return Some(OpenMode::Fork); }
    if s == "same" { return Some(OpenMode::Same); }
    return None;
}

fn digit(c: u8) -> bool { return c >= 48 && c <= 57; }
pub fn alnum(c: u8) -> bool { return digit(c) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122); }

pub fn thread_byte(c: u8) -> bool { return alnum(c) || c == 95 || c == 46 || c == 45; }

pub fn model_byte(c: u8) -> bool { return thread_byte(c) || c == 58 || c == 47 || c == 91 || c == 93; }

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    return digit(c) || (c >= 97 && c <= 102) || (c >= 65 && c <= 70);
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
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

fn no_nul(s: &str) -> bool {
    let n: usize = s.len();
    let mut i: usize = 0;
    while i < n {
        if s.as_bytes()[i] == 0 { return false; }
        i = i + 1;
    }
    return true;
}

fn source_ok(source: &str) -> bool {
    return source.len() > 0 && utf16_fits(source, 80);
}

fn folder_ok(folder: &str, absolute: bool) -> bool {
    return absolute && utf16_fits(folder, 8192);
}

pub fn batch_id_ok(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, 100);
}

pub fn thread_id_ok(s: &str) -> bool {
    let n: usize = s.len();
    if n == 0 || n > 200 { return false; }
    let mut i: usize = 0;
    while i < n {
        if !thread_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn model_ok(s: &str) -> bool {
    let n: usize = s.len();
    if n == 0 || n > 128 || !alnum(s.as_bytes()[0]) { return false; }
    let mut i: usize = 1;
    while i < n {
        if !model_byte(s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

// Ok(None): no engine field.
pub fn check_engine(object: bool, engine: &TextField) -> Result<Option<Engine>, EngineFail> {
    if !object { return Err(EngineFail::Object); }
    match engine {
        TextField::Absent => { return Ok(None); }
        TextField::Text(v) => {
            match engine_of(v) { Some(e) => { return Ok(Some(e)); } None => { return Err(EngineFail::Engine); } }
        }
        TextField::Other => { return Err(EngineFail::Engine); }
    }
}

// Null reverts the path.
pub fn engine_path(object: bool, engine: &str, path: &PathField) -> Result<(), PathFail> {
    if !object { return Err(PathFail::Object); }
    match engine_of(engine) { None => { return Err(PathFail::Engine); } Some(_e) => {} }
    match path {
        PathField::Null => { return Ok(()); }
        PathField::Text(v) => {
            if utf16_fits(v, 4096) && no_nul(v) { return Ok(()); }
            return Err(PathFail::Path);
        }
        PathField::Absent => { return Err(PathFail::Path); }
        PathField::Other => { return Err(PathFail::Path); }
    }
}

pub fn engine_install(engine: &str) -> Result<Engine, EngineFail> {
    match engine_of(engine) { Some(e) => { return Ok(e); } None => { return Err(EngineFail::Engine); } }
}

pub fn engine_install_cancel(engine: &str, job: &str) -> Result<(), JobFail> {
    match engine_of(engine) { None => { return Err(JobFail::Engine); } Some(_e) => {} }
    if !id_ok(job) { return Err(JobFail::Job); }
    return Ok(());
}

pub fn engine_update(engine: &str) -> Result<Engine, EngineFail> {
    match engine_of(engine) { Some(e) => { return Ok(e); } None => { return Err(EngineFail::Engine); } }
}

pub fn engine_update_cancel(engine: &str, job: &str) -> Result<(), JobFail> {
    match engine_of(engine) { None => { return Err(JobFail::Engine); } Some(_e) => {} }
    if !id_ok(job) { return Err(JobFail::Job); }
    return Ok(());
}

// The first copy of each engine, in order. Result<Vec<Engine>, _> is refused (LMAPPLAN181-G1), so the check is
// engine_update_all.
pub fn engines_of(engines: &[String]) -> Vec<Engine> {
    let n: usize = engines.len();
    let mut out: Vec<Engine> = Vec::with_capacity(n);
    let mut i: usize = 0;
    while i < n {
        match engine_of(&engines[i]) {
            None => {}
            Some(e) => {
                let mut seen: bool = false;
                let mut j: usize = 0;
                while j < out.len() {
                    if out[j] == e { seen = true; }
                    j = j + 1;
                }
                if !seen { out.push(e); }
            }
        }
        i = i + 1;
    }
    return out;
}

pub fn engine_update_all(object: bool, shape: ListShape, engines: &[String]) -> Result<(), ListFail> {
    if !object { return Err(ListFail::Object); }
    match shape {
        ListShape::Absent => { return Ok(()); }
        ListShape::NotArray => { return Err(ListFail::Shape); }
        ListShape::Array => {}
    }
    let n: usize = engines.len();
    if n > 10 { return Err(ListFail::Count); }
    let mut i: usize = 0;
    while i < n {
        match engine_of(&engines[i]) { None => { return Err(ListFail::Engine); } Some(_e) => {} }
        i = i + 1;
    }
    return Ok(());
}

pub fn engine_update_all_cancel(batch: &str) -> Result<(), BatchFail> {
    if batch.len() == 0 { return Err(BatchFail::Empty); }
    if !batch_id_ok(batch) { return Err(BatchFail::Long); }
    return Ok(());
}

pub fn engine_import_list(source: &str, folder: &FolderPath) -> Result<(), ImportFail> {
    if !source_ok(source) { return Err(ImportFail::Source); }
    if !folder_ok(&folder.text, folder.absolute) { return Err(ImportFail::Folder); }
    return Ok(());
}

// account: Text is a value the host accepted as an account id, Other one it refused.
pub fn engine_import_open(source: &str, folder: &FolderPath, thread: &str, mode: Option<OpenMode>, account: &TextField) -> Result<(), ImportFail> {
    if !source_ok(source) { return Err(ImportFail::Source); }
    if !folder_ok(&folder.text, folder.absolute) { return Err(ImportFail::Folder); }
    if !thread_id_ok(thread) { return Err(ImportFail::Thread); }
    match mode { None => { return Err(ImportFail::Mode); } Some(_m) => {} }
    match account {
        TextField::Other => { return Err(ImportFail::Account); }
        _ => { return Ok(()); }
    }
}

pub fn session_take_over(session: &str, request: &str, project: &FolderPath) -> Result<(), TakeOverFail> {
    if !id_ok(session) { return Err(TakeOverFail::Session); }
    if !id_ok(request) { return Err(TakeOverFail::Request); }
    if !folder_ok(&project.text, project.absolute) { return Err(TakeOverFail::Path); }
    return Ok(());
}

// Ok(true) keeps `detail`.
pub fn system_resources(object: bool, detail: DetailField) -> Result<bool, DetailFail> {
    if !object { return Err(DetailFail::Object); }
    match detail {
        DetailField::Absent => { return Ok(false); }
        DetailField::True => { return Ok(true); }
        DetailField::Other => { return Err(DetailFail::Detail); }
    }
}

// Ok(true) keeps `baseUrl`.
pub fn local_model_unload(provider_ok: bool, model: &str, url: &TextField) -> Result<bool, UnloadFail> {
    if !provider_ok { return Err(UnloadFail::Provider); }
    if !model_ok(model) { return Err(UnloadFail::Model); }
    match url {
        TextField::Absent => { return Ok(false); }
        TextField::Text(v) => {
            if utf16_fits(v, 2048) { return Ok(true); }
            return Err(UnloadFail::Url);
        }
        TextField::Other => { return Err(UnloadFail::Url); }
    }
}
