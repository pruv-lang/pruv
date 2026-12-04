// LMAP-I hand Rust (written first; the Pruv port in ../root.pruv has the same structure).
// Lair commit 657ef63e:
// - src/screen/capture.ts: the frame drop and next-keyframe decision of the capture window
//   (onDoor :238-258, onEncoded send tail :349-371, onChunkSent :172-183 key part, onFrame gate :496-545).
// - src/web/session-history.ts: the history entry read (navOf :11-14) and the popstate / seek-driver decisions
//   (:34-51, :53-57).
// Ints and bools only; times are integer milliseconds, input timestamps integer microseconds.
#![allow(dead_code)]

// ---------------------------------------------------------------- screen/capture.ts

/// The capture-window state the decisions read and write (module `let`s in capture.ts).
/// `has_input == false` stands for `lastInputTs = -Infinity`, `starved == false` for `lastStarved = -Infinity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture {
    pub credits: i64,
    pub force_key: bool,
    pub need_config: bool,
    pub key_wait: bool,
    pub last_key_at: i64,
    pub has_input: bool,
    pub last_input_ts: i64,
    pub starved: bool,
    pub last_starved: i64,
    pub dropped_deltas: i64,
    pub dropped: i64,
}

/// What onFrame does with a frame once the encoder is configured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameAction { NoSlot, FlushHold, QueueFull, BadTs, Delta, Key }

/// What onEncoded does with an encoded chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkAction { Stale, DropDelta, DropNoCredit, WaitConfig, Send, ConfigSend }

pub const KEY_INTERVAL_MS: i64 = 2000;
pub const STARVED_KEY_INTERVAL_MS: i64 = 10000;
pub const STARVED_WINDOW_MS: i64 = 5000;
pub const QUEUE_LIMIT: i64 = 2;

/// onDoor 'keyframe' (:241-252): a new generation restarts the input-time order; credits are replaced; the next
/// frame is a keyframe; a config request makes the next send carry the config.
pub fn door_keyframe(c: &mut Capture, prev_generation: i64, generation: i64, credits: i64, config: bool) {
    if generation != prev_generation {
        c.has_input = false;
    }
    c.credits = if credits > 0 { credits } else { 0 };
    c.force_key = true;
    if config {
        c.need_config = true;
    }
}

/// onDoor 'credit' (:253-255): negative grants add nothing.
pub fn door_credit(c: &mut Capture, n: i64) {
    if n > 0 {
        c.credits += n;
    }
}

/// onFrame after the encoder is configured (:496-545). `port`, `generation`, `tags` (frames in the encoder),
/// `flushing` and `queue` (encodeQueueSize) are read from the module; `ts` is frame.timestamp, `now` performance.now().
pub fn frame_step(c: &mut Capture, port: bool, generation: i64, tags: i64, flushing: bool, queue: i64, ts: i64, now: i64) -> FrameAction {
    if !port || generation == 0 || c.credits - tags <= 0 {
        if generation != 0 {
            c.starved = true;
            c.last_starved = now;
        }
        return FrameAction::NoSlot;
    }
    if flushing {
        return FrameAction::FlushHold;
    }
    if queue > QUEUE_LIMIT {
        return FrameAction::QueueFull;
    }
    if c.has_input && ts <= c.last_input_ts {
        return FrameAction::BadTs;
    }
    let interval = if c.starved && now - c.last_starved < STARVED_WINDOW_MS { STARVED_KEY_INTERVAL_MS } else { KEY_INTERVAL_MS };
    let key = c.force_key || now - c.last_key_at >= interval;
    if key {
        c.force_key = false;
        c.last_key_at = now;
    }
    c.has_input = true;
    c.last_input_ts = ts;
    if key { FrameAction::Key } else { FrameAction::Delta }
}

/// onEncoded send tail (:349-371). `live` is `tag && tag.gen === gen && tag.epoch === epoch && port && gen !== 0`;
/// `has_decoder_config` is `decoderConfig !== null`. A send spends one credit.
pub fn chunk_step(c: &mut Capture, live: bool, key: bool, has_decoder_config: bool) -> ChunkAction {
    if !live {
        return ChunkAction::Stale;
    }
    if c.key_wait && !key {
        c.dropped_deltas += 1;
        return ChunkAction::DropDelta;
    }
    if c.credits <= 0 {
        c.dropped += 1;
        c.force_key = true;
        return ChunkAction::DropNoCredit;
    }
    if c.need_config {
        if !key || !has_decoder_config {
            c.force_key = true;
            return ChunkAction::WaitConfig;
        }
        c.need_config = false;
        c.credits -= 1;
        return ChunkAction::ConfigSend;
    }
    c.credits -= 1;
    ChunkAction::Send
}

/// The chunk post result (:370-371, onChunkSent :175): a sent keyframe ends the key wait; an unsent keyframe forces
/// the next one.
pub fn chunk_posted(c: &mut Capture, key: bool, sent: bool) {
    if sent {
        if key {
            c.key_wait = false;
        }
    } else if key {
        c.force_key = true;
    }
}

// ---------------------------------------------------------------- web/session-history.ts

/// A Lair history entry (`history.state.lairNav`). The epoch text is decoded by the caller into an id
/// (equal texts, equal ids), so no text leaves the read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nav {
    pub epoch: i64,
    pub i: i64,
}

/// What onPopState does after seekTo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopAction { Restamp, Stay, Back, Forward }

/// navOf (:11-14). `has_nav`: `state?.lairNav` is truthy; `epoch_is_text`: `typeof nav.epoch === 'string'`;
/// `i_is_finite`: `typeof nav.i === 'number' && Number.isFinite(nav.i)` (an integer, see README boundary decoding).
pub fn nav_of(has_nav: bool, epoch_is_text: bool, epoch: i64, i_is_finite: bool, i: i64) -> Option<Nav> {
    if has_nav && epoch_is_text && i_is_finite {
        Some(Nav { epoch, i })
    } else {
        None
    }
}

/// onPopState first half (:35-38): the cursor to seek to, or none (then stampCurrent).
pub fn pop_target(nav: Option<Nav>, mine: i64) -> Option<i64> {
    match nav {
        Some(n) if n.epoch == mine => Some(n.i),
        _ => None,
    }
}

/// onPopState after seekTo (:39-47). `applied` is seekTo's result, `cursor` navCursor() after it.
pub fn pop_after(target: i64, from: i64, applied: i64, cursor: i64, base: i64, end: i64) -> PopAction {
    if cursor != target {
        return PopAction::Restamp;
    }
    if applied == 0 {
        if target < from && target > base {
            return PopAction::Back;
        } else if target > from && target < end {
            return PopAction::Forward;
        }
    }
    PopAction::Stay
}

/// The seek driver (:53-56): the history.go distance, 0 for no call.
pub fn seek_delta(target: i64, browser_at: i64) -> i64 {
    target - browser_at
}
