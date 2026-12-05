const DAY_MS: i64 = 86_400_000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for &c in &b[at..at + n] {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    Some(v)
}

fn iso_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let n = b.len();
    if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY_MS;
    if n == 10 {
        return Some(day);
    }
    if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
    if h > 24 || mi > 59 || s > 59 {
        return None;
    }
    let mut zone = 19;
    let mut f = 0;
    if n == 24 || n == 29 {
        if b[19] != b'.' {
            return None;
        }
        f = digits(b, 20, 3)?;
        zone = 23;
    }
    if h == 24 && (mi | s | f) != 0 {
        return None;
    }
    let off = if n == 20 || n == 24 {
        if b[zone] != b'Z' {
            return None;
        }
        0
    } else {
        let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
        if b[zone + 3] != b':' {
            return None;
        }
        let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600_000 + om * 60_000)
    };
    Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
}

pub fn budget_shown_minutes(active_ms: i64, active_since: &Option<String>, now: i64) -> i64 {
    let running = active_since.as_deref().and_then(iso_parse).map_or(0, |at| (now - at).max(0));
    (active_ms + running).div_euclid(60_000)
}

fn push_row(mut out: Vec<i64>, kind: i64, used: i64, has_limit: i64, limit: i64, hint: i64) -> Vec<i64> {
    out.push(kind);
    out.push(used);
    out.push(has_limit);
    out.push(limit);
    out.push(hint);
    out
}

pub fn budget_parts(full: bool, unlimited: bool, active_ms: i64, active_since: &Option<String>, now: i64,
    delegations: i64, commands: i64, reviews: i64, checks: i64, tools: i64, failures: i64, retries: i64,
    limit_minutes: i64, limit_delegations: i64, limit_commands: i64, limit_reviews: i64, limit_checks: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(40);
    let mut has_limit: i64 = 1;
    if unlimited { has_limit = 0; }
    out = push_row(out, 0, budget_shown_minutes(active_ms, active_since, now), has_limit, limit_minutes * has_limit, 0);
    out = push_row(out, 1, delegations, has_limit, limit_delegations * has_limit, 0);
    out = push_row(out, 2, commands, has_limit, limit_commands * has_limit, 0);
    out = push_row(out, 3, reviews, has_limit, limit_reviews * has_limit, 0);
    out = push_row(out, 4, checks, has_limit, limit_checks * has_limit, 0);
    if full { out = push_row(out, 5, tools, 0, 0, 0); }
    if failures > 0 { out = push_row(out, 6, failures, 0, 0, 0); }
    if !full { out = push_row(out, 5, tools, 0, 0, 1); }
    let mut retry_hint: i64 = 0;
    if !full { retry_hint = 1; }
    if retries > 0 { out = push_row(out, 7, retries, 0, 0, retry_hint); }
    out
}

pub fn budget_default_size(has_unit: bool, default_unlimited: bool) -> i64 {
    if has_unit && default_unlimited { return 0; }
    1
}

fn decode_three(a: u8, b: u8, c: u8) -> u16 {
    u16::from(a % 16) * 4096 + u16::from(b % 64) * 64 + u16::from(c % 64)
}

fn hangul_at(text: &[u8], i: usize) -> bool {
    let n = text.len();
    if i >= n || n - i < 3 { return false; }
    let a = text[i];
    if a < 224 || a > 239 { return false; }
    let c = decode_three(a, text[i + 1], text[i + 2]);
    (12593 <= c && c <= 12686) || (44032 <= c && c <= 55203)
}

pub fn speech_lang_of_text(text: &str) -> i64 {
    let text = text.as_bytes();
    let mut i = 0;
    let n = text.len();
    while i < n {
        if hangul_at(text, i) { return 0; }
        i += 1;
    }
    1
}

pub fn speech_lang_of_ui(ui: i64) -> i64 {
    if ui == 0 { return 0; }
    1
}

fn trim_width(text: &[u8], i: usize) -> usize {
    let n = text.len();
    let a = text[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if a == 194 && n - i >= 2 && text[i + 1] == 160 { return 2; }
    if 224 <= a && a <= 239 && n - i >= 3 {
        let c = decode_three(a, text[i + 1], text[i + 2]);
        if c == 5760 || (8192 <= c && c <= 8202) || c == 8232 || c == 8233 ||
              c == 8239 || c == 8287 || c == 12288 || c == 65279 { return 3; }
    }
    0
}

pub fn speech_lang_for_notice(last_reply: &str, ui: i64) -> i64 {
    let mut i = 0;
    let n = last_reply.len();
    while i < n {
        let width = trim_width(last_reply.as_bytes(), i);
        if width == 0 { return speech_lang_of_text(last_reply); }
        i = i + width;
    }
    speech_lang_of_ui(ui)
}

pub fn speech_lang_of_setting(has: bool, setting: &str, ui: i64) -> i64 {
    if has && setting == "ko" { return 0; }
    if has && setting == "en" { return 1; }
    speech_lang_of_ui(ui)
}

pub fn speech_text(lang: i64, item: i64) -> String {
    if lang == 0 && item == 0 { return "코드 생략.".to_owned(); }
    if lang == 0 && item == 1 { return "표 생략.".to_owned(); }
    if lang == 0 && item == 2 { return "링크".to_owned(); }
    if lang == 0 && item == 3 { return "이미지".to_owned(); }
    if lang == 0 && item == 4 { return "확인이 필요합니다. 화면에서 고르세요.".to_owned(); }
    if lang == 0 && item == 5 { return "요청이 끝나지 못했습니다. 화면에서 확인하세요.".to_owned(); }
    if lang == 0 { return "안녕하세요. 이렇게 읽어 드립니다.".to_owned(); }
    if lang == 1 && item == 0 { return "Code skipped.".to_owned(); }
    if lang == 1 && item == 1 { return "Table skipped.".to_owned(); }
    if lang == 1 && item == 2 { return "link".to_owned(); }
    if lang == 1 && item == 3 { return "image".to_owned(); }
    if lang == 1 && item == 4 { return "Your input is needed. Choose on screen.".to_owned(); }
    if lang == 1 && item == 5 { return "The request didn't finish. Check the screen.".to_owned(); }
    "Hi, this is how I will read.".to_owned()
}

fn hint_tail(mut out: String) -> String {
    out.push_str(".");
    out
}

pub fn speech_hint(lang: i64, terms: &str) -> String {
    if terms.len() as u64 > 1099511627776 - 23 { return String::new(); }
    let mut prefix_len = 20;
    if lang == 0 { prefix_len = 22; }
    let mut out = String::with_capacity(terms.len() + prefix_len + 1);
    if lang == 0 {
        out.push_str("이 대화의 용어: ");
    } else {
        out.push_str("Terms in this chat: ");
    }
    out.push_str(terms);
    hint_tail(out)
}

pub fn ko_voice_probe() -> String {
    "안녕".to_owned()
}
