#![allow(dead_code)]
// LMAP-OL hand Rust: Lair ea9c703a src/desktop/provider-keys.ts and src/desktop/participant-keys.ts, the pure parts only.
// Text is UTF-8 walked as u8 with usize indexes (LMAPHE-S1). The host trims (`value.trim()`) before the key checks,
// keeps safeStorage, file IO, JSON, the `t(...)` texts, the `Record` / `Set` walks and the `typeof` tests.

// MAX_KEY (provider-keys.ts l10)
pub fn provider_key_max() -> i64 {
    4096
}

// MIN_KEY (participant-keys.ts l13)
pub fn participant_key_min() -> i64 {
    20
}

// MAX_KEY (participant-keys.ts l14)
pub fn participant_key_max() -> i64 {
    400
}

// providerKeyStatus (provider-keys.ts l16-22) on the host's safeStorage answers: 0 available, 1 encryption not
// available, 2 linux `basic_text` backend, 3 a safeStorage call threw. Every non-zero code is `{ available: false }`.
pub fn key_status_code(encryption_ok: bool, linux: bool, basic_text: bool, threw: bool) -> i64 {
    if threw {
        3
    } else if !encryption_ok {
        1
    } else if linux && basic_text {
        2
    } else {
        0
    }
}

// [0-9a-f]
fn is_hex_lower(b: u8) -> bool {
    b.is_ascii_digit() || (b >= b'a' && b <= b'f')
}

// [a-f\d] with the `i` flag
fn is_hex_any(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

// UTF-16 units a UTF-8 byte starts: 2 for a 4-byte lead, 0 for a continuation byte, else 1
fn units(b: u8) -> usize {
    if b >= 240 {
        2
    } else if b < 128 || b >= 192 {
        1
    } else {
        0
    }
}

// the control set [\u0000-\u001f\u007f-\u009f  ] starts at byte i (C0 and DEL, C2 80..9F, E2 80 A8/A9)
fn ctl_at(t: &[u8], i: usize) -> bool {
    let b = t[i];
    if b < 32 || b == 127 {
        return true;
    }
    if b == 194 && i + 1 < t.len() && t[i + 1] >= 128 && t[i + 1] <= 159 {
        return true;
    }
    if b == 226 && i + 2 < t.len() && t[i + 1] == 128 && (t[i + 2] == 168 || t[i + 2] == 169) {
        return true;
    }
    false
}

// bytes[start..] is exactly `pattern`
fn eq_from(t: &[u8], start: usize, pattern: &str) -> bool {
    let p = pattern.as_bytes();
    if t.len() - start != p.len() {
        return false;
    }
    let mut i = 0;
    while i < p.len() {
        if t[start + i] != p[i] {
            return false;
        }
        i += 1;
    }
    true
}

// ACCOUNT_ID /^acc_[0-9a-f]{16}$/ (provider-keys.ts l9, validAccountId l24 after the host's `typeof`)
pub fn valid_account_id(id: &str) -> bool {
    let t = id.as_bytes();
    if t.len() != 20 {
        return false;
    }
    if t[0] != 97 || t[1] != 99 || t[2] != 99 || t[3] != 95 {
        return false;
    }
    let mut i = 4;
    while i < 20 {
        if !is_hex_lower(t[i]) {
            return false;
        }
        i += 1;
    }
    true
}

// cleanProviderKey (provider-keys.ts l27-35) on the host-trimmed key: 0 ok, 1 empty, 2 longer than 4096 UTF-16 units,
// 3 control character. The host keeps code 4 (not text) and the reason texts.
pub fn clean_provider_key(key: &str) -> i64 {
    let t = key.as_bytes();
    let n = t.len();
    if n == 0 {
        return 1;
    }
    let mut u = 0;
    let mut ctl = false;
    let mut i = 0;
    while i < n {
        if ctl_at(t, i) {
            ctl = true;
        }
        u += units(t[i]);
        if u > 4096 {
            return 2;
        }
        i += 1;
    }
    if ctl {
        return 3;
    }
    0
}

// the first 36 bytes are 8-4-4-4-12 hex (either case); the caller holds at least 36 bytes
fn person_ok(t: &[u8]) -> bool {
    let mut i = 0;
    while i < 36 {
        let b = t[i];
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if b != 45 {
                return false;
            }
        } else if !is_hex_any(b) {
            return false;
        }
        i += 1;
    }
    true
}

// PERSON_ID (participant-keys.ts l11, validPerson l16 after the host's `typeof`): 8-4-4-4-12 hex, either case
pub fn valid_person(id: &str) -> bool {
    let t = id.as_bytes();
    t.len() == 36 && person_ok(t)
}

// the provider code of t[from..]: 1 anthropic, 2 openai, 0 neither
fn provider_code(t: &[u8], from: usize) -> i64 {
    if eq_from(t, from, "anthropic") {
        1
    } else if eq_from(t, from, "openai") {
        2
    } else {
        0
    }
}

// validProvider (participant-keys.ts l12, l17 after the host's `typeof`): 1 anthropic, 2 openai, 0 neither
pub fn valid_provider(name: &str) -> i64 {
    provider_code(name.as_bytes(), 0)
}

// `name.split(':')[0]` as a byte offset (participant-keys.ts l67 and l105): the first ':' or the whole name
pub fn person_end(name: &str) -> i64 {
    let t = name.as_bytes();
    let mut i = 0;
    while i < t.len() && t[i] != 58 {
        i += 1;
    }
    i as i64
}

// the readSealed name filter (participant-keys.ts l42-43): `person:provider` and nothing after it.
// 0 malformed, else the provider code (1 anthropic, 2 openai). A valid name has its person in name[..36].
pub fn valid_slot(name: &str) -> i64 {
    let t = name.as_bytes();
    if t.len() < 37 || t[36] != 58 {
        return 0;
    }
    if !person_ok(t) {
        return 0;
    }
    provider_code(t, 37)
}

// cleanParticipantKey (participant-keys.ts l21-28) on the host-trimmed key: 0 ok, 1 fewer than 20 or more than 400
// UTF-16 units, 2 control character. The host keeps code 4 (not text) and the reason texts.
pub fn clean_participant_key(key: &str) -> i64 {
    let t = key.as_bytes();
    let n = t.len();
    let mut u = 0;
    let mut ctl = false;
    let mut i = 0;
    while i < n {
        if ctl_at(t, i) {
            ctl = true;
        }
        u += units(t[i]);
        if u > 400 {
            return 1;
        }
        i += 1;
    }
    if u < 20 {
        return 1;
    }
    if ctl {
        return 2;
    }
    0
}
