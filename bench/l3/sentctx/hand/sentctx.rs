// LMAP-EN hand Rust (written first): Lair 590e20c4 src/backend/sent-context.ts, the decision half: `BLOCKS`,
// `RESENDLESS_ENGINES`, `pickContextBlocks`, the `markCompacted` drop test and `recordCompleted`'s apply test and kept
// prints (README.md "Entries"). Blocks are slots 0 memory, 1 rules, 2 output (bit `1 << b`); the host passes the
// 16-char print of each present block (`contextFingerprint` is crypto) and keeps the pending map by turn id.
#![allow(dead_code)]

// engine codes (the host maps the engine string; any other engine is 0)
pub fn engine_claude() -> i64 { 1 }
pub fn engine_codex() -> i64 { 2 }

// BLOCKS: memory, rules, output
pub fn block_count() -> i64 { 3 }

// RESENDLESS_ENGINES.has(engine)
pub fn resendless(engine: i64) -> bool {
    engine == engine_claude() || engine == engine_codex()
}

// pickContextBlocks: send mask | pending mask << 3 | skipped << 6
pub fn pick_blocks(engine: i64, resume: &str, has_resume: bool, has_binding: bool, bound_thread: &str, has_bound: bool,
    fork: bool, rewind: bool, stored: &Vec<String>, stored_has: i64, prints: &Vec<String>, present: i64) -> i64 {
    let listed = resendless(engine);
    let reusable = listed && has_resume && !resume.is_empty() && has_binding && has_bound && bound_thread == resume
        && !fork && !rewind;
    let mut send: i64 = 0;
    let mut pending: i64 = 0;
    let mut skipped: i64 = 0;
    let mut b: i64 = 0;
    while b < 3 {
        let bit: i64 = 1 << b;
        if present & bit != 0 {
            if listed {
                pending |= bit;
            }
            if reusable && stored_has & bit != 0 && stored[b as usize] == prints[b as usize] {
                skipped = 1;
            } else {
                send |= bit;
            }
        }
        b += 1;
    }
    send | pending << 3 | skipped << 6
}

// recordCompleted's early return: a pending entry, not compacted, a binding whose thread is the result thread
pub fn record_applies(has_pending: bool, compacted: bool, has_binding: bool, bound_thread: &str, has_bound: bool,
    thread: &str) -> bool {
    has_pending && !compacted && has_binding && has_bound && bound_thread == thread
}

// recordCompleted's kept prints: a pending print whose block was sent, or every pending print when the request
// resumed the result thread
pub fn record_kept(pending: i64, sent: i64, resume: &str, has_resume: bool, thread: &str) -> i64 {
    let same = has_resume && resume == thread;
    let mut kept: i64 = 0;
    let mut b: i64 = 0;
    while b < 3 {
        let bit: i64 = 1 << b;
        if pending & bit != 0 && (same || sent & bit != 0) {
            kept |= bit;
        }
        b += 1;
    }
    kept
}

// markCompacted: the slot binding's sentContext is dropped when it has one
pub fn compact_drops(has_sent_context: bool) -> bool {
    has_sent_context
}
