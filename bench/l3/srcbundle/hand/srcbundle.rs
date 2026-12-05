use std::collections::HashMap;

pub fn source_wait_ms() -> i64 {
    20_000
}
pub fn source_prepare_ms() -> i64 {
    30_000
}
pub fn project_share_max() -> i64 {
    16_000
}
pub fn project_max_hits() -> i64 {
    12
}
pub fn chunk_head_chars() -> i64 {
    48
}
pub fn project_min_score_tenths() -> i64 {
    8
}
pub fn keep_keys(texts_len: i64, has_pairs: bool, pairs_len: i64) -> bool {
    has_pairs && texts_len == pairs_len
}
pub fn keyed(has_key: &[bool]) -> bool {
    has_key.iter().any(|&key| key)
}
pub fn partial_note(has_reason: bool) -> i64 {
    i64::from(has_reason)
}

pub fn summary_head(requests: i64, projects: i64, chunks: i64) -> i64 {
    if chunks == 0 {
        return 0;
    }
    if requests != 0 && projects != 0 {
        return 1;
    }
    if requests != 0 {
        return 2;
    }
    if projects != 0 {
        return 3;
    }
    4
}

pub fn fit_detail(raw_units: &[i64], has_text: &[bool]) -> i64 {
    let mut used = 0;
    let mut kept = 0;
    let mut keyed = false;
    while kept < raw_units.len() && kept < 30 {
        let cost = detail_cost(raw_units[kept], kept as i64);
        if used + cost > 4000 { break; }
        used += cost;
        keyed |= has_text[kept];
        kept += 1;
    }
    if keyed { kept as i64 } else { 0 }
}

pub fn unit_cost(byte: i64) -> i64 {
    if byte < 128 {
        return 1;
    }
    if byte < 192 {
        return 0;
    }
    if byte < 240 {
        return 1;
    }
    2
}

pub fn u16_units(s: &str) -> i64 {
    s.bytes().map(|byte| unit_cost(i64::from(byte))).sum()
}

pub fn raw_cut(s: &str) -> i64 {
    let mut units = 0;
    for (at, byte) in s.bytes().enumerate() {
        units += unit_cost(i64::from(byte));
        if units > 500 {
            return at as i64;
        }
    }
    s.len() as i64
}

pub fn first_line_end(summary: &str) -> i64 {
    let bytes = summary.as_bytes();
    let mut at = 0;
    while at < bytes.len() && bytes[at] != b'\n' {
        at += 1;
    }
    at as i64
}

pub fn summary_flags(has_title_key: bool, detail_count: i64) -> i64 {
    i64::from(has_title_key) + 2 * i64::from(detail_count != 0)
}

pub fn number_sources(
    prior_keys: &[String],
    prior_ns: &[i64],
    other_ns: &[i64],
    want: &[String],
) -> Vec<i64> {
    let mut numbered = HashMap::<&str, i64>::new();
    let mut max_n = 0;
    for (key, &n) in prior_keys.iter().zip(prior_ns) {
        numbered.insert(key, n);
        max_n = max_n.max(n);
    }
    for &n in other_ns {
        max_n = max_n.max(n);
    }
    let mut out = Vec::new();
    for key in want {
        let mut n = numbered.get(key.as_str()).copied().unwrap_or(0);
        if n == 0 {
            max_n += 1;
            n = max_n;
            numbered.insert(key, n);
        }
        out.push(n);
    }
    out
}

pub fn request_status(
    state_code: i64,
    has_status: bool,
    prior: bool,
    has_ref: bool,
    chunk_count: i64,
) -> i64 {
    if !has_status {
        return if prior { 1 } else { 2 };
    }
    if state_code == 0 || state_code == 1 {
        return 3;
    }
    if state_code == 2 {
        return if prior { 1 } else { 4 };
    }
    if state_code == 3 || !has_ref {
        return 5;
    }
    if chunk_count == 0 {
        return 6;
    }
    0
}

pub fn projects_on(project_on: bool, has_live: bool, sources_off: bool) -> bool {
    project_on && has_live && !sources_off
}

pub fn project_health(
    over_limit: bool,
    checked: bool,
    health_code: i64,
    failed_same: bool,
    archived: bool,
    has_versions: bool,
) -> i64 {
    if over_limit {
        return 3;
    }
    if !checked {
        return 4;
    }
    if health_code == 4 {
        return 5;
    }
    if health_code == 0 {
        return if has_versions { 0 } else { 2 };
    }
    if failed_same {
        return 6;
    }
    if health_code != 1 && archived && has_versions {
        return 1;
    }
    if health_code == 1 {
        return 7;
    }
    8
}

pub fn split_budget(base_chars: i64, reserve: i64, has_project: bool) -> Vec<i64> {
    let mut chars = base_chars;
    if reserve > 0 {
        chars = (base_chars - reserve).max(0);
    }
    let mut share = 0;
    if has_project {
        share = (chars / 5).min(project_share_max());
    }
    vec![chars, share, chars - share]
}

pub fn search_budget(x: i64) -> i64 {
    x * 9 / 10
}

pub fn wants_full(head_chars: &[i64], request_budget: i64, reattached: bool) -> bool {
    if reattached {
        return false;
    }
    let mut sum = 0;
    for &chars in head_chars {
        sum += chars + chunk_head_chars();
    }
    sum <= request_budget
}

pub fn needs_front_fill(source_count: i64, found_chunks: i64, request_budget: i64) -> bool {
    source_count > 0 && found_chunks == 0 && request_budget > 0
}

pub fn front_fill(chunk_chars: &[i64], ends: &[i64], cap: i64) -> Vec<i64> {
    let mut out = Vec::new();
    if ends.is_empty() {
        return out;
    }
    let share = cap / ends.len() as i64;
    let mut used_all = 0;
    let mut start = 0;
    for &end in ends {
        let mut at = start;
        let mut used = 0;
        while at < end {
            let cost = chunk_chars[at as usize] + chunk_head_chars();
            if used + cost > share || used_all + cost > cap { break; }
            used += cost;
            used_all += cost;
            at += 1;
        }
        out.push(at - start);
        start = end;
    }
    out
}

pub fn project_search(use_count: i64, project_share: i64, has_query: bool) -> bool {
    use_count > 0 && project_share > 0 && has_query
}

pub fn trim_step(chunk_counts: &[i64]) -> i64 {
    let mut at = chunk_counts.len();
    while at > 0 {
        at -= 1;
        if chunk_counts[at] != 0 {
            return at as i64;
        }
    }
    if chunk_counts.is_empty() { -2 } else { -1 }
}

pub fn total_chunks(chunk_counts: &[i64]) -> i64 {
    chunk_counts.iter().sum()
}

pub fn count_origin(origins: &[i64], origin: i64) -> i64 {
    origins.iter().map(|&value| origin_match(value, origin)).sum()
}

pub fn summary_empty(ordered_count: i64, skipped_count: i64) -> bool {
    ordered_count == 0 && skipped_count == 0
}

pub fn note_take(note_counts: &[i64]) -> Vec<i64> {
    let mut left = 5;
    let mut out = Vec::new();
    for &count in note_counts {
        let taken = count.min(left);
        out.push(taken);
        left -= taken;
    }
    out
}

pub fn no_room(used: i64, budget_chars: i64) -> bool {
    used == 0 && budget_chars == 0
}

pub fn detail_cost(raw: i64, at: i64) -> i64 {
    if raw < 0 {
        return 0;
    }
    raw.min(500) + i64::from(at != 0)
}

pub fn origin_match(value: i64, origin: i64) -> i64 {
    i64::from(value == origin)
}
