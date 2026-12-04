// LMAP-CG hand Rust: Lair cabeafa5 src/logic/answered-source.ts `LEGACY_LOCAL_ANSWER` (l4) and `answeredSource`
// (l13-18), written first. `answeredFrom` is a code the host reads from the string (absent, 'local', 'device', any
// other string); `answeredBy` and `answeredDevice` are plain UTF-8 `&str`: in this function `undefined` and `''` act
// the same (the truthiness tests and `?? ''`), so `''` stands for both. The result union is a kind code plus one entry
// per field (LMAPAH-G1); the host rebuilds the object. The fns are in the same order as root.pruv.
#![allow(dead_code)]

const FROM_LOCAL: i64 = 1;
const FROM_DEVICE: i64 = 2;
const NONE: i64 = 0;
const LOCAL: i64 = 1;
const DEVICE: i64 = 2;
const LEGACY: i64 = 3;

// ---------------------------------------------------------------- codes (the host's answeredFrom -> code map)
pub fn from_absent() -> i64 {
    return 0;
}

pub fn from_local() -> i64 {
    return FROM_LOCAL;
}

pub fn from_device() -> i64 {
    return FROM_DEVICE;
}

pub fn from_other() -> i64 {
    return 3;
}

// ---------------------------------------------------------------- result kinds (null, local, device, legacy)
pub fn kind_none() -> i64 {
    return NONE;
}

pub fn kind_local() -> i64 {
    return LOCAL;
}

pub fn kind_device() -> i64 {
    return DEVICE;
}

pub fn kind_legacy() -> i64 {
    return LEGACY;
}

// ---------------------------------------------------------------- LEGACY_LOCAL_ANSWER (l4)
pub fn legacy_local_answer() -> String {
    return String::from("호스트 창");
}

// ---------------------------------------------------------------- answeredSource (l13-18)
// which member of the union (0 = null)
pub fn answered_source_kind(from: i64, by: &str, device: &str) -> i64 {
    if from == FROM_LOCAL {
        return LOCAL;
    }
    if from == FROM_DEVICE {
        return DEVICE;
    }
    if by.len() == 0 && device.len() == 0 {
        return NONE;
    }
    return LEGACY;
}

// `name: a.answeredBy ?? ''` of device and legacy; '' for null and local
pub fn answered_source_name(from: i64, by: &str, device: &str) -> String {
    let k = answered_source_kind(from, by, device);
    if k == DEVICE || k == LEGACY {
        return String::from(by);
    }
    return String::new();
}

// `...(a.answeredDevice ? { deviceId } : {})` of device and legacy
pub fn answered_source_has_device(from: i64, by: &str, device: &str) -> bool {
    let k = answered_source_kind(from, by, device);
    return (k == DEVICE || k == LEGACY) && device.len() > 0;
}

// the `deviceId` value when `answered_source_has_device`, else ''
pub fn answered_source_device(from: i64, by: &str, device: &str) -> String {
    if answered_source_has_device(from, by, device) {
        return String::from(device);
    }
    return String::new();
}

// `hostText: a.answeredBy === LEGACY_LOCAL_ANSWER` of legacy; false for the others
pub fn answered_source_host_text(from: i64, by: &str, device: &str) -> bool {
    return answered_source_kind(from, by, device) == LEGACY && by == "호스트 창";
}
