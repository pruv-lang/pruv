// LMAP-AK hand Rust (written first): Lair 657ef63e src/desktop/browser/action-risk.ts classifyWords (WORDS), judgeFacts,
// judgeUpload, judgePress, judgeDialog, grantsCover, summarizeText, rectRatio (unit), dialogSignature and the private
// ordered / SAFE_ORDER, with the fixed tables BROWSER_ACTION_RISKS, BROWSER_ALWAYS_ASK_RISKS and
// BROWSER_RISK_MODE_DEFAULTS of src/shared/browser-origins.ts and src/shared/schedule-lists.ts.
// A risk kind is an i64 code in BROWSER_ACTION_RISKS order (= SAFE_ORDER): payment 0, delete 1, send 2, account 3,
// submit 4, unknown 5, credential 6, upload 7. A Set of kinds is a [bool; 8] by code. A mode is ask 0, site 1, allow 2.
// The WORDS regexes are byte loops: the ko / ja / zh words are byte substrings, the English words are ASCII
// case-free (the regexes have /i without u) between ASCII word boundaries (\b without u).
// trim() and \s are ASCII (KD-1); a UTF-16 cut never splits a surrogate pair (KD-2). See README.md.

pub const PAYMENT: i64 = 0;
pub const SUBMIT: i64 = 4;
pub const UNKNOWN: i64 = 5;
pub const UPLOAD: i64 = 7;
pub const KINDS: i64 = 8;
pub const ASK: i64 = 0;
pub const SITE: i64 = 1;
pub const ALLOW: i64 = 2;

// ---------------------------------------------------------------- byte classes
pub fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_word(b: u8) -> bool { (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95 }
fn lower(b: u8) -> u8 { if b >= 65 && b <= 90 { b + 32 } else { b } }

// ---------------------------------------------------------------- WORDS
// The byte string w occurs in t.
fn has(t: &str, w: &str) -> bool {
    let t = t.as_bytes();
    let w = w.as_bytes();
    let n = t.len() as i64;
    let m = w.len() as i64;
    let mut i: i64 = 0;
    while i + m <= n {
        let mut k: i64 = 0;
        while k < m && t[(i + k) as usize] == w[k as usize] {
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
    let n = t.len() as i64;
    let m = w.len() as i64;
    let mut i: i64 = 0;
    while i + m <= n {
        if i == 0 || !is_word(t[(i - 1) as usize]) {
            let mut k: i64 = 0;
            while k < m && lower(t[(i + k) as usize]) == w[k as usize] {
                k += 1;
            }
            if k == m && (i + m == n || !is_word(t[(i + m) as usize])) {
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

// pattern.test(text) for WORDS[kind]
fn words_match(kind: i64, t: &str) -> bool {
    if kind == 0 {
        payment_words(t)
    } else if kind == 1 {
        delete_words(t)
    } else if kind == 2 {
        send_words(t)
    } else {
        account_words(t)
    }
}

/// classifyWords: the kinds whose words occur in text, in table order.
pub fn classify_words(text: &str) -> Vec<i64> {
    let mut found: Vec<i64> = Vec::new();
    if text.is_empty() {
        return found;
    }
    let mut kind: i64 = 0;
    while kind < 4 {
        if words_match(kind, text) {
            found.push(kind);
        }
        kind += 1;
    }
    found
}

// found.add(kind) for every kind of classifyWords(text)
fn add_words(found: &mut [bool; 8], text: &str) -> i64 {
    let kinds = classify_words(text);
    let mut i: i64 = 0;
    while i < kinds.len() as i64 {
        found[kinds[i as usize] as usize] = true;
        i += 1;
    }
    kinds.len() as i64
}

// ordered: SAFE_ORDER.filter(kind => found.has(kind)); SAFE_ORDER is the code order.
fn ordered(found: &[bool; 8]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut kind: i64 = 0;
    while kind < KINDS {
        if found[kind as usize] {
            out.push(kind);
        }
        kind += 1;
    }
    out
}

fn one(kind: i64) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    out.push(kind);
    out
}

// ---------------------------------------------------------------- RiskFacts
/// The RiskFacts fields the judges read (type, secret, dest, destKey and frameUrl are not read by them).
pub struct Facts<'a> {
    pub empty: bool,
    pub tag: &'a str,
    pub role: &'a str,
    pub name: &'a str,
    pub in_form: bool,
    pub is_submit: bool,
    pub is_button: bool,
    pub textual: bool,
    pub method: &'a str,
    pub form_origin: &'a str,
    pub in_dialog: bool,
    pub context: &'a str,
    pub is_search: bool,
    pub frame_origin: &'a str,
}

fn judge_facts_of(f: &Facts, implicit: bool) -> Vec<i64> {
    if f.empty {
        return Vec::new();
    }
    let submits = f.is_submit || (implicit && f.in_form);
    let mut found: [bool; 8] = [false; 8];
    let _named = add_words(&mut found, f.name);
    if submits || f.in_form || f.in_dialog {
        let _near = add_words(&mut found, f.context);
    }
    let mut any = false;
    let mut kind: i64 = 0;
    while kind < KINDS {
        any = any || found[kind as usize];
        kind += 1;
    }
    if any {
        return ordered(&found);
    }
    if submits {
        if f.method == "post" {
            return one(SUBMIT);
        }
        if !f.form_origin.is_empty() && f.form_origin != f.frame_origin && !f.is_search {
            return one(SUBMIT);
        }
    }
    if f.name.is_empty() && (submits || (f.is_button && (f.in_form || f.in_dialog))) {
        return one(UNKNOWN);
    }
    Vec::new()
}

/// judgeFacts(has ? facts : null, { implicit })
#[allow(clippy::too_many_arguments)]
pub fn judge_facts(has: bool, empty: bool, tag: &str, role: &str, name: &str, in_form: bool, is_submit: bool,
                   is_button: bool, textual: bool, method: &str, form_origin: &str, in_dialog: bool, context: &str,
                   is_search: bool, frame_origin: &str, implicit: bool) -> Vec<i64> {
    if !has {
        return one(UNKNOWN);
    }
    let f = Facts { empty, tag, role, name, in_form, is_submit, is_button, textual, method, form_origin, in_dialog,
                    context, is_search, frame_origin };
    judge_facts_of(&f, implicit)
}

/// judgeUpload(has ? facts : null, button)
#[allow(clippy::too_many_arguments)]
pub fn judge_upload(has: bool, empty: bool, tag: &str, role: &str, name: &str, in_form: bool, is_submit: bool,
                    is_button: bool, textual: bool, method: &str, form_origin: &str, in_dialog: bool, context: &str,
                    is_search: bool, frame_origin: &str, button: bool) -> Vec<i64> {
    let mut found: [bool; 8] = [false; 8];
    found[UPLOAD as usize] = true;
    if !has {
        found[UNKNOWN as usize] = true;
    } else if button {
        let f = Facts { empty, tag, role, name, in_form, is_submit, is_button, textual, method, form_origin, in_dialog,
                        context, is_search, frame_origin };
        let kinds = judge_facts_of(&f, false);
        let mut i: i64 = 0;
        while i < kinds.len() as i64 {
            found[kinds[i as usize] as usize] = true;
            i += 1;
        }
    }
    ordered(&found)
}

/// judgePress(has ? facts : null, kind): kind 0 is 'enter', 1 is 'space'.
#[allow(clippy::too_many_arguments)]
pub fn judge_press(has: bool, empty: bool, tag: &str, role: &str, name: &str, in_form: bool, is_submit: bool,
                   is_button: bool, textual: bool, method: &str, form_origin: &str, in_dialog: bool, context: &str,
                   is_search: bool, frame_origin: &str, kind: i64) -> Vec<i64> {
    if !has {
        return one(UNKNOWN);
    }
    if empty {
        return Vec::new();
    }
    let f = Facts { empty, tag, role, name, in_form, is_submit, is_button, textual, method, form_origin, in_dialog,
                    context, is_search, frame_origin };
    if is_button {
        return judge_facts_of(&f, false);
    }
    if kind == 0 && in_form && textual {
        return judge_facts_of(&f, true);
    }
    if kind == 0 && (tag == "a" || role == "link") {
        return judge_facts_of(&f, false);
    }
    Vec::new()
}

// ---------------------------------------------------------------- dialogs
// message.trim() (ASCII, KD-1) as the byte range [lo, hi)
fn trim_lo(t: &[u8]) -> i64 {
    let mut lo: i64 = 0;
    while lo < t.len() as i64 && is_space(t[lo as usize]) {
        lo += 1;
    }
    lo
}

fn trim_hi(t: &[u8], lo: i64) -> i64 {
    let mut hi: i64 = t.len() as i64;
    while hi > lo && is_space(t[(hi - 1) as usize]) {
        hi -= 1;
    }
    hi
}

/// type === 'alert'
pub fn is_alert(ty: &str) -> bool {
    ty == "alert"
}

// judgeDialog: alert is safe, an empty (trimmed) message is unknown, else the message words.
pub fn judge_dialog(ty: &str, message: &str) -> Vec<i64> {
    if is_alert(ty) {
        return Vec::new();
    }
    let b = message.as_bytes();
    let lo = trim_lo(b);
    let hi = trim_hi(b, lo);
    if lo == hi {
        return one(UNKNOWN);
    }
    let mut found: [bool; 8] = [false; 8];
    let _said = add_words(&mut found, &message[lo as usize..hi as usize]);
    ordered(&found)
}

// UTF-16 units of the char whose UTF-8 lead byte is b: 2 for a 4-byte char, else 1 (b is a lead byte).
fn units(b: u8) -> i64 { if b >= 240 { 2 } else { 1 } }

// The end byte of the longest prefix of t[lo..hi) with at most max UTF-16 units that does not split a char (KD-2).
fn cut_units(t: &[u8], lo: i64, hi: i64, max: i64) -> i64 {
    let mut at: i64 = lo;
    let mut used: i64 = 0;
    while at < hi {
        let u = units(t[at as usize]);
        if used + u > max {
            return at;
        }
        used += u;
        let next = at + 1;
        at = next;
        while at < hi && t[at as usize] >= 128 && t[at as usize] < 192 {
            at += 1;
        }
    }
    at
}

/// dialogSignature: `dialog|${type}|${message.trim().slice(0, 200)}`
pub fn dialog_signature(ty: &str, message: &str) -> String {
    let b = message.as_bytes();
    let lo = trim_lo(b);
    let hi = trim_hi(b, lo);
    let end = cut_units(b, lo, hi, 200);
    let mut out = String::new();
    out.push_str("dialog|");
    out.push_str(ty);
    out.push_str("|");
    out.push_str(&message[lo as usize..end as usize]);
    out
}

// ---------------------------------------------------------------- grantsCover
fn default_mode(kind: i64) -> i64 {
    if kind == 1 || kind == 2 || kind == 4 || kind == 7 { SITE } else { ASK }
}

// grant === `${origin}|${BROWSER_ACTION_RISKS[kind]}`
fn grant_of(g: &str, origin: &str, kind: i64) -> bool {
    if kind == 0 {
        grant_is(g, origin, "payment")
    } else if kind == 1 {
        grant_is(g, origin, "delete")
    } else if kind == 2 {
        grant_is(g, origin, "send")
    } else if kind == 3 {
        grant_is(g, origin, "account")
    } else if kind == 4 {
        grant_is(g, origin, "submit")
    } else if kind == 5 {
        grant_is(g, origin, "unknown")
    } else if kind == 6 {
        grant_is(g, origin, "credential")
    } else {
        grant_is(g, origin, "upload")
    }
}

// g === `${origin}|${name}`
fn grant_is(g: &str, origin: &str, name: &str) -> bool {
    let g = g.as_bytes();
    let o = origin.as_bytes();
    let w = name.as_bytes();
    let n = o.len() as i64;
    if g.len() as i64 != n + 1 + w.len() as i64 || g[n as usize] != 124 {
        return false;
    }
    let mut k: i64 = 0;
    while k < n {
        if g[k as usize] != o[k as usize] {
            return false;
        }
        k += 1;
    }
    let mut j: i64 = 0;
    while j < w.len() as i64 {
        if g[(n + 1 + j) as usize] != w[j as usize] {
            return false;
        }
        j += 1;
    }
    true
}

// one kind of risks.every(...)
fn kind_covered(origin: &str, kind: i64, has_grants: bool, grants: &Vec<String>, modes: &Vec<i64>) -> bool {
    if kind == PAYMENT {
        return false;
    }
    let mut mode = modes[kind as usize];
    if mode < 0 {
        mode = default_mode(kind);
    }
    if mode == ALLOW {
        return true;
    }
    if mode != SITE || !has_grants {
        return false;
    }
    let mut i: i64 = 0;
    while i < grants.len() as i64 {
        if grant_of(&grants[i as usize], origin, kind) {
            return true;
        }
        i += 1;
    }
    false
}

/// grantsCover(origin, risks, has_grants ? grants : undefined, modes): modes[kind] is -1 when the kind has no mode.
pub fn grants_cover(origin: &str, risks: &Vec<i64>, has_grants: bool, grants: &Vec<String>, modes: &Vec<i64>) -> bool {
    if risks.is_empty() {
        return false;
    }
    let mut i: i64 = 0;
    while i < risks.len() as i64 {
        if !kind_covered(origin, risks[i as usize], has_grants, grants, modes) {
            return false;
        }
        i += 1;
    }
    true
}

// UTF-16 units of t[a..b) (a char boundary range)
fn utf16_len(t: &[u8], a: i64, b: i64) -> i64 {
    let mut k: i64 = a;
    let mut u: i64 = 0;
    while k < b {
        let c = t[k as usize];
        if c < 128 || c >= 192 {
            u += units(c);
        }
        k += 1;
    }
    u
}

// ---------------------------------------------------------------- summarizeText
/// summarizeText: none for a secret field, else white space runs as one space, trimmed, the first 120 UTF-16 units
/// (ASCII white space, KD-1; never half a surrogate pair, KD-2); an empty summary is none.
pub fn summarize_text(text: &str, secret: bool) -> Option<String> {
    if secret {
        return None;
    }
    let t = text.as_bytes();
    let n = t.len() as i64;
    let mut out = String::new();
    let mut used: i64 = 0;
    let mut a: i64 = trim_lo(t);
    while a < n {
        let mut b: i64 = a;
        while b < n && !is_space(t[b as usize]) {
            b += 1;
        }
        if used > 0 {
            if used + 1 > 120 {
                break;
            }
            out.push(' ');
            used += 1;
        }
        let end = cut_units(t, a, b, 120 - used);
        out.push_str(&text[a as usize..end as usize]);
        if end < b {
            break;
        }
        used += utf16_len(t, a, b);
        a = b;
        while a < n && is_space(t[a as usize]) {
            a += 1;
        }
    }
    if out.is_empty() {
        return None;
    }
    Some(out)
}


// ---------------------------------------------------------------- rectRatio
pub struct Ratio { pub x: f64, pub y: f64, pub width: f64, pub height: f64 }

// unit: Math.min(1, Math.max(0, value)) for a value that is not NaN (+0 for -0, as Math.max(0, -0)).
fn unit(v: f64) -> f64 {
    if v > 0.0 {
        if v < 1.0 { v } else { 1.0 }
    } else {
        0.0
    }
}

#[allow(clippy::too_many_arguments)]
fn rect_ratio(has_rect: bool, rx: f64, ry: f64, rw: f64, rh: f64, has_view: bool, vw: f64, vh: f64) -> Option<Ratio> {
    if !has_rect || !has_view || vw <= 0.0 || vh <= 0.0 || rw <= 0.0 || rh <= 0.0 {
        return None;
    }
    let left = unit(rx / vw);
    let top = unit(ry / vh);
    let width = unit((rx + rw) / vw) - left;
    let height = unit((ry + rh) / vh) - top;
    if width > 0.0 && height > 0.0 {
        return Some(Ratio { x: left, y: top, width, height });
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn rect_ratio_flag(has_rect: bool, rx: f64, ry: f64, rw: f64, rh: f64, has_view: bool, vw: f64, vh: f64) -> bool {
    rect_ratio(has_rect, rx, ry, rw, rh, has_view, vw, vh).is_some()
}

#[allow(clippy::too_many_arguments)]
pub fn rect_ratio_x(has_rect: bool, rx: f64, ry: f64, rw: f64, rh: f64, has_view: bool, vw: f64, vh: f64) -> f64 {
    match rect_ratio(has_rect, rx, ry, rw, rh, has_view, vw, vh) { Some(r) => r.x, None => 0.0 }
}

#[allow(clippy::too_many_arguments)]
pub fn rect_ratio_y(has_rect: bool, rx: f64, ry: f64, rw: f64, rh: f64, has_view: bool, vw: f64, vh: f64) -> f64 {
    match rect_ratio(has_rect, rx, ry, rw, rh, has_view, vw, vh) { Some(r) => r.y, None => 0.0 }
}

#[allow(clippy::too_many_arguments)]
pub fn rect_ratio_width(has_rect: bool, rx: f64, ry: f64, rw: f64, rh: f64, has_view: bool, vw: f64, vh: f64) -> f64 {
    match rect_ratio(has_rect, rx, ry, rw, rh, has_view, vw, vh) { Some(r) => r.width, None => 0.0 }
}

#[allow(clippy::too_many_arguments)]
pub fn rect_ratio_height(has_rect: bool, rx: f64, ry: f64, rw: f64, rh: f64, has_view: bool, vw: f64, vh: f64) -> f64 {
    match rect_ratio(has_rect, rx, ry, rw, rh, has_view, vw, vh) { Some(r) => r.height, None => 0.0 }
}
