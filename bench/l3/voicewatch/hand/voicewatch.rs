use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Block { Incomplete, Repeated, CardHeld, AttachHeld }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase { Off, Listening, Holding, Sending, Reading }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MicState { Off, Listening, Muted, Reading }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TapAction { Ignore, StopReading, OpenMic, FinishUtterance, HoldAndMute, Mute }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TurnStatus { Active, WaitingApproval, Completed, Failed, Interrupted, Unknown }

pub struct Approval {
    pub id: String,
    pub pending: bool,
}

pub struct WatchLists {
    pub approvals: Vec<Approval>,
    pub noticed: Vec<String>,
}

#[derive(Clone, Copy)]
pub struct TurnFacts {
    pub status: TurnStatus,
    pub unknown_steer: bool,
    pub fallback_noticed: bool,
}

#[derive(Clone, Copy)]
pub struct WatchFacts {
    pub active: bool,
    pub queued: bool,
    pub reading: bool,
    pub elapsed_ms: i64,
    pub turn: Option<TurnFacts>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WatchStep {
    NoChange,
    Wait,
    Missing(i64),
    Fail,
    Read,
    Notice(usize),
    NoticeWaiting,
}

fn sentence_end(c: char) -> bool {
    matches!(c, '.' | '?' | '!' | '。' | '？' | '！')
}

fn space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
        | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub fn repeated(text: &str) -> bool {
    let mut counts = HashMap::<String, i64>::new();
    let mut key = String::new();
    let mut units: usize = 0;
    for c in text.chars() {
        if sentence_end(c) {
            if units >= 4 {
                let count = counts.get(&key).copied().unwrap_or(0);
                if count >= 3 {
                    return true;
                }
                counts.insert(std::mem::take(&mut key), count + 1);
            }
            key = String::new();
            units = 0;
        } else if c != ',' && !space(c) {
            key.push(c);
            if units < 4 {
                units += if c > '\u{ffff}' { 2 } else { 1 };
            }
        }
    }
    units >= 4 && counts.get(&key).copied().unwrap_or(0) >= 3
}

pub fn auto_block(complete: bool, text: &str, card_waiting: bool, attach_waiting: bool) -> Option<Block> {
    if !complete { return Some(Block::Incomplete); }
    if repeated(text) { return Some(Block::Repeated); }
    if card_waiting { return Some(Block::CardHeld); }
    if attach_waiting { return Some(Block::AttachHeld); }
    None
}

pub fn mic_state(phase: Phase, muted: bool) -> MicState {
    if phase == Phase::Off { return MicState::Off; }
    if muted { return MicState::Muted; }
    if phase == Phase::Reading { return MicState::Reading; }
    MicState::Listening
}

pub fn tap_step(phase: Phase, muted: bool, speaking: bool) -> TapAction {
    if phase == Phase::Off { return TapAction::Ignore; }
    if phase == Phase::Reading { return TapAction::StopReading; }
    if muted { return TapAction::OpenMic; }
    if speaking { return TapAction::FinishUtterance; }
    if phase == Phase::Holding { return TapAction::HoldAndMute; }
    TapAction::Mute
}

fn was_noticed(noticed: &[String], id: &str) -> bool {
    let mut i = 0;
    while i < noticed.len() {
        if noticed[i] == id { return true; }
        i += 1;
    }
    false
}

pub fn watch_step(f: WatchFacts, lists: &WatchLists) -> WatchStep {
    if !f.active { return WatchStep::NoChange; }
    let Some(turn) = &f.turn else {
        if f.queued { return WatchStep::Wait; }
        if f.elapsed_ms < 10_000 { return WatchStep::Missing(10_000 - f.elapsed_ms); }
        return WatchStep::Fail;
    };
    if turn.unknown_steer { return WatchStep::Fail; }
    if turn.status == TurnStatus::Completed { return WatchStep::Read; }
    if turn.status == TurnStatus::Failed || turn.status == TurnStatus::Interrupted
        || turn.status == TurnStatus::Unknown { return WatchStep::Fail; }
    if f.reading { return WatchStep::NoChange; }
    let mut pending = false;
    let mut i = 0;
    while i < lists.approvals.len() {
        let approval = &lists.approvals[i];
        if approval.pending {
            pending = true;
            if !was_noticed(&lists.noticed, &approval.id) {
                // Lair's truthiness guard stops at the first fresh empty ID.
                if approval.id.is_empty() { return WatchStep::NoChange; }
                return WatchStep::Notice(i);
            }
        }
        i += 1;
    }
    if turn.status == TurnStatus::WaitingApproval && !pending && !turn.fallback_noticed {
        return WatchStep::NoticeWaiting;
    }
    WatchStep::NoChange
}
