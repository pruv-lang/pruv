// Kind 2 stores rounded tenths in the payload.
pub fn chars_plan(chars: i64, ko: bool) -> i64 {
    if !ko && chars >= 1000 { return chars * 4 + 1; }
    if ko && chars >= 10000 { return ((chars + 500) / 1000) * 4 + 2; }
    return chars * 4;
}

pub fn token_plan(value: i64, ko: bool) -> i64 {
    if value < 10000 { return value * 4; }
    if !ko { return value * 4 + 1; }
    return ((value + 500) / 1000) * 4 + 2;
}

pub fn handoff_plan(
    recovered: bool, has_restart: bool, restart_turns: i64, restart_docs: i64,
    delta: bool, turns: i64, omitted: i64, has_summary: bool, covers: i64,
    decisions: i64, attachments: i64, chars: i64, clipped: bool, ko: bool
) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(17);
    if recovered { out.push(1); }
    else if has_restart { out.push(2); }
    else if delta { out.push(3); }
    else { out.push(4); }
    if turns != 0 || !has_restart {
        out.push(5);
        out.push(turns);
    }
    if has_restart {
        out.push(6);
        out.push(restart_turns);
        out.push(restart_docs);
    }
    if has_summary { out.push(7); }
    if decisions != 0 {
        out.push(8);
        out.push(decisions);
    }
    if attachments != 0 {
        out.push(9);
        out.push(attachments);
    }
    out.push(10);
    out.push(chars_plan(chars, ko));
    if omitted != 0 {
        if has_summary && covers >= omitted {
            out.push(11);
            out.push(omitted);
        } else if has_summary {
            out.push(12);
            out.push(omitted);
            out.push(covers);
        } else {
            out.push(13);
            out.push(omitted);
        }
    }
    if clipped { out.push(14); }
    return out;
}

fn bit(flag: bool) -> i64 {
    if flag { return 1; }
    return 0;
}

fn seconds(ms: i64) -> i64 {
    let rounded: i64 = (ms + 500) / 1000;
    if rounded < 1 { return 1; }
    return rounded;
}

pub fn compaction_plan(
    is_summary: bool, status: i64, has_restart: bool, restart_auto: bool,
    reason_nonempty: bool, new_work: bool, docs: i64, folded: i64,
    trigger_auto: bool, has_pre: bool, pre: i64, has_post: bool, post: i64,
    has_duration: bool, duration_ms: i64, has_chars: bool, summary_chars: i64, ko: bool
) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(8);
    if has_restart {
        if status < 4 {
            out.push(20 + status);
            out.push(bit(restart_auto));
            return out;
        }
        if restart_auto {
            out.push(24);
            if reason_nonempty { out.push(26); }
        } else {
            out.push(25);
        }
        if folded != 0 {
            out.push(27);
            out.push(folded);
        }
        if !restart_auto && !new_work { out.push(28); }
        if docs != 0 {
            out.push(29);
            out.push(docs);
        }
        return out;
    }
    if is_summary {
        out.push(30 + status);
        if status < 4 { return out; }
        out.push(40);
        if has_chars {
            out.push(10);
            out.push(summary_chars * 4);
        }
    } else {
        out.push(35 + status);
        out.push(bit(trigger_auto));
        if status < 4 { return out; }
        out.push(40);
        if has_pre && has_post {
            out.push(41);
            out.push(token_plan(pre, ko));
            out.push(token_plan(post, ko));
        }
    }
    if has_duration {
        out.push(42);
        out.push(seconds(duration_ms));
    }
    return out;
}

fn failure_line_len(text: &str) -> usize {
    let bytes: &[u8] = text.as_bytes();
    let mut i: usize = 0;
    let mut used: usize = 0;
    while i < text.len() {
        let b: u8 = bytes[i];
        if b == 10 { break; }
        if b < 128 || b >= 192 {
            let mut added: usize = 1;
            if b >= 240 { added = 2; }
            if used + added > 4000 { break; }
            used = used + added;
        }
        i = i + 1;
    }
    return i;
}

pub fn failure_line(text: &str) -> &str {
    return &text[..failure_line_len(text)];
}
