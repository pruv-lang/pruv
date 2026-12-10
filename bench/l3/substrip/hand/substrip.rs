// Pure decisions from Lair dc75b4738, src/renderer/sub-session-strip.ts, written by hand in the shape of root.pruv.
// Signatures mirror the generated Pruv entries so the harness calls both the same way.
#![allow(clippy::len_zero, clippy::ptr_arg)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown, Idle }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorktreeKind { Worktree, Copy }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorktreeStage { Creating, Preparing, SetupFailed, Ready, Merging, RecoveryNeeded, Removed, Broken }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerKind { Plan, Question, Approval, BrowserWait }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot { Neutral, Warn, Live, Info, Danger, Success }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipText { AskWait, ApprovalWait, BrowserWait, Plan, CompactSummary, CompactContext, Replying, Stopping, DelegPlain, ChipQueued, Held, Failed, Unknown, Stopped, ChipIdle, ChipMerged, ChipDone }
#[derive(Clone, Debug)]
pub struct SessionLink { pub parent_id: Option<String>, pub temporary: bool }
#[derive(Clone, Debug)]
pub struct AttentionRow { pub session_id: Option<String>, pub kind: Option<AnswerKind> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnswerKinds { pub plan: bool, pub question: bool, pub approval: bool, pub browser_wait: bool }
#[derive(Clone, Debug)]
pub struct WorktreeRecord { pub id: String, pub kind: WorktreeKind, pub out_of_root: bool, pub stage: WorktreeStage, pub merged: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChipInput { pub status: SessionStatus, pub asking: bool, pub open_question: bool, pub compacting: bool, pub summarizing: bool, pub delegating: bool, pub queued: bool, pub held: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChipState { pub dot: Dot, pub text: ChipText }

pub fn child_rows(sessions: &[SessionLink], parent: &str) -> Vec<usize> {
    let mut out = Vec::new();
    if parent.len() == 0 {
        return out;
    }
    let mut i = 0;
    while i < sessions.len() {
        let row = &sessions[i];
        if !row.temporary {
            match &row.parent_id {
                None => {}
                Some(p) => {
                    if p == parent {
                        out.push(i);
                    }
                }
            }
        }
        i += 1;
    }
    out
}

pub fn answer_kinds(items: &[AttentionRow], session: &str) -> Option<AnswerKinds> {
    if session.len() == 0 {
        return None;
    }
    let mut plan = false;
    let mut question = false;
    let mut approval = false;
    let mut browser_wait = false;
    let mut i = 0;
    while i < items.len() {
        let row = &items[i];
        match &row.session_id {
            None => {}
            Some(s) => {
                if s == session {
                    match row.kind {
                        None => {}
                        Some(k) => {
                            match k {
                                AnswerKind::Plan => { plan = true; }
                                AnswerKind::Question => { question = true; }
                                AnswerKind::Approval => { approval = true; }
                                AnswerKind::BrowserWait => { browser_wait = true; }
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    if !plan && !question && !approval && !browser_wait {
        return None;
    }
    Some(AnswerKinds { plan, question, approval, browser_wait })
}

pub fn worktree_pick(records: &[WorktreeRecord], id: &Option<String>) -> Option<usize> {
    match id {
        None => None,
        Some(want) => {
            if want.len() == 0 {
                return None;
            }
            let mut i = records.len();
            while i > 0 {
                i -= 1;
                let row = &records[i];
                if row.id == *want {
                    return Some(i);
                }
            }
            None
        }
    }
}

pub fn sub_running(status: SessionStatus, compacting: bool) -> bool {
    match status {
        SessionStatus::Running => true,
        SessionStatus::Stopping => true,
        _ => compacting,
    }
}

pub fn mergeable(record: &Option<WorktreeRecord>) -> bool {
    match record {
        None => false,
        Some(r) => {
            if r.out_of_root {
                return false;
            }
            match r.kind {
                WorktreeKind::Copy => { return false; }
                WorktreeKind::Worktree => {}
            }
            match r.stage {
                WorktreeStage::Ready => true,
                _ => false,
            }
        }
    }
}

pub fn chip_state(summary: ChipInput, kinds: Option<AnswerKinds>, worktree: &Option<WorktreeRecord>) -> ChipState {
    match summary.status {
        SessionStatus::WaitingApproval => {
            if summary.asking {
                return ChipState { dot: Dot::Warn, text: ChipText::AskWait };
            }
            return ChipState { dot: Dot::Warn, text: ChipText::ApprovalWait };
        }
        _ => {}
    }
    if summary.open_question {
        return ChipState { dot: Dot::Warn, text: ChipText::AskWait };
    }
    match kinds {
        None => {}
        Some(k) => {
            if k.browser_wait && !sub_running(summary.status, summary.compacting) {
                return ChipState { dot: Dot::Warn, text: ChipText::BrowserWait };
            }
            if k.plan {
                return ChipState { dot: Dot::Warn, text: ChipText::Plan };
            }
            if k.question {
                return ChipState { dot: Dot::Warn, text: ChipText::AskWait };
            }
            if k.approval {
                return ChipState { dot: Dot::Warn, text: ChipText::ApprovalWait };
            }
        }
    }
    if summary.compacting {
        if summary.summarizing {
            return ChipState { dot: Dot::Live, text: ChipText::CompactSummary };
        }
        return ChipState { dot: Dot::Live, text: ChipText::CompactContext };
    }
    match summary.status {
        SessionStatus::Running => { return ChipState { dot: Dot::Live, text: ChipText::Replying }; }
        SessionStatus::Stopping => { return ChipState { dot: Dot::Live, text: ChipText::Stopping }; }
        _ => {}
    }
    if summary.delegating {
        return ChipState { dot: Dot::Live, text: ChipText::DelegPlain };
    }
    if summary.queued {
        return ChipState { dot: Dot::Info, text: ChipText::ChipQueued };
    }
    if summary.held {
        return ChipState { dot: Dot::Info, text: ChipText::Held };
    }
    match summary.status {
        SessionStatus::Failed => { return ChipState { dot: Dot::Danger, text: ChipText::Failed }; }
        SessionStatus::Unknown => { return ChipState { dot: Dot::Danger, text: ChipText::Unknown }; }
        SessionStatus::Interrupted => { return ChipState { dot: Dot::Neutral, text: ChipText::Stopped }; }
        SessionStatus::Idle => { return ChipState { dot: Dot::Neutral, text: ChipText::ChipIdle }; }
        _ => {}
    }
    match worktree {
        None => {}
        Some(w) => {
            if w.merged > 0 {
                return ChipState { dot: Dot::Success, text: ChipText::ChipMerged };
            }
        }
    }
    ChipState { dot: Dot::Neutral, text: ChipText::ChipDone }
}
