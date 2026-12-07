#[derive(Clone, Copy)]
pub enum KeyKind { Session, New, None }

#[derive(Clone, Copy)]
pub struct Incoming { pub cli: bool, pub has_prompt: bool }

#[derive(Clone, Copy)]
pub struct Shown {
    pub cli: bool,
    pub has_text: bool,
    pub has_ticket: bool,
    pub note_count: usize,
}

#[derive(Clone, Copy)]
pub struct SlotFacts {
    pub pane_terminal: bool,
    pub key: KeyKind,
    pub has_slot: bool,
    pub incoming: Option<Incoming>,
    pub shown: Option<Shown>,
    pub text_empty: bool,
    pub hold_active: bool,
}

#[derive(Debug)]
pub enum LineTextKind {
    PendingSetupCli, PendingSetupLink, PendingCli, PendingLink,
    FromCli, FromLink, Notes(usize), PickFolder,
}

#[derive(Debug)]
pub enum ActionKind { Replace, Discard, DontSend, Close, PickFolder }

pub struct LinePlan {
    pub parts: Vec<LineTextKind>,
    pub actions: Vec<ActionKind>,
    pub close_shown: bool,
}

pub fn line_plan(facts: &SlotFacts) -> Option<LinePlan> {
    if facts.pane_terminal || matches!(facts.key, KeyKind::None) || !facts.has_slot {
        return None;
    }
    let hold = matches!(facts.key, KeyKind::New) && facts.hold_active;
    let mut plan = LinePlan { parts: Vec::new(), actions: Vec::new(), close_shown: false };
    if hold {
        plan.actions.push(ActionKind::PickFolder);
    }
    if let Some(incoming) = facts.incoming {
        plan.parts.push(match (incoming.has_prompt, incoming.cli) {
            (false, true) => LineTextKind::PendingSetupCli,
            (false, false) => LineTextKind::PendingSetupLink,
            (true, true) => LineTextKind::PendingCli,
            (true, false) => LineTextKind::PendingLink,
        });
        plan.actions.push(ActionKind::Replace);
        plan.actions.push(ActionKind::Discard);
    } else if let Some(shown) = facts.shown {
        if shown.has_text && facts.text_empty {
            plan.close_shown = true;
        } else {
            if shown.has_text {
                plan.parts.push(if shown.cli { LineTextKind::FromCli } else { LineTextKind::FromLink });
            }
            if shown.note_count > 0 {
                plan.parts.push(LineTextKind::Notes(shown.note_count));
            }
            plan.actions.push(if shown.has_ticket { ActionKind::DontSend } else { ActionKind::Close });
        }
    }
    if hold {
        plan.parts.push(LineTextKind::PickFolder);
    }
    if plan.actions.is_empty() && plan.parts.is_empty() && !plan.close_shown {
        return None;
    }
    Some(plan)
}

pub fn is_new_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    bytes.len() >= 4 && bytes[0] == b'n' && bytes[1] == b'e' && bytes[2] == b'w' && bytes[3] == b':'
}

pub fn new_key_of(pane_id: &str) -> String {
    let mut key = String::with_capacity(4 + pane_id.len());
    key.push_str("new:");
    key.push_str(pane_id);
    key
}

pub fn hold_active(pane_matches: bool, showing_new: bool, terminal: bool) -> bool {
    pane_matches && showing_new && !terminal
}
