pub fn args_ok(object_code: i64, value_kinds: &[i64], json_bytes: i64) -> bool {
    if object_code != 1 { return false; }
    let mut i: usize = 0;
    while i < value_kinds.len() {
        if value_kinds[i] < 0 || value_kinds[i] > 2 { return false; }
        i += 1;
    }
    json_bytes <= 4096
}

pub fn time_ok(finite_number: bool, at_least_zero: bool) -> bool {
    finite_number && at_least_zero
}

pub fn flag_bit(on: bool, bit: i64) -> i64 {
    if on { return bit; }
    0
}

pub fn call_mask(
    has_call: bool, call_id_is_string: bool, call_id_empty: bool, command_is_string: bool,
    session_state: i64, args_present: bool, object_code: i64, value_kinds: &[i64],
    json_bytes: i64, remaining_finite: bool, remaining_at_least_zero: bool,
    deadline_finite: bool, deadline_at_least_zero: bool, window_hidden_true: bool
) -> i64 {
    if !has_call || !call_id_is_string || call_id_empty || !command_is_string
        || (session_state != 0 && session_state != 1) { return -1; }
    if args_present && !args_ok(object_code, value_kinds, json_bytes) { return -1; }
    let remaining = time_ok(remaining_finite, remaining_at_least_zero);
    let deadline = time_ok(deadline_finite, deadline_at_least_zero);
    flag_bit(session_state == 1, 1) + flag_bit(args_present, 2)
        + flag_bit(remaining, 4) + flag_bit(deadline, 8) + flag_bit(window_hidden_true, 16)
}

pub fn section_codes(app_actions: bool, guides: bool, memory: bool, web: bool, codex: bool) -> Vec<i64> {
    let core = app_actions && guides;
    let mut sections = Vec::with_capacity(14);
    sections.push(0);
    if memory {
        if core { sections.push(1); } else { sections.push(2); }
    }
    if codex { sections.push(3); } else { sections.push(4); }
    if core { sections.push(5); } else { sections.push(6); }
    if web { sections.push(7); }
    sections.push(8);
    sections.push(9);
    sections.push(10);
    if core { sections.push(11); } else { sections.push(12); }
    if app_actions {
        if core {
            sections.push(13);
            sections.push(14);
        } else {
            sections.push(15);
            sections.push(16);
        }
    }
    if core { sections.push(17); } else { sections.push(18); }
    sections.push(19);
    sections.push(20);
    sections
}
