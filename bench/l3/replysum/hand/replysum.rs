#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pattern { Haiku, Luna, Mini, FlashLite, Lite, Flash, Small, Terra }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status { Running, WaitingApproval, Stopping, Finished }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language { Same, Japanese, Korean, Chinese }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Body { Ok, NoReply, Growing }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Selection { Ok, TooShort, TooLong }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reply { Ok, TooShort, NoReply }
#[derive(Clone, Copy, Debug)]
pub struct Turn { pub status: Status, pub has_body: bool }

/// Priority order of the light model names.
const LIGHT_PATTERNS: [Pattern; 8] = [
    Pattern::Haiku, Pattern::Luna, Pattern::Mini, Pattern::FlashLite,
    Pattern::Lite, Pattern::Flash, Pattern::Small, Pattern::Terra,
];

pub fn reply_min() -> usize { 400 }
pub fn reply_max() -> usize { 40000 }
pub fn selection_min() -> usize { 80 }
pub fn selection_max() -> usize { 20000 }
pub fn quote_chars() -> usize { 80 }

fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { return b + 32; }
    b
}

fn letter(b: u8) -> bool {
    let folded = lower(b);
    folded >= 97 && folded <= 122
}

fn pattern_text(p: Pattern) -> &'static str {
    match p {
        Pattern::Haiku => "haiku",
        Pattern::Luna => "luna",
        Pattern::Mini => "mini",
        Pattern::FlashLite => "flash-lite",
        Pattern::Lite => "lite",
        Pattern::Flash => "flash",
        Pattern::Small => "small",
        Pattern::Terra => "terra",
    }
}

fn equal_at(id: &str, needle: &str, start: usize) -> bool {
    let mut j = 0;
    while j < needle.len() {
        if lower(id.as_bytes()[start + j]) != needle.as_bytes()[j] {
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
            && (!word || ((i == 0 || !letter(id.as_bytes()[i - 1]))
                && (i + m == n || !letter(id.as_bytes()[i + m])))) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn matches_pattern(id: &str, p: Pattern) -> bool {
    let needle = pattern_text(p);
    scan(id, needle, p == Pattern::Mini)
}

fn eligible(id: &str, p: Pattern) -> bool {
    let fast = "fast";
    !scan(id, fast, false) && matches_pattern(id, p)
}

pub fn lightest_model(ids: &[String]) -> Option<usize> {
    for &p in LIGHT_PATTERNS.iter() {
        let mut i = 0;
        while i < ids.len() {
            if eligible(&ids[i], p) { return Some(i); }
            i += 1;
        }
    }
    None
}

fn scalar_units(code: u32) -> usize {
    if code >= 65536 { return 2; }
    1
}

pub fn language_code(text: &str, letters: usize) -> Language {
    if letters == 0 { return Language::Same; }
    let mut units = 0;
    let mut kana = 0;
    let mut hangul = 0;
    let mut cjk = 0;
    for c in text.chars() {
        let code = u32::from(c);
        let width = scalar_units(code);
        if units + width > 4000 { break; }
        units += width;
        if code >= 12352 && code <= 12543 { kana += 1; }
        if code >= 44032 && code <= 55203 { hangul += 1; }
        if code >= 13312 && code <= 40959 { cjk += 1; }
    }
    language_vote(kana, hangul, cjk, letters)
}

fn language_vote(kana: usize, hangul: usize, cjk: usize, letters: usize) -> Language {
    if kana * 20 >= letters { return Language::Japanese; }
    if hangul * 5 >= letters { return Language::Korean; }
    if cjk * 10 >= letters * 3 { return Language::Chinese; }
    Language::Same
}

fn language_rule(l: Language) -> &'static str {
    match l {
        Language::Japanese => "- Write every bullet in Japanese.",
        Language::Korean => "- Write every bullet in Korean.",
        Language::Chinese => "- Write every bullet in Chinese.",
        Language::Same => "- Write the bullets in the same language as the text.",
    }
}

pub fn summary_prompt(text: &str, letters: usize) -> String {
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

fn space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}

fn trim(raw: &str) -> &str {
    let mut lo = 0;
    let mut hi = raw.len();
    while lo < hi && space(raw.as_bytes()[lo]) { lo += 1; }
    while hi > lo && space(raw.as_bytes()[hi - 1]) { hi -= 1; }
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

pub fn growing(status: Status) -> bool {
    matches!(status, Status::Running | Status::WaitingApproval | Status::Stopping)
}

pub fn latest_finished(turns: &[Turn]) -> Option<usize> {
    let mut i = turns.len();
    while i > 0 {
        i -= 1;
        let turn = turns[i];
        if !growing(turn.status) && turn.has_body { return Some(i); }
    }
    None
}

pub fn reply_body(found: Option<Status>) -> Body {
    match found {
        None => Body::NoReply,
        Some(status) => {
            if growing(status) { return Body::Growing; }
            Body::Ok
        }
    }
}

pub fn selection_check(units: usize) -> Selection {
    if units < selection_min() { return Selection::TooShort; }
    if units > selection_max() { return Selection::TooLong; }
    Selection::Ok
}

pub fn reply_check(units: usize) -> Reply {
    if units == 0 { return Reply::NoReply; }
    if units < reply_min() { return Reply::TooShort; }
    Reply::Ok
}

fn byte_units(b: u8) -> usize {
    if b >= 128 && b < 192 { return 0; }
    if b >= 240 { return 2; }
    1
}

pub fn cut_units(text: &str, max_units: usize) -> String {
    let mut units = 0;
    let mut end = 0;
    while end < text.len() {
        let width = byte_units(text.as_bytes()[end]);
        if units + width > max_units { break; }
        units += width;
        end += 1;
    }
    String::from(&text[..end])
}
