pub fn is_version(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 64 { return false; }
    let mut i: usize = 0;
    while i < bytes.len() {
        let b: u8 = bytes[i];
        if !((48 <= b && b <= 57) || (97 <= b && b <= 102)) { return false; }
        i += 1;
    }
    return true;
}

fn at(bytes: &[u8], start: usize, pattern: &str) -> bool {
    let pattern = pattern.as_bytes();
    if pattern.len() > bytes.len() - start { return false; }
    let mut i: usize = 0;
    while i < pattern.len() {
        if bytes[start + i] != pattern[i] { return false; }
        i += 1;
    }
    return true;
}

fn space(bytes: &[u8], i: usize) -> usize {
    let x: u8 = bytes[i];
    if (9 <= x && x <= 13) || x == 32 { return 1; }
    if bytes.len() - i < 2 { return 0; }
    let y: u8 = bytes[i + 1];
    if x == 194 && y == 160 { return 2; }
    if bytes.len() - i < 3 { return 0; }
    let z: u8 = bytes[i + 2];
    if x == 225 && y == 154 && z == 128 { return 3; }
    if x == 226 && y == 128 && ((128 <= z && z <= 138) || z == 168 || z == 169 || z == 175) { return 3; }
    if x == 226 && y == 129 && z == 159 { return 3; }
    if x == 227 && y == 128 && z == 128 { return 3; }
    if x == 239 && y == 187 && z == 191 { return 3; }
    return 0;
}

pub fn has_rules_marker(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i: usize = 0;
    while i < bytes.len() {
        if bytes[i] == 60 && at(bytes, i, "<!--") {
            if at(bytes, i, "<!-- lair:rules:end -->") { return true; }
            let mut j: usize = i + 4;
            while j < bytes.len() {
                let width: usize = space(bytes, j);
                if width == 0 { break; }
                j += width;
            }
            if at(bytes, j, "lair:rules:start") { return true; }
        }
        i += 1;
    }
    return false;
}

fn contains(engines: &[i64], engine: i64) -> bool {
    let mut i: usize = 0;
    while i < engines.len() {
        if engines[i] == engine { return true; }
        i += 1;
    }
    return false;
}

pub fn engine_mask(engines: &[i64]) -> i64 {
    let mut engine: i64 = 0;
    let mut bit: i64 = 1;
    let mut mask: i64 = 0;
    while engine < 10 {
        if contains(engines, engine) { mask += bit; }
        bit *= 2;
        engine += 1;
    }
    return mask;
}

pub fn ai_read_bits(for_ai: bool, has_offset: bool) -> i64 {
    if !for_ai { return 0; }
    if has_offset { return 3; }
    return 1;
}

pub fn expected_revision_of(state: i64, value: i64) -> i64 {
    if state == 1 { return -1; }
    if state == 2 && 0 <= value && value <= 9007199254740991 { return value; }
    return -2;
}

pub fn memory_code(ids_ok: bool, kind: i64, name_ok: bool, for_ai: bool, has_offset: bool,
                   version_is_str: bool, version: &str, text_is_str: bool, text_units: i64) -> i64 {
    if !ids_ok { return -1; }
    if kind == 0 { return 0; }
    if !name_ok { return -2; }
    if kind == 1 {
        let mut code: i64 = 8 + ai_read_bits(for_ai, has_offset);
        if for_ai && version_is_str { code += 4; }
        return code;
    }
    if !version_is_str || !is_version(version) { return -3; }
    if kind == 3 { return 16; }
    if kind == 2 && text_is_str && text_units <= 2097152 { return 24; }
    return -1;
}

pub fn project_code(id_ok: bool, kind: i64, name_code: i64, for_ai: bool, has_offset: bool,
                    version_is_str: bool, version: &str, text_is_str: bool, text_units: i64) -> i64 {
    if !id_ok { return -1; }
    if kind == 0 { return ai_read_bits(for_ai, has_offset); }
    if name_code < 0 || name_code >= 5 { return -2; }
    if kind == 1 {
        let mut code: i64 = 8 + ai_read_bits(for_ai, has_offset);
        if for_ai && version_is_str { code += 4; }
        return code;
    }
    if kind == 2 && version_is_str && is_version(version) && text_is_str && text_units <= 2097152 {
        return 16;
    }
    return -1;
}

fn entries_ok(entries: &[i64], max: i64) -> bool {
    let mut i: usize = 0;
    while i < entries.len() {
        let value: i64 = entries[i];
        if value < 0 || value > max { return false; }
        i += 1;
    }
    return true;
}

pub fn common_code(kind: i64, for_ai: bool, has_offset: bool, scope_state: i64, rev_state: i64,
                   rev_value: i64, text_is_str: bool, text: &str, engines_is_array: bool,
                   engines: &[i64], consent_state: i64, consent: &[i64], resolve_path_ok: bool,
                   mode_ok: bool, exp_state: i64, exp_value: i64) -> i64 {
    if kind == 0 {
        if !for_ai { return 0; }
        if scope_state == 2 { return -1; }
        let mut code: i64 = 8;
        if has_offset { code += 1; }
        if scope_state == 1 { code += 2; }
        if expected_revision_of(rev_state, rev_value) >= 0 { code += 4; }
        return code;
    }
    if scope_state != 1 { return -1; }
    if kind == 1 {
        if !text_is_str || text.len() > 32768 { return -2; }
        if has_rules_marker(text) { return -3; }
        if !engines_is_array || !entries_ok(engines, 9) { return -4; }
        if consent_state == 2 || (consent_state == 1 && (consent.len() > 8 || !entries_ok(consent, 4096))) {
            return -5;
        }
        if expected_revision_of(exp_state, exp_value) == -2 { return -6; }
        return 16;
    }
    if kind == 2 && resolve_path_ok && mode_ok {
        if expected_revision_of(exp_state, exp_value) == -2 { return -6; }
        return 24;
    }
    return -1;
}
