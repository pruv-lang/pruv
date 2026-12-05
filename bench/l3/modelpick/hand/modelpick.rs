pub fn fallback_from() -> String {
    String::from("claude-sonnet-5-5")
}

pub fn fallback_to() -> String {
    String::from("sonnet")
}

pub fn exact_index(ids: &[String], id: &str) -> i64 {
    let mut i = 0;
    while i < ids.len() {
        if ids[i] == id {
            return i as i64;
        }
        i += 1;
    }
    -1
}

pub fn listed_index(ids: &[String], id: &str) -> i64 {
    let exact = exact_index(ids, id);
    if exact >= 0 {
        return exact;
    }
    if id == "claude-sonnet-5-5" {
        return exact_index(ids, "sonnet");
    }
    -1
}

pub fn stored_row_index(ids: &[String], has_current: bool, current: &str) -> i64 {
    if !has_current || current.is_empty() {
        return -1;
    }
    let found = listed_index(ids, current);
    if found < 0 || ids[found as usize] == current {
        return -1;
    }
    found
}

pub fn items_gate(is_array: bool, count: i64) -> i64 {
    if !is_array || count > 100 {
        return 1;
    }
    0
}

pub fn request_byte_ok(i: i64, b: i64) -> bool {
    if i == 8 || i == 13 || i == 18 || i == 23 {
        return b == 45;
    }
    (48 <= b && b <= 57) || (65 <= b && b <= 70) || (97 <= b && b <= 102)
}

pub fn request_id_ok(id: &str) -> bool {
    if id.len() != 36 {
        return false;
    }
    let mut i = 0;
    while i < 36 {
        if !request_byte_ok(i, id.as_bytes()[i as usize] as i64) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn item_found(session_id_is_str: bool, request_id_is_str: bool, request_id: &str,
                  has_session: bool, temporary: bool, ids: &[String]) -> bool {
    if !session_id_is_str || !request_id_is_str || !request_id_ok(request_id) {
        return false;
    }
    if !has_session || temporary {
        return false;
    }
    exact_index(ids, request_id) >= 0
}
