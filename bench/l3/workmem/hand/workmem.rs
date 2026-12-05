use std::collections::HashSet;

fn flag(on: bool, bit: i64) -> i64 {
    if on { return bit; }
    return 0;
}

fn own(text: &str) -> String {
    return text.to_owned();
}

fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 { return 0; }
    if c >= 240 { return 2; }
    return 1;
}

pub fn paste_over(text: &str) -> bool {
    let mut i = 0;
    let mut units = 0;
    while i < text.len() {
        units += width(text.as_bytes()[i]);
        if units > paste_limit() { return true; }
        i += 1;
    }
    return false;
}

fn link_at(text: &str, i: usize) -> bool {
    let b = text.as_bytes();
    if b.len() - i < 8 { return false; }
    if (b[i] | 32) != 104 || (b[i+1] | 32) != 116 || (b[i+2] | 32) != 116 || (b[i+3] | 32) != 112 {
        return false;
    }
    let mut j = i + 4;
    if (b[j] | 32) == 115 { j += 1; }
    if b.len() - j < 4 { return false; }
    let c = b[j+3];
    return b[j] == 58 && b[j+1] == 47 && b[j+2] == 47 && !(c == 32 || (9 <= c && c <= 13));
}

pub fn has_link(text: &str) -> bool {
    let mut i = 0;
    while i < text.len() {
        if link_at(text, i) { return true; }
        i += 1;
    }
    return false;
}

pub fn paste_limit() -> i64 {
    return 262144;
}

pub fn candidate_limit() -> i64 {
    return 200;
}

pub fn item_limit() -> i64 {
    return 500;
}

pub fn paste_keep(count: i64) -> i64 {
    if count > candidate_limit() { return candidate_limit(); }
    return count;
}

pub fn usage_code(tool: i64, claude: bool, codex: bool, qwen: bool, grok: bool, claude_fact: i64, codex_fact: i64, reads: bool) -> i64 {
    if tool == 0 && claude && reads { return claude_fact; }
    if tool == 1 && codex { return codex_fact; }
    if tool == 2 && qwen { return 1; }
    if tool == 4 && grok { return 2; }
    return 0;
}

pub fn candidate_already(global_has: bool, has_hint: bool, hint_has: bool) -> bool {
    return global_has || (has_hint && hint_has);
}

pub fn candidate_state(already: bool, chars: i64, limit: i64) -> i64 {
    if already { return 1; }
    if chars > limit { return 2; }
    return 0;
}

pub fn candidate_group(noise: bool, used_count: i64) -> i64 {
    if noise { return 1; }
    if used_count > 0 { return 2; }
    return 0;
}

pub fn apply_gate(undo_running: bool, applying: bool, is_row: bool, line_found: bool) -> i64 {
    if undo_running || applying { return 1; }
    if is_row && !line_found { return 2; }
    return 0;
}

pub fn pre_verdict(duplicate: bool, found: bool, has_text: bool, chars: i64, scope_project: bool, project_ok: bool, sensitive: bool, confirmed: bool) -> i64 {
    if duplicate { return 1; }
    if !found { return 2; }
    if !has_text { return 3; }
    if chars > item_limit() { return 4; }
    if scope_project && !project_ok { return 5; }
    if sensitive && !confirmed { return 6; }
    return 0;
}

pub fn store_verdict(find_failed: bool, same: bool, begin_ok: bool, insert_ok: bool, write_code: i64) -> i64 {
    if find_failed { return 7; }
    if same { return 1; }
    if !begin_ok || !insert_ok { return 7; }
    if write_code == 0 { return 8; }
    if write_code == 1 { return 9; }
    return 7;
}

pub fn apply_finish(wrote: bool, has_run: bool, items: i64) -> i64 {
    return flag(wrote, 1) + flag(has_run, 2) + flag(!has_run || items == 0, 4);
}

pub fn notes_code(text: &str, sensitive: bool, hidden: bool) -> i64 {
    return flag(sensitive, 1) + flag(hidden, 2) + flag(has_link(text), 4);
}

pub fn page(total: i64, offset: i64) -> Vec<i64> {
    assert!(total >= 0);
    let mut at = offset;
    if at < 0 { at = 0; }
    if at > total { at = total; }
    let next = at + paste_keep(total - at);
    let mut out = Vec::new();
    out.push(at);
    out.push(next);
    out.push(flag(next < total, 1));
    return out;
}

pub fn dedup_pick(tools: &[i64], texts: &[String], reads: &[bool], ends: &[i64], cap: i64) -> Vec<i64> {
    let n = tools.len();
    assert!(texts.len() < 1000000000);
    let size = texts.len() as i64;
    let mut out = Vec::new();
    if reads.len() != n || ends.len() != n || cap < 0 {
        out.push(-1);
        return out;
    }
    let mut src = 0;
    let mut last = 0;
    while src < n {
        let end = ends[src];
        if end < last || end > size || tools[src] < 0 || tools[src] > 5 {
            out.push(-1);
            return out;
        }
        last = end;
        src += 1;
    }
    if last != size {
        out.push(-1);
        return out;
    }
    let mut seen0 = HashSet::new();
    let mut seen1 = HashSet::new();
    let mut seen2 = HashSet::new();
    let mut seen3 = HashSet::new();
    let mut seen4 = HashSet::new();
    let mut seen5 = HashSet::new();
    let mut kept = Vec::new();
    let mut truncated = 0;
    let mut pass = 0;
    while pass < 2 {
        let mut s = 0;
        let mut start = 0;
        while s < n {
            let end = ends[s];
            if reads[s] == (pass == 0) {
                let mut i = start;
                while i < end {
                    let tool = tools[s];
                    let fresh;
                    if tool == 0 { fresh = seen0.insert(own(&texts[i as usize])); }
                    else if tool == 1 { fresh = seen1.insert(own(&texts[i as usize])); }
                    else if tool == 2 { fresh = seen2.insert(own(&texts[i as usize])); }
                    else if tool == 3 { fresh = seen3.insert(own(&texts[i as usize])); }
                    else if tool == 4 { fresh = seen4.insert(own(&texts[i as usize])); }
                    else { fresh = seen5.insert(own(&texts[i as usize])); }
                    if fresh {
                        if (kept.len() as i64) < cap { kept.push(i); }
                        else { truncated = 1; }
                    }
                    i += 1;
                }
            }
            start = end;
            s += 1;
        }
        pass += 1;
    }
    out.push(truncated);
    let mut k = 0;
    while k < kept.len() {
        out.push(kept[k]);
        k += 1;
    }
    return out;
}

pub fn summary_counts(tools: &[i64], states: &[i64], groups: &[i64], guides: i64, problems: i64) -> Vec<i64> {
    let n = tools.len();
    assert!(n < 1000000000 && states.len() == n && groups.len() == n);
    let mut ready = [0i64; 6];
    let mut used = [0i64; 6];
    let mut order = [0i64; 6];
    let mut slots = 0;
    let mut pending = 0;
    let mut in_use = 0;
    let mut i = 0;
    while i < n {
        let tool = tools[i];
        if 0 <= tool && tool < 6 && states[i] != 1 && groups[i] != 1 {
            let t = tool as usize;
            if ready[t] == 0 && used[t] == 0 {
                if slots < 6 { order[slots] = tool; slots += 1; }
            }
            if groups[i] == 2 { used[t] += 1; in_use += 1; }
            else { ready[t] += 1; pending += 1; }
        }
        i += 1;
    }
    let mut out = Vec::new();
    if pending == 0 && in_use == 0 && guides == 0 && problems == 0 {
        out.push(0);
        return out;
    }
    out.push(1);
    out.push(pending);
    out.push(in_use);
    let mut j = 0;
    while j < slots {
        let tool = order[j];
        let t = tool as usize;
        out.push(tool);
        out.push(ready[t] + used[t]);
        out.push(ready[t]);
        out.push(used[t]);
        j += 1;
    }
    return out;
}
