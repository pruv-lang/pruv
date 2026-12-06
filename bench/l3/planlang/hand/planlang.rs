pub fn latest_plan(plan_status: &[i64]) -> i64 {
    let mut i = plan_status.len() as i64;
    while i > 0 {
        i -= 1;
        if plan_status[i as usize] != -1 {
            return i;
        }
    }
    -1
}

pub struct TurnIds {
    turn_ids: Vec<String>,
}

pub fn turn_ids_new(turn_ids: Vec<String>) -> TurnIds {
    TurnIds { turn_ids }
}

pub fn plan_problem(
    rows: &TurnIds,
    plan_status: &[i64],
    copied: &[bool],
    plan_turn_id: &str,
) -> i64 {
    let turn_ids = &rows.turn_ids;
    let mut i = 0i64;
    while i < turn_ids.len() as i64 {
        if turn_ids[i as usize] == plan_turn_id {
            break;
        }
        i += 1;
    }
    if i == turn_ids.len() as i64 || plan_status[i as usize] == -1 {
        return 1;
    }
    if copied[i as usize] {
        return 2;
    }
    if plan_status[i as usize] == 2 {
        return 3;
    }
    if plan_status[i as usize] == 3 {
        return 4;
    }
    let latest = latest_plan(plan_status);
    if latest == -1 || turn_ids[latest as usize] != plan_turn_id {
        return 4;
    }
    if plan_status[i as usize] != 0 {
        return 5;
    }
    0
}

pub fn previous_language(codes: &[i64]) -> i64 {
    let mut i = codes.len() as i64;
    while i > 0 {
        i -= 1;
        if codes[i as usize] >= 0 {
            return codes[i as usize];
        }
    }
    -1
}
