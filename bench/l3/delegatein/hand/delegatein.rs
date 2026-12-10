// Hand Rust for Lair's delegation input readers (src/backend/inputs/delegation.ts at dc75b4738): which field shapes
// each reader accepts and which optional fields it keeps. root.pruv follows this file function by function and type
// by type.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision { Accept, Decline }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleId { Research, Design, Implement, Verify, Review, Chores, Debate, Docs, Translate }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeAction { Apply, Undo, Discard, CancelSchedule, ScheduleApply }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipConflicts { Absent, Yes, No, Wrong }

#[derive(Clone, Debug)]
pub enum TextField { Absent, Wrong, Text(String) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueField { Absent, Wrong, Present }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetOutcome { Absent, Kept, PlainError, WireError }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeRead { Apply(bool), Undo, Discard, CancelSchedule, ScheduleApply }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectKeep { pub role: bool, pub mode: bool, pub folder: bool, pub continuation: bool, pub timeout: bool, pub target: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectVerdict { Shape, TargetError, TargetWireError, Read(DirectKeep) }

#[derive(Clone, Debug)]
pub struct DirectInput { pub session: String, pub client: String, pub task: Option<String>, pub role: TextField, pub mode: TextField, pub folder: TextField, pub continuation: TextField, pub timeout: ValueField, pub target: TargetOutcome }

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
    if s.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if !id_byte(i, s.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

// UTF-16 code units that one UTF-8 byte stands for.
fn width(c: u8) -> usize {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn utf16_fits(s: &str, max: usize) -> bool {
    if s.len() <= max { return true; }
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < s.len() {
        let w: usize = width(s.as_bytes()[i]);
        if w > max - units { return false; }
        units = units + w;
        i = i + 1;
    }
    return true;
}

pub fn decision(s: &str) -> Option<Decision> {
    if s == "accept" { return Some(Decision::Accept); }
    if s == "decline" { return Some(Decision::Decline); }
    return None;
}

pub fn role(s: &str) -> Option<RoleId> {
    if s == "research" { return Some(RoleId::Research); }
    if s == "design" { return Some(RoleId::Design); }
    if s == "implement" { return Some(RoleId::Implement); }
    if s == "verify" { return Some(RoleId::Verify); }
    if s == "review" { return Some(RoleId::Review); }
    if s == "chores" { return Some(RoleId::Chores); }
    if s == "debate" { return Some(RoleId::Debate); }
    if s == "docs" { return Some(RoleId::Docs); }
    if s == "translate" { return Some(RoleId::Translate); }
    return None;
}

pub fn change_action(s: &str) -> Option<ChangeAction> {
    if s == "apply" { return Some(ChangeAction::Apply); }
    if s == "undo" { return Some(ChangeAction::Undo); }
    if s == "discard" { return Some(ChangeAction::Discard); }
    if s == "cancel-schedule" { return Some(ChangeAction::CancelSchedule); }
    if s == "schedule-apply" { return Some(ChangeAction::ScheduleApply); }
    return None;
}

pub fn task_ok(s: &str) -> bool {
    return utf16_fits(s, 20000);
}

pub fn folder_ok(s: &str) -> bool {
    return utf16_fits(s, 4096);
}

pub fn version_ok(s: &str) -> bool {
    return s.len() > 0 && utf16_fits(s, 200);
}

pub fn stop(session: &str, delegation: &str) -> bool {
    return id_ok(session) && id_ok(delegation);
}

pub fn retry(session: &str, delegation: &str) -> bool {
    return id_ok(session) && id_ok(delegation);
}

pub fn release(session: &str, delegation: &str) -> bool {
    return id_ok(session) && id_ok(delegation);
}

pub fn steer(session: &str, turn: &str, steer: &str) -> bool {
    return id_ok(session) && id_ok(turn) && id_ok(steer);
}

pub fn approval(session: &str, delegation: &str, approval: &str, decision: Option<Decision>) -> Option<Decision> {
    if !id_ok(session) || !id_ok(delegation) || !id_ok(approval) { return None; }
    return decision;
}

// None rejects the request; Some(kept) says whether the reader keeps skipConflicts.
fn skip_slot(skip: SkipConflicts) -> Option<bool> {
    match skip {
        SkipConflicts::Absent => { return Some(false); }
        SkipConflicts::Yes => { return Some(true); }
        SkipConflicts::No => { return Some(false); }
        SkipConflicts::Wrong => { return None; }
    }
}

pub fn view(action: Option<ChangeAction>, session: &str, delegation: &str, attempt: &str, skip: SkipConflicts) -> Option<bool> {
    match action {
        None => { return None; }
        Some(a) => {
            match a {
                ChangeAction::Apply => {}
                _ => { return None; }
            }
        }
    }
    if !id_ok(session) || !id_ok(delegation) || !id_ok(attempt) { return None; }
    return skip_slot(skip);
}

pub fn change(session: &str, delegation: &str, action: Option<ChangeAction>, attempt: &str, version: &str, skip: SkipConflicts) -> Option<ChangeRead> {
    if !id_ok(session) || !id_ok(delegation) { return None; }
    match action {
        None => { return None; }
        Some(a) => {
            match a {
                ChangeAction::Apply => {
                    if !id_ok(attempt) || !version_ok(version) { return None; }
                    match skip_slot(skip) {
                        None => { return None; }
                        Some(kept) => { return Some(ChangeRead::Apply(kept)); }
                    }
                }
                ChangeAction::Undo => { return Some(ChangeRead::Undo); }
                ChangeAction::Discard => { return Some(ChangeRead::Discard); }
                ChangeAction::CancelSchedule => { return Some(ChangeRead::CancelSchedule); }
                ChangeAction::ScheduleApply => {
                    if id_ok(attempt) { return Some(ChangeRead::ScheduleApply); }
                    return None;
                }
            }
        }
    }
}

// An optional string field: None is a shape error; Some(kept). `max` is None where Lair sets no cap.
fn text_slot(f: &TextField, max: Option<usize>) -> Option<bool> {
    match f {
        TextField::Absent => { return Some(false); }
        TextField::Wrong => { return None; }
        TextField::Text(value) => {
            match max {
                None => { return Some(true); }
                Some(m) => {
                    if utf16_fits(value, m) { return Some(true); }
                    return None;
                }
            }
        }
    }
}

fn role_slot(f: &TextField) -> Option<bool> {
    match f {
        TextField::Absent => { return Some(false); }
        TextField::Wrong => { return None; }
        TextField::Text(value) => {
            match role(value) {
                None => { return None; }
                Some(_) => { return Some(true); }
            }
        }
    }
}

// Every shape check comes before the target outcome.
pub fn direct(input: &DirectInput) -> DirectVerdict {
    if !id_ok(&input.session) || !id_ok(&input.client) { return DirectVerdict::Shape; }
    match &input.task {
        None => { return DirectVerdict::Shape; }
        Some(task) => { if !task_ok(task) { return DirectVerdict::Shape; } }
    }
    let mut role_kept: bool = false;
    match role_slot(&input.role) {
        None => { return DirectVerdict::Shape; }
        Some(kept) => { role_kept = kept; }
    }
    let mut mode_kept: bool = false;
    match text_slot(&input.mode, None) {
        None => { return DirectVerdict::Shape; }
        Some(kept) => { mode_kept = kept; }
    }
    let mut folder_kept: bool = false;
    match text_slot(&input.folder, Some(4096)) {
        None => { return DirectVerdict::Shape; }
        Some(kept) => { folder_kept = kept; }
    }
    let mut continuation_kept: bool = false;
    match text_slot(&input.continuation, None) {
        None => { return DirectVerdict::Shape; }
        Some(kept) => { continuation_kept = kept; }
    }
    let mut timeout_kept: bool = false;
    match input.timeout {
        ValueField::Absent => { timeout_kept = false; }
        ValueField::Present => { timeout_kept = true; }
        ValueField::Wrong => { return DirectVerdict::Shape; }
    }
    let mut target_kept: bool = false;
    match input.target {
        TargetOutcome::Absent => { target_kept = false; }
        TargetOutcome::Kept => { target_kept = true; }
        TargetOutcome::PlainError => { return DirectVerdict::TargetError; }
        TargetOutcome::WireError => { return DirectVerdict::TargetWireError; }
    }
    return DirectVerdict::Read(DirectKeep { role: role_kept, mode: mode_kept, folder: folder_kept, continuation: continuation_kept, timeout: timeout_kept, target: target_kept });
}
