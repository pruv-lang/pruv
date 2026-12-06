// Hand Rust for LMAP-OK: the pure half of Lair 33d3e35c src/backend/delegation/rules-text.ts (delegateOffered, the gate of
// requestRulesBlock, readModeDelegationRefusal, targetLabel and the line plan of delegationRulesBlock). The host keeps the
// text tables, the i18n, policy resolving and the app tool names, and passes engine class codes, per-field flags and
// interned i64 keys. Codes: engine class 0 claude, 1 grok, 2 codex, 3 ACP engine, 4 other; request mode 1 research, 2 plan,
// other 0; mode bit 1 research, 2 generate, 4 write, 8 check; notes kind 0 none, 1 lair-dev, 2 dev-rules marker, 3 user text.

fn class_claude() -> i64 { 0 }
fn class_grok() -> i64 { 1 }
fn class_codex() -> i64 { 2 }
fn class_acp() -> i64 { 3 }
fn mode_research() -> i64 { 1 }
fn mode_write() -> i64 { 4 }
fn mode_check() -> i64 { 8 }
fn kind_head() -> i64 { 1 }
fn kind_frequency() -> i64 { 2 }
fn kind_frequency_high_read() -> i64 { 3 }
fn kind_contract_how() -> i64 { 4 }
fn kind_receive_how() -> i64 { 5 }
fn kind_followup_how() -> i64 { 6 }
fn kind_delegate_roles() -> i64 { 7 }
fn kind_delegate_none() -> i64 { 8 }
fn kind_main_roles() -> i64 { 9 }
fn kind_off_roles() -> i64 { 10 }
fn kind_review_rounds() -> i64 { 11 }
fn kind_write_delegation() -> i64 { 12 }
fn kind_read_only_line() -> i64 { 13 }
fn kind_main_applies() -> i64 { 14 }
fn kind_user_rules() -> i64 { 15 }
fn kind_targets_limited() -> i64 { 16 }
fn kind_workers() -> i64 { 17 }
fn kind_engine_modes() -> i64 { 18 }

// delegateOffered (l23-30): temporary or participant run never; claude / grok always; codex in execute mode or a new thread;
// ACP engines always; others never.
pub fn delegate_offered(engine_class: i64, mode_is_execute: bool, temporary: bool, participant_run: bool, new_thread: bool) -> i64 {
    if temporary || participant_run {
        return 0;
    }
    if engine_class == class_claude() || engine_class == class_grok() {
        return 1;
    }
    if engine_class == class_codex() {
        return if mode_is_execute || new_thread { 1 } else { 0 };
    }
    if engine_class == class_acp() {
        return 1;
    }
    0
}

// the gate of requestRulesBlock (l43-46): 0 no block, 1 normal block, 2 read-only block (codex outside execute mode).
pub fn rules_gate(has_main: bool, has_engine: bool, policy_invalid: bool, has_delegate_tool: bool, offered: bool, engine_is_codex: bool, mode_is_execute: bool) -> i64 {
    if !has_main || !has_engine || policy_invalid || !has_delegate_tool || !offered {
        return 0;
    }
    if engine_is_codex && !mode_is_execute { 2 } else { 1 }
}

// readModeDelegationRefusal (l66): 1 refuse, 0 allow.
pub fn read_refusal(engine_is_codex: bool, request_mode_code: i64, delegate_mode_is_research: bool) -> i64 {
    if !engine_is_codex || (request_mode_code != 1 && request_mode_code != 2) || delegate_mode_is_research {
        return 0;
    }
    1
}

// targetLabel (l74-77): which parts are joined. 1 engine label, 2 model, 4 effort, 8 the " · speed" tail.
pub fn target_label_parts(engine_ok: bool, model_ok: bool, effort_ok: bool, speed_ok: bool) -> i64 {
    let mut mask: i64 = 0;
    if engine_ok { mask += 1; }
    if model_ok { mask += 2; }
    if effort_ok { mask += 4; }
    if speed_ok { mask += 8; }
    mask
}

// rolesWith (l94): flag 1 for each role whose use matches and, in read-only mode, whose default mode is research.
pub fn roles_with(use_codes: &[i64], default_is_research: &[i64], want_use: i64, read_only: bool) -> Vec<i64> {
    let n = use_codes.len();
    let mut out: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < n {
        out.push(if use_codes[i] == want_use && (!read_only || default_is_research[i] != 0) { 1 } else { 0 });
        i += 1;
    }
    out
}

// the delegated role list (l101-108): per delegated role five numbers [kind, more, label parts, worker label parts,
// engine from main]. kind 0 one target, 1 with `more(n - 1)`, 2 auto (no first target: the label is main's).
pub fn delegated_plan(has_first: &[i64], target_counts: &[i64], first_model_ok: &[i64], first_effort_ok: &[i64], first_speed_ok: &[i64], main_model_ok: bool, main_effort_ok: bool) -> Vec<i64> {
    let n = has_first.len();
    let mut out: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < n {
        if has_first[i] != 0 {
            let count = target_counts[i];
            out.push(if count > 1 { 1 } else { 0 });
            out.push(if count > 1 { count - 1 } else { 0 });
            out.push(target_label_parts(true, first_model_ok[i] != 0, first_effort_ok[i] != 0, first_speed_ok[i] != 0));
            out.push(target_label_parts(true, first_model_ok[i] != 0, false, false));
            out.push(0);
        } else {
            out.push(2);
            out.push(0);
            out.push(target_label_parts(true, main_model_ok, main_effort_ok, false));
            out.push(target_label_parts(true, main_model_ok, false, false));
            out.push(1);
        }
        i += 1;
    }
    out
}

// the merge of workers by (label, caps) (l129-136): per group in first-seen order [first item index, mode count, modes in
// first-seen order, each once].
pub fn merge_workers(label_ids: &[i64], cap_ids: &[i64], mode_codes: &[i64]) -> Vec<i64> {
    let n = label_ids.len();
    let mut firsts: Vec<i64> = Vec::new();
    let mut group_of: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < n {
        let mut found: usize = firsts.len();
        let mut g: usize = 0;
        while g < firsts.len() {
            let f = firsts[g] as usize;
            if label_ids[f] == label_ids[i] && cap_ids[f] == cap_ids[i] {
                found = g;
                break;
            }
            g += 1;
        }
        if found == firsts.len() {
            firsts.push(i as i64);
        }
        group_of.push(found as i64);
        i += 1;
    }
    let mut out: Vec<i64> = Vec::new();
    let mut g: usize = 0;
    while g < firsts.len() {
        out.push(firsts[g]);
        let at = out.len();
        out.push(0);
        let mut count: usize = 0;
        let mut j: usize = 0;
        while j < n {
            if group_of[j] == g as i64 {
                let mode = mode_codes[j];
                let mut seen = false;
                let mut k: usize = 0;
                while k < count {
                    if out[at + 1 + k] == mode {
                        seen = true;
                        break;
                    }
                    k += 1;
                }
                if !seen {
                    out.push(mode);
                    count += 1;
                }
            }
            j += 1;
        }
        out[at] = count as i64;
        g += 1;
    }
    out
}

// the per-engine mode lines (l143-148): the mode bits that survive per engine, 0 for an engine that is not allowed. The host
// prints its own list order filtered by these bits and omits an engine whose bits are 0. Outside execute mode write and
// check are already dropped (l47); read-only keeps research only; writes denied drops write.
pub fn engine_mode_lines(allowed_flags: &[i64], mode_bits: &[i64], read_only: bool, allow_write: bool, mode_is_execute: bool) -> Vec<i64> {
    let n = allowed_flags.len();
    let mut out: Vec<i64> = Vec::new();
    let mut i: usize = 0;
    while i < n {
        let mut bits: i64 = if allowed_flags[i] != 0 { mode_bits[i] } else { 0 };
        if !mode_is_execute {
            bits = bits & (15 - mode_write() - mode_check());
        }
        if read_only {
            bits = bits & mode_research();
        } else if !allow_write {
            bits = bits & (15 - mode_write());
        }
        out.push(bits);
        i += 1;
    }
    out
}

// the line plan of delegationRulesBlock (l110-149): pairs [kind, argument] in order. Arguments: delegate roles the delegated
// count, main / off roles the listed count (0 prints "none"), user rules the notes kind, workers and engine modes the
// number of lines the host fills.
pub fn lines_plan(read_only: bool, frequency_high: bool, delegated_count: i64, main_count: i64, off_count: i64, main_applies: bool, notes_kind: i64, targets_limited: bool, workers_count: i64, engine_lines_count: i64) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    out.push(kind_head());
    out.push(0);
    out.push(if read_only && frequency_high { kind_frequency_high_read() } else { kind_frequency() });
    out.push(0);
    out.push(kind_contract_how());
    out.push(0);
    out.push(kind_receive_how());
    out.push(0);
    out.push(kind_followup_how());
    out.push(0);
    if delegated_count > 0 {
        out.push(kind_delegate_roles());
        out.push(delegated_count);
    } else {
        out.push(kind_delegate_none());
        out.push(0);
    }
    out.push(kind_main_roles());
    out.push(main_count);
    out.push(kind_off_roles());
    out.push(off_count);
    if !read_only {
        out.push(kind_review_rounds());
        out.push(0);
        out.push(kind_write_delegation());
        out.push(0);
    }
    if read_only {
        out.push(kind_read_only_line());
        out.push(0);
    }
    if main_applies && !read_only {
        out.push(kind_main_applies());
        out.push(0);
    }
    if notes_kind > 0 && !(read_only && (notes_kind == 1 || notes_kind == 2)) {
        out.push(kind_user_rules());
        out.push(notes_kind);
    }
    if targets_limited {
        out.push(kind_targets_limited());
        out.push(0);
    }
    if workers_count > 0 {
        out.push(kind_workers());
        out.push(workers_count);
    }
    if engine_lines_count > 0 {
        out.push(kind_engine_modes());
        out.push(engine_lines_count);
    }
    out
}
