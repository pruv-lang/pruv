pub fn boundary_code(has_boundary: bool, available: bool) -> i64 {
    if !has_boundary {
        return 0;
    }
    return if available { 1 } else { 2 };
}

pub fn keys_line_mask(has_anthropic: bool, has_openai: bool) -> i64 {
    let anthropic: i64 = if has_anthropic { 1 } else { 0 };
    let openai: i64 = if has_openai { 2 } else { 0 };
    return anthropic + openai;
}

pub fn run_allow_state(editor: bool, run: bool, allowed: i64, available: bool, disabled: bool) -> i64 {
    if !editor {
        return 0;
    }
    let policy_off: bool = allowed == 2;
    let on: bool = run && !policy_off;
    let input_disabled: bool = disabled || policy_off || (!available && !run);
    let desc: i64 = if policy_off {
        1
    } else if !available && run {
        2
    } else if !available {
        3
    } else if run {
        4
    } else {
        5
    };
    let policy_bit: i64 = if policy_off { 2 } else { 0 };
    let on_bit: i64 = if on { 4 } else { 0 };
    let disabled_bit: i64 = if input_disabled { 8 } else { 0 };
    return 1 + policy_bit + on_bit + disabled_bit + 16 * desc;
}

pub fn toggle_needs_confirm(next: bool) -> bool {
    return next;
}

pub fn owner_sees(has_run_as: bool, participant_mode: bool) -> bool {
    return has_run_as && !participant_mode;
}

pub fn run_view_present(person_id: &str, has_run: bool) -> bool {
    return person_id.len() != 0 && has_run;
}

pub fn project_id_source(has_own: bool, found: bool) -> i64 {
    if has_own {
        return 1;
    }
    return if found { 2 } else { 0 };
}

pub fn is_editor(roles: &[i64]) -> bool {
    let mut i: usize = 0;
    while i < roles.len() {
        if roles[i] == 1 {
            return true;
        }
        i = i + 1;
    }
    return false;
}

pub fn may_run(has_view: bool, project_id: &str, listed: bool) -> bool {
    return has_view && project_id.len() != 0 && listed;
}

pub fn participant_run_provider(engine: i64) -> i64 {
    if engine == 0 {
        return 0;
    }
    return if engine == 1 { 1 } else { -1 };
}

pub fn run_session_provider(has_view: bool, has_run_as: bool, run_as_person: &str, view_person: &str, may: bool, engine: i64) -> i64 {
    if !has_view || !has_run_as || run_as_person != view_person {
        return -1;
    }
    if !may {
        return -1;
    }
    return participant_run_provider(engine);
}

fn ascii_alnum(byte: u8) -> bool {
    return (byte >= 48 && byte <= 57) || (byte >= 65 && byte <= 90) || (byte >= 97 && byte <= 122);
}

pub fn key_tail_start(tail: &str) -> i64 {
    let bytes = tail.as_bytes();
    if bytes.len() == 0 {
        return -1;
    }
    let mut i: usize = 0;
    while i < bytes.len() {
        if ascii_alnum(bytes[i]) {
            break;
        }
        i = i + 1;
    }
    return i as i64;
}

pub fn run_open(has_session: bool, connected: bool) -> bool {
    return has_session && connected;
}

pub fn has_key_tail(stripped: &str) -> bool {
    return stripped.len() != 0;
}

fn ascii_space(byte: u8) -> bool {
    return byte == 32 || (byte >= 9 && byte <= 13);
}

fn skip_space(value: &str) -> usize {
    let bytes = value.as_bytes();
    let mut lo: usize = 0;
    while lo < bytes.len() {
        if !ascii_space(bytes[lo]) {
            break;
        }
        lo = lo + 1;
    }
    return lo;
}

fn claude_default(model: &str) -> bool {
    return model.as_bytes() == b"sonnet";
}

fn codex_default(model: &str) -> bool {
    return model.as_bytes() == b"gpt-5.6-luna";
}

pub fn default_model_swap(model: &str, old_engine: i64) -> bool {
    if old_engine != 0 && old_engine != 1 {
        return false;
    }
    let bytes = model.as_bytes();
    let lo: usize = skip_space(model);
    let mut hi: usize = bytes.len();
    while hi > lo {
        if !ascii_space(bytes[hi - 1]) {
            break;
        }
        hi = hi - 1;
    }
    let trimmed = &model[lo..hi];
    if old_engine == 0 {
        return claude_default(trimmed);
    }
    return codex_default(trimmed);
}

pub fn input_blocked(value: &str, busy: bool) -> bool {
    return busy || skip_space(value) == value.len();
}

pub fn remove_disabled(raw_tail: &str, busy: bool) -> bool {
    if busy || raw_tail.len() == 0 {
        return true;
    }
    return key_tail_start(raw_tail) == raw_tail.len() as i64;
}
