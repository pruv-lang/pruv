pub fn compare_w() -> i64 { 96 }
pub fn compare_h() -> i64 { 54 }
pub fn cell_diff() -> i64 { 24 }
pub fn cell_count() -> i64 { 6 }
pub fn candidate_gap_ms() -> i64 { 500 }
pub fn interval_ms() -> i64 { 5000 }
pub fn candidate_pool() -> usize { 24 }
pub fn scene_slices() -> i64 { 6 }
pub fn clip_frames() -> usize { 8 }

fn inner_kind(kind: i64) -> bool { kind != 0 && kind != 3 }

fn clamp_ms(ms: i64) -> i64 {
    if ms < 0 { return 0; }
    if ms > 1099511627776 { return 1099511627776; }
    return ms;
}

pub fn trim_plan(ms: &[i64], score: &[i64], kind: &[i64]) -> i64 {
    let n = ms.len() as i64;
    if n <= candidate_pool() as i64 { return -1; }
    let mut inner: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < n {
        if inner_kind(kind[i as usize]) { inner.push(i); }
        i = i + 1;
    }
    let m = inner.len() as i64;
    if m < 2 { return -1; }
    i = 1;
    while i < m {
        let mut j = i;
        while j > 0 && ms[inner[(j - 1) as usize] as usize] > ms[inner[j as usize] as usize] {
            inner.swap((j - 1) as usize, j as usize);
            j = j - 1;
        }
        i = i + 1;
    }
    let mut pair: i64 = 0;
    let mut gap = clamp_ms(ms[inner[1] as usize]) - clamp_ms(ms[inner[0] as usize]);
    i = 1;
    while i < m - 1 {
        let next_gap = clamp_ms(ms[inner[(i + 1) as usize] as usize]) - clamp_ms(ms[inner[i as usize] as usize]);
        if next_gap < gap {
            pair = i;
            gap = next_gap;
        }
        i = i + 1;
    }
    let first = inner[pair as usize];
    let second = inner[(pair + 1) as usize];
    if score[second as usize] < score[first as usize] { return second; }
    return first;
}

fn frame_slice(ms: i64, d: i64) -> i64 {
    if ms < 0 { return -1; }
    if ms >= d { return scene_slices() - 1; }
    return ms * scene_slices() / d;
}

pub fn select_plan(ms: &[i64], score: &[i64], kind: &[i64], dur: i64) -> Vec<i64> {
    let n = ms.len() as i64;
    let limit = clip_frames() as i64;
    let mut order: Vec<i64> = Vec::new();
    let mut i: i64 = 0;
    while i < n {
        order.push(i);
        let mut j = i;
        while j > 0 && ms[order[(j - 1) as usize] as usize] > ms[order[j as usize] as usize] {
            order.swap((j - 1) as usize, j as usize);
            j = j - 1;
        }
        i = i + 1;
    }
    if n <= limit { return order; }
    let mut chosen: Vec<bool> = Vec::new();
    let mut count: i64 = 0;
    i = 0;
    while i < n {
        let keep = count < limit && !inner_kind(kind[i as usize]);
        chosen.push(keep);
        if keep { count = count + 1; }
        i = i + 1;
    }
    let mut d = dur;
    if d < 1 { d = 1; }
    let mut slice: i64 = 0;
    while slice < scene_slices() && count < limit {
        let mut best: i64 = -1;
        i = 0;
        while i < n {
            if !chosen[i as usize] && inner_kind(kind[i as usize]) && frame_slice(ms[i as usize], d) == slice &&
                (best < 0 || score[i as usize] > score[best as usize]) {
                best = i;
            }
            i = i + 1;
        }
        if best >= 0 {
            chosen[best as usize] = true;
            count = count + 1;
        }
        slice = slice + 1;
    }
    let mut left: Vec<i64> = Vec::new();
    i = 0;
    while i < n {
        if !chosen[i as usize] && inner_kind(kind[i as usize]) {
            let mut j = left.len() as i64;
            left.push(i);
            while j > 0 {
                let a = left[(j - 1) as usize];
                let b = left[j as usize];
                if score[a as usize] > score[b as usize] ||
                    (score[a as usize] == score[b as usize] && ms[a as usize] <= ms[b as usize]) { break; }
                left.swap((j - 1) as usize, j as usize);
                j = j - 1;
            }
        }
        i = i + 1;
    }
    i = 0;
    while i < left.len() as i64 && count < limit {
        let idx = left[i as usize];
        chosen[idx as usize] = true;
        count = count + 1;
        i = i + 1;
    }
    let mut out: Vec<i64> = Vec::new();
    i = 0;
    while i < n && (out.len() as i64) < limit {
        let idx = order[i as usize];
        if chosen[idx as usize] { out.push(idx); }
        i = i + 1;
    }
    return out;
}

fn gray_value(r: u8, g: u8, b: u8) -> i64 {
    return ((r as i64) * 77 + (g as i64) * 150 + (b as i64) * 29) >> 8;
}

pub fn frame_score(data: &[u8], previous: &[u8], current: &mut [u8], has_previous: bool) -> i64 {
    let n = current.len();
    let mut i: usize = 0;
    let mut score: i64 = 0;
    while i < n {
        let pixel = 4 * i;
        let gray = gray_value(data[pixel], data[pixel + 1], data[pixel + 2]);
        current[i] = gray as u8;
        let diff = gray - previous[i] as i64;
        if has_previous && (diff >= cell_diff() || diff <= -cell_diff()) { score = score + 1; }
        i = i + 1;
    }
    return score;
}

pub fn candidate_kind(score: i64, ms: i64, last_ms: i64) -> i64 {
    let gap = ms - last_ms;
    if score >= cell_count() && gap >= candidate_gap_ms() { return 1; }
    if gap >= interval_ms() { return 2; }
    return -1;
}

pub fn candidate_score(kind: i64, score: i64) -> i64 {
    if kind == 1 { return score; }
    return 0;
}

pub fn poster_pick(score: &[i64], kind: &[i64]) -> i64 {
    let n = score.len() as i64;
    if n == 0 { return -1; }
    let mut best: i64 = -1;
    let mut start: i64 = -1;
    let mut i: i64 = 0;
    while i < n {
        if start < 0 && kind[i as usize] == 0 { start = i; }
        if score[i as usize] > 0 && (best < 0 || score[i as usize] > score[best as usize]) { best = i; }
        i = i + 1;
    }
    if best >= 0 { return best; }
    if start >= 0 { return start; }
    return 0;
}
