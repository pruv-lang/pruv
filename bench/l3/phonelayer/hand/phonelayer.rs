// Layer verdict of one stored role policy. state: 0 none, 1 retired, 2 unknown, 3 invalid.
// 0: ok with no policy, 1: ok, 2: invalid (unreadable), 3: invalid (mismatch).
pub fn layer_verdict(state: i64, has_policy: bool, parse_ok: bool) -> i64
{
    if state == 3 { return 2; }
    if state != 0 { return 3; }
    if !has_policy { return 0; }
    if !parse_ok { return 2; }
    return 1;
}

// Resolution of a layer list: 0 ok, 1 unavailable. A layer flag of 0 is a layer that is not ok.
pub fn resolution_verdict(ok_flags: &[i64], resolved_ok: bool) -> i64
{
    let mut k: usize = 0;
    while k < ok_flags.len() {
        if ok_flags[k] == 0 { return 1; }
        k += 1;
    }
    if !resolved_ok { return 1; }
    return 0;
}

// Layer bits: global 1, project 2, session 4. Result parents * 8 + all. Scope: 0 global, 1 project, 2 session.
pub fn layers_for(scope: i64, has_project: bool) -> i64
{
    if scope == 0 { return 1; }
    if scope == 1 { return 11; }
    if has_project { return 31; }
    return 13;
}

// Which stored revision answers the edit: 0 none, 1 global, 2 project, 3 session.
pub fn revision_pick(scope: i64, global: bool, project: bool, session: bool) -> i64
{
    if scope == 0 { if global { return 1; } return 0; }
    if scope == 1 { if project { return 2; } return 0; }
    if session { return 3; }
    return 0;
}

// reason * 2 + editable. Reason: 0 none, 1 unreadable, 2 mismatch (the first layer that is not ok).
pub fn edit_verdict(ok_flags: &[i64], reasons: &[i64], revision_code: i64, literal_unavailable: bool, can_change: bool) -> i64
{
    let mut k: usize = 0;
    while k < ok_flags.len() {
        if ok_flags[k] == 0 {
            let r: i64 = reasons[k];
            if r == 1 { return 2; }
            if r == 2 { return 4; }
            return 0;
        }
        k += 1;
    }
    if revision_code != 0 && !literal_unavailable && can_change { return 1; }
    return 0;
}

// The wire keeps the first six rule fields and drops delegationAccounts (index 6).
pub fn rule_field_kept(index: i64) -> bool
{
    return index >= 0 && index < 6;
}
