// Hand Rust for the field-shape verdicts of Lair's project group and saved filter readers at dc75b4738.
// Same types, functions and function order as root.pruv.
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterState { Attention, Running, Unread, Failed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity { Today, Week, Month }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupRef { NoGroup, Id }
/// A `name` slot. `Read` carries `name_ok` over the raw text and the trimmed view the host borrows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameField { Absent, Wrong, Read(bool) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveField { Absent, Up, Down, Wrong }
/// set-project-group's required but nullable `groupId`.
#[derive(Clone, Debug)]
pub enum GroupField { Absent, Null, Id(String), Wrong }
#[derive(Clone, Debug)]
pub enum TextField { Absent, Wrong, Text(String) }
/// An optional list of strings; the items travel next to it and are empty unless `Items`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListShape { Absent, Wrong, Items }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleField { Absent, Wrong, Object }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupVerdict { Reject, Accept, NameError, GroupChangeError, FilterChangeError }

pub fn digit(c: u8) -> bool { c >= 48 && c <= 57 }

pub fn lower_hex(c: u8) -> bool { digit(c) || (c >= 97 && c <= 102) }

pub fn id_byte(i: usize, c: u8) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 { return c == 45; }
    lower_hex(c) || (c >= 65 && c <= 70)
}

pub fn id_ok(s: &str) -> bool {
    if s.len() != 36 { return false; }
    let b = s.as_bytes();
    let mut i: usize = 0;
    while i < 36 {
        let c = b[i];
        if !id_byte(i, c) { return false; }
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
    let n = s.len();
    if n <= max { return true; }
    let b = s.as_bytes();
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c = b[i];
        let w = width(c);
        if w > max - units { return false; }
        units += w;
        i += 1;
    }
    true
}

pub fn has_control(s: &str) -> bool {
    let n = s.len();
    let b = s.as_bytes();
    let mut i: usize = 0;
    while i < n {
        let c = b[i];
        if c < 32 || c == 127 { return true; }
        if c == 194 && n - i >= 2 && b[i + 1] >= 128 && b[i + 1] <= 159 { return true; }
        if c == 226 && n - i >= 3 && b[i + 1] == 128 && (b[i + 2] == 168 || b[i + 2] == 169) { return true; }
        i += 1;
    }
    false
}

fn space_width(s: &str, i: usize, end: usize) -> usize {
    let t = s.as_bytes();
    let c = t[i];
    if (c >= 9 && c <= 13) || c == 32 { return 1; }
    if end - i >= 2 && c == 194 && t[i + 1] == 160 { return 2; }
    if end - i < 3 { return 0; }
    let b = t[i + 1];
    let d = t[i + 2];
    if (c == 225 && b == 154 && d == 128)
        || (c == 226 && b == 128 && ((d >= 128 && d <= 138) || d == 168 || d == 169 || d == 175))
        || (c == 226 && b == 129 && d == 159)
        || (c == 227 && b == 128 && d == 128)
        || (c == 239 && b == 187 && d == 191) { return 3; }
    0
}

pub fn trim_lo(s: &str) -> usize {
    let n = s.len();
    let mut lo: usize = 0;
    while lo < n {
        let w = space_width(s, lo, n);
        if w == 0 { return lo; }
        lo += w;
    }
    lo
}

pub fn trim_hi(s: &str, lo: usize) -> usize {
    let mut hi = s.len();
    while hi > lo {
        if hi - lo >= 3 && space_width(s, hi - 3, hi) == 3 { hi -= 3; }
        else if hi - lo >= 2 && space_width(s, hi - 2, hi) == 2 { hi -= 2; }
        else if space_width(s, hi - 1, hi) == 1 { hi -= 1; }
        else { return hi; }
    }
    hi
}

pub fn name_ok(raw: &str, trimmed: &str) -> bool {
    !has_control(raw) && trimmed.len() != 0 && utf16_fits(trimmed, 40)
}

pub fn state_of(s: &str) -> Option<FilterState> {
    if s == "attention" { return Some(FilterState::Attention); }
    if s == "running" { return Some(FilterState::Running); }
    if s == "unread" { return Some(FilterState::Unread); }
    if s == "failed" { return Some(FilterState::Failed); }
    None
}

pub fn activity_of(s: &str) -> Option<Activity> {
    if s == "today" { return Some(Activity::Today); }
    if s == "7d" { return Some(Activity::Week); }
    if s == "30d" { return Some(Activity::Month); }
    None
}

pub fn group_ref(s: &str) -> Option<GroupRef> {
    if s == "none" { return Some(GroupRef::NoGroup); }
    if id_ok(s) { return Some(GroupRef::Id); }
    None
}

fn slot(state: FilterState) -> usize {
    match state {
        FilterState::Attention => { return 0; }
        FilterState::Running => { return 1; }
        FilterState::Unread => { return 2; }
        FilterState::Failed => { return 3; }
    }
}

// None: an item is not a state. Otherwise the first copy of each state, in order.
pub fn read_states(raw: &[String]) -> Option<Vec<FilterState>> {
    let mut seen = [false; 4];
    let mut out: Vec<FilterState> = Vec::new();
    let mut i: usize = 0;
    while i < raw.len() {
        match state_of(&raw[i]) {
            None => { return None; }
            Some(state) => {
                let k = slot(state);
                if !seen[k] {
                    seen[k] = true;
                    out.push(state);
                }
            }
        }
        i += 1;
    }
    Some(out)
}

pub fn dedupe_ids(ids: &[String]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let n = ids.len();
    if n == 0 { return out; }
    let mut seen: HashSet<&str> = HashSet::new();
    seen.insert(ids[0].as_str());
    out.push(0);
    let mut i: usize = 1;
    while i < n {
        if seen.insert(ids[i].as_str()) { out.push(i); }
        i += 1;
    }
    out
}

fn ids_ok(items: &[String]) -> bool {
    let mut i: usize = 0;
    while i < items.len() {
        match group_ref(&items[i]) {
            None => { return false; }
            Some(_found) => {}
        }
        i += 1;
    }
    true
}

fn activity_ok(activity: &TextField) -> bool {
    match activity {
        TextField::Absent => { return true; }
        TextField::Wrong => { return false; }
        TextField::Text(value) => {
            match activity_of(value) {
                None => { return false; }
                Some(_found) => { return true; }
            }
        }
    }
}

pub fn rule_ok(rule: RuleField, states: ListShape, state_items: &[String], activity: &TextField,
               ids: ListShape, id_items: &[String]) -> bool {
    if rule != RuleField::Object { return false; }
    let states_fine;
    match states {
        ListShape::Absent => { states_fine = true; }
        ListShape::Wrong => { states_fine = false; }
        ListShape::Items => {
            match read_states(state_items) {
                None => { states_fine = false; }
                Some(_kept) => { states_fine = true; }
            }
        }
    }
    let ids_fine;
    match ids {
        ListShape::Absent => { ids_fine = true; }
        ListShape::Wrong => { ids_fine = false; }
        ListShape::Items => { ids_fine = ids_ok(id_items); }
    }
    states_fine && activity_ok(activity) && ids_fine
}

fn id_given(id: &Option<String>) -> bool {
    match id {
        None => { return false; }
        Some(value) => { return id_ok(value); }
    }
}

fn name_verdict(ok: bool) -> GroupVerdict {
    if ok { return GroupVerdict::Accept; }
    GroupVerdict::NameError
}

pub fn create_group(name: NameField, project: &TextField) -> GroupVerdict {
    let project_fine;
    match project {
        TextField::Absent => { project_fine = true; }
        TextField::Wrong => { project_fine = false; }
        TextField::Text(value) => { project_fine = id_ok(value); }
    }
    if !project_fine { return GroupVerdict::Reject; }
    match name {
        NameField::Absent => { return GroupVerdict::Reject; }
        NameField::Wrong => { return GroupVerdict::Reject; }
        NameField::Read(ok) => { return name_verdict(ok); }
    }
}

pub fn update_group(group_id: &Option<String>, name: NameField, mv: MoveField) -> GroupVerdict {
    if !id_given(group_id) || mv == MoveField::Wrong { return GroupVerdict::Reject; }
    match name {
        NameField::Wrong => { return GroupVerdict::Reject; }
        NameField::Read(ok) => { return name_verdict(ok); }
        NameField::Absent => {
            if mv == MoveField::Absent { return GroupVerdict::GroupChangeError; }
            return GroupVerdict::Accept;
        }
    }
}

pub fn delete_group(group_id: &Option<String>) -> bool { id_given(group_id) }

pub fn set_group(project_id: &Option<String>, group: &GroupField) -> bool {
    if !id_given(project_id) { return false; }
    match group {
        GroupField::Absent => { return false; }
        GroupField::Wrong => { return false; }
        GroupField::Null => { return true; }
        GroupField::Id(value) => { return id_ok(value); }
    }
}

pub fn create_filter(name: NameField, rule: Option<bool>) -> GroupVerdict {
    match rule {
        None => { return GroupVerdict::Reject; }
        Some(fine) => {
            if !fine { return GroupVerdict::Reject; }
        }
    }
    match name {
        NameField::Absent => { return GroupVerdict::Reject; }
        NameField::Wrong => { return GroupVerdict::Reject; }
        NameField::Read(ok) => { return name_verdict(ok); }
    }
}

pub fn update_filter(filter_id: &Option<String>, name: NameField, rule: Option<bool>) -> GroupVerdict {
    if !id_given(filter_id) { return GroupVerdict::Reject; }
    let mut ruled = false;
    match rule {
        None => {}
        Some(fine) => {
            if !fine { return GroupVerdict::Reject; }
            ruled = true;
        }
    }
    match name {
        NameField::Wrong => { return GroupVerdict::Reject; }
        NameField::Read(ok) => { return name_verdict(ok); }
        NameField::Absent => {
            if !ruled { return GroupVerdict::FilterChangeError; }
            return GroupVerdict::Accept;
        }
    }
}

pub fn delete_filter(filter_id: &Option<String>) -> bool { id_given(filter_id) }
