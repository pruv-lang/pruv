// LMAP-QD, Lair 15d7f777, src/desktop/remote-lifecycle.ts:17-47.

pub fn resolve_flags(
    has_close: bool, close_true: bool, has_discard: bool, discard_true: bool,
    has_end: bool, end_true: bool,
) -> i64 {
    let close = i64::from(has_close && close_true);
    let discard = i64::from(has_discard && discard_true) * 2;
    let end = i64::from(has_end && end_true) * 4;
    close + discard + end
}

pub fn blocker_key(kind: i64) -> i64 {
    if (0..=5).contains(&kind) { kind } else { 6 }
}

pub fn blocker_count(kind: i64, count: i64, items_len: i64) -> i64 {
    let key = blocker_key(kind);
    if key == 0 || key == 5 { return count; }
    if key == 4 || key == 6 { return items_len; }
    0
}

pub fn what_key(what: i64) -> i64 {
    if (0..=2).contains(&what) { what } else { 3 }
}

fn append_blocker(out: &mut String, kind: i64, count: i64) {
    let key = blocker_key(kind);
    let (prefix, suffix) = match key {
        0 => ("진행 중이거나 승인 대기인 작업 ", "개"),
        1 => ("저장하지 못한 결과", ""),
        2 => ("사본 저장이나 백업 중", ""),
        3 => ("연결한 컴퓨터의 Lair 창에서 보낸 요청의 접수 확인 중", ""),
        4 => ("프로그램이 도는 터미널 ", "개"),
        5 => ("임시 대화 ", "개(다시 시작하면 사라져)"),
        _ => ("연결한 컴퓨터의 Lair 창에 저장하지 않은 글 ", "개"),
    };
    out.push_str(prefix);
    if key == 0 || key >= 4 {
        use std::fmt::Write;
        write!(out, "{count}").unwrap();
        out.push_str(suffix);
    }
}

pub fn blocker_sentence(kind: i64, count: i64) -> String {
    let mut out = String::new();
    append_blocker(&mut out, kind, count);
    out
}

pub fn blocked_sentence(what: i64, kinds: &[i64], counts: &[i64]) -> String {
    assert_eq!(kinds.len(), counts.len());
    let mut out = String::new();
    out.push_str("연결한 컴퓨터를 ");
    match what_key(what) {
        0 => out.push_str("다시 시작"),
        1 => out.push_str("백업"),
        2 => out.push_str("복원"),
        _ => out.push_str("가져오기"),
    }
    out.push_str("할 수 없어. ");
    let mut i: usize = 0;
    while i < kinds.len() {
        if i != 0 { out.push_str(", "); }
        append_blocker(&mut out, kinds[i], counts[i]);
        i += 1;
    }
    out.push_str(".");
    out
}
