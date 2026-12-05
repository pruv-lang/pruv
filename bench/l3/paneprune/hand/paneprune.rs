pub fn pane_session_code(has_terminal: bool, terminal_id_is_str: bool, session_is_str: bool) -> i64 {
    if has_terminal {
        if terminal_id_is_str { return 1; }
        return 0;
    }
    if session_is_str { return 2; }
    return 0;
}

pub fn layout_sessions(
    is_object: &[bool], has_terminal: &[bool], terminal_id_is_str: &[bool], session_is_str: &[bool],
) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < is_object.len() {
        if is_object[i] && pane_session_code(has_terminal[i], terminal_id_is_str[i], session_is_str[i]) != 0 {
            out.push(i as i64);
        }
        i += 1;
    }
    return out;
}

pub fn prune(
    kind: &[i64], left: &[i64], right: &[i64], leaf: &[i64],
    present: &[bool], has_session: &[bool], gone: &[bool], focused: i64,
) -> Vec<i64> {
    let n = kind.len() as i64;
    let m = present.len() as i64;
    let l = 4;
    let r = l + n;
    let d = r + n;
    let mut parent = Vec::new();
    let mut out = Vec::new();
    out.push(0);
    out.push(0);
    out.push(focused);
    out.push(-1);
    let mut i = 0;
    while i < n {
        parent.push(-1);
        out.push(left[i as usize]);
        i += 1;
    }
    i = 0;
    while i < n {
        out.push(right[i as usize]);
        if kind[i as usize] == 1 {
            let a = left[i as usize];
            let b = right[i as usize];
            parent[a as usize] = i;
            parent[b as usize] = i;
        }
        i += 1;
    }
    i = 0;
    while i < m {
        out.push(0);
        i += 1;
    }
    let mut x = 0;
    while x < n {
        if kind[x as usize] == 0 {
            let p = leaf[x as usize];
            if out[(d + p) as usize] == 0 && present[p as usize] && has_session[p as usize] && gone[p as usize] {
                out[0] = 1;
                let q = parent[x as usize];
                if q < 0 {
                    out[3] = p;
                } else {
                    let mut s = out[(l + q) as usize];
                    if s == x { s = out[(r + q) as usize]; }
                    let g = parent[q as usize];
                    if g < 0 {
                        out[1] = s;
                    } else if out[(l + g) as usize] == q {
                        out[(l + g) as usize] = s;
                    } else {
                        out[(r + g) as usize] = s;
                    }
                    parent[s as usize] = g;
                    out[(d + p) as usize] = 1;
                    if out[2] == p {
                        let mut first = s;
                        while kind[first as usize] == 1 {
                            first = out[(l + first) as usize];
                        }
                        out[2] = leaf[first as usize];
                    }
                }
            }
        }
        x += 1;
    }
    return out;
}
