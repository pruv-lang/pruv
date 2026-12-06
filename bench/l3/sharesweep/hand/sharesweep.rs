pub fn valid_meta(v: i64, id_match: i64, id_pattern: i64, session_str: i64, title_str: i64, public_title_str: i64, created_str: i64, expires_str: i64, expires_finite: i64, key_str: i64, key_pattern: i64, size_fin: i64, turns_fin: i64, files_fin: i64, masked_bool: i64, opens_fin: i64) -> i64
{
    if v == 1 && id_match != 0 && id_pattern != 0 && session_str != 0 && title_str != 0 && public_title_str != 0 && created_str != 0 && expires_str != 0 && expires_finite != 0 && key_str != 0 && key_pattern != 0 && size_fin != 0 && turns_fin != 0 && files_fin != 0 && masked_bool != 0 && opens_fin != 0 { return 1; }
    return 0;
}

pub fn sweep_code(expires: i64, now: i64, has_session: i64) -> i64
{
    if expires <= now { return 1; }
    if has_session == 0 { return 2; }
    return 0;
}

pub fn list_keep(expires: i64, now: i64, filter_on: i64, session_match: i64) -> i64
{
    if (filter_on == 0 || session_match != 0) && expires > now { return 1; }
    return 0;
}

fn push_sorted(order: &mut Vec<usize>, created: &[i64], idrank: &[i64], index: usize) {
    let mut at = order.len();
    order.push(index);
    while at > 0 {
        let previous = order[at - 1];
        if created[previous] > created[index]
            || (created[previous] == created[index] && idrank[previous] <= idrank[index])
        {
            return;
        }
        order[at] = previous;
        order[at - 1] = index;
        at -= 1;
    }
}

pub fn list_order(created: &[i64], idrank: &[i64]) -> Vec<usize> {
    let mut order = Vec::with_capacity(created.len());
    let mut i = 0;
    while i < created.len() {
        push_sorted(&mut order, created, idrank, i);
        i += 1;
    }
    order
}

pub fn expires_at(created: i64, days: i64) -> i64
{
    return created + days * 86400000;
}

pub fn stale_name(is_revoked_file: i64, kind: i64, live: i64) -> i64
{
    if is_revoked_file == 0 && (kind == 0 || live == 0) { return 1; }
    return 0;
}
