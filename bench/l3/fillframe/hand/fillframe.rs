// LMAP-AX hand Rust: Lair b90b6c53 src/desktop/browser/fill-frame.ts — FIELD_FOCUS (as a text fn), sameOriginChain,
// reachesTop, frameHolds. `ownersFocused` (async CDP `send`) and the private OWNER_FOCUS it alone uses are not ported.
// `FillFrameInfo[]` is per-field params (LMAPAM-P1): ids, loader_ids, origins, parent_ids, with `parentId: string | null`
// as has_parent (false: null) + parent_ids (the text, read only when has_parent). `FillFrameTree | null` is has_now +
// the top frame's id / loader id / origin + the frame lists; `crossTopOrigin?: string` is (has_cross, cross)
// (LMAPAS-G1: undefined and '' differ). The TS cursor `string | null` is the index of the frame whose parent text it is
// (-1: the frame id param) plus `live` (false: null): a `Vec<String>` element view cannot be held in a `let` in Pruv
// (LG-14), so the hand keeps the same shape.

const MAX_DEPTH: i64 = 16;

// FIELD_FOCUS (line 20)
pub fn field_focus() -> String {
    String::from("function () { return this === document.activeElement && this.isConnected; }")
}

// tree.all.find(each => each.id === id): the first frame with that id, -1 when none
fn find(ids: &[String], id: &str) -> i64 {
    let mut i: i64 = 0;
    while i < ids.len() as i64 {
        if ids[i as usize] == id {
            return i;
        }
        i += 1;
    }
    -1
}

// sameOriginChain(tree, frameId, origin) (line 25)
pub fn same_origin_chain(ids: &[String], origins: &[String], parent_ids: &[String], has_parent: &[bool], frame_id: &str,
                         origin: &str) -> bool {
    let mut at: i64 = -1;
    let mut live: bool = true;
    let mut depth: i64 = 0;
    while live && depth < MAX_DEPTH {
        let mut k: i64 = -1;
        if at < 0 {
            k = find(ids, frame_id);
        } else {
            k = find(ids, &parent_ids[at as usize]);
        }
        if k < 0 || origins[k as usize] != origin {
            return false;
        }
        live = has_parent[k as usize];
        at = k;
        depth += 1;
    }
    !live
}

// reachesTop(tree, frameId) (line 36); the cursor is never null inside the loop (a null parent returns)
pub fn reaches_top(ids: &[String], parent_ids: &[String], has_parent: &[bool], frame_id: &str) -> bool {
    let mut at: i64 = -1;
    let mut depth: i64 = 0;
    while depth < MAX_DEPTH {
        let mut k: i64 = -1;
        if at < 0 {
            k = find(ids, frame_id);
        } else {
            k = find(ids, &parent_ids[at as usize]);
        }
        if k < 0 {
            return false;
        }
        if !has_parent[k as usize] {
            return depth > 0;
        }
        at = k;
        depth += 1;
    }
    false
}

// frameHolds(now, guard) (line 48)
pub fn frame_holds(has_now: bool, top_id: &str, top_loader: &str, top_origin: &str, ids: &[String], loader_ids: &[String],
                   origins: &[String], parent_ids: &[String], has_parent: &[bool], frame_id: &str, loader_id: &str,
                   top_frame_id: &str, top_loader_id: &str, origin: &str, has_cross: bool, cross: &str) -> bool {
    if !has_now || top_id != top_frame_id || top_loader != top_loader_id {
        return false;
    }
    let t: i64 = find(ids, frame_id);
    if t < 0 || loader_ids[t as usize] != loader_id || origins[t as usize] != origin {
        return false;
    }
    if has_cross {
        return top_origin == cross && reaches_top(ids, parent_ids, has_parent, frame_id);
    }
    top_origin == origin && same_origin_chain(ids, origins, parent_ids, has_parent, frame_id, origin)
}
