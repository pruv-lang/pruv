// LMAP-NQ / LMAP-ABY hand Rust: pure parts of src/remote/phone-delegation.ts at Lair dc75b4738 (steer text paging,
// direct and retry record picks). Walks bytes as u8 / usize and never widens to i64 (LMAPHE-S1). Source and Candidate
// are passed by value / slice as the Pruv entries take them (no `ref` enum params, LMAPPLAN176-G1).

#[derive(Debug, PartialEq)]
pub struct Page { pub start_byte: usize, pub end_byte: usize, pub start_units: usize, pub next_units: Option<usize> }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source { Missing, Pending, Ready }

pub struct Candidate { pub was_before: bool, pub same_lineage: bool }

#[derive(Debug, PartialEq)]
pub enum Retry { Lost, Waiting, Created(usize) }

// DELEGATION_STEER_PAGE_CHARS (54): 32 * 1024 UTF-16 units
fn page_units() -> usize {
    32768
}

// delegationSteerText paging (64-76). One byte walk counts UTF-16 units (a 4-byte lead is 2 units, a continuation byte
// none). The first character holding unit `offset` is where the page starts (an offset on the low unit of a pair
// pulls back to the pair); the first character that reaches unit `start + page` ends the page before it.
pub fn page_bounds(text: &str, offset_units: usize) -> Page {
    let b = text.as_bytes();
    let n = b.len();
    let mut started = false;
    let mut ended = false;
    let mut start_byte = 0usize;
    let mut start_units = 0usize;
    let mut limit = 0usize;
    let mut end_byte = n;
    let mut next_units: Option<usize> = None;
    let mut u = 0usize;
    let mut i = 0usize;
    while i < n && !ended {
        let c = b[i];
        if c < 128 || c >= 192 {
            let mut w = 1usize;
            if c >= 240 {
                w = 2;
            }
            if !started {
                if u + w > offset_units {
                    started = true;
                    start_byte = i;
                    start_units = u;
                    limit = u + page_units();
                }
            } else if u + w > limit {
                ended = true;
                end_byte = i;
                next_units = Some(u);
            }
            u += w;
        }
        i += 1;
    }
    if !started {
        start_byte = n;
        start_units = u;
    }
    Page { start_byte, end_byte, start_units, next_units }
}

// delegationDirect lookup (105-114): the first record whose direct.clientRequestId matches, or None (lost).
pub fn direct_pick(matches: &[bool]) -> Option<usize> {
    let n = matches.len();
    let mut i = 0;
    while i < n {
        let m = matches[i];
        if m {
            return Some(i);
        }
        i += 1;
    }
    None
}

// delegationRetry pick (125-146): lost, waiting, or the one fresh record of the source lineage.
pub fn retry_pick(source: Source, list: &[Candidate]) -> Retry {
    match source {
        Source::Missing => { return Retry::Lost; }
        Source::Pending => { return Retry::Waiting; }
        Source::Ready => {}
    }
    let n = list.len();
    let mut found: Option<usize> = None;
    let mut count = 0usize;
    let mut i = 0;
    while i < n {
        let r = &list[i];
        if !r.was_before && r.same_lineage {
            if count == 0 {
                found = Some(i);
            }
            count += 1;
        }
        i += 1;
    }
    if count == 1 {
        match found {
            Some(f) => { return Retry::Created(f); }
            None => { return Retry::Lost; }
        }
    }
    Retry::Lost
}
