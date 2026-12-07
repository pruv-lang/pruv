// Hand Rust for login-capture.ts (Lair 5f14b25b): concrete / ownOrigin (207-219), originsIn (221-228),
// the sync key of syncOrigins (230-237) and allowedRate (238-243), plus vault.ts isStorableOrigin (98-106).
// Host: `new URL(origin).origin === origin` (LMAPBE-G1), the frame and context maps, Date.now, timers.
// Bytes are walked as u8 / usize (LMAPHE-S1).

const RATE_LIMIT: u32 = 5;
const WINDOW_MS: u64 = 1000;

pub struct RateStep {
    pub at: u64,
    pub count: u32,
    pub allowed: bool,
}

// `reparsed_same` is the host fact `new URL(origin).origin === origin` (false when the parse throws).
pub fn concrete(origin: &str, reparsed_same: bool) -> bool {
    !origin.is_empty() && origin != "null" && reparsed_same
}

pub fn own_origin(origin: &str, reparsed_same: bool) -> String {
    if concrete(origin, reparsed_same) { origin.to_owned() } else { String::new() }
}

// isStorableOrigin on an own origin (already concrete): the scheme is http or https.
fn storable(origin: &str) -> bool {
    let bytes = origin.as_bytes();
    bytes.starts_with(b"http://") || bytes.starts_with(b"https://")
}

pub fn origins_in(list: &Vec<String>) -> Vec<String> {
    let mut found: Vec<String> = list.iter().filter(|o| storable(o)).cloned().collect();
    found.sort();
    found.dedup();
    found
}

// The run-time length guard of the Pruv side (2^39 bytes) is mirrored; it is far above the judged range.
const KEY_LIMIT: usize = 549_755_813_888;

pub fn sync_key(list: &Vec<String>) -> String {
    let mut out = String::new();
    for (i, origin) in list.iter().enumerate() {
        if i > 0 && out.len() < KEY_LIMIT {
            out.push('\n');
        }
        if origin.len() <= KEY_LIMIT - out.len() {
            out.push_str(origin);
        }
    }
    out
}

pub fn allowed_rate(at: u64, count: u32, now: u64) -> RateStep {
    let (at, count) = if now >= at && now - at >= WINDOW_MS { (now, 0) } else { (at, count) };
    let count = count + 1;
    RateStep { at, count, allowed: count <= RATE_LIMIT }
}
