fn is_ime_key(key: &str) -> bool {
    return key == "CapsLock" || key == "HangulMode" || key == "Hangul" || key == "HanjaMode"
        || key == "Hanja" || key == "Lang1" || key == "Lang2" || key == "KanaMode"
        || key == "Convert" || key == "NonConvert" || key == "Process" || key == "Dead"
        || key == "Unidentified";
}

fn modifier_class(code: &str) -> i64 {
    if code == "ShiftLeft" || code == "ShiftRight" || code == "AltLeft" || code == "AltRight" { return 1; }
    if code == "ControlLeft" || code == "ControlRight" { return 2; }
    if code == "MetaLeft" || code == "MetaRight" || code == "OSLeft" || code == "OSRight" { return 3; }
    return 0;
}

fn is_one_char(key: &str) -> bool {
    let bytes: &[u8] = key.as_bytes();
    if bytes.len() == 0 { return false; }
    let mut i: usize = 1;
    while i < bytes.len() {
        let byte: u8 = bytes[i];
        if byte < 128 || byte >= 192 { return false; }
        i = i + 1;
    }
    return true;
}

pub fn input_ready(has_state: bool, input_problem: bool, phase_open: bool, video_width: i64) -> bool {
    return has_state && !input_problem && phase_open && video_width != 0;
}

pub fn pointer_ready(
    has_state: bool, input_problem: bool, phase_open: bool, video_width: i64, pointer_hold: bool
) -> bool {
    return input_ready(has_state, input_problem, phase_open, video_width) && !pointer_hold;
}

pub fn host_code_index(code: &str, guest_mac: bool, host_mac: bool) -> i64 {
    if guest_mac == host_mac { return -1; }
    if code == "MetaLeft" { return 0; }
    if code == "MetaRight" { return 1; }
    if code == "OSLeft" { return 2; }
    if code == "OSRight" { return 3; }
    if code == "ControlLeft" { return 4; }
    if code == "ControlRight" { return 5; }
    return -1;
}

pub fn holds_paste_modifier(code: &str, guest_mac: bool, host_mac: bool) -> bool {
    let idx: i64 = host_code_index(code, guest_mac, host_mac);
    if idx < 0 {
        if host_mac { return code == "MetaLeft"; }
        return code == "ControlLeft";
    }
    if host_mac { return idx == 4; }
    return idx == 0 || idx == 2;
}

pub fn release_plan(down_sent: bool, phase_open: bool) -> i64 {
    let mut out: i64 = 0;
    if down_sent { out = out * 16 + 1; }
    out = out * 16 + 2;
    out = out * 16 + 3;
    if phase_open { out = out * 16 + 4; }
    return out;
}

pub fn paste_plan(ok: bool, empty: bool, held: bool) -> i64 {
    if !ok { return 5; }
    if empty { return 6; }
    let mut out: i64 = 0;
    if !held { out = out * 16 + 1; }
    out = out * 16 + 2;
    out = out * 16 + 3;
    if !held { out = out * 16 + 4; }
    return out;
}

pub fn on_key(
    root: bool, is_down: bool, sent_has_code: bool, inside_root: bool, grab: bool,
    palette: bool, target_is_ime: bool, input_ready_now: bool, event_composing: bool,
    composing: bool, key_code: i64, alt_graph: bool, meta: bool, ctrl: bool,
    alt: bool, repeat: bool, guest_mac: bool, code: &str, key: &str
) -> i64 {
    let mut out: i64 = 0;
    if !root { return out; }
    let sent: bool = !is_down && sent_has_code;
    if sent { out = out * 16 + 3; }
    if !inside_root { return out; }
    if is_down && !grab && palette && key != "Escape" { return out; }
    out = out * 16 + 1;
    if !is_down {
        if sent { out = out * 16 + 2; }
        return out;
    }
    if !target_is_ime || !input_ready_now { return out; }
    if event_composing || composing || key_code == 229 || is_ime_key(key) { return out; }
    let shortcut: bool = !alt_graph && (meta || ctrl || (alt && !guest_mac));
    if code == "KeyV" && ((guest_mac && meta && !ctrl) || (!guest_mac && ctrl && !meta)) && !alt {
        out = out * 16 + 2;
        if !repeat { out = out * 16 + 4; }
        return out;
    }
    let class: i64 = modifier_class(code);
    if class != 0 {
        if class >= 2 && !grab { return out; }
        if !guest_mac && class == 3 { return out; }
        out = out * 16 + 2;
        if !repeat && !sent_has_code { out = out * 16 + 5; }
        return out;
    }
    if (meta || ctrl) && !grab { return out; }
    if !shortcut && is_one_char(key) && !(key == " " && code == "Space") {
        out = out * 16 + 2;
        out = out * 16 + 6;
        return out;
    }
    out = out * 16 + 2;
    let win_combo: bool = !guest_mac && meta;
    if win_combo && repeat { return out; }
    if repeat && sent_has_code {
        out = out * 16 + 7;
        return out;
    }
    if win_combo { out = out * 16 + 8; }
    out = out * 16 + 5;
    if meta { out = out * 16 + 3; }
    if win_combo { out = out * 16 + 9; }
    return out;
}
