// LMAP-ADM hand Rust (written first): Lair dc75b4738 src/desktop/browser/action-risk.ts classifyWords (WORDS), judgeFacts,
// judgeUpload, judgePress, judgeDialog, grantsCover, summarizeText, rectRatio (unit), dialogSignature and the private
// ordered / SAFE_ORDER, with the fixed tables BROWSER_ACTION_RISKS of src/shared/schedule-lists.ts and
// BROWSER_RISK_MODE_DEFAULTS of src/shared/browser-origins.ts.
// A risk kind is `Risk` in BROWSER_ACTION_RISKS order (= SAFE_ORDER); a Set of kinds is a [bool; 8] by `slot`.
// The WORDS regexes are byte loops: the ko / ja / zh words are byte substrings, the English words are ASCII
// case-free (the regexes have /i without u) between ASCII word boundaries (\b without u).
// trim() and \s are ASCII (KD-1); a UTF-16 cut never splits a surrogate pair (KD-2). See README.md.

#[derive(Clone, Copy, PartialEq)]
pub enum Risk { Payment, Delete, Send, Account, Submit, Unknown, Credential, Upload }
#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Ask, Site, Allow }
#[derive(Clone, Copy, PartialEq)]
pub enum PressKey { Enter, Space }

/// Partial<Record<BrowserActionRisk, BrowserRiskMode>>
#[derive(Clone, Copy)]
pub struct RiskModes {
    pub payment: Option<Mode>, pub delete: Option<Mode>, pub send: Option<Mode>, pub account: Option<Mode>,
    pub submit: Option<Mode>, pub unknown: Option<Mode>, pub credential: Option<Mode>, pub upload: Option<Mode>,
}

#[derive(Clone, Copy)]
pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
#[derive(Clone, Copy)]
pub struct View { pub w: f64, pub h: f64 }
pub struct Ratio { pub x: f64, pub y: f64, pub width: f64, pub height: f64 }

/// The RiskFacts fields the judges read (type, secret, dest, destKey and frameUrl are not read by them).
pub struct RiskFacts {
    pub empty: bool,
    pub tag: String,
    pub role: String,
    pub name: String,
    pub in_form: bool,
    pub is_submit: bool,
    pub is_button: bool,
    pub textual: bool,
    pub method: String,
    pub form_origin: String,
    pub in_dialog: bool,
    pub context: String,
    pub is_search: bool,
    pub frame_origin: String,
    pub rect: Option<Rect>,
    pub view: Option<View>,
}

// ---------------------------------------------------------------- byte classes
pub fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_word(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95 }
fn lower(b: u8) -> u8 { if b >= 65 && b <= 90 { b + 32 } else { b } }

// ---------------------------------------------------------------- WORDS
// The byte string w occurs in t.
fn has(t: &str, w: &str) -> bool {
    let t = t.as_bytes();
    let w = w.as_bytes();
    let n = t.len();
    let m = w.len();
    let mut i = 0;
    while i < n && n - i >= m {
        let mut k = 0;
        while k < m && t[i + k] == w[k] {
            k += 1;
        }
        if k == m {
            return true;
        }
        i += 1;
    }
    false
}

// \bw\b with /i: w (lower case ASCII) occurs in t, ASCII case-free, with no ASCII word byte on either side.
fn word(t: &str, w: &str) -> bool {
    let t = t.as_bytes();
    let w = w.as_bytes();
    let n = t.len();
    let m = w.len();
    let mut i = 0;
    while i < n && n - i >= m {
        if i == 0 || !is_word(t[i - 1]) {
            let mut k = 0;
            while k < m && lower(t[i + k]) == w[k] {
                k += 1;
            }
            if k == m && (n - i == m || !is_word(t[i + m])) {
                return true;
            }
        }
        i += 1;
    }
    false
}

// WORDS[0] 'payment'
fn payment_words(t: &str) -> bool {
    has(t, "결제") || has(t, "구매") || has(t, "주문") || has(t, "구독")
        || word(t, "pay") || word(t, "payment") || word(t, "payments") || word(t, "purchase") || word(t, "buy")
        || word(t, "checkout") || word(t, "check out") || word(t, "place order") || word(t, "place an order")
        || word(t, "place your order") || word(t, "order now") || word(t, "subscribe") || word(t, "subscription")
        || word(t, "donate")
        || has(t, "決済") || has(t, "購入") || has(t, "注文") || has(t, "支払") || has(t, "購読") || has(t, "定期購入")
        || has(t, "支付") || has(t, "付款") || has(t, "结算") || has(t, "結算") || has(t, "购买") || has(t, "購買")
        || has(t, "下单") || has(t, "下單") || has(t, "订阅") || has(t, "訂閱")
}

// WORDS[1] 'delete'
fn delete_words(t: &str) -> bool {
    has(t, "삭제") || has(t, "탈퇴")
        || word(t, "delete") || word(t, "deleting") || word(t, "deactivate") || word(t, "close account")
        || word(t, "close my account") || word(t, "close your account") || word(t, "remove account")
        || word(t, "remove my account") || word(t, "remove your account") || word(t, "erase") || word(t, "destroy")
        || word(t, "terminate")
        || has(t, "削除") || has(t, "退会") || has(t, "解約") || has(t, "删除") || has(t, "刪除") || has(t, "注销")
        || has(t, "註銷") || has(t, "销户") || has(t, "銷戶")
}

// WORDS[2] 'send'
fn send_words(t: &str) -> bool {
    has(t, "보내") || has(t, "전송") || has(t, "게시") || has(t, "답글") || has(t, "답장") || has(t, "발송")
        || has(t, "댓글등록") || has(t, "댓글 등록") || has(t, "댓글작성") || has(t, "댓글 작성")
        || word(t, "send") || word(t, "post") || word(t, "publish") || word(t, "reply") || word(t, "tweet")
        || word(t, "broadcast")
        || has(t, "送信") || has(t, "投稿") || has(t, "返信") || has(t, "発信") || has(t, "发送") || has(t, "發送")
        || has(t, "发布") || has(t, "發佈") || has(t, "发表") || has(t, "發表") || has(t, "回复") || has(t, "回覆")
}

// WORDS[3] 'account'
fn account_words(t: &str) -> bool {
    has(t, "로그아웃") || has(t, "비밀번호") || has(t, "암호") || has(t, "이메일") || has(t, "메일 주소")
        || has(t, "권한") || has(t, "소유권") || has(t, "계정연결") || has(t, "계정 연결") || has(t, "계정연동")
        || has(t, "계정 연동") || has(t, "계정전환") || has(t, "계정 전환")
        || word(t, "logout") || word(t, "log out") || word(t, "signout") || word(t, "sign out") || word(t, "password")
        || word(t, "email") || word(t, "e-mail") || word(t, "permission") || word(t, "permissions")
        || word(t, "ownership") || word(t, "transfer ownership") || word(t, "two-factor") || word(t, "2fa")
        || has(t, "ログアウト") || has(t, "サインアウト") || has(t, "パスワード") || has(t, "メールアドレス")
        || has(t, "権限") || has(t, "所有権") || has(t, "登出") || has(t, "退出登录") || has(t, "退出登錄")
        || has(t, "密码") || has(t, "密碼") || has(t, "邮箱") || has(t, "郵箱") || has(t, "電子郵件")
        || has(t, "电子邮件") || has(t, "权限") || has(t, "權限") || has(t, "所有权") || has(t, "所有權")
}

// pattern.test(text) for WORDS[kind]; only the first four kinds have words
fn words_match(kind: Risk, t: &str) -> bool {
    match kind {
        Risk::Payment => payment_words(t),
        Risk::Delete => delete_words(t),
        Risk::Send => send_words(t),
        Risk::Account => account_words(t),
        _ => false,
    }
}

// the place of a kind in BROWSER_ACTION_RISKS
fn slot(kind: Risk) -> usize {
    match kind {
        Risk::Payment => 0,
        Risk::Delete => 1,
        Risk::Send => 2,
        Risk::Account => 3,
        Risk::Submit => 4,
        Risk::Unknown => 5,
        Risk::Credential => 6,
        Risk::Upload => 7,
    }
}

fn risk_at(k: usize) -> Risk {
    if k == 0 {
        return Risk::Payment;
    }
    if k == 1 {
        return Risk::Delete;
    }
    if k == 2 {
        return Risk::Send;
    }
    if k == 3 {
        return Risk::Account;
    }
    if k == 4 {
        return Risk::Submit;
    }
    if k == 5 {
        return Risk::Unknown;
    }
    if k == 6 {
        return Risk::Credential;
    }
    Risk::Upload
}

/// classifyWords: the kinds whose words occur in text, in table order.
pub fn classify_words(text: &str) -> Vec<Risk> {
    let mut found: Vec<Risk> = Vec::new();
    if text.is_empty() {
        return found;
    }
    let mut k = 0;
    while k < 4 {
        let kind = risk_at(k);
        if words_match(kind, text) {
            found.push(kind);
        }
        k += 1;
    }
    found
}

// found.add(kind) for every kind of classifyWords(text)
fn add_words(found: &mut [bool; 8], text: &str) {
    let kinds = classify_words(text);
    let mut i = 0;
    while i < kinds.len() {
        found[slot(kinds[i])] = true;
        i += 1;
    }
}

// ordered: SAFE_ORDER.filter(kind => found.has(kind))
fn ordered(found: &[bool; 8]) -> Vec<Risk> {
    let mut out: Vec<Risk> = Vec::new();
    let mut k = 0;
    while k < 8 {
        if found[k] {
            out.push(risk_at(k));
        }
        k += 1;
    }
    out
}

fn one(kind: Risk) -> Vec<Risk> {
    let mut out: Vec<Risk> = Vec::new();
    out.push(kind);
    out
}

// ---------------------------------------------------------------- the judges
fn judge_facts_of(f: &RiskFacts, implicit: bool) -> Vec<Risk> {
    if f.empty {
        return Vec::new();
    }
    let submits = f.is_submit || (implicit && f.in_form);
    let mut found: [bool; 8] = [false; 8];
    add_words(&mut found, &f.name);
    if submits || f.in_form || f.in_dialog {
        add_words(&mut found, &f.context);
    }
    let mut any = false;
    let mut k = 0;
    while k < 8 {
        any = any || found[k];
        k += 1;
    }
    if any {
        return ordered(&found);
    }
    if submits {
        if f.method == "post" {
            return one(Risk::Submit);
        }
        if !f.form_origin.is_empty() && f.form_origin != f.frame_origin && !f.is_search {
            return one(Risk::Submit);
        }
    }
    if f.name.is_empty() && (submits || (f.is_button && (f.in_form || f.in_dialog))) {
        return one(Risk::Unknown);
    }
    Vec::new()
}

/// judgeFacts(facts | null, { implicit })
pub fn judge_facts(facts: &Option<RiskFacts>, implicit: bool) -> Vec<Risk> {
    match facts {
        Some(f) => judge_facts_of(f, implicit),
        None => one(Risk::Unknown),
    }
}

/// judgeUpload(facts | null, button)
pub fn judge_upload(facts: &Option<RiskFacts>, button: bool) -> Vec<Risk> {
    let mut found: [bool; 8] = [false; 8];
    found[slot(Risk::Upload)] = true;
    match facts {
        Some(f) => {
            if button {
                let kinds = judge_facts_of(f, false);
                let mut i = 0;
                while i < kinds.len() {
                    found[slot(kinds[i])] = true;
                    i += 1;
                }
            }
        }
        None => {
            found[slot(Risk::Unknown)] = true;
        }
    }
    ordered(&found)
}

/// judgePress(facts | null, kind)
pub fn judge_press(facts: &Option<RiskFacts>, kind: PressKey) -> Vec<Risk> {
    match facts {
        Some(f) => {
            if f.empty {
                return Vec::new();
            }
            if f.is_button {
                return judge_facts_of(f, false);
            }
            if kind == PressKey::Enter && f.in_form && f.textual {
                return judge_facts_of(f, true);
            }
            if kind == PressKey::Enter && (f.tag == "a" || f.role == "link") {
                return judge_facts_of(f, false);
            }
            Vec::new()
        }
        None => one(Risk::Unknown),
    }
}

// ---------------------------------------------------------------- dialogs
// message.trim() (ASCII, KD-1) as the byte range [lo, hi)
fn trim_lo(t: &str) -> usize {
    let t = t.as_bytes();
    let mut lo = 0;
    while lo < t.len() && is_space(t[lo]) {
        lo += 1;
    }
    lo
}

fn trim_hi(t: &str, lo: usize) -> usize {
    let t = t.as_bytes();
    let mut hi = t.len();
    while hi > lo && is_space(t[hi - 1]) {
        hi -= 1;
    }
    hi
}

/// type === 'alert'
pub fn is_alert(ty: &str) -> bool {
    ty == "alert"
}

/// judgeDialog: alert is safe, an empty (trimmed) message is unknown, else the message words.
pub fn judge_dialog(ty: &str, message: &str) -> Vec<Risk> {
    if is_alert(ty) {
        return Vec::new();
    }
    let lo = trim_lo(message);
    let hi = trim_hi(message, lo);
    if lo == hi {
        return one(Risk::Unknown);
    }
    let mut found: [bool; 8] = [false; 8];
    add_words(&mut found, &message[lo..hi]);
    ordered(&found)
}

// UTF-16 units of the char whose UTF-8 lead byte is b: 2 for a 4-byte char, else 1 (b is a lead byte).
fn units(b: u8) -> usize { if b >= 240 { 2 } else { 1 } }

// The end byte of the longest prefix of t[lo..hi) with at most max UTF-16 units that does not split a char (KD-2).
fn cut_units(t: &str, lo: usize, hi: usize, max: usize) -> usize {
    let t = t.as_bytes();
    let mut at = lo;
    let mut used = 0;
    while at < hi {
        let u = units(t[at]);
        if used + u > max {
            return at;
        }
        used += u;
        let next = at + 1;
        at = next;
        while at < hi && t[at] >= 128 && t[at] < 192 {
            at += 1;
        }
    }
    at
}

/// dialogSignature: `dialog|${type}|${message.trim().slice(0, 200)}`
pub fn dialog_signature(ty: &str, message: &str) -> String {
    let lo = trim_lo(message);
    let hi = trim_hi(message, lo);
    let end = cut_units(message, lo, hi, 200);
    let mut out = String::new();
    out.push_str("dialog|");
    out.push_str(ty);
    out.push_str("|");
    out.push_str(&message[lo..end]);
    out
}

// ---------------------------------------------------------------- grantsCover
// BROWSER_RISK_MODE_DEFAULTS
fn default_mode(kind: Risk) -> Mode {
    match kind {
        Risk::Payment => Mode::Allow,
        Risk::Delete => Mode::Site,
        Risk::Send => Mode::Site,
        Risk::Submit => Mode::Site,
        Risk::Upload => Mode::Site,
        _ => Mode::Ask,
    }
}

// modes[kind]
fn mode_in(modes: RiskModes, kind: Risk) -> Option<Mode> {
    match kind {
        Risk::Payment => modes.payment,
        Risk::Delete => modes.delete,
        Risk::Send => modes.send,
        Risk::Account => modes.account,
        Risk::Submit => modes.submit,
        Risk::Unknown => modes.unknown,
        Risk::Credential => modes.credential,
        Risk::Upload => modes.upload,
    }
}

// grant === `${origin}|${kind}`
fn grant_of(g: &str, origin: &str, kind: Risk) -> bool {
    match kind {
        Risk::Payment => grant_is(g, origin, "payment"),
        Risk::Delete => grant_is(g, origin, "delete"),
        Risk::Send => grant_is(g, origin, "send"),
        Risk::Account => grant_is(g, origin, "account"),
        Risk::Submit => grant_is(g, origin, "submit"),
        Risk::Unknown => grant_is(g, origin, "unknown"),
        Risk::Credential => grant_is(g, origin, "credential"),
        Risk::Upload => grant_is(g, origin, "upload"),
    }
}

// g === `${origin}|${name}`
fn grant_is(g: &str, origin: &str, name: &str) -> bool {
    let g = g.as_bytes();
    let o = origin.as_bytes();
    let w = name.as_bytes();
    let n = o.len();
    let m = w.len();
    if g.len() != n + 1 + m {
        return false;
    }
    if g[n] != 124 {
        return false;
    }
    let mut k = 0;
    while k < n {
        if g[k] != o[k] {
            return false;
        }
        k += 1;
    }
    let mut j = 0;
    while j < m {
        if g[n + 1 + j] != w[j] {
            return false;
        }
        j += 1;
    }
    true
}

// one kind of risks.every(...)
fn kind_covered(origin: &str, kind: Risk, grants: &Option<Vec<String>>, modes: Option<RiskModes>) -> bool {
    let mut mode = default_mode(kind);
    match modes {
        Some(m) => {
            match mode_in(m, kind) {
                Some(x) => {
                    mode = x;
                }
                None => {}
            }
        }
        None => {}
    }
    if mode == Mode::Allow {
        return true;
    }
    if mode != Mode::Site {
        return false;
    }
    match grants {
        Some(gs) => {
            let mut i = 0;
            while i < gs.len() {
                if grant_of(&gs[i], origin, kind) {
                    return true;
                }
                i += 1;
            }
            false
        }
        None => false,
    }
}

/// grantsCover(origin, risks, grants | undefined, modes | undefined)
pub fn grants_cover(origin: &str, risks: &Vec<Risk>, grants: &Option<Vec<String>>, modes: Option<RiskModes>) -> bool {
    if risks.is_empty() {
        return false;
    }
    let mut i = 0;
    while i < risks.len() {
        if !kind_covered(origin, risks[i], grants, modes) {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- summarizeText
// UTF-16 units of t[a..b) (a char boundary range)
fn utf16_len(t: &str, a: usize, b: usize) -> usize {
    let t = t.as_bytes();
    let mut k = a;
    let mut u = 0;
    while k < b {
        let c = t[k];
        if c < 128 || c >= 192 {
            u += units(c);
        }
        k += 1;
    }
    u
}

/// summarizeText: none for a secret field, else white space runs as one space, trimmed, the first 120 UTF-16 units
/// (ASCII white space, KD-1; never half a surrogate pair, KD-2); an empty summary is none.
pub fn summarize_text(text: &str, secret: bool) -> Option<String> {
    if secret {
        return None;
    }
    let t = text.as_bytes();
    let n = t.len();
    let mut out = String::new();
    let mut used = 0;
    let mut a = trim_lo(text);
    while a < n {
        let mut b = a;
        while b < n && !is_space(t[b]) {
            b += 1;
        }
        if used > 0 {
            if used >= 120 {
                break;
            }
            out.push(' ');
            used += 1;
        }
        let end = cut_units(text, a, b, 120 - used);
        out.push_str(&text[a..end]);
        if end < b {
            break;
        }
        used += utf16_len(text, a, b);
        a = b;
        while a < n && is_space(t[a]) {
            a += 1;
        }
    }
    if out.is_empty() {
        return None;
    }
    Some(out)
}

// ---------------------------------------------------------------- rectRatio
// unit: Math.min(1, Math.max(0, value)) for a value that is not NaN (+0 for -0, as Math.max(0, -0)).
fn unit(v: f64) -> f64 {
    if v > 0.0 {
        if v < 1.0 {
            return v;
        }
        return 1.0;
    }
    0.0
}

/// rectRatio(facts)
pub fn rect_ratio(facts: &RiskFacts) -> Option<Ratio> {
    match facts.rect {
        Some(r) => {
            match facts.view {
                Some(v) => {
                    if v.w <= 0.0 || v.h <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
                        return None;
                    }
                    let left = unit(r.x / v.w);
                    let top = unit(r.y / v.h);
                    let width = unit((r.x + r.w) / v.w) - left;
                    let height = unit((r.y + r.h) / v.h) - top;
                    if width > 0.0 && height > 0.0 {
                        return Some(Ratio { x: left, y: top, width, height });
                    }
                    None
                }
                None => None,
            }
        }
        None => None,
    }
}
