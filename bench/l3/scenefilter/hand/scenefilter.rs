// LMAP-BT hand Rust: the scene watch frame filter of Lair src/backend/automation/filter.ts at e148099a
// (`initialSceneState`, `similarity`, `testSample`, `filterFrame`) and the thumb size of src/shared/automation-frame.ts.
// root.pruv has the same functions in the same order with the same loops (README.md, structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- shared/automation-frame.ts
pub fn thumb_width() -> i64 { 96 }
pub fn thumb_height() -> i64 { 54 }
// TASK_FRAME_THUMB_WIDTH * TASK_FRAME_THUMB_HEIGHT * 4 RGBA bytes
pub fn thumb_bytes() -> i64 { 96 * 54 * 4 }

// ---------------------------------------------------------------- SceneState
// value: 0 in, 1 out, 2 armed. `since` / `frames` are has-flag + value; `unobservable` undefined reads as false.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneState {
    pub value: i64,
    pub since_has: bool,
    pub since: i64,
    pub outside: i64,
    pub failures: i64,
    pub frames_has: bool,
    pub frames: i64,
    pub unobservable: bool,
}

pub fn initial_scene_state() -> SceneState {
    SceneState { value: 1, since_has: false, since: 0, outside: 0, failures: 0, frames_has: false, frames: 0, unobservable: false }
}

// ---------------------------------------------------------------- similarity
// 1 - (sum of |a - b| over the R, G, B bytes) / (pixels * 3 * 255); 0 when empty, unequal or not whole pixels.
pub fn similarity(a: &[u8], b: &[u8]) -> f64 {
    let n = a.len();
    if n == 0 || n != b.len() || n % 4 != 0 {
        return 0.0;
    }
    let mut difference: i64 = 0;
    let mut p = 0;
    while p < n {
        let d0 = a[p] as i64 - b[p] as i64;
        let d1 = a[p + 1] as i64 - b[p + 1] as i64;
        let d2 = a[p + 2] as i64 - b[p + 2] as i64;
        difference += d0.abs() + d1.abs() + d2.abs();
        p += 4;
    }
    1.0 - difference as f64 / ((n / 4 * 3 * 255) as i64) as f64
}

// ---------------------------------------------------------------- testSample
// hay.includes(nd) on UTF-8 bytes: candidates at each first byte of nd (memchr), then a byte compare.
extern "C" {
    fn memchr(s: *const u8, c: i32, n: usize) -> *const u8;
}
fn find_byte(a: &[u8], c: u8, lo: usize, hi: usize) -> usize {
    if lo >= hi {
        return hi;
    }
    let s = &a[lo..hi];
    let p = unsafe { memchr(s.as_ptr(), c as i32, s.len()) };
    if p.is_null() { hi } else { lo + (p as usize - s.as_ptr() as usize) }
}

fn includes(hay: &str, nd: &str) -> bool {
    let h = hay.as_bytes();
    let n = nd.as_bytes();
    if n.len() == 0 {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    let last = h.len() - n.len();
    let mut i = find_byte(h, n[0], 0, last + 1);
    while i <= last {
        if &h[i..i + n.len()] == n {
            return true;
        }
        i = find_byte(h, n[0], i + 1, last + 1);
    }
    false
}

// result: 0 capture, 1 excluded, 2 no. reason: 0 match, 1 excluded, 2 scene, 3 text, 4 unobservable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verdict {
    pub result: i64,
    pub reason: i64,
    pub similarity: f64,
}

// The excluded samples come joined: thumb k is ex_thumbs[ex_ends[k-1]..ex_ends[k]] and its text hash is
// ex_hashes[hash_ends[k-1]..hash_ends[k]] (k = 0 starts at 0).
// scene_set: watch.sceneSampleId is set; scene_has: the scene sample was found (its thumb is `scene`).
// watch_text / sample_text: '' and undefined read the same (README).
pub fn test_verdict(
    bytes: &[u8],
    text_hash: &str,
    sample_text: &str,
    scene_has: bool,
    scene: &[u8],
    ex_thumbs: &[u8],
    ex_ends: &[i64],
    ex_hashes: &str,
    hash_ends: &[i64],
    scene_set: bool,
    threshold: f64,
    watch_text: &str,
) -> Verdict {
    let mut score: f64 = 1.0;
    if scene_has {
        score = similarity(bytes, scene);
    }
    if bytes.len() as i64 != thumb_bytes() {
        return Verdict { result: 2, reason: 4, similarity: score };
    }
    let hb = text_hash.as_bytes();
    let eb = ex_hashes.as_bytes();
    let mut t0: usize = 0;
    let mut h0: usize = 0;
    for k in 0..ex_ends.len() {
        let t1 = ex_ends[k] as usize;
        let h1 = hash_ends[k] as usize;
        if (hb.len() != 0 && h1 - h0 == hb.len() && &eb[h0..h1] == hb) || similarity(bytes, &ex_thumbs[t0..t1]) >= 0.98 {
            return Verdict { result: 1, reason: 1, similarity: score };
        }
        t0 = t1;
        h0 = h1;
    }
    if !scene_set && watch_text.len() == 0 {
        return Verdict { result: 2, reason: 2, similarity: score };
    }
    if scene_set && (!scene_has || score < threshold) {
        return Verdict { result: 2, reason: 2, similarity: score };
    }
    if watch_text.len() != 0 && !includes(sample_text, watch_text) {
        return Verdict { result: 2, reason: 3, similarity: score };
    }
    Verdict { result: 0, reason: 0, similarity: score }
}

// ---------------------------------------------------------------- filterFrame
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStep {
    pub state: SceneState,
    pub capture: bool,
}

// One pure step. frames_has / frames_finite: `input.frames !== undefined` / `Number.isFinite(input.frames)`.
// mode: 0 first, 1 each. hold_ms: Math.ceil(holdSeconds * 1000) on the host (exact for integer `now - since`).
// A non-finite frame count is stored as no count (README KD-1).
pub fn filter_frame(
    previous: SceneState,
    valid: bool,
    frames_has: bool,
    frames_finite: bool,
    frames: i64,
    matches: bool,
    now: i64,
    mode: i64,
    hold_ms: i64,
) -> FrameStep {
    let mut state = previous;
    let known = frames_has && frames_finite;
    let invalid = !valid || !known || (state.frames_has && frames <= state.frames);
    state.frames_has = known;
    state.frames = if known { frames } else { 0 };
    if invalid {
        state.failures += 1;
        state.since_has = false;
        state.since = 0;
        if state.failures >= 3 {
            state.unobservable = true;
        }
        return FrameStep { state, capture: false };
    }
    if state.unobservable {
        state = initial_scene_state();
        state.frames_has = true;
        state.frames = frames;
    }
    state.failures = 0;
    state.unobservable = false;
    if !matches {
        state.since_has = false;
        state.since = 0;
        state.outside += 1;
        if state.value != 0 || (mode == 1 && state.outside >= 2) {
            state.value = 2;
        }
        return FrameStep { state, capture: false };
    }
    state.outside = 0;
    if state.value == 0 {
        return FrameStep { state, capture: false };
    }
    if !state.since_has {
        state.since_has = true;
        state.since = now;
    }
    if now - state.since < hold_ms {
        return FrameStep { state, capture: false };
    }
    state.value = 0;
    FrameStep { state, capture: true }
}
