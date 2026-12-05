pub fn reply_min() -> i64 { 400 }
pub fn reply_max() -> i64 { 40000 }
pub fn selection_min() -> i64 { 80 }
pub fn selection_max() -> i64 { 20000 }
pub fn quote_chars() -> i64 { 80 }

fn lower(b: i64) -> i64 {
    if b >= 65 && b <= 90 { return b + 32; }
    b
}

fn letter(b: i64) -> bool {
    let folded = lower(b);
    folded >= 97 && folded <= 122
}

fn pattern_text(pattern: i64) -> &'static str {
    if pattern == 0 { return "haiku"; }
    if pattern == 1 { return "luna"; }
    if pattern == 2 { return "mini"; }
    if pattern == 3 { return "flash-lite"; }
    if pattern == 4 { return "lite"; }
    if pattern == 5 { return "flash"; }
    if pattern == 6 { return "small"; }
    if pattern == 7 { return "terra"; }
    "fast"
}

fn equal_at(id: &str, needle: &str, start: usize) -> bool {
    let mut j = 0;
    while j < needle.len() {
        if lower(id.as_bytes()[start + j] as i64) != needle.as_bytes()[j] as i64 {
            return false;
        }
        j += 1;
    }
    true
}

fn scan(id: &str, needle: &str, word: bool) -> bool {
    let n = id.len();
    let m = needle.len();
    let mut i = 0;
    while i + m <= n {
        if equal_at(id, needle, i)
            && (!word || ((i == 0 || !letter(id.as_bytes()[i - 1] as i64))
                && (i + m == n || !letter(id.as_bytes()[i + m] as i64)))) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn matches_pattern(id: &str, pattern: i64) -> bool {
    let needle = pattern_text(pattern);
    scan(id, needle, pattern == 2)
}

fn eligible(id: &str, pattern: i64) -> bool {
    let fast = pattern_text(8);
    !scan(id, fast, false) && matches_pattern(id, pattern)
}

pub fn lightest_model(ids: &Vec<String>) -> i64 {
    let mut pattern = 0;
    while pattern < 8 {
        let mut i = 0;
        while i < ids.len() {
            if eligible(&ids[i], pattern) { return i as i64; }
            i += 1;
        }
        pattern += 1;
    }
    -1
}

fn scalar_units(code: i64) -> i64 {
    if code >= 65536 { return 2; }
    1
}

pub fn language_code(text: &str, letters: i64) -> i64 {
    if letters == 0 { return 0; }
    let mut units = 0;
    let mut kana = 0;
    let mut hangul = 0;
    let mut cjk = 0;
    for c in text.chars() {
        let code = c as i64;
        let width = scalar_units(code);
        if units + width > 4000 { break; }
        units += width;
        if code >= 12352 && code <= 12543 { kana += 1; }
        if code >= 44032 && code <= 55203 { hangul += 1; }
        if code >= 13312 && code <= 40959 { cjk += 1; }
    }
    language_vote(kana, hangul, cjk, letters)
}

fn language_vote(kana: i64, hangul: i64, cjk: i64, letters: i64) -> i64 {
    if kana * 20 >= letters { return 1; }
    if hangul * 5 >= letters { return 2; }
    if cjk * 10 >= letters * 3 { return 3; }
    0
}

fn language_rule(code: i64) -> &'static str {
    if code == 1 { return "- Write every bullet in Japanese."; }
    if code == 2 { return "- Write every bullet in Korean."; }
    if code == 3 { return "- Write every bullet in Chinese."; }
    "- Write the bullets in the same language as the text."
}

pub fn summary_prompt(text: &str, letters: i64) -> String {
    let rule = language_rule(language_code(text, letters));
    let intro = "Summarize the text between the <<<TEXT and TEXT>>> markers as 3 to 5 bullet points.\n";
    let instructions = "\n- Start every line with \"- \". Output only the list: no heading, no closing remark.\n- Every file name, path and code identifier that appears in the text (for example src/app.ts) must appear in the bullets, copied character for character.\n- Every number, unit and command that appears in the text must also appear in the bullets, copied character for character.\n- Never flip the meaning of a negation (for example \"did not\", \"no\", \"could not\").\n- Do not add anything that is not in the text.\n\n<<<TEXT\n";
    let ending = "\nTEXT>>>";
    let mut out = String::with_capacity(intro.len() + rule.len() + instructions.len() + text.len() + ending.len());
    out.push_str(intro);
    out.push_str(rule);
    out.push_str(instructions);
    out.push_str(text);
    out.push_str(ending);
    out
}

fn space(b: i64) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn trim(raw: &str) -> &str {
    let mut lo = 0;
    let mut hi = raw.len();
    while lo < hi && space(raw.as_bytes()[lo] as i64) { lo += 1; }
    while hi > lo && space(raw.as_bytes()[hi - 1] as i64) { hi -= 1; }
    &raw[lo..hi]
}

fn fence(text: &str, at: usize) -> bool {
    let b = text.as_bytes()[at];
    (b == 96 || b == 126) && text.as_bytes()[at + 1] == b && text.as_bytes()[at + 2] == b
}

fn unfence(text: &str) -> &str {
    let n = text.len();
    if n >= 7 && fence(text, 0) && fence(text, n - 3) {
        let mut nl = 3;
        while nl < n - 3 && text.as_bytes()[nl] != 10 { nl += 1; }
        if nl < n - 3 {
            let lo = nl + 1;
            let mut hi = n - 3;
            if hi > lo && text.as_bytes()[hi - 1] == 10 { hi -= 1; }
            return &text[lo..hi];
        }
    }
    text
}

pub fn clean_reply(raw: &str) -> String {
    String::from(trim(unfence(trim(raw))))
}

pub fn growing(status: i64) -> bool {
    status == 0 || status == 1 || status == 2
}

pub fn latest_finished(statuses: &[i64], has_body: &[bool]) -> i64 {
    if statuses.len() != has_body.len() { return -1; }
    let mut i = statuses.len();
    while i > 0 {
        i -= 1;
        if !growing(statuses[i]) && has_body[i] { return i as i64; }
    }
    -1
}

pub fn reply_body_code(found: bool, status: i64) -> i64 {
    if !found { return 1; }
    if growing(status) { return 2; }
    0
}

pub fn selection_code(units: i64) -> i64 {
    if units < selection_min() { return 1; }
    if units > selection_max() { return 2; }
    0
}

pub fn reply_code(units: i64) -> i64 {
    if units == 0 { return 3; }
    if units < reply_min() { return 1; }
    0
}

fn byte_units(b: i64) -> i64 {
    if b >= 128 && b < 192 { return 0; }
    if b >= 240 { return 2; }
    1
}

pub fn cut_units(text: &str, max_units: i64) -> String {
    let mut units = 0;
    let mut end = 0;
    while end < text.len() {
        let width = byte_units(text.as_bytes()[end] as i64);
        if units + width > max_units { break; }
        units += width;
        end += 1;
    }
    String::from(&text[..end])
}
