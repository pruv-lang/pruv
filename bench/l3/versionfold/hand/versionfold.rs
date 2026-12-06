pub fn same_content(a: i64, al: bool, ah: i64, b: i64, bl: bool, bh: i64) -> bool {
    (a == 1 && b == 1) || (a == 0 && b == 0 && ah == bh && al == bl)
}

pub fn source_take(a: i64, b: i64) -> i64 {
    (a + b).min(20)
}

pub fn request_kind(before: i64, cur: i64, same: bool) -> i64 {
    if (before != 0 && before != 1) || (cur != 0 && cur != 1) { 2 }
    else if same { 1 } else { 0 }
}

pub fn fill_count(pred: i64, removed: i64) -> bool {
    pred == 0 || removed == 0
}

#[allow(clippy::too_many_arguments)]
pub fn fold_plan(
    has_prev: &[i64], has_pred: &[i64], overflow: &[i64], broken: &[i64],
    interleaved: &[i64], touched: &[i64], unconfirmed: &[i64], mixed: &[i64],
    owner: &[i64], pred_same_key: &[i64], app_hit: &[i64],
    cur: &[i64], cl: &[i64], ch: &[i64], pred: &[i64], pl: &[i64], ph: &[i64],
    before: &[i64], bl: &[i64], bh: &[i64], counted_in: i64,
) -> Vec<i64> {
    let n = has_prev.len();
    let mut out = Vec::with_capacity(4 + n + 5 * n.min(100));
    out.extend([0, 0, -1, counted_in]);
    let mut lines = Vec::with_capacity(5 * n.min(100));
    let mut i = 0;
    let mut groups = 0;
    let mut capped = false;
    let mut base = if n == 0 { -1 } else { -2 };
    let mut counted = counted_in;
    while i < n {
        let mut plan = -1;
        if capped {
            plan = -2;
        } else if has_prev[i] != 0 {
            let complete = overflow[i] == 0 && broken[i] == 0 && interleaved[i] == 0 && has_pred[i] != 0;
            if !(complete && touched[i] == 0)
                && !(!complete && has_pred[i] != 0 && same_content(cur[i], cl[i] != 0, ch[i], pred[i], pl[i] != 0, ph[i]))
            {
                let mut incomplete = !complete;
                let mut kind = 2;
                let mut sources = 0;
                if owner[i] == 1 {
                    kind = 3;
                } else if owner[i] == 2 {
                    let request = request_kind(before[i], cur[i], same_content(before[i], bl[i] != 0, bh[i], cur[i], cl[i] != 0, ch[i]));
                    kind = if request == 0 { 0 } else { 4 };
                    incomplete = incomplete || request == 2;
                    sources = 1;
                } else if cur[i] == 0 && ch[i] >= 0 && app_hit[i] != 0 {
                    kind = 1;
                }
                let flags = i64::from(incomplete) + 2 * i64::from(unconfirmed[i] != 0) + 4 * i64::from(mixed[i] != 0);
                let mut wants = 0;
                if counted < 20 && has_pred[i] != 0 && pred_same_key[i] != 0 && cur[i] == 0 && (pred[i] == 0 || pred[i] == 1) {
                    counted += 1;
                    wants = 1;
                }
                let mut fold = false;
                if groups > 0 {
                    let head = lines[5 * (groups - 1)] as usize;
                    fold = same_content(cur[head], cl[head] != 0, ch[head], cur[i], cl[i] != 0, ch[i]);
                }
                if fold {
                    let last = 5 * (groups - 1);
                    lines[last + 2] |= flags;
                    lines[last + 3] = source_take(lines[last + 3], sources);
                    lines[last + 4] = 0;
                    plan = (groups - 1) as i64;
                } else if groups >= 100 {
                    capped = true;
                    plan = -2;
                } else {
                    plan = groups as i64;
                    lines.extend([i as i64, kind, flags, sources, wants]);
                    groups += 1;
                }
                base = if !capped && has_pred[i] != 0 { i as i64 } else { -1 };
            }
        }
        out.push(plan);
        i += 1;
    }
    out[0] = groups as i64;
    out[1] = i64::from(capped);
    out[2] = base;
    out[3] = counted;
    let mut j = 0;
    while j < lines.len() {
        out.push(lines[j]);
        j += 1;
    }
    out
}

pub fn merge_versions(ats: &[String], first_ats: &[String], first_state: &[i64]) -> Vec<i64> {
    let n = ats.len();
    let more = n > 100;
    let mut first = -1;
    let mut i = 0;
    while !more && i < first_ats.len() {
        if first_state[i] == 0 && (first < 0 || first_ats[i] < first_ats[first as usize]) {
            first = i as i64;
        }
        i += 1;
    }
    let mut out = Vec::with_capacity(2 + n.min(100));
    out.extend([i64::from(more), first]);
    i = 0;
    while i < n {
        let mut at = out.len();
        if at < 102 {
            out.push(i as i64);
        } else {
            at -= 1;
            if ats[i] > ats[out[at] as usize] {
                out[at] = i as i64;
            }
        }
        if out[at] == i as i64 {
            while at > 2 {
                let previous = out[at - 1];
                if ats[previous as usize] >= ats[i] {
                    break;
                }
                out[at] = previous;
                out[at - 1] = i as i64;
                at -= 1;
            }
        }
        i += 1;
    }
    out
}

pub fn now_rules(has_newest: bool, latest: i64, ll: bool, lh: i64, disk: i64, dl: bool, dh: i64, app_hit: bool) -> i64 {
    let unrecorded = has_newest && (latest == 0 || latest == 1)
        && !same_content(latest, ll, lh, disk, dl, dh) && disk != 2;
    let app = disk == 0 && !dl && dh >= 0 && app_hit;
    i64::from(disk == 0) + 8 * i64::from(unrecorded) + 16 * i64::from(app)
}
