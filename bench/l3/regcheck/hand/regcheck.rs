// LMAP-TQ hand Rust: registry.ts record checks (the `Invalid` throws become one error enum), written as a Rust programmer would
// (std only, references and slices, bytes as u8, positions as usize). Same types and fns in the same order as root.pruv.

use std::collections::HashSet;

mod isotime {
    const ISO_MIN_MS: i64 = -62_167_219_200_000;
    const ISO_MAX_MS: i64 = 253_402_300_799_999;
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

    fn push2(out: &mut Vec<u8>, v: i64) {
        out.push(b'0' + (v / 10) as u8);
        out.push(b'0' + (v % 10) as u8);
    }

    pub fn iso_text(ms: i64) -> String {
        assert!((ISO_MIN_MS..=ISO_MAX_MS).contains(&ms));
        let days = ms.div_euclid(DAY_MS);
        let t = ms.rem_euclid(DAY_MS);
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
        let mut out = Vec::with_capacity(24);
        push2(&mut out, y / 100);
        push2(&mut out, y % 100);
        out.push(b'-');
        push2(&mut out, m);
        out.push(b'-');
        push2(&mut out, d);
        out.push(b'T');
        push2(&mut out, t / 3_600_000);
        out.push(b':');
        push2(&mut out, t / 60_000 % 60);
        out.push(b':');
        push2(&mut out, t / 1000 % 60);
        out.push(b'.');
        out.push(b'0' + (t % 1000 / 100) as u8);
        push2(&mut out, t % 100);
        out.push(b'Z');
        String::from_utf8(out).unwrap()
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

    pub fn iso_parse(text: &str) -> Option<i64> {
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
}

pub const JS_TIME_MAX: i64 = 8_640_000_000_000_000;

// Date.parse of the ISO_TIME texts: iso_parse covers lengths 10 / 20 / 24 / 25 / 29, the `.d` / `.dd` forms (22 / 23)
// are padded to three digits and parsed as the 24 byte form (the same wrapper as bench/l3/regview)
fn parse_ms(text: &str) -> Option<i64> {
    let n = text.len();
    if (n == 22 || n == 23) && text.is_char_boundary(20) && text.is_char_boundary(n - 1) {
        let mut wide = String::with_capacity(24);
        wide.push_str(&text[..20]);
        wide.push_str(&text[20..n - 1]);
        wide.push_str(if n == 22 { "00" } else { "0" });
        wide.push_str(&text[n - 1..]);
        return isotime::iso_parse(&wide);
    }
    isotime::iso_parse(text)
}

// a JSON value seen from the host: `Num` is a safe integer, `NumOther` any other finite number, `TextList` an array of strings
#[derive(Clone, Debug, PartialEq)]
pub enum JVal { Absent, Null, Text(String), Num(i64), NumOther, BoolT, BoolF, Obj, TextList, Other }

// one variant per `throw new Invalid(..)` site of registry.ts; the host maps it to the Korean text
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bad {
    WcObj, WcMode, WcExpires, PersonIdBad, PersonPerm,
    SignInObj, SignInIssuer, SignInSubject, SignInEmpty, SignInUnknownKey,
    IdentityObj, IdentityIssuer, IdentitySubject, IdentityEmpty, IdentityUnknownKey, IdentityEmail, IdentityBoundAt,
    DevObj, DevIdText, DevIdUuid, DevNameText, DevNameEmpty, DevKind, DevKeyText, DevKeyHex, DevPermission, DevTunnel, DevVia,
    DevIdentity, DevSignInTie, DevOs, DevAppVersion, DevRegisteredAt, DevRevokedAt,
    PersonObj, PersonUnknownKey, PersonIdInvalid, PersonNameText, PersonEmpty, PersonGeneration, PersonAccessList, PersonAccessRow,
    PersonProjectText, PersonGrantedAt, PersonDupProject, PersonCreatedAt, PersonRemovedAt,
    AuditObj, AuditKeys, AuditId, AuditKind, AuditActor, AuditTarget, AuditDetail, AuditAt,
    InviteObj, InviteUnknownKey, InviteIdInvalid, InviteHashText, InviteNameText, InviteProjectText, InviteRole,
    InviteProjectRole, InvitePersonInvalid, InviteNameEmpty, InviteNoPerson, InviteCreatedAt, InviteExpiresAt, InviteUsedAt,
    InviteUsedByInvalid, InviteRevokedAt,
    ReissueObj, ReissueRequest, ReissueHash, ReissueDevice, ReissueKind, ReissueExpires,
    SpentBad, SpentUntil,
    RegVersion, RegReissueMissing, DevicesMissing, DevDup, OutboxBad, OutboxDup, RegV2Fields, RegV3Lists, RegPolicy,
    RegV3Four, RegDupPerson, RegDupInvite, RegOrphan, RegDupIdentity,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutboxState { Absent, NotList, List }

// ---- scalar checks (registry.ts:246-260) ----

// `/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,3})?Z$/` and a finite `Date.parse`
pub fn iso_time_ok(text: &str) -> bool {
    let b = text.as_bytes();
    let n = b.len();
    if !matches!(n, 20 | 22 | 23 | 24) { return false; }
    for (i, &c) in b.iter().enumerate() {
        let ok = match i {
            4 | 7 => c == b'-',
            10 => c == b'T',
            13 | 16 => c == b':',
            19 if n > 20 => c == b'.',
            _ if i == n - 1 => c == b'Z',
            _ => c.is_ascii_digit(),
        };
        if !ok { return false; }
    }
    parse_ms(text).is_some()
}

// `/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i`
fn hex_digit(c: u8) -> bool { c.is_ascii_hexdigit() }

pub fn uuid_ok(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() != 36 { return false; }
    b.iter().enumerate().all(|(i, &c)| if matches!(i, 8 | 13 | 18 | 23) { c == b'-' } else { hex_digit(c) })
}

// `/^[0-9a-f]{64}$/` (lower case only)
pub fn hex64_ok(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 64 && b.iter().all(|&c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

// UTF-16 length of a UTF-8 text, as `String.prototype.length` counts it
fn units(text: &str) -> usize {
    text.chars().map(|c| if (c as u32) >= 65536 { 2 } else { 1 }).sum()
}

// `typeof value === 'string' && value.length <= max`
pub fn text_ok(text: &str, max: usize) -> bool { units(text) <= max }

// the white space `String.prototype.trim` strips (WhiteSpace and LineTerminator of ECMAScript)
fn js_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

// `.trim()` is not empty
fn has_content(text: &str) -> bool { text.chars().any(|c| !js_space(c)) }

// ---- JVal helpers: each is one `typeof` / `text()` / `time()` test of registry.ts ----

fn is_text(v: &JVal, max: usize) -> bool { matches!(v, JVal::Text(t) if text_ok(t, max)) }
fn is_str(v: &JVal, s: &str) -> bool { matches!(v, JVal::Text(t) if t == s) }
fn is_uuid(v: &JVal) -> bool { matches!(v, JVal::Text(t) if uuid_ok(t)) }
fn is_hex64(v: &JVal) -> bool { matches!(v, JVal::Text(t) if hex64_ok(t)) }
fn is_time(v: &JVal) -> bool { matches!(v, JVal::Text(t) if iso_time_ok(t)) }
fn is_null_time(v: &JVal) -> bool { matches!(v, JVal::Null) || is_time(v) }
fn is_null_id(v: &JVal) -> bool { matches!(v, JVal::Null) || is_uuid(v) }
fn is_role(v: &JVal) -> bool { is_str(v, "editor") || is_str(v, "viewer") }
fn is_empty_text(v: &JVal) -> bool { matches!(v, JVal::Text(t) if t.is_empty()) }
fn is_blank(v: &JVal) -> bool { matches!(v, JVal::Text(t) if !has_content(t)) }
fn present(v: &JVal) -> bool { !matches!(v, JVal::Absent) }

// ---- device (registry.ts:262-326) ----

pub struct DevIn {
    pub is_obj: bool, pub id: JVal, pub name: JVal, pub kind: JVal, pub os: JVal, pub app_version: JVal, pub key_hash: JVal,
    pub permission: JVal, pub registered_at: JVal, pub identity: JVal, pub tunnel: JVal, pub via: JVal, pub admission: JVal,
    pub revoked_at: JVal, pub web_origin: JVal, pub web_origin_id: JVal, pub person_id: JVal,
    pub web_cred: JVal, pub wc_version: JVal, pub wc_mode: JVal, pub wc_expires: JVal,
    pub sign_in: JVal, pub si_keys_ok: bool, pub si_issuer: JVal, pub si_subject: JVal,
}
pub struct DevOut { pub err: Option<Bad>, pub admission: bool, pub web_origin: bool, pub web_origin_id: bool }

fn web_credential_err(d: &DevIn) -> Option<Bad> {
    if !matches!(d.web_cred, JVal::Obj) || d.wc_version != JVal::Num(1) { return Some(Bad::WcObj); }
    if !is_str(&d.wc_mode, "remembered") && !is_str(&d.wc_mode, "public") { return Some(Bad::WcMode); }
    if !is_time(&d.wc_expires) { return Some(Bad::WcExpires); }
    None
}

fn sign_in_err(d: &DevIn) -> Option<Bad> {
    if matches!(d.sign_in, JVal::Obj) && !d.si_keys_ok { return Some(Bad::SignInUnknownKey); }
    if !matches!(d.sign_in, JVal::Obj) { return Some(Bad::SignInObj); }
    if !is_text(&d.si_issuer, 2048) { return Some(Bad::SignInIssuer); }
    if !is_text(&d.si_subject, 255) { return Some(Bad::SignInSubject); }
    if is_empty_text(&d.si_issuer) || is_empty_text(&d.si_subject) { return Some(Bad::SignInEmpty); }
    None
}

fn device_err(d: &DevIn) -> Option<Bad> {
    if !d.is_obj { return Some(Bad::DevObj); }
    if !is_text(&d.id, 64) { return Some(Bad::DevIdText); }
    if !is_uuid(&d.id) { return Some(Bad::DevIdUuid); }
    if !is_text(&d.name, 80) { return Some(Bad::DevNameText); }
    if is_empty_text(&d.name) { return Some(Bad::DevNameEmpty); }
    if !is_str(&d.kind, "phone") && !is_str(&d.kind, "desktop") { return Some(Bad::DevKind); }
    if !is_text(&d.key_hash, 64) { return Some(Bad::DevKeyText); }
    if !is_hex64(&d.key_hash) { return Some(Bad::DevKeyHex); }
    if !is_str(&d.permission, "full") && !is_str(&d.permission, "view-only") { return Some(Bad::DevPermission); }
    if !matches!(d.tunnel, JVal::Null) && !is_str(&d.tunnel, "tailscale") && !is_str(&d.tunnel, "cloudflare") { return Some(Bad::DevTunnel); }
    if !is_str(&d.via, "code") && !is_str(&d.via, "password") && !is_str(&d.via, "recovery") && !is_str(&d.via, "oidc") { return Some(Bad::DevVia); }
    if !matches!(d.identity, JVal::Null | JVal::Text(_)) { return Some(Bad::DevIdentity); }
    if present(&d.web_cred) { if let Some(err) = web_credential_err(d) { return Some(err); } }
    if present(&d.sign_in) { if let Some(err) = sign_in_err(d) { return Some(err); } }
    if is_str(&d.via, "oidc") != present(&d.sign_in) || (present(&d.sign_in) && !present(&d.person_id)) { return Some(Bad::DevSignInTie); }
    if !is_text(&d.os, 200) { return Some(Bad::DevOs); }
    if !is_text(&d.app_version, 80) { return Some(Bad::DevAppVersion); }
    if !is_time(&d.registered_at) { return Some(Bad::DevRegisteredAt); }
    if !is_null_time(&d.revoked_at) { return Some(Bad::DevRevokedAt); }
    if present(&d.person_id) {
        if !is_uuid(&d.person_id) { return Some(Bad::PersonIdBad); }
        if !is_str(&d.permission, "view-only") { return Some(Bad::PersonPerm); }
    }
    None
}

// the visible-only fields: `admission` is kept for 'tailscale', `webOrigin` for a text of at most 300 units, `webOriginId` for a safe integer > 0
pub fn check_device(d: &DevIn) -> DevOut {
    DevOut {
        err: device_err(d),
        admission: is_str(&d.admission, "tailscale"),
        web_origin: is_text(&d.web_origin, 300),
        web_origin_id: matches!(d.web_origin_id, JVal::Num(n) if n > 0),
    }
}

// ---- person (registry.ts:328-356) ----

// nested record lists are flat Vecs with an `owner` row index (Pruv records cannot hold Vec<record>); rows of one owner are contiguous
pub struct AccessIn { pub owner: usize, pub is_obj: bool, pub keys_ok: bool, pub project_id: JVal, pub role: JVal, pub run: JVal, pub granted_at: JVal }
pub struct PersonIn {
    pub is_obj: bool, pub keys_ok: bool, pub id: JVal, pub name: JVal, pub generation: JVal, pub access_list: bool,
    pub created_at: JVal, pub removed_at: JVal,
    pub identity: JVal, pub id_keys_ok: bool, pub id_issuer: JVal, pub id_subject: JVal, pub id_email: JVal, pub id_bound_at: JVal,
}

fn identity_err(p: &PersonIn) -> Option<Bad> {
    if matches!(p.identity, JVal::Obj) && !p.id_keys_ok { return Some(Bad::IdentityUnknownKey); }
    if !matches!(p.identity, JVal::Obj) { return Some(Bad::IdentityObj); }
    if !is_text(&p.id_issuer, 2048) { return Some(Bad::IdentityIssuer); }
    if !is_text(&p.id_subject, 255) { return Some(Bad::IdentitySubject); }
    if is_empty_text(&p.id_issuer) || is_empty_text(&p.id_subject) { return Some(Bad::IdentityEmpty); }
    let email_ok = match &p.id_email { JVal::Null => true, JVal::Text(t) => !t.is_empty() && units(t) <= 254, _ => false };
    if !email_ok { return Some(Bad::IdentityEmail); }
    if !is_time(&p.id_bound_at) { return Some(Bad::IdentityBoundAt); }
    None
}

// the rows of `owner` start at `start` and end where the owner changes
fn access_end(access: &[AccessIn], owner: usize, start: usize) -> usize {
    let mut end = start;
    while end < access.len() && access[end].owner == owner { end += 1; }
    end
}

fn person_err(p: &PersonIn, access: &[AccessIn], owner: usize, start: usize) -> Option<Bad> {
    let rows = &access[start..access_end(access, owner, start)];
    if !p.is_obj { return Some(Bad::PersonObj); }
    if !p.keys_ok { return Some(Bad::PersonUnknownKey); }
    if !is_null_id(&p.id) { return Some(Bad::PersonIdInvalid); }
    if !is_text(&p.name, 40) { return Some(Bad::PersonNameText); }
    if matches!(p.id, JVal::Null) || is_blank(&p.name) { return Some(Bad::PersonEmpty); }
    if !matches!(p.generation, JVal::Num(n) if n >= 0) { return Some(Bad::PersonGeneration); }
    if !p.access_list { return Some(Bad::PersonAccessList); }
    for a in rows {
        if !a.is_obj || !a.keys_ok { return Some(Bad::PersonAccessRow); }
        if !is_text(&a.project_id, 200) { return Some(Bad::PersonProjectText); }
        if is_empty_text(&a.project_id) || !is_role(&a.role) { return Some(Bad::PersonAccessRow); }
        if !is_time(&a.granted_at) { return Some(Bad::PersonGrantedAt); }
    }
    let projects: HashSet<&str> = rows.iter().filter_map(|a| if let JVal::Text(t) = &a.project_id { Some(t.as_str()) } else { None }).collect();
    if projects.len() != rows.len() { return Some(Bad::PersonDupProject); }
    if !is_time(&p.created_at) { return Some(Bad::PersonCreatedAt); }
    if !is_null_time(&p.removed_at) { return Some(Bad::PersonRemovedAt); }
    if present(&p.identity) { if let Some(err) = identity_err(p) { return Some(err); } }
    None
}

pub fn check_person(p: &PersonIn, access: &[AccessIn]) -> Option<Bad> { person_err(p, access, 0, 0) }

// `run` is kept only as `true` on an editor row (7-4 R3)
pub fn access_runs(access: &[AccessIn]) -> Vec<bool> {
    access.iter().map(|a| matches!(a.run, JVal::BoolT) && is_str(&a.role, "editor")).collect()
}

// ---- invite (registry.ts:393-408) ----

pub struct InviteIn {
    pub is_obj: bool, pub keys_ok: bool, pub id: JVal, pub code_hash: JVal, pub name: JVal, pub project_id: JVal, pub role: JVal,
    pub person_id: JVal, pub created_at: JVal, pub expires_at: JVal, pub used_at: JVal, pub used_by: JVal, pub revoked_at: JVal,
}

fn invite_err(i: &InviteIn) -> Option<Bad> {
    if !i.is_obj { return Some(Bad::InviteObj); }
    if !i.keys_ok { return Some(Bad::InviteUnknownKey); }
    if !is_null_id(&i.id) { return Some(Bad::InviteIdInvalid); }
    if !is_text(&i.code_hash, 64) { return Some(Bad::InviteHashText); }
    if matches!(i.id, JVal::Null) || !is_hex64(&i.code_hash) { return Some(Bad::InviteObj); }
    if !is_text(&i.name, 40) { return Some(Bad::InviteNameText); }
    if !matches!(i.project_id, JVal::Null) && !is_text(&i.project_id, 200) { return Some(Bad::InviteProjectText); }
    if !matches!(i.role, JVal::Null) && !is_role(&i.role) { return Some(Bad::InviteRole); }
    if matches!(i.project_id, JVal::Null) != matches!(i.role, JVal::Null) { return Some(Bad::InviteProjectRole); }
    if !is_null_id(&i.person_id) { return Some(Bad::InvitePersonInvalid); }
    if matches!(i.person_id, JVal::Null) && is_blank(&i.name) { return Some(Bad::InviteNameEmpty); }
    if matches!(i.project_id, JVal::Null) && matches!(i.person_id, JVal::Null) { return Some(Bad::InviteNoPerson); }
    if !is_time(&i.created_at) { return Some(Bad::InviteCreatedAt); }
    if !is_time(&i.expires_at) { return Some(Bad::InviteExpiresAt); }
    if !is_null_time(&i.used_at) { return Some(Bad::InviteUsedAt); }
    if !is_null_id(&i.used_by) { return Some(Bad::InviteUsedByInvalid); }
    if !is_null_time(&i.revoked_at) { return Some(Bad::InviteRevokedAt); }
    None
}

pub fn check_invite(i: &InviteIn) -> Option<Bad> { invite_err(i) }

// ---- reissue and spent rows (registry.ts:410-427) ----

pub struct ReissueIn { pub is_obj: bool, pub request_id: JVal, pub content_hash: JVal, pub device_id: JVal, pub kind: JVal, pub expires_at: JVal }

fn reissue_err(r: &ReissueIn) -> Option<Bad> {
    if !r.is_obj { return Some(Bad::ReissueObj); }
    if !is_uuid(&r.request_id) { return Some(Bad::ReissueRequest); }
    if !is_hex64(&r.content_hash) { return Some(Bad::ReissueHash); }
    if !is_uuid(&r.device_id) { return Some(Bad::ReissueDevice); }
    if !is_str(&r.kind, "code") { return Some(Bad::ReissueKind); }
    if !is_time(&r.expires_at) { return Some(Bad::ReissueExpires); }
    None
}

pub fn check_reissue(r: &ReissueIn) -> Option<Bad> { reissue_err(r) }

pub struct SpentIn { pub is_obj: bool, pub request_id: JVal, pub until: JVal }

fn spent_err(s: &SpentIn) -> Option<Bad> {
    if !s.is_obj || !is_uuid(&s.request_id) { return Some(Bad::SpentBad); }
    if !is_time(&s.until) { return Some(Bad::SpentUntil); }
    None
}

pub fn check_spent(s: &SpentIn) -> Option<Bad> { spent_err(s) }

// ---- audit event (registry.ts:359-384) ----

// the action table of src/remote/shared.ts:461 (`AUDIT_ACTIONS[category].includes(action)`)
pub fn action_ok(category: &str, action: &str) -> bool {
    match category {
        "remote" => matches!(action, "enable" | "disable" | "view-outside-file"),
        "device" => matches!(action, "register" | "revoke" | "revoke-all" | "rename" | "permission" | "expire"),
        "invite" => matches!(action, "create" | "revoke" | "use"),
        "person" => matches!(action, "set-role" | "set-run" | "remove-project" | "remove" | "identity-bind" | "identity-clear"),
        "policy" => action == "change",
        "oidc" => matches!(action, "configure" | "update" | "remove"),
        "signin" => matches!(action, "oidc" | "failed"),
        "run" => matches!(action, "start" | "end"),
        "share" => matches!(action, "create" | "revoke" | "expire" | "remove"),
        _ => false,
    }
}

// `/^[A-Za-z0-9._:-]{1,120}$/` (src/backend/input-limits.ts:6)
pub fn id_text_ok(text: &str) -> bool {
    let b = text.as_bytes();
    !b.is_empty() && b.len() <= 120 && b.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b':' | b'-'))
}

fn id_val(v: &JVal) -> bool { matches!(v, JVal::Text(t) if id_text_ok(t)) }

pub struct TargetIn { pub owner: usize, pub known_key: bool, pub value: JVal }
pub struct DetailIn { pub owner: usize, pub value: JVal }
pub struct AuditIn {
    pub is_obj: bool, pub v: JVal, pub source: JVal, pub keys_ok: bool, pub id: JVal, pub category: JVal, pub action: JVal,
    pub actor: JVal, pub actor_keys: usize, pub actor_kind: JVal, pub actor_device: JVal, pub actor_person: JVal, pub actor_via: JVal,
    pub target: JVal, pub detail: JVal, pub at: JVal,
}

fn target_end(items: &[TargetIn], owner: usize, start: usize) -> usize {
    let mut end = start;
    while end < items.len() && items[end].owner == owner { end += 1; }
    end
}

fn detail_end(items: &[DetailIn], owner: usize, start: usize) -> usize {
    let mut end = start;
    while end < items.len() && items[end].owner == owner { end += 1; }
    end
}

fn audit_err(e: &AuditIn, targets: &[TargetIn], details: &[DetailIn], owner: usize, t_start: usize, d_start: usize) -> Option<Bad> {
    if !e.is_obj || e.v != JVal::Num(1) || !is_str(&e.source, "door") { return Some(Bad::AuditObj); }
    if !e.keys_ok { return Some(Bad::AuditKeys); }
    if !id_val(&e.id) { return Some(Bad::AuditId); }
    let kind_ok = match (&e.category, &e.action) { (JVal::Text(c), JVal::Text(a)) => action_ok(c, a), _ => false };
    if !kind_ok { return Some(Bad::AuditKind); }
    if !matches!(e.actor, JVal::Obj) { return Some(Bad::AuditActor); }
    let actor_ok = if is_str(&e.actor_kind, "owner-window") || is_str(&e.actor_kind, "system") { e.actor_keys == 1 }
        else if is_str(&e.actor_kind, "owner-device") { id_val(&e.actor_device) }
        else if is_str(&e.actor_kind, "participant") { id_val(&e.actor_person) && (!present(&e.actor_device) || id_val(&e.actor_device)) }
        else if is_str(&e.actor_kind, "anonymous") { is_str(&e.actor_via, "web") || is_str(&e.actor_via, "desktop") }
        else { false };
    if !actor_ok { return Some(Bad::AuditActor); }
    if present(&e.target) && (!matches!(e.target, JVal::Obj) || targets[t_start..target_end(targets, owner, t_start)].iter().any(|t| !t.known_key || !id_val(&t.value))) { return Some(Bad::AuditTarget); }
    if present(&e.detail) {
        if !matches!(e.detail, JVal::Obj) { return Some(Bad::AuditDetail); }
        let value_ok = |v: &JVal| matches!(v, JVal::Null | JVal::BoolT | JVal::BoolF | JVal::Text(_) | JVal::Num(_) | JVal::NumOther | JVal::TextList);
        if !details[d_start..detail_end(details, owner, d_start)].iter().all(|d| value_ok(&d.value)) { return Some(Bad::AuditDetail); }
    }
    if !is_time(&e.at) { return Some(Bad::AuditAt); }
    None
}

pub fn check_audit_event(e: &AuditIn, targets: &[TargetIn], details: &[DetailIn]) -> Option<Bad> { audit_err(e, targets, details, 0, 0, 0) }

// ---- whole registry (registry.ts:437-459) ----

pub struct RegIn {
    pub is_obj: bool, pub version: JVal, pub reissue_list: bool, pub devices_list: bool, pub outbox: OutboxState, pub spent_list: bool,
    pub has_people: bool, pub has_invites: bool, pub people_list: bool, pub invites_list: bool, pub policy: JVal,
}

fn first_err<T>(rows: &[T], check: impl Fn(&T) -> Option<Bad>) -> Option<Bad> { rows.iter().find_map(check) }

fn text_of(v: &JVal) -> Option<&str> { if let JVal::Text(t) = v { Some(t.as_str()) } else { None } }

fn has_dup<'a>(keys: impl Iterator<Item = Option<&'a str>>) -> bool {
    let mut seen: HashSet<&str> = HashSet::new();
    keys.flatten().any(|k| !seen.insert(k))
}

pub fn check_registry(reg: &RegIn, devices: &[DevIn], outbox: &[AuditIn], reissue: &[ReissueIn], spent_rows: &[SpentIn],
                      people: &[PersonIn], invites: &[InviteIn], access: &[AccessIn], targets: &[TargetIn], details: &[DetailIn]) -> Option<Bad> {
    let version = match reg.version { JVal::Num(n) if n == 2 || n == 3 || n == 4 => n, _ => 0 };
    if !reg.is_obj || version == 0 { return Some(Bad::RegVersion); }
    if !reg.reissue_list { return Some(Bad::RegReissueMissing); }
    if !reg.devices_list { return Some(Bad::DevicesMissing); }
    if let Some(err) = first_err(devices, device_err) { return Some(err); }
    if has_dup(devices.iter().map(|d| text_of(&d.id))) { return Some(Bad::DevDup); }
    if reg.outbox == OutboxState::NotList { return Some(Bad::OutboxBad); }
    if reg.outbox == OutboxState::List {
        let (mut t, mut d) = (0, 0);
        for (i, e) in outbox.iter().enumerate() {
            if let Some(err) = audit_err(e, targets, details, i, t, d) { return Some(err); }
            t = target_end(targets, i, t);
            d = detail_end(details, i, d);
        }
        if has_dup(outbox.iter().map(|e| text_of(&e.id))) { return Some(Bad::OutboxDup); }
    }
    if let Some(err) = first_err(reissue, reissue_err) { return Some(err); }
    if !reg.spent_list { return Some(Bad::SpentBad); }
    if let Some(err) = first_err(spent_rows, spent_err) { return Some(err); }
    if version == 2 {
        if reg.has_people || reg.has_invites || present(&reg.policy) || devices.iter().any(|d| present(&d.person_id)) { return Some(Bad::RegV2Fields); }
        return None;
    }
    if !reg.people_list || !reg.invites_list { return Some(Bad::RegV3Lists); }
    if present(&reg.policy) && reg.policy != JVal::BoolT { return Some(Bad::RegPolicy); }
    let mut a = 0;
    for (i, p) in people.iter().enumerate() {
        if let Some(err) = person_err(p, access, i, a) { return Some(err); }
        a = access_end(access, i, a);
    }
    if let Some(err) = first_err(invites, invite_err) { return Some(err); }
    if version == 3 && (present(&reg.policy) || people.iter().any(|p| present(&p.identity)) || devices.iter().any(|d| present(&d.sign_in))) { return Some(Bad::RegV3Four); }
    if has_dup(people.iter().map(|p| text_of(&p.id))) { return Some(Bad::RegDupPerson); }
    if has_dup(invites.iter().map(|i| text_of(&i.id))) { return Some(Bad::RegDupInvite); }
    let orphan = devices.iter().any(|d| present(&d.person_id) && matches!(d.revoked_at, JVal::Null)
        && !people.iter().any(|p| text_of(&p.id) == text_of(&d.person_id)));
    if orphan { return Some(Bad::RegOrphan); }
    // the same identity cannot be bound to two live people (O2): `issuer\nsubject` is the key
    let bound: Vec<String> = people.iter().filter(|p| matches!(p.removed_at, JVal::Null) && present(&p.identity))
        .map(|p| format!("{}\n{}", text_of(&p.id_issuer).unwrap_or(""), text_of(&p.id_subject).unwrap_or(""))).collect();
    if has_dup(bound.iter().map(|k| Some(k.as_str()))) { return Some(Bad::RegDupIdentity); }
    None
}
