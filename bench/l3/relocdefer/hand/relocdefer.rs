pub fn reserve_verdict(session_holds: bool, project_ids: &[i64], entry_project: i64) -> i64 {
    if session_holds { return 1; }
    let n: usize = project_ids.len();
    let mut i: usize = 0;
    while i < n {
        if project_ids[i] == entry_project { return 2; }
        i += 1;
    }
    0
}

pub fn take_verdict(has_held: bool, turn_matches: bool, proceed: bool) -> i64 {
    if !has_held || !turn_matches { return 0; }
    if !proceed { return 1; }
    2
}

pub fn recheck_verdict(project_found: bool, expect_present: bool, same_path: bool, is_rename: bool,
  target_ok: bool, inside_ok: bool, blocks_count: i64, plan_id_equal: bool) -> i64 {
    if !project_found { return 1; }
    if !expect_present || !same_path { return 2; }
    if !target_ok { return 3; }
    if !is_rename && !inside_ok { return 4; }
    if blocks_count > 0 { return 5; }
    if !plan_id_equal { return 6; }
    0
}
