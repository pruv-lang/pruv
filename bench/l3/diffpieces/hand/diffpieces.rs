fn context_lines() -> i64 {
    return 3;
}

fn gap_min_lines() -> i64 {
    return 4;
}

fn push_piece(prior: Vec<i64>, hunk: i64, first: i64, count: i64, gap: i64) -> Vec<i64> {
    let mut out = prior;
    out.push(hunk);
    out.push(first);
    out.push(count);
    out.push(gap);
    return out;
}

pub fn plan_pieces(item_hunks: &[i64], item_rows: &[i64], context: bool) -> Vec<i64> {
    let mut out = Vec::new();
    let n = item_hunks.len();
    let mut first: i64 = 0;
    let mut i: usize = 0;
    while i < n {
        let rows = item_rows[i];
        let hunk = item_hunks[i];
        if hunk >= 0 || !context {
            out = push_piece(out, hunk, first, rows, 0);
        } else {
            let head = if i > 0 { context_lines() } else { 0 };
            let tail = if i + 1 < n { context_lines() } else { 0 };
            let hidden = rows - head - tail;
            if hidden < gap_min_lines() {
                out = push_piece(out, -1, first, rows, 0);
            } else {
                if head > 0 {
                    out = push_piece(out, -1, first, head, 0);
                }
                out = push_piece(out, -1, first + head, hidden, 1);
                if tail > 0 {
                    out = push_piece(out, -1, first + head + hidden, tail, 0);
                }
            }
        }
        first = first + rows;
        i = i + 1;
    }
    return out;
}

pub fn hunk_kind(kinds: &[i64], from: i64, to: i64) -> i64 {
    let end = to as usize;
    let mut i = from as usize;
    while i < end && kinds[i] == 2 {
        i = i + 1;
    }
    if i == end {
        return 2;
    }
    let mut j = from as usize;
    while j < end && kinds[j] == 3 {
        j = j + 1;
    }
    if j == end {
        return 3;
    }
    return 1;
}

pub fn chip_label(ni: &[i64], from: i64, to: i64, labels: &[i64]) -> i64 {
    let mut k = -1;
    let end = to as usize;
    let mut i = from as usize;
    while i < end {
        let index = ni[i];
        if index >= 0 && (index as usize) < labels.len() {
            let value = labels[index as usize];
            if value > k {
                k = value;
            }
        }
        i = i + 1;
    }
    return k;
}
