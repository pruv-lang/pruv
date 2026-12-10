// LMAP-YV hand Rust: Lair dc75b4738 src/backend/app-rules-delivery.ts — the decision half: lastRequestDelivered (88),
// narrationDelivered (97), appRulesPending (111), the base / omitted part of appInstructionsInfo (76) and the cache key
// text of rulesOf (26). The text, the sha256 version, `chars`, the cache Map, ensureRulesFile and appRulesText stay in the
// host. AppRulesDelivery is engine-contract.ts:254, InstructionLanguage's list is engine-text.ts:21.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery { System, ThreadStart, Prefix, ResumeInject }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language { Ko, En }

// a recorded turn's status: `running`, `cancelled`, absent and anything else are Other
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status { Completed, Failed, Other }

// `rules.app.narration` is Some only for a boolean; `rules.app.version` is None when absent (an empty text stays Some)
#[derive(Clone, Debug)]
pub struct Turn { pub id: String, pub status: Status, pub narration: Option<bool>, pub version: Option<String> }

#[derive(Clone, Debug)]
pub struct Binding { pub thread_id: Option<String>, pub last_turn_id: Option<String> }

// RulesSections; `codex` is `engine === 'codex'`, decided by the host
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sections { pub memory: Option<bool>, pub web: Option<bool>, pub guides: Option<bool>, pub codex: bool }

// the sections left out; both false is the full version with nothing left out
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Omitted { pub memory: bool, pub web: bool }

// `binding?.threadId` is truthy: present and not empty
fn has_thread(binding: &Option<Binding>) -> bool {
    match binding {
        Some(b) => match &b.thread_id {
            Some(t) => t.len() > 0,
            None => false,
        },
        None => false,
    }
}

// the first turn whose id is `id`
fn find_turn(turns: &[Turn], id: &str) -> Option<usize> {
    let mut i: usize = 0;
    while i < turns.len() {
        let turn: &Turn = &turns[i];
        if turn.id == id {
            return Some(i);
        }
        i += 1;
    }
    None
}

// turns.find(turn => turn.id === binding?.lastTurnId): an absent binding or lastTurnId finds nothing
fn last_index(binding: &Option<Binding>, turns: &[Turn]) -> Option<usize> {
    match binding {
        Some(b) => match &b.last_turn_id {
            Some(t) => find_turn(turns, t),
            None => None,
        },
        None => None,
    }
}

// lastRequestDelivered (line 88)
pub fn last_request_delivered(binding: &Option<Binding>, turns: &[Turn]) -> bool {
    match last_index(binding, turns) {
        None => false,
        Some(i) => {
            let turn: &Turn = &turns[i];
            match turn.narration {
                Some(n) => n,
                None => false,
            }
        }
    }
}

// narrationDelivered (line 97)
pub fn narration_delivered(delivery: Delivery, binding: &Option<Binding>, turns: &[Turn]) -> bool {
    if delivery != Delivery::ThreadStart {
        return true;
    }
    if !has_thread(binding) {
        return true;
    }
    last_request_delivered(binding, turns)
}

// appRulesPending (line 111): None is undefined
pub fn app_rules_pending(delivery: Delivery, binding: &Option<Binding>, turns: &[Turn], current: &str) -> Option<bool> {
    if delivery != Delivery::Prefix && delivery != Delivery::ResumeInject {
        return None;
    }
    if !has_thread(binding) {
        return Some(delivery == Delivery::Prefix);
    }
    match last_index(binding, turns) {
        None => Some(true),
        Some(i) => {
            let turn: &Turn = &turns[i];
            if delivery == Delivery::ResumeInject {
                if turn.status != Status::Completed {
                    return Some(true);
                }
                match &turn.version {
                    Some(v) => return Some(v.len() == 0 || v != current),
                    None => return Some(true),
                }
            }
            match turn.narration {
                Some(n) => {
                    if !n {
                        return Some(true);
                    }
                }
                None => return Some(true),
            }
            if turn.status == Status::Failed {
                return Some(true);
            }
            match &turn.version {
                Some(v) => Some(v != current),
                None => Some(true),
            }
        }
    }
}

// rulesOf key (line 31): `${language}:${actions|plain}:${memory|nomemory}:${web|noweb}:${codex|base}:${core|full}`;
// only an explicit false turns memory / web off, and the core version needs app actions
pub fn rules_key(language: Language, app_actions: bool, sections: Sections) -> String {
    let memory: bool = match sections.memory { Some(m) => m, None => true };
    let web: bool = match sections.web { Some(w) => w, None => true };
    let guides: bool = app_actions && match sections.guides { Some(g) => g, None => true };
    let mut out = String::with_capacity(40);
    // INSTRUCTION_LANGUAGES (engine-text.ts:21)
    if language == Language::Ko {
        out.push_str("ko");
    } else {
        out.push_str("en");
    }
    if app_actions {
        out.push_str(":actions");
    } else {
        out.push_str(":plain");
    }
    if memory {
        out.push_str(":memory");
    } else {
        out.push_str(":nomemory");
    }
    if web {
        out.push_str(":web");
    } else {
        out.push_str(":noweb");
    }
    if sections.codex {
        out.push_str(":codex");
    } else {
        out.push_str(":base");
    }
    if guides {
        out.push_str(":core");
    } else {
        out.push_str(":full");
    }
    out
}

// the key appInstructionsInfo looks `base` up with (line 81): the same app actions and engine, no section named
pub fn base_key(language: Language, app_actions: bool, codex: bool) -> String {
    rules_key(language, app_actions, Sections { memory: None, web: None, guides: None, codex: codex })
}

// appInstructionsInfo (lines 78-81): None is no `base`; Some names the omitted sections
pub fn info_base(app_actions: bool, sections: Sections) -> Option<Omitted> {
    let memory: bool = match sections.memory { Some(m) => !m, None => false };
    let web: bool = match sections.web { Some(w) => !w, None => false };
    let full: bool = app_actions && match sections.guides { Some(g) => !g, None => false };
    if !memory && !web && !full {
        return None;
    }
    Some(Omitted { memory: memory, web: web })
}
