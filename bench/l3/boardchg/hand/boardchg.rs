// LMAP-DL hand Rust (written first): Lair 2b94c19e src/logic/board-changes.ts (isId, boardChanges). The request and
// result are read on the host into per-field params (LMAPAM-P1); `typeof x === 'string'` checks become `*_is` flags.
// Kind codes (source order): board-create 0, board-rename 1, board-duplicate 2, board-delete 3, board-add-text 4,
// board-add-image 5, board-save-text 6, board-set-thumb 7, board-move 8, board-delete-cards 9, board-restore-cards 10,
// board-transfer 11, anything else -1 (default).
// Rows: `[board_slot, revision, card_source]` per change. board_slot: 0 null, 1 request boardId, 2 result card boardId,
// 3 fromBoardId, 4 toBoardId. card_source: 0 no cardIds, 1 [result card id], 2 applied ++ conflicts, 3 requested
// filtered by isId, 4 restored list filtered by isId. The list itself is `card_ids` (the TS local `cardIds`), one owned
// builder that both transfer rows share.
// Shared params (both entries): request boardId / fromBoardId / toBoardId as (is_string, text); requested cardIds as
// (req_is_array, ids, per-element is_string); result card boardId / id; move applied / conflicts ids; revision as
// (present = an integer number, value); truncated 0 falsy / 1 exactly true / 2 other truthy; result_is_array; the
// restored list's ids (the array result, else `cards` when it is an array, else empty) with per-element is_string.
#![allow(dead_code, clippy::too_many_arguments)]

// ---------------------------------------------------------------- request.kind
// the kind's position in the switch, -1 for the default branch
pub fn board_kind(kind: &str) -> i64 {
    let names: [&str; 12] = ["board-create", "board-rename", "board-duplicate", "board-delete", "board-add-text",
                             "board-add-image", "board-save-text", "board-set-thumb", "board-move", "board-delete-cards",
                             "board-restore-cards", "board-transfer"];
    let mut k = 0;
    while k < 12 {
        if kind == names[k] {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// ---------------------------------------------------------------- isId
pub fn is_id(is_string: i64, value: &str) -> bool {
    is_string != 0 && !value.is_empty()
}

// some element of the list is an id (`list.filter(isId).length > 0`)
fn has_id(ids: &[String], is: &[i64]) -> bool {
    let mut i = 0;
    while i < ids.len() {
        if is_id(is[i], &ids[i]) {
            return true;
        }
        i += 1;
    }
    false
}

// one owned copy of an id; a `Vec<String>` element is lent here as `&str` (the Pruv side's LG-14 shape)
fn own(s: &str) -> String {
    String::from(s)
}

// ---------------------------------------------------------------- boardChanges: the rows
pub fn board_changes(kind: i64, board_is: i64, board: &str, from_is: i64, from: &str, to_is: i64, to: &str,
                     req_is_array: i64, req: &[String], req_is: &[i64], card_board_is: i64, card_board: &str,
                     card_id_is: i64, card_id: &str, applied: &[String], conflicts: &[String], rev_present: i64,
                     rev: i64, truncated: i64, result_is_array: i64, list: &[String], list_is: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut revision = 0;
    if rev_present != 0 {
        revision = rev;
    }
    if kind >= 0 && kind <= 3 {
        out.push(0);
        out.push(0);
        out.push(0);
    } else if kind >= 4 && kind <= 7 {
        if is_id(card_board_is, card_board) && is_id(card_id_is, card_id) {
            out.push(2);
            out.push(0);
            out.push(1);
        }
    } else if kind == 8 {
        if truncated != 0 {
            if is_id(board_is, board) {
                out.push(1);
                out.push(revision);
                out.push(0);
            }
        } else if is_id(board_is, board) && applied.len() + conflicts.len() > 0 {
            out.push(1);
            out.push(revision);
            out.push(2);
        }
    } else if kind == 9 {
        if is_id(board_is, board) {
            out.push(1);
            out.push(revision);
            out.push(3);
        }
    } else if kind == 10 {
        if result_is_array == 0 && truncated == 1 {
            if is_id(board_is, board) {
                out.push(1);
                out.push(0);
                out.push(0);
            }
        } else if is_id(board_is, board) && has_id(list, list_is) {
            out.push(1);
            out.push(0);
            out.push(4);
        }
    } else if kind == 11 {
        if is_id(from_is, from) {
            out.push(3);
            out.push(0);
            out.push(3);
        }
        if is_id(to_is, to) {
            out.push(4);
            out.push(revision);
            out.push(3);
        }
    }
    out
}

// ---------------------------------------------------------------- boardChanges: the cardIds list
pub fn card_ids(kind: i64, board_is: i64, board: &str, from_is: i64, from: &str, to_is: i64, to: &str,
                req_is_array: i64, req: &[String], req_is: &[i64], card_board_is: i64, card_board: &str,
                card_id_is: i64, card_id: &str, applied: &[String], conflicts: &[String], rev_present: i64,
                rev: i64, truncated: i64, result_is_array: i64, list: &[String], list_is: &[i64]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if kind >= 4 && kind <= 7 {
        if is_id(card_board_is, card_board) && is_id(card_id_is, card_id) {
            out.push(String::from(card_id));
        }
    } else if kind == 8 {
        let mut i = 0;
        while i < applied.len() {
            out.push(own(&applied[i]));
            i += 1;
        }
        let mut j = 0;
        while j < conflicts.len() {
            out.push(own(&conflicts[j]));
            j += 1;
        }
    } else if kind == 9 || kind == 11 {
        if req_is_array != 0 {
            let mut i = 0;
            while i < req.len() {
                if is_id(req_is[i], &req[i]) {
                    out.push(own(&req[i]));
                }
                i += 1;
            }
        }
    } else if kind == 10 {
        let mut i = 0;
        while i < list.len() {
            if is_id(list_is[i], &list[i]) {
                out.push(own(&list[i]));
            }
            i += 1;
        }
    }
    out
}
