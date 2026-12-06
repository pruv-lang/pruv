use std::collections::HashSet;

// Token estimate: ceil(UTF-16 units / 2). Units are counted once from the UTF-8 bytes:
// ASCII / 2- / 3-byte lead = 1 unit, 4-byte lead = 2 units (surrogate pair), continuation = 0.
fn units_of(bytes: &[u8], start: usize, end: usize) -> usize {
    let mut i: usize = start;
    let mut units: usize = 0;
    while i < end {
        let b: u8 = bytes[i];
        if b < 128 || b >= 192 {
            if b >= 240 { units = units + 2; } else { units = units + 1; }
        }
        i = i + 1;
    }
    return units;
}

pub fn tokens_of(text: &str) -> i64 {
    let units: usize = units_of(text.as_bytes(), 0, text.len());
    return ((units + 1) / 2) as i64;
}

// handoffBudget with the host answers (engineCompactAt, baseLoadTokens, localLimits.output) as ints.
pub fn handoff_budget(context: i64, user_compact: i64, limit: i64, base: i64, output: i64) -> i64 {
    if context == 0 { return 0; }
    let mut compact: i64 = limit;
    if user_compact != 0 && user_compact < limit { compact = user_compact; }
    let quarter: i64 = context / 4;
    let mut half: i64 = 0;
    if compact > base { half = (compact - base) / 2; }
    let room: i64 = context - output - base;
    let mut best: i64 = quarter;
    if half < best { best = half; }
    if room < best { best = room; }
    if best < 0 { return 0; }
    return best;
}

// Layout: [dropped, start0, end0, start1, end1, ...] with the kept lines in text order.
// `lines` holds trimmed, non-empty, RETAIN-matching lines in text order joined by '\n' (host work).
pub fn kept_from(lines: &str, budget: i64) -> Vec<i64> {
    let bytes: &[u8] = lines.as_bytes();
    let cap: usize = budget as usize;
    let mut picked: Vec<i64> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut dropped: i64 = 0;
    let mut used: usize = 0;
    let mut rest: usize = lines.len() + 1;
    while rest > 0 {
        let end: usize = rest - 1;
        let mut start: usize = end;
        while start > 0 && bytes[start - 1] != 10 { start = start - 1; }
        if end > start && lines.is_char_boundary(start) && lines.is_char_boundary(end) {
            let line: &str = &lines[start..end];
            if !seen.contains(line) {
                seen.insert(line);
                let units: usize = units_of(bytes, start, end);
                let toks: usize = (units + 1) / 2;
                if units > 500 || used + toks > cap {
                    dropped = dropped + 1;
                } else {
                    picked.push(start as i64);
                    picked.push(end as i64);
                    used = used + toks;
                }
            }
        }
        rest = start;
    }
    let mut out: Vec<i64> = Vec::with_capacity(picked.len() + 1);
    out.push(dropped);
    let mut k: usize = picked.len();
    while k >= 2 {
        out.push(picked[k - 2]);
        out.push(picked[k - 1]);
        k = k - 2;
    }
    return out;
}

fn push_dropped(s: String, lang: i64, n: i64) -> String {
    let mut o: String = s;
    if lang == 1 {
        o.push_str("(");
        o.push_str(&n.to_string());
        o.push_str(" instruction line");
        if n != 1 { o.push_str("s"); }
        o.push_str(" could not fit in the context. Check the previous chat and paste them if needed.)");
    } else {
        o.push_str("(문맥 길이 때문에 지시 ");
        o.push_str(&n.to_string());
        o.push_str("줄을 싣지 못했습니다. 이전 대화에서 확인해 필요하면 직접 붙여 넣으세요.)");
    }
    return o;
}

fn head_text(lang: i64) -> &'static str {
    if lang == 1 { return "[Instructions carried over from the previous chat]"; }
    return "[이전 대화에서 이어 가는 지시]";
}

fn request_label(lang: i64) -> &'static str {
    if lang == 1 { return "[Request to resend]"; }
    return "[다시 보낼 요청]";
}

fn attach_text(lang: i64) -> &'static str {
    if lang == 1 { return "(Attachments of the previous request were not carried over. Attach them again if needed.)"; }
    return "(이전 요청의 첨부는 옮기지 않았습니다. 필요하면 다시 붙이세요.)";
}

// parts.join('\n') of localHandoffDraft; lang 0 ko / 1 en (the host maps any other language to ko).
pub fn draft_text(lines: &str, budget: i64, request: &str, lang: i64, attach: bool) -> String {
    let kept: Vec<i64> = kept_from(lines, budget);
    let dropped: i64 = kept[0];
    let mut o: String = String::with_capacity(request.len() + lines.len() * 4 + 512);
    if kept.len() > 1 || dropped != 0 {
        let head: &str = head_text(lang);
        o.push_str(head);
        let mut k: usize = 1;
        while k + 1 < kept.len() {
            let s: i64 = kept[k];
            let e: i64 = kept[k + 1];
            if 0 <= s && s <= e && e <= lines.len() as i64 && o.len() as i64 + (e - s) + 3 <= 2097152
              && lines.is_char_boundary(s as usize) && lines.is_char_boundary(e as usize) {
                o.push_str("\n- ");
                o.push_str(&lines[s as usize..e as usize]);
            }
            k = k + 2;
        }
        if dropped != 0 {
            o.push_str("\n");
            o = push_dropped(o, lang, dropped);
        }
        o.push_str("\n\n");
        let label: &str = request_label(lang);
        o.push_str(label);
        o.push_str("\n");
    }
    o.push_str(request);
    if attach {
        o.push_str("\n");
        let note: &str = attach_text(lang);
        o.push_str(note);
    }
    return o;
}
