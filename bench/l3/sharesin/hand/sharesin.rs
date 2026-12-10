#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListShape { Absent, NotArray, Array }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListRule { TurnId, AsciiId, ShortText, IncludeText, PathText }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListFail { Shape, Item, Length }
#[derive(Clone, Debug, PartialEq)]
pub enum TextField { Absent, Text(String), Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrueField { Absent, True, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoolField { Absent, Bool, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RevisionField { Absent, Finite, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldType { Absent, Text, Number, Object, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base { Number, Text, Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CopyField { Absent, Copy(Base, bool), Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DaysField { Absent, Number(i64, bool), Other }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExpiryDays { One, Seven, Thirty }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick { Create, Copy, Skip, Overwrite, Append }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selection { Notes, Boards, Folder, Sessions, Skills, Mcp, PaneSets }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side { In, Out }
#[derive(Clone, Debug, PartialEq)]
pub struct ShareFile { pub object: bool, pub turn: Option<String>, pub path: Option<String>, pub now: TrueField }
#[derive(Clone, Debug, PartialEq)]
pub struct PaneRecord { pub object: bool, pub id: Option<String>, pub name: FieldType, pub layout: FieldType, pub auto: FieldType, pub copy: CopyField }
#[derive(Clone, Debug, PartialEq)]
pub struct Choice { pub object: bool, pub key: Option<String>, pub value: Option<String> }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PreviewFail { Object, SessionId, Turns, TurnId, Files, FileObject, FileTurnId, FilePath, FileNow }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShareCreateFail { Object, DraftId, Days, Mask, Confirm }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShareListFail { Object, SessionId }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShareRevokeFail { Object, Id }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CopyFail { Object, Base, Depth }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaneFail { Object, Records, Item, Id, Name, Layout, Auto, CopyObject, CopyBase, CopyDepth, Length, Removed, RemovedItem, RemovedLength, Order, OrderItem, OrderLength, Revision }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExportFail { Object, Selection, NoteIds, BoardId, CardIds, FolderPath, Include, Git, ExportId, SessionIds, WithChildren, SkillFolders, McpIds, PaneSetIds }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InspectFail { Object, PackageId, Target }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiscardFail { Object, PackageId, Side }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IdFail { Object, Id }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum QueryFail { Object, Query }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ApplyFail { Object, PackageId, Choices, ChoiceObject, Key, Value, Length, Confirmed, BoardTarget, ProjectTarget, Target }

fn str_len(s: &str) -> i64 { s.len() as i64 }
fn byte(s: &str, i: usize) -> u8 { s.as_bytes()[i] }
fn string_eq(a: &str, b: &str) -> bool { a == b }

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

pub fn turn_max() -> usize
{
    return 100;
}

pub fn files_max() -> usize
{
    return 20;
}

pub fn pane_max() -> usize
{
    return 64;
}

pub fn choice_max() -> usize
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

fn id_field(field: &TextField) -> bool
{
    match field {
        TextField::Text(value) => { return id_ok(value); }
        _ => { return false; }
    }
}

fn ascii_field(field: &TextField, low: i64, high: i64) -> bool
{
    match field {
        TextField::Text(value) => { return ascii_ok(value, low, high, false); }
        _ => { return false; }
    }
}

fn path_field(field: &TextField) -> bool
{
    match field {
        TextField::Text(value) => { return text_ok(value, 1, path_max()); }
        _ => { return false; }
    }
}

fn optional_ascii(field: &TextField) -> bool
{
    match field {
        TextField::Absent => { return true; }
        _ => { return ascii_field(field, 1, 200); }
    }
}

fn optional_path(field: &TextField) -> bool
{
    match field {
        TextField::Absent => { return true; }
        _ => { return path_field(field); }
    }
}

fn item_ok(s: &str, rule: ListRule) -> bool
{
    match rule {
        ListRule::TurnId => { return id_ok(s); }
        ListRule::AsciiId => { return ascii_ok(s, 1, 200, false); }
        ListRule::ShortText => { return text_ok(s, 1, 200); }
        ListRule::IncludeText => { return text_ok(s, 1, 1024); }
        ListRule::PathText => { return text_ok(s, 1, path_max()); }
    }
}

fn text_list(shape: ListShape, items: &Vec<String>, min: usize, max: usize, rule: ListRule) -> Result<(), ListFail>
{
    match shape {
        ListShape::Array => {}
        _ => { return Err(ListFail::Shape); }
    }
    let mut i: usize = 0;
    while i < items.len() {
        if !item_ok(&items[i], rule) { return Err(ListFail::Item); }
        i = i + 1;
    }
    if items.len() < min || items.len() > max { return Err(ListFail::Length); }
    return Ok(());
}

fn list_ok(shape: ListShape, items: &Vec<String>, min: usize, max: usize, rule: ListRule) -> bool
{
    match text_list(shape, items, min, max, rule) {
        Ok(()) => { return true; }
        Err(_fail) => { return false; }
    }
}

fn optional_list_ok(shape: ListShape, items: &Vec<String>, min: usize, max: usize, rule: ListRule) -> bool
{
    match shape {
        ListShape::Absent => { return true; }
        _ => { return list_ok(shape, items, min, max, rule); }
    }
}

fn share_turns(shape: ListShape, turns: &Vec<String>, original_len: usize) -> Result<(), PreviewFail>
{
    match shape {
        ListShape::Array => {}
        _ => { return Err(PreviewFail::Turns); }
    }
    if original_len > turn_max() { return Err(PreviewFail::Turns); }
    if !list_ok(shape, turns, 0, turn_max(), ListRule::TurnId) { return Err(PreviewFail::TurnId); }
    return Ok(());
}

fn share_file(file: &ShareFile) -> Result<(), PreviewFail>
{
    if !file.object { return Err(PreviewFail::FileObject); }
    match &file.turn {
        None => { return Err(PreviewFail::FileTurnId); }
        Some(turn) => { if !id_ok(turn) { return Err(PreviewFail::FileTurnId); } }
    }
    match &file.path {
        None => { return Err(PreviewFail::FilePath); }
        Some(path) => { if !text_ok(path, 1, 4096) { return Err(PreviewFail::FilePath); } }
    }
    match file.now {
        TrueField::Other => { return Err(PreviewFail::FileNow); }
        _ => { return Ok(()); }
    }
}

pub fn share_preview(object: bool, session: &TextField, turns_shape: ListShape, turns: &Vec<String>, turns_len: usize, files_shape: ListShape, files: &Vec<ShareFile>, files_len: usize) -> Result<(), PreviewFail>
{
    if !object { return Err(PreviewFail::Object); }
    if !id_field(session) { return Err(PreviewFail::SessionId); }
    match share_turns(turns_shape, turns, turns_len) {
        Ok(()) => {}
        Err(fail) => { return Err(fail); }
    }
    match files_shape {
        ListShape::Array => {}
        _ => { return Err(PreviewFail::Files); }
    }
    if files_len > files_max() { return Err(PreviewFail::Files); }
    let mut i: usize = 0;
    while i < files.len() {
        match share_file(&files[i]) {
            Ok(()) => {}
            Err(fail) => { return Err(fail); }
        }
        i = i + 1;
    }
    return Ok(());
}

pub fn days_of(days: DaysField) -> Option<ExpiryDays>
{
    match days {
        DaysField::Number(value, integer) => {
            if !integer { return None; }
            if value == 1 { return Some(ExpiryDays::One); }
            if value == 7 { return Some(ExpiryDays::Seven); }
            if value == 30 { return Some(ExpiryDays::Thirty); }
            return None;
        }
        _ => { return None; }
    }
}

pub fn share_create(object: bool, draft: &TextField, days: DaysField, mask: BoolField, confirm: TrueField) -> Result<(), ShareCreateFail>
{
    if !object { return Err(ShareCreateFail::Object); }
    if !ascii_field(draft, 8, 64) { return Err(ShareCreateFail::DraftId); }
    match days_of(days) {
        None => { return Err(ShareCreateFail::Days); }
        Some(_days) => {}
    }
    match mask {
        BoolField::Bool => {}
        _ => { return Err(ShareCreateFail::Mask); }
    }
    match confirm {
        TrueField::Other => { return Err(ShareCreateFail::Confirm); }
        _ => { return Ok(()); }
    }
}

pub fn share_list(object: bool, session: &TextField) -> Result<(), ShareListFail>
{
    if !object { return Err(ShareListFail::Object); }
    match session {
        TextField::Absent => { return Ok(()); }
        _ => {
            if !id_field(session) { return Err(ShareListFail::SessionId); }
            return Ok(());
        }
    }
}

pub fn share_revoke(object: bool, id: &TextField) -> Result<(), ShareRevokeFail>
{
    if !object { return Err(ShareRevokeFail::Object); }
    if !ascii_field(id, 22, 22) { return Err(ShareRevokeFail::Id); }
    return Ok(());
}

pub fn pane_copy(copy: CopyField) -> Result<(), CopyFail>
{
    match copy {
        CopyField::Copy(base, depth_ok) => {
            match base {
                Base::Other => { return Err(CopyFail::Base); }
                _ => {}
            }
            if !depth_ok { return Err(CopyFail::Depth); }
            return Ok(());
        }
        _ => { return Err(CopyFail::Object); }
    }
}

fn pane_record(record: &PaneRecord) -> Result<(), PaneFail>
{
    if !record.object { return Err(PaneFail::Item); }
    match &record.id {
        None => { return Err(PaneFail::Id); }
        Some(id) => { if !text_ok(id, 1, 200) { return Err(PaneFail::Id); } }
    }
    match record.name {
        FieldType::Text => {}
        _ => { return Err(PaneFail::Name); }
    }
    match record.layout {
        FieldType::Object => {}
        _ => { return Err(PaneFail::Layout); }
    }
    match record.auto {
        FieldType::Absent => {}
        FieldType::Number => {}
        _ => { return Err(PaneFail::Auto); }
    }
    match record.copy {
        CopyField::Absent => { return Ok(()); }
        _ => {
            match pane_copy(record.copy) {
                Ok(()) => { return Ok(()); }
                Err(fail) => {
                    match fail {
                        CopyFail::Object => { return Err(PaneFail::CopyObject); }
                        CopyFail::Base => { return Err(PaneFail::CopyBase); }
                        CopyFail::Depth => { return Err(PaneFail::CopyDepth); }
                    }
                }
            }
        }
    }
}

fn pane_records(shape: ListShape, records: &Vec<PaneRecord>) -> Result<(), PaneFail>
{
    match shape {
        ListShape::Array => {}
        _ => { return Err(PaneFail::Records); }
    }
    let mut i: usize = 0;
    while i < records.len() {
        match pane_record(&records[i]) {
            Ok(()) => {}
            Err(fail) => { return Err(fail); }
        }
        i = i + 1;
    }
    if records.len() > pane_max() { return Err(PaneFail::Length); }
    return Ok(());
}

pub fn pane_sets_import(object: bool, shape: ListShape, records: &Vec<PaneRecord>) -> Result<(), PaneFail>
{
    if !object { return Err(PaneFail::Object); }
    return pane_records(shape, records);
}

fn pane_removed(shape: ListShape, removed: &Vec<String>) -> Result<(), PaneFail>
{
    match shape {
        ListShape::Absent => { return Ok(()); }
        _ => {
            match text_list(shape, removed, 0, pane_max(), ListRule::ShortText) {
                Ok(()) => { return Ok(()); }
                Err(fail) => {
                    match fail {
                        ListFail::Shape => { return Err(PaneFail::Removed); }
                        ListFail::Item => { return Err(PaneFail::RemovedItem); }
                        ListFail::Length => { return Err(PaneFail::RemovedLength); }
                    }
                }
            }
        }
    }
}

fn pane_order(shape: ListShape, order: &Vec<String>) -> Result<(), PaneFail>
{
    match shape {
        ListShape::Absent => { return Ok(()); }
        _ => {
            match text_list(shape, order, 0, pane_max(), ListRule::ShortText) {
                Ok(()) => { return Ok(()); }
                Err(fail) => {
                    match fail {
                        ListFail::Shape => { return Err(PaneFail::Order); }
                        ListFail::Item => { return Err(PaneFail::OrderItem); }
                        ListFail::Length => { return Err(PaneFail::OrderLength); }
                    }
                }
            }
        }
    }
}

pub fn pane_sets_save(object: bool, upsert: ListShape, records: &Vec<PaneRecord>, removed_shape: ListShape, removed: &Vec<String>, order_shape: ListShape, order: &Vec<String>, revision: RevisionField) -> Result<(), PaneFail>
{
    if !object { return Err(PaneFail::Object); }
    match upsert {
        ListShape::Absent => {}
        _ => {
            match pane_records(upsert, records) {
                Ok(()) => {}
                Err(fail) => { return Err(fail); }
            }
        }
    }
    match pane_removed(removed_shape, removed) {
        Ok(()) => {}
        Err(fail) => { return Err(fail); }
    }
    match pane_order(order_shape, order) {
        Ok(()) => {}
        Err(fail) => { return Err(fail); }
    }
    match revision {
        RevisionField::Other => { return Err(PaneFail::Revision); }
        _ => { return Ok(()); }
    }
}

pub fn selection_of(s: &str) -> Option<Selection>
{
    if string_eq(s, "notes") { return Some(Selection::Notes); }
    if string_eq(s, "boards") { return Some(Selection::Boards); }
    if string_eq(s, "folder") { return Some(Selection::Folder); }
    if string_eq(s, "sessions") { return Some(Selection::Sessions); }
    if string_eq(s, "skills") { return Some(Selection::Skills); }
    if string_eq(s, "mcp") { return Some(Selection::Mcp); }
    if string_eq(s, "pane-sets") { return Some(Selection::PaneSets); }
    return None;
}

fn export_folder(shape: ListShape, items: &Vec<String>, path: &TextField, git: BoolField, export_id: &TextField) -> Result<(), ExportFail>
{
    if !path_field(path) { return Err(ExportFail::FolderPath); }
    if !optional_list_ok(shape, items, 0, 10000, ListRule::IncludeText) { return Err(ExportFail::Include); }
    match git {
        BoolField::Bool => {}
        _ => { return Err(ExportFail::Git); }
    }
    if !optional_ascii(export_id) { return Err(ExportFail::ExportId); }
    return Ok(());
}

fn export_sessions(shape: ListShape, items: &Vec<String>, children: BoolField) -> Result<(), ExportFail>
{
    if !list_ok(shape, items, 1, 10000, ListRule::AsciiId) { return Err(ExportFail::SessionIds); }
    match children {
        BoolField::Other => { return Err(ExportFail::WithChildren); }
        _ => { return Ok(()); }
    }
}

pub fn transfer_export(object: bool, selection: Option<Selection>, all: bool, shape: ListShape, items: &Vec<String>, primary: &TextField, git: BoolField, export_id: &TextField, children: BoolField) -> Result<(), ExportFail>
{
    if !object { return Err(ExportFail::Object); }
    match selection {
        None => { return Err(ExportFail::Selection); }
        Some(kind) => {
            match kind {
                Selection::Notes => {
                    if !all && !list_ok(shape, items, 0, 10000, ListRule::AsciiId) { return Err(ExportFail::NoteIds); }
                    return Ok(());
                }
                Selection::Boards => {
                    if !ascii_field(primary, 1, 200) { return Err(ExportFail::BoardId); }
                    if !optional_list_ok(shape, items, 0, 10000, ListRule::AsciiId) { return Err(ExportFail::CardIds); }
                    return Ok(());
                }
                Selection::Folder => { return export_folder(shape, items, primary, git, export_id); }
                Selection::Sessions => { return export_sessions(shape, items, children); }
                Selection::Skills => {
                    if !list_ok(shape, items, 1, 64, ListRule::PathText) { return Err(ExportFail::SkillFolders); }
                    return Ok(());
                }
                Selection::Mcp => {
                    if !list_ok(shape, items, 1, 32, ListRule::AsciiId) { return Err(ExportFail::McpIds); }
                    return Ok(());
                }
                Selection::PaneSets => {
                    if !list_ok(shape, items, 1, 9, ListRule::AsciiId) { return Err(ExportFail::PaneSetIds); }
                    return Ok(());
                }
            }
        }
    }
}

pub fn transfer_inspect(object: bool, package: &TextField, target: &TextField) -> Result<(), InspectFail>
{
    if !object { return Err(InspectFail::Object); }
    if !ascii_field(package, 1, 200) { return Err(InspectFail::PackageId); }
    if !optional_path(target) { return Err(InspectFail::Target); }
    return Ok(());
}

pub fn side_of(s: &str) -> Option<Side>
{
    if string_eq(s, "in") { return Some(Side::In); }
    if string_eq(s, "out") { return Some(Side::Out); }
    return None;
}

pub fn transfer_discard(object: bool, package: &TextField, side: Option<Side>) -> Result<(), DiscardFail>
{
    if !object { return Err(DiscardFail::Object); }
    if !ascii_field(package, 1, 200) { return Err(DiscardFail::PackageId); }
    match side {
        None => { return Err(DiscardFail::Side); }
        Some(_side) => { return Ok(()); }
    }
}

pub fn transfer_export_cancel(object: bool, id: &TextField) -> Result<(), IdFail>
{
    if !object { return Err(IdFail::Object); }
    if !ascii_field(id, 1, 200) { return Err(IdFail::Id); }
    return Ok(());
}

pub fn transfer_undo(object: bool, id: &TextField) -> Result<(), IdFail>
{
    if !object { return Err(IdFail::Object); }
    if !ascii_field(id, 1, 200) { return Err(IdFail::Id); }
    return Ok(());
}

pub fn transfer_skill_candidates(object: bool, query: &TextField) -> Result<(), QueryFail>
{
    if !object { return Err(QueryFail::Object); }
    match query {
        TextField::Absent => { return Ok(()); }
        TextField::Text(value) => {
            if !utf16_fits(value, path_max()) { return Err(QueryFail::Query); }
            return Ok(());
        }
        TextField::Other => { return Err(QueryFail::Query); }
    }
}

pub fn pick_of(s: &str) -> Option<Pick>
{
    if string_eq(s, "create") { return Some(Pick::Create); }
    if string_eq(s, "copy") { return Some(Pick::Copy); }
    if string_eq(s, "skip") { return Some(Pick::Skip); }
    if string_eq(s, "overwrite") { return Some(Pick::Overwrite); }
    if string_eq(s, "append") { return Some(Pick::Append); }
    return None;
}

fn choice_ok(choice: &Choice) -> Result<(), ApplyFail>
{
    if !choice.object { return Err(ApplyFail::ChoiceObject); }
    match &choice.key {
        None => { return Err(ApplyFail::Key); }
        Some(key) => { if !utf16_fits(key, 500) { return Err(ApplyFail::Key); } }
    }
    match &choice.value {
        None => { return Err(ApplyFail::Value); }
        Some(value) => {
            match pick_of(value) {
                None => { return Err(ApplyFail::Value); }
                Some(_pick) => { return Ok(()); }
            }
        }
    }
}

pub fn choices_check(shape: ListShape, choices: &Vec<Choice>) -> Result<(), ApplyFail>
{
    match shape {
        ListShape::Array => {}
        _ => { return Err(ApplyFail::Choices); }
    }
    let mut i: usize = 0;
    while i < choices.len() {
        match choice_ok(&choices[i]) {
            Ok(()) => {}
            Err(fail) => { return Err(fail); }
        }
        i = i + 1;
    }
    if choices.len() > choice_max() { return Err(ApplyFail::Length); }
    return Ok(());
}

pub fn transfer_apply(object: bool, package: &TextField, shape: ListShape, choices: &Vec<Choice>, confirmed: TrueField, board: &TextField, project: &TextField, target: &TextField) -> Result<(), ApplyFail>
{
    if !object { return Err(ApplyFail::Object); }
    if !ascii_field(package, 1, 200) { return Err(ApplyFail::PackageId); }
    match choices_check(shape, choices) {
        Ok(()) => {}
        Err(fail) => { return Err(fail); }
    }
    match confirmed {
        TrueField::True => {}
        _ => { return Err(ApplyFail::Confirmed); }
    }
    if !optional_ascii(board) { return Err(ApplyFail::BoardTarget); }
    if !optional_ascii(project) { return Err(ApplyFail::ProjectTarget); }
    if !optional_path(target) { return Err(ApplyFail::Target); }
    return Ok(());
}
