// LMAP-DE hand Rust: Lair 0db0d8f2 src/backend/app-rules-delivery.ts — the decision half: lastRequestDelivered (81),
// narrationDelivered (90), appRulesPending (104), the omitted list of appInstructionsInfo (71) and the cache key text of
// rulesOf (23). The text, the sha256 version, `chars`, the cache Map, ensureRulesFile and appRulesText stay in the host.
// `Binding | undefined` is has_binding + thread_id + last_turn_id; `RecordedTurns` is per-field slices (LMAPAM-P1):
// turn_ids, turn_status (0 completed, 1 failed, 2 other / absent), turn_narration (1 true, 0 false, -1 absent / other),
// turn_version + turn_has_version. AppRulesDelivery (engine-contract.ts:247) is a code: 0 other ('system'), 1
// 'thread-start', 2 'prefix', 3 'resume-inject'. Optional booleans (sections.memory / web) are -1 absent, 0 false, 1 true.
// InstructionLanguage (engine-text.ts:20) is 0 'ko', 1 'en'.

const THREAD_START: i64 = 1;
const PREFIX: i64 = 2;
const RESUME_INJECT: i64 = 3;
const COMPLETED: i64 = 0;
const FAILED: i64 = 1;

// `binding?.threadId` is truthy: present and not empty
fn has_thread(has_binding: bool, thread_id: &Option<String>) -> bool {
    if !has_binding {
        return false;
    }
    match thread_id {
        Some(t) => t.len() > 0,
        None => false,
    }
}

// the first index whose id is `id`, -1 when none
fn find(ids: &[String], id: &str) -> i64 {
    let mut i: i64 = 0;
    while i < ids.len() as i64 {
        if ids[i as usize] == id {
            return i;
        }
        i += 1;
    }
    -1
}

// turns.find(turn => turn.id === binding?.lastTurnId): an absent binding or lastTurnId finds nothing
fn find_turn(has_binding: bool, last_turn_id: &Option<String>, turn_ids: &[String]) -> i64 {
    if !has_binding {
        return -1;
    }
    match last_turn_id {
        Some(id) => find(turn_ids, id),
        None => -1,
    }
}

// lastRequestDelivered (line 81)
pub fn last_request_delivered(has_binding: bool, last_turn_id: &Option<String>, turn_ids: &[String],
                              turn_narration: &[i64]) -> bool {
    let k = find_turn(has_binding, last_turn_id, turn_ids);
    k >= 0 && turn_narration[k as usize] == 1
}

// narrationDelivered (line 90)
pub fn narration_delivered(delivery: i64, has_binding: bool, thread_id: &Option<String>, last_turn_id: &Option<String>,
                           turn_ids: &[String], turn_narration: &[i64]) -> bool {
    if delivery != THREAD_START {
        return true;
    }
    if !has_thread(has_binding, thread_id) {
        return true;
    }
    last_request_delivered(has_binding, last_turn_id, turn_ids, turn_narration)
}

// appRulesPending (line 104): 1 true, 0 false, -1 undefined
pub fn app_rules_pending(delivery: i64, has_binding: bool, thread_id: &Option<String>, last_turn_id: &Option<String>,
                         turn_ids: &[String], turn_status: &[i64], turn_narration: &[i64], turn_version: &[String],
                         turn_has_version: &[bool], current_version: &str) -> i64 {
    if delivery == RESUME_INJECT {
        if !has_thread(has_binding, thread_id) {
            return 0;
        }
        let k = find_turn(has_binding, last_turn_id, turn_ids);
        if k < 0 || turn_status[k as usize] != COMPLETED || !turn_has_version[k as usize]
            || turn_version[k as usize].len() == 0 || turn_version[k as usize] != current_version {
            return 1;
        }
        return 0;
    }
    if delivery != PREFIX {
        return -1;
    }
    if !has_thread(has_binding, thread_id) {
        return 1;
    }
    let k = find_turn(has_binding, last_turn_id, turn_ids);
    if k < 0 || turn_narration[k as usize] != 1 {
        return 1;
    }
    if turn_status[k as usize] == FAILED || !turn_has_version[k as usize] || turn_version[k as usize] != current_version {
        return 1;
    }
    0
}

// rulesOf key (line 27): `${language}:${actions|plain}:${memory|nomemory}:${web|noweb}:${codex|base}`;
// only an explicit false (0) turns memory / web off
pub fn rules_key(language: i64, app_actions: bool, memory: i64, web: i64, codex: bool) -> String {
    // INSTRUCTION_LANGUAGES (engine-text.ts:21)
    let languages: [&str; 2] = ["ko", "en"];
    let mut out = String::with_capacity(32);
    out.push_str(languages[language as usize]);
    if app_actions {
        out.push_str(":actions");
    } else {
        out.push_str(":plain");
    }
    if memory != 0 {
        out.push_str(":memory");
    } else {
        out.push_str(":nomemory");
    }
    if web != 0 {
        out.push_str(":web");
    } else {
        out.push_str(":noweb");
    }
    if codex {
        out.push_str(":codex");
    } else {
        out.push_str(":base");
    }
    out
}

// appInstructionsInfo omitted list (line 73): bit 1 'memory', bit 2 'web' (list order memory then web); 0 = no base / omitted
pub fn omitted_mask(memory: i64, web: i64) -> i64 {
    let mut mask: i64 = 0;
    if memory == 0 {
        mask += 1;
    }
    if web == 0 {
        mask += 2;
    }
    mask
}
