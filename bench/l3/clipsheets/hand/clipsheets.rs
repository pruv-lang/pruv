// LMAP-NU hand Rust: the pure plan of src/backend/clip-sheets.ts at Lair ec8f9b03 (the Pruv twin is root.pruv).
// The host keeps the joined clip ids + cumulative i64 ends, the flag arrays and the Attachment objects. Positions are
// usize (LMAPHE-S1); the i64 entry values are converted once per use.
use std::collections::HashMap;

// ------------------------------------------------------------------ sheetAttachments (139-167)
/// Plan per attachment in input order: `0, i` plain; `1, i, n, s0..s(n-1)` the head of a clip group at its first member
/// with the members sorted by ms (stable); `2, i` a later member. Groups number in first-appearance order of clipId.
/// A malformed end makes that attachment plain (the host never passes one).
pub fn sheet_plan(clip_ids: &str, clip_ends: &[i64], has_scene: &[i64], ms: &[i64]) -> Vec<i64> {
    let n = clip_ends.len();
    let mut by_clip: HashMap<&str, usize> = HashMap::new();
    let mut gid: Vec<i64> = vec![-1; n];
    let mut cnt: Vec<usize> = vec![0; n];
    let mut groups = 0usize;
    let mut scenes = 0usize;
    let mut start = 0usize;
    for i in 0..n {
        let e = clip_ends[i];
        if e >= 0 && start <= e as usize && e as usize <= clip_ids.len() && clip_ids.is_char_boundary(start) && clip_ids.is_char_boundary(e as usize) {
            let e = e as usize;
            if has_scene[i] != 0 {
                match by_clip.get(&clip_ids[start..e]) {
                    Some(&g) => {
                        gid[i] = g as i64;
                        cnt[g] += 1;
                        scenes += 1;
                    }
                    None => {
                        by_clip.insert(&clip_ids[start..e], groups);
                        gid[i] = groups as i64;
                        cnt[groups] = 1;
                        groups += 1;
                        scenes += 1;
                    }
                }
            }
            start = e;
        }
    }
    // bucket offsets: group g owns order[off[g] .. off[g] + cnt[g]] (a bucket that would not fit gets an empty slot)
    let mut off: Vec<usize> = vec![0; n];
    let mut fill: Vec<usize> = vec![0; n];
    let mut total = 0usize;
    for g in 0..groups {
        let c = cnt[g];
        off[g] = total;
        if c <= scenes - total {
            total += c;
        }
    }
    let mut order: Vec<usize> = vec![0; scenes];
    for i in 0..n {
        let gi = gid[i];
        if gi >= 0 && (gi as usize) < groups {
            let gi = gi as usize;
            // stable insertion into the bucket (strict >, equal ms keep input order)
            let base = off[gi];
            let end = base + fill[gi];
            if end < scenes {
                let mut p = end;
                while p > base && order[p - 1] < n && ms[order[p - 1]] > ms[i] {
                    order[p] = order[p - 1];
                    p -= 1;
                }
                order[p] = i;
                fill[gi] += 1;
            }
        }
    }
    let mut out: Vec<i64> = Vec::with_capacity(2 * n + scenes + groups);
    let mut placed: Vec<u8> = vec![0; n];
    let mut emitted = 0usize;
    for i in 0..n {
        let gi = gid[i];
        if gi < 0 || gi as usize >= groups {
            out.push(0);
            out.push(i as i64);
        } else {
            let gi = gi as usize;
            let base = off[gi];
            let c = fill[gi];
            if placed[gi] == 0 && base + c <= scenes && c <= scenes - emitted {
                placed[gi] = 1;
                out.push(1);
                out.push(i as i64);
                out.push(c as i64);
                for k in 0..c {
                    out.push(order[base + k] as i64);
                }
                emitted += c;
            } else {
                out.push(2);
                out.push(i as i64);
            }
        }
    }
    out
}

// ------------------------------------------------------------------ sheetsOf (91-132)
/// Number of sheets of n frames: CELLS_PER_SHEET = BOARD_CLIP_SHEET_CELLS = 4 frames each.
pub fn sheet_count(n_frames: i64) -> i64 {
    (n_frames + 3) / 4
}

/// `from` of sheet n (1-based): the first frame index of that sheet.
pub fn sheet_from(n: i64) -> i64 {
    (n - 1) * 4
}

/// End (exclusive) of the frames of sheet n: `frames.slice(from, from + 4)`.
pub fn sheet_to(n_frames: i64, n: i64) -> i64 {
    let to = (n - 1) * 4 + 4;
    if to < n_frames { to } else { n_frames }
}

/// The cell number printed on a sheet: `from + index + 1`.
pub fn cell_number(from: i64, index: i64) -> i64 {
    from + index + 1
}

/// The position (in `sorted`) of the first frame with a card id, else 0; an index out of range counts as no card.
pub fn first_frame(has_card: &[i64], sorted: &[i64]) -> i64 {
    for (k, &f) in sorted.iter().enumerate() {
        if f >= 0 && (f as usize) < has_card.len() && has_card[f as usize] != 0 {
            return k as i64;
        }
    }
    0
}

/// Whether any frame of sorted[from..to] is ai.
pub fn part_ai(is_ai: &[i64], sorted: &[i64], from: i64, to: i64) -> bool {
    for k in from as usize..to as usize {
        let f = sorted[k];
        if f >= 0 && (f as usize) < is_ai.len() && is_ai[f as usize] != 0 {
            return true;
        }
    }
    false
}
