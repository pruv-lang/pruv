pub struct EndingRows {
    turn_ids: Vec<String>,
    completed: Vec<bool>,
    run_from: Vec<i64>,
    run_to: Vec<i64>,
    run_turn: Vec<String>,
    compaction: Vec<bool>,
}

pub fn ending_rows_new(
    turn_ids: Vec<String>,
    completed: &[bool],
    run_from: &[i64],
    run_to: &[i64],
    run_turn: Vec<String>,
    compaction: &[bool],
) -> EndingRows {
    assert_eq!(turn_ids.len(), completed.len());
    let len = run_turn.len();
    assert!(run_from.len() == len && run_to.len() == len && compaction.len() == len);
    assert!(run_from.iter().zip(run_to).all(|(&from, &to)| {
        0 <= from && from <= to && to as u64 <= turn_ids.len() as u64
    }));
    EndingRows {
        turn_ids,
        completed: completed.to_vec(),
        run_from: run_from.to_vec(),
        run_to: run_to.to_vec(),
        run_turn,
        compaction: compaction.to_vec(),
    }
}

pub fn ending(rows: &EndingRows) -> i64 {
    let mut count = 0;
    let mut r = 0;
    while r < rows.run_turn.len() {
        if !rows.compaction[r] {
            let start = rows.run_from[r];
            let end = rows.run_to[r];
            let mut i = end;
            let target = rows.run_turn[r].as_str();
            while i > start && rows.turn_ids[(i - 1) as usize].as_str() != target {
                i -= 1;
            }
            if i > start && rows.completed[(i - 1) as usize] {
                count += 1;
            }
        }
        r += 1;
    }
    count
}

pub fn active_total(active: i64, preparing: i64, exporting: bool) -> i64 {
    let base = active + preparing;
    if exporting {
        return base + 1;
    }
    base
}

pub fn temporary_count(temporary: &[bool]) -> i64 {
    let mut count = 0;
    let mut i = 0;
    while i < temporary.len() {
        if temporary[i] {
            count += 1;
        }
        i += 1;
    }
    count
}

pub fn stricter_count(override_code: &[i64], run_as: &[bool], assistant: &[bool]) -> i64 {
    let mut count = 0;
    let mut i = 0;
    while i < override_code.len() {
        let code = override_code[i];
        if code != -1 && code != 0 && !run_as[i] && !assistant[i] {
            count += 1;
        }
        i += 1;
    }
    count
}
