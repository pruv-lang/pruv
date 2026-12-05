// The generated Pruv ABI checks borrowed array and string lengths at entry.
const MAX_VIEW_LEN: u64 = 1 << 40;

pub fn sources_page() -> i64 {
    50
}

pub fn conversations_page() -> i64 {
    100
}

pub fn read_byte_budget() -> i64 {
    262144
}


pub fn cut_piece(bytes: &[u8], rest: i64, remaining: i64, used: i64) -> Vec<i64> {
    assert!((bytes.len() as u64) <= MAX_VIEW_LEN);
    let len = bytes.len() as i64;
    let mut end = remaining;
    if rest <= remaining {
        end = rest;
    }
    if len < end {
        end = len;
    }
    let mut cut = 0;
    let mut stop = 0;
    if rest > remaining {
        let mut k = end;
        while k > 0 {
            if bytes[(k - 1) as usize] == 10 {
                break;
            }
            k -= 1;
        }
        if k > 0 {
            end = k;
        } else {
            let limit = end;
            while end > 0 && end < len {
                let b: u8 = bytes[end as usize];
                if b < 128 || b > 191 {
                    break;
                }
                end -= 1;
            }
            if end == 0 {
                if used > 0 {
                    stop = 1;
                } else {
                    end = limit;
                }
            }
        }
        if stop == 0 {
            cut = 1;
        }
    }
    let mut out = Vec::new();
    out.push(end);
    out.push(cut);
    out.push(stop);
    out
}

pub struct ReadRows {
    seqs: Vec<i64>,
    data: Vec<u8>,
    ends: Vec<i64>,
}

pub fn read_rows_new(
    seqs: &[i64],
    data: &[u8],
    ends: &[i64],
) -> ReadRows {
    assert!(seqs.len() as u64 <= 274877906943 && seqs.len() == ends.len());
    assert!(data.len() as u64 <= MAX_VIEW_LEN);
    assert!(ends.iter().all(|&end| end >= 0 && end as u64 <= data.len() as u64));
    assert!(ends.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(seqs.iter().all(|seq| (-9007199254740992..9007199254740992).contains(seq)));
    ReadRows {
        seqs: seqs.to_vec(),
        data: data.to_vec(),
        ends: ends.to_vec(),
    }
}

pub fn plan_read(rows: &ReadRows, offset: i64, from: i64) -> Vec<i64> {
    let mut out = Vec::new();
    let n = rows.seqs.len() as i64;
    let mut i = 0;
    let mut seq = offset;
    let mut pos = from;
    if pos < 0 {
        pos = 0;
    }
    let mut used = 0;
    let mut more = 0;
    let mut next_off = offset;
    let mut next_from = pos;
    while i < n && rows.seqs[i as usize] < seq {
        i += 1;
    }
    while i < n {
        let remaining = read_byte_budget() - used;
        let row_seq = rows.seqs[i as usize];
        if remaining <= 0 {
            more = 1;
            next_off = row_seq;
            next_from = 0;
            break;
        }
        let mut start = 0;
        if i > 0 {
            start = rows.ends[(i - 1) as usize];
        }
        let len = rows.ends[i as usize] - start;
        let mut rest = 0;
        if pos < len {
            rest = len - pos;
        }
        let mut taken = 0;
        let mut cut = 0;
        if pos == 0 && len <= remaining {
            taken = rest;
        } else if rest > 0 {
            let mut count = rest;
            if rest > remaining {
                count = remaining + 1;
            }
            let lo = start + pos;
            let bytes = &rows.data[lo as usize..(lo + count) as usize];
            let piece = cut_piece(bytes, rest, remaining, used);
            taken = piece[0];
            cut = piece[1];
            if piece[2] != 0 {
                more = 1;
                next_off = row_seq;
                next_from = pos;
                break;
            }
        }
        out.push(row_seq);
        out.push(pos);
        out.push(taken);
        out.push(cut);
        used += taken;
        if cut != 0 {
            more = 1;
            next_off = row_seq;
            next_from = pos + taken;
            break;
        }
        seq = row_seq + 1;
        pos = 0;
        next_off = seq;
        next_from = 0;
        i += 1;
    }
    out.push(next_off);
    out.push(next_from);
    out.push(more);
    out
}

pub fn page_tail(offset: i64, got: i64, total: i64) -> Vec<i64> {
    let next = offset + got;
    let mut more = 0;
    if next < total {
        more = 1;
    }
    let mut out = Vec::new();
    out.push(next);
    out.push(more);
    out
}

pub fn parse_counts(has: &[bool], vals: &[i64]) -> Vec<i64> {
    assert!((has.len() as u64) <= MAX_VIEW_LEN && (vals.len() as u64) <= MAX_VIEW_LEN);
    let mut out = Vec::new();
    let mut i: i64 = 0;
    while i < 7 {
        let mut val = 0;
        if has[i as usize] {
            val = vals[i as usize];
        }
        out.push(val);
        i += 1;
    }
    out
}

pub fn source_state(state: &str) -> i64 {
    assert!((state.len() as u64) <= MAX_VIEW_LEN);
    if state == "done" {
        return 1;
    }
    0
}

pub fn origin_keep(is_str: &[bool]) -> Vec<i64> {
    assert!((is_str.len() as u64) <= MAX_VIEW_LEN);
    let mut out = Vec::new();
    let mut i = 0;
    while i < is_str.len() as i64 {
        if is_str[i as usize] {
            out.push(i);
        }
        i += 1;
    }
    out
}

pub fn row_flags(created: bool, updated: bool) -> i64 {
    let mut flags = 0;
    if created {
        flags += 1;
    }
    if updated {
        flags += 2;
    }
    flags
}

pub fn source_flags(ended: bool, error: &str) -> i64 {
    assert!((error.len() as u64) <= MAX_VIEW_LEN);
    let mut flags = 0;
    if ended {
        flags += 1;
    }
    if !error.is_empty() {
        flags += 2;
    }
    flags
}

pub fn model_flag(model: &str) -> i64 {
    assert!((model.len() as u64) <= MAX_VIEW_LEN);
    if !model.is_empty() {
        return 1;
    }
    0
}
