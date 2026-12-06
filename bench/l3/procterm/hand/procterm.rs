pub fn same_process(now_null: i64, pid_exists: i64, recorded_null: i64, equal: i64) -> i64
{
    if now_null == 1 {
        if pid_exists == 1 { return 3; }
        return 1;
    }
    if recorded_null == 1 { return 3; }
    if equal == 1 { return 0; }
    return 2;
}

pub fn merge_tree(group_reaped_code: i64, left: i64) -> i64
{
    if group_reaped_code == 0 { return 0; }
    if left < 0 { return 0; }
    if left > 0 { return 0; }
    return 2;
}

pub fn terminate_plan(pid: i64, platform: i64, state: i64, owned: i64, owned_ok: i64, has_job: i64, job_verdict: i64, sent: i64, waited: i64, again: i64, killed: i64) -> i64
{
    if pid <= 0 { return 2; }
    if state == 4 { return 35; }
    let mut checked: i64 = state;
    if platform == 0 && state == 3 && owned == 1 && owned_ok == 1 {
        checked = 0;
    }
    let mut verdict: i64 = 2;
    if platform == 1 && has_job == 1
        && ((owned == 1 && owned_ok == 1) || checked == 0 || checked == 1)
    {
        if job_verdict == 1 { return 4; }
        if job_verdict != 3 {
            if again == 4 { return 35; }
            verdict = job_verdict;
            checked = again;
        }
    }
    if checked == 2 { return 6 + verdict; }
    if platform == 1 {
        if checked != 0 { return 9 + verdict; }
        return 12 + verdict;
    }
    if checked == 3 { return 17; }
    if sent == 1 { return 19; }
    if sent == 2 { return 23; }
    if waited == 1 { return 25; }
    if again == 4 { return 35; }
    let mut rechecked: i64 = again;
    if again == 3 && owned == 1 && owned_ok == 1 {
        rechecked = 0;
    }
    if rechecked != 0 && rechecked != 1 { return 29; }
    return 30 + killed;
}
