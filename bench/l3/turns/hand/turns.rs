// LMAP-M hand Rust (written first): turns and sends (Lair 657ef63e). shared/turn-outcome.ts `activityOutcome`,
// logic/send-cancel.ts `sameSendCancelTarget`, logic/delegation-time.ts `delegationLongSeconds`, cli/lair.ts
// `limitFor`, logic/board-spot.ts `freeBoardSpot`. No IO. root.pruv has the same structure (README.md has the table).
#![allow(dead_code)]

// ---------------------------------------------------------------- byte helper
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

// ---------------------------------------------------------------- shared/turn-outcome.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Running, Done, NoResult, Failed, Declined }

/// `activityOutcome`: declined, then a confirmed search (searchExempt) with exit 1 is no-result, then failed status or a
/// non-zero exit code is failed, then running or ok. `search_exempt` is `searchExempt === true`.
pub fn activity_outcome(kind: &str, status: &str, exit_code: Option<i64>, search_exempt: bool) -> Outcome {
    if same(status, "declined") {
        return Outcome::Declined;
    }
    if same(kind, "command") && search_exempt && exit_code == Some(1) {
        return Outcome::NoResult;
    }
    let mut nonzero = false;
    if let Some(code) = exit_code {
        nonzero = code != 0;
    }
    if same(status, "failed") || nonzero {
        return Outcome::Failed;
    }
    if same(status, "running") { Outcome::Running } else { Outcome::Done }
}

// ---------------------------------------------------------------- logic/send-cancel.ts
/// `(a.steerId ?? '') === (b.steerId ?? '')`: a missing steer id is the empty string.
fn same_steer(a_has: bool, a_steer: &str, b_has: bool, b_steer: &str) -> bool {
    if a_has && b_has {
        return same(a_steer, b_steer);
    }
    if a_has {
        return a_steer.len() == 0;
    }
    if b_has {
        return b_steer.len() == 0;
    }
    true
}

/// `sameSendCancelTarget(a, b)`: both present, the same turn, and the same steer id (missing = "").
pub fn same_send_cancel_target(a_present: bool, a_turn: &str, a_has_steer: bool, a_steer: &str,
                               b_present: bool, b_turn: &str, b_has_steer: bool, b_steer: &str) -> bool {
    if !a_present || !b_present {
        return false;
    }
    same(a_turn, b_turn) && same_steer(a_has_steer, a_steer, b_has_steer, b_steer)
}

// ---------------------------------------------------------------- logic/delegation-time.ts, cli/lair.ts
pub const DELEGATION_LONG_SECONDS: i64 = 7 * 60;
pub const COMMAND_LONG_SECONDS: i64 = 30 * 60;
pub const CLI_WAIT_LIMIT_MS: i64 = 10 * 60 * 1000;
pub const CLI_WAIT_SLACK_MS: i64 = 15_000;
pub const CLI_QUICK_LIMIT_MS: i64 = 30_000;

/// `delegationLongSeconds`: app delegations 7 minutes; command delegations the longer of 30 minutes and half the
/// limit. `timeoutMinutes` is a whole minute count (Lair stores only integers), missing = 60, so the TS
/// `Math.round(t * 30)` is `t * 30`.
pub fn delegation_long_seconds(mode: &str, has_timeout: bool, timeout_minutes: i64) -> i64 {
    if !same(mode, "command") {
        return DELEGATION_LONG_SECONDS;
    }
    let mut minutes = 60;
    if has_timeout {
        minutes = timeout_minutes;
    }
    let half = minutes * 30;
    if half > COMMAND_LONG_SECONDS { half } else { COMMAND_LONG_SECONDS }
}

/// `limitFor(wait)`: the connection limit of `new`/`send`.
pub fn limit_for(wait: bool) -> i64 {
    if wait { CLI_WAIT_LIMIT_MS + CLI_WAIT_SLACK_MS } else { CLI_QUICK_LIMIT_MS }
}

// ---------------------------------------------------------------- logic/board-spot.ts
pub const BOARD_PICK_GAP: i64 = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Card { pub x: i64, pub y: i64, pub w: i64, pub h: i64 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spot { pub x: i64, pub y: i64 }

/// The `.some(card => overlap)` of `freeBoardSpot`, as a loop.
fn hits(cards: &[Card], x: i64, y: i64, w: i64, h: i64) -> bool {
    let mut i = 0;
    while i < cards.len() {
        let c = cards[i];
        if x < c.x + c.w && x + w > c.x && y < c.y + c.h && y + h > c.y {
            return true;
        }
        i += 1;
    }
    false
}

/// `freeBoardSpot`: next to or below the lowest card (the card with the largest bottom, first on a tie), never in a
/// gap above it; else below everything.
pub fn free_board_spot(cards: &[Card], w: i64, h: i64, limit: i64) -> Spot {
    let mut right = w + 48;
    if limit > w + 48 {
        right = limit;
    }
    let mut bottom = 0;
    let mut top = 0;
    let mut i = 0;
    while i < cards.len() {
        let c = cards[i];
        if c.y + c.h > bottom {
            bottom = c.y + c.h;
            top = c.y;
        }
        i += 1;
    }
    let mut y = BOARD_PICK_GAP;
    if top > BOARD_PICK_GAP {
        y = top;
    }
    while y < bottom {
        let mut x = BOARD_PICK_GAP;
        while x + w <= right || x == BOARD_PICK_GAP {
            if !hits(cards, x, y, w, h) {
                return Spot { x, y };
            }
            if x + 24 + w > right {
                break;
            }
            x += 24;
        }
        y += 24;
    }
    Spot { x: BOARD_PICK_GAP, y: bottom + BOARD_PICK_GAP }
}
