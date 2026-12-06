pub fn pin_project(has_id: bool, known: bool) -> bool
{
    return has_id && known;
}

pub fn pin_stop(temporary: bool, memory_off: bool, withdrawn: bool, picked: usize) -> i64
{
    if temporary {
        if withdrawn { return 4; }
        return 1;
    }
    if memory_off {
        if withdrawn { return 5; }
        return 2;
    }
    if picked == 0 {
        if withdrawn { return 6; }
        return 3;
    }
    return 0;
}

pub fn restore_pick(pinned: bool, state: i64, has_version: bool) -> i64
{
    if pinned && state != 3 { return 1; }
    if state == 0 { return 0; }
    if state == 2 { return 2; }
    if state != 1 || !has_version { return 0; }
    return 3;
}

pub fn item_bucket(found: bool, scope: i64) -> i64
{
    if !found { return 0; }
    if scope == 0 { return 1; }
    if scope == 2 { return 2; }
    return 3;
}

pub fn restore_end(global: usize, project: usize, own: usize) -> i64
{
    if global == 0 && project == 0 && own == 0 { return 0; }
    if project != 0 { return 2; }
    return 1;
}
