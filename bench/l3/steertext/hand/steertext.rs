// LMAP-NQ hand Rust: pure parts of src/remote/phone-delegation.ts at Lair ec8f9b03 (steer text paging, direct and
// retry record picks). Walks bytes as u8 / usize and never widens to i64 (LMAPHE-S1); the four i64 result fields and
// the i64 offset are the entry boundary only.

pub struct PageBounds { pub start_byte: i64, pub end_byte: i64, pub start_units: i64, pub next_units: i64 }

// DELEGATION_STEER_PAGE_CHARS (53): 32 * 1024 UTF-16 units
fn page_units() -> usize { 32768 }

// delegationSteerText paging (64-79). One byte walk counts UTF-16 units (a 4-byte lead is 2 units, a continuation byte
// none). The first character holding unit `offset` is where the page starts (an offset on the low unit of a pair
// pulls back to the pair); the first character that reaches unit `start + page` ends the page before it.
pub fn page_bounds(text: &str, offset_units: i64) -> PageBounds {
    let b = text.as_bytes();
    let n = b.len();
    let s = offset_units as usize;
    let mut started = false;
    let mut ended = false;
    let mut start_byte = 0usize;
    let mut start_units = 0usize;
    let mut limit = 0usize;
    let mut end_byte = n;
    let mut next_units: i64 = -1;
    let mut u = 0usize;
    let mut i = 0usize;
    while i < n && !ended {
        let c = b[i];
        if c < 128 || c >= 192 {
            let w = if c >= 240 { 2 } else { 1 };
            if !started {
                if u + w > s {
                    started = true;
                    start_byte = i;
                    start_units = u;
                    limit = u + page_units();
                }
            } else if u + w > limit {
                ended = true;
                end_byte = i;
                next_units = u as i64;
            }
            u += w;
        }
        i += 1;
    }
    if !started {
        start_byte = n;
        start_units = u;
    }
    PageBounds { start_byte: start_byte as i64, end_byte: end_byte as i64, start_units: start_units as i64, next_units }
}

// delegationDirect lookup (105-114): the first record whose direct.clientRequestId matches, or -1 (lost).
pub fn direct_pick(match_flags: &[i64]) -> i64 {
    let mut i = 0;
    while i < match_flags.len() {
        if match_flags[i] != 0 { return i as i64; }
        i += 1;
    }
    -1
}

// delegationRetry pick (125-146): -1 lost, -2 waiting, else the one fresh record of the source lineage.
pub fn retry_pick(source_found: bool, source_pending: bool, was_before: &[i64], same_lineage: &[i64]) -> i64 {
    if !source_found { return -1; }
    if source_pending { return -2; }
    let mut found = -1i64;
    let mut count = 0usize;
    let mut i = 0;
    while i < was_before.len() {
        if was_before[i] == 0 && same_lineage[i] != 0 {
            if count == 0 { found = i as i64; }
            count += 1;
        }
        i += 1;
    }
    if count == 1 { found } else { -1 }
}
