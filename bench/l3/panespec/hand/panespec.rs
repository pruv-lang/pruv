fn is_space(byte: u8) -> bool {
    return byte == 32 || (9 <= byte && byte <= 13);
}

fn skip(text: &str, start: usize) -> usize {
    let mut at = start;
    while at < text.len() && is_space(text.as_bytes()[at]) {
        at = at + 1;
    }
    return at;
}

fn saturation() -> i64 {
    return 9007199254740992;
}

fn append_digit(value: i64, digit: i64) -> i64 {
    let next = value * 10 + digit;
    if next >= saturation() { return saturation(); }
    return next;
}

fn number(text: &str, at: usize) -> (usize, i64) {
    let mut end = at;
    let mut value = 0;
    while end < text.len() && 48 <= text.as_bytes()[end] && text.as_bytes()[end] <= 57 {
        value = append_digit(value, text.as_bytes()[end] as i64 - 48);
        end = end + 1;
    }
    if end == at { return (end, -1); }
    return (end, value);
}

fn valid_share(share: i64) -> bool {
    return 1 <= share && share < saturation();
}

fn ratio_fits(share: i64, rest: i64) -> bool {
    let q = rest / 10000;
    let r = rest % 10000;
    let lo = 499 * q + (499 * r + 9999) / 10000;
    let hi = 9501 * q + (9501 * r) / 10000;
    return lo <= share && share <= hi;
}

// Count the mandatory child slots that an open group still needs.
fn missing(children: i64) -> i64 {
    if children <= 0 { return 2; }
    if children == 1 { return 1; }
    return 0;
}

fn status(code: i64) -> Vec<i64> {
    let mut out = Vec::new();
    out.push(code);
    return out;
}

pub fn parse_layout(text: &str, count: i64) -> Vec<i64> {
    let mut at = skip(text, 0);
    if at == text.len() { return status(1); }
    let mut kinds: Vec<i64> = Vec::new();
    let mut panes: Vec<i64> = Vec::new();
    let mut shares: Vec<i64> = Vec::new();
    let mut children: Vec<i64> = Vec::new();
    let mut parents: Vec<usize> = Vec::new();
    // Reuse slots past depth when a sibling opens another group.
    let mut stack: Vec<usize> = Vec::new();
    let mut depth = 0;

    let mut leaves = 0;
    let mut numbered = 0;
    let mut seen = 0i64;
    let mut bad_panes = false;

    while at < text.len() {
        let index = kinds.len();
        let mut parent = 0;
        let mut share = 0;
        if depth > 0 {
            parent = stack[depth - 1];
            let mark = at;
            let candidate = number(text, at);
            at = skip(text, candidate.0);
            if candidate.1 >= 0 && at < text.len() && text.as_bytes()[at] == 58 {
                if !valid_share(candidate.1) { return status(1); }
                share = candidate.1;
                at = skip(text, at + 1);
            } else {
                at = mark;
            }
            // Preorder places the first child immediately after its parent.
            if children[parent] > 0 && (shares[parent + 1] == 0) != (share == 0) {
                return status(1);
            }
            let next_children = children[parent] + 1;
            children[parent] = next_children;
        }
        if at == text.len() { return status(1); }

        let key = text.as_bytes()[at];
        let mut pane = 0;
        let mut kind = 0;
        if key == 104 || key == 118 {
            kind = 2;
            if key == 118 { kind = 3; }
            at = skip(text, at + 1);
            if at == text.len() || text.as_bytes()[at] != 91 { return status(1); }
            at = skip(text, at + 1);
        } else if key == 43 {
            kind = 1;
            at = at + 1;
            leaves = leaves + 1;
        } else {
            let parsed = number(text, at);
            pane = parsed.1;
            if pane < 0 { return status(1); }
            at = parsed.0;
            leaves = leaves + 1;
            numbered = numbered + 1;
            if pane < 1 || pane > count {
                bad_panes = true;
            } else {
                let bit = 1i64 << (pane - 1);
                if (seen & bit) != 0 { bad_panes = true; }
                seen = seen | bit;
            }
        }

        kinds.push(kind);
        panes.push(pane);
        shares.push(share);
        children.push(0);
        parents.push(parent);
        if kind >= 2 {
            if depth == stack.len() {
                stack.push(index);
            } else {
                stack[depth] = index;
            }
            depth = depth + 1;
            continue;
        }

        at = skip(text, at);
        while depth > 0 && at < text.len() && text.as_bytes()[at] == 93 {
            let group = stack[depth - 1];
            if missing(children[group]) > 0 { return status(1); }
            depth = depth - 1;
            at = skip(text, at + 1);
        }
        if depth == 0 { break; }
        if at == text.len() || text.as_bytes()[at] != 44 { return status(1); }
        at = skip(text, at + 1);
    }

    if depth != 0 || at != text.len() { return status(1); }
    if bad_panes || numbered != count { return status(2); }
    if leaves > 16 { return status(3); }

    let mut suffix: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < kinds.len() {
        suffix.push(0);
        i = i + 1;
    }
    // A zero suffix marks the last child, which does not split the remainder.
    i = kinds.len();
    while i > 1 {
        i = i - 1;
        let parent = parents[i];
        let mut share = shares[i];
        if share == 0 { share = 1; }
        let later = suffix[parent];
        let rest = share + later;
        if later != 0 && !ratio_fits(share, rest) { return status(4); }
        suffix[parent] = rest;
    }

    let mut out = status(0);
    i = 0;
    while i < kinds.len() {
        let mut share = shares[i];
        if i > 0 && share == 0 { share = 1; }
        out.push(kinds[i]);
        out.push(panes[i]);
        out.push(share);
        out.push(children[i]);
        i = i + 1;
    }
    return out;
}
