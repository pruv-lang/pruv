use std::collections::HashMap;

pub fn dirty_rank(kind: i64, untracked: i64) -> i64 {
    if kind == 3 { return 5; }
    if untracked == 1 { return 4; }
    if kind == 1 { return 3; }
    if kind == 0 { return 2; }
    1
}

pub fn dirty_kinds(paths: &[String], kinds: &[i64], untracked: &[i64]) -> (i64, i64, i64, i64, i64, i64) {
    let mut slots: HashMap<&str, i64> = HashMap::new();
    let mut ranks = Vec::new();
    let mut i = 0;
    while i < paths.len() {
        let path = paths[i].as_str();
        let rank = dirty_rank(kinds[i], untracked[i]);
        match slots.get(path).copied() {
            Some(slot) => {
                let at = slot as usize;
                if ranks[at] < rank { ranks[at] = rank; }
            }
            None => {
                slots.insert(path, ranks.len() as i64);
                ranks.push(rank);
            }
        }
        i += 1;
    }

    let mut counts = [0, 0, 0, 0, 0, ranks.len() as i64];
    let mut j = 0;
    while j < ranks.len() {
        let rank = ranks[j];
        let mut at = rank - 1;
        if rank >= 4 { at = 8 - rank; }
        counts[at as usize] += 1;
        j += 1;
    }
    (counts[0], counts[1], counts[2], counts[3], counts[4], counts[5])
}

pub fn dirty_chips(counts: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < 5 {
        if counts[i] != 0 { out.push(i as i64); }
        i += 1;
    }
    out
}

fn table_note(code: i64) -> &'static str {
    if code == 0 { return "다른 대화의 요청이 바꿨어"; }
    if code == 1 { return "같은 폴더에서 다른 대화가 함께 돌아 어느 쪽 변경인지 가려내지 못했어"; }
    if code == 2 { return "원래 요청 뒤의 요청이나 되돌리기가 바꿨어"; }
    if code == 3 { return "명령 위임·터미널이 함께 바꿔 이 요청의 변경만 가려내지 못했어"; }
    if code == 4 { return "결과를 알 수 없는 요청이 바꿨어"; }
    if code == 5 { return "그 뒤 사용자나 다른 도구가 바꿨어"; }
    if code == 6 { return "지금 내용이 마지막 기록과 달라(그 뒤 바뀜)"; }
    if code == 7 { return "겹치는 다른 폴더 범위의 기록에서도 바뀌었어"; }
    if code == 8 { return "변경 기록이 끊겨 확인하지 못했어"; }
    if code == 9 { return "갈래 쪽에서 체크포인트 밖이 됐어"; }
    "기록에 없는 변경이라 확인하지 못했어"
}

fn append_note(mut out: String, code: i64, title: &str, has_title: bool) -> String {
    if code == 0 {
        out.push_str("다른 대화(");
        if has_title { out.push_str(title); }
        out.push_str(")의 요청이 바꿨어");
    } else if code == 1 && has_title && !title.is_empty() {
        out.push_str("같은 폴더에서 다른 대화(");
        out.push_str(title);
        out.push_str(")가 함께 돌아 어느 쪽 변경인지 가려내지 못했어");
    } else {
        let note = table_note(code);
        out.push_str(note);
    }
    out
}

pub fn reason_note(code: i64, title: &str, has_title: bool) -> String {
    let out = String::new();
    append_note(out, code, title, has_title)
}

pub fn reason_wire_code(code: i64, has_title: bool, untitled: bool) -> i64 {
    if code <= 1 && has_title && !untitled { return 11 + code; }
    code
}

fn reason_at(codes: &[i64], code: i64) -> i64 {
    let mut i = 0;
    while i < codes.len() {
        if codes[i] == code { return i as i64; }
        i += 1;
    }
    -1
}

pub fn protect_order(codes: &[i64]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut code = 0;
    while code < 11 {
        if reason_at(codes, code) >= 0 { out.push(code); }
        code += 1;
    }
    out
}

pub fn protect_note(codes: &[i64], titles: &[String], has_title: &[i64], _untitled: &[i64]) -> String {
    let mut out = String::new();
    let mut code = 0;
    while code < 11 {
        let at = reason_at(codes, code);
        if at >= 0 {
            let title = titles[at as usize].as_str();
            if !out.is_empty() { out.push_str(" · "); }
            out = append_note(out, code, title, has_title[at as usize] == 1);
        }
        code += 1;
    }
    out
}

fn prefix(item: &str, path: &str) -> bool {
    let item = item.as_bytes();
    let path = path.as_bytes();
    let mut i = 0;
    while i < item.len() {
        if item[i] != path[i] { return false; }
        i += 1;
    }
    true
}

fn excluded_match(item: &str, path: &str) -> bool {
    let n = item.len();
    (n == path.len() || (n < path.len() && n > 0 && item.as_bytes()[n - 1] == b'/'))
        && prefix(item, path)
}

pub fn excluded_at(paths: &[String], path: &str) -> i64 {
    let mut i = 0;
    while i < paths.len() {
        if excluded_match(paths[i].as_str(), path) { return i as i64; }
        i += 1;
    }
    -1
}

fn part_ok(path: &str, start: usize, end: usize) -> bool {
    let b = path.as_bytes();
    let width = end - start;
    if width == 0 { return false; }
    if width == 1 { return b[start] != b'.'; }
    if width == 2 { return b[start] != b'.' || b[start + 1] != b'.'; }
    !(width == 4 && b[start] == b'.'
        && (b[start + 1] == b'g' || b[start + 1] == b'G')
        && (b[start + 2] == b'i' || b[start + 2] == b'I')
        && (b[start + 3] == b't' || b[start + 3] == b'T'))
}

pub fn safe_parts_ok(path: &str, host_absolute: bool) -> bool {
    let b = path.as_bytes();
    if b.is_empty() || host_absolute || b[0] == b'/' { return false; }
    let mut units = 0;
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == 0 || c == b'\\' { return false; }
        // A UTF-8 leading byte contributes one unit, or two for a non-BMP scalar.
        if c >= 240 { units += 2; }
        else if c < 128 || c >= 192 { units += 1; }
        if units > 4096 { return false; }
        if c == b'/' {
            if !part_ok(path, start, i) { return false; }
            start = i + 1;
        }
        i += 1;
    }
    part_ok(path, start, i)
}
