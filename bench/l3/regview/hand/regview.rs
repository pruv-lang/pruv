// LMAP-TP hand Rust: registry.ts view / prune / disk-version pieces written as a Rust programmer would
// (std only, references and slices, positions as usize). Same types and pub fns in the same order as root.pruv.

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

const SPENT_MS: i64 = 24 * 3_600_000;
const INVITE_KEEP_MS: i64 = 30 * 24 * 3_600_000;
const DEVICE_KEEP_MS: i64 = 365 * 24 * 3_600_000;
const OUTBOX_LIMIT: usize = 2000;
const SPENT_MAX: usize = 1000;
const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum InviteState { Used, Revoked, Expired, Open }
pub struct Invite { pub used_at: Option<String>, pub revoked_at: Option<String>, pub expires_at: String }
pub struct IState { pub state: InviteState }
pub struct Dev { pub revoked_at: Option<String> }
pub struct Person { pub removed_at: Option<String> }
pub struct Pruned { pub changed: bool, pub devices: Vec<usize>, pub invites: Vec<usize>, pub people: Vec<usize> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ver { V2, V3, V4 }
pub struct RegFlags { pub version: i64, pub policy_active: bool, pub people: usize, pub invites: usize, pub any_identity: bool, pub any_sign_in: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ActorKind { Participant, OwnerDevice }

// Date.parse of the ISO_TIME texts: iso_parse covers lengths 10 / 20 / 24 / 25 / 29, the `.d` / `.dd` forms (22 / 23)
// are padded to three digits and parsed as the 24 byte form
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

pub fn outbox_full(count: usize) -> bool { count >= OUTBOX_LIMIT }

pub fn device_actor(person_id: &Option<String>) -> ActorKind {
    match person_id {
        Some(id) if !id.is_empty() => ActorKind::Participant,
        _ => ActorKind::OwnerDevice,
    }
}

pub fn code_from_bytes(bytes: &[u8], length: usize) -> String {
    let mut out = String::new();
    for &b in bytes {
        if out.len() >= length { break; }
        out.push(CODE_ALPHABET[(b % 32) as usize] as char);
    }
    out
}

fn has_four_fields(policy_active: bool, any_identity: bool, any_sign_in: bool) -> bool {
    policy_active || any_identity || any_sign_in
}

pub fn disk_version(flags: RegFlags) -> Ver {
    let four = flags.version == 4 || has_four_fields(flags.policy_active, flags.any_identity, flags.any_sign_in);
    let three = four || flags.version == 3 || flags.people > 0 || flags.invites > 0;
    if !three { return Ver::V2; }
    if four { return Ver::V4; }
    Ver::V3
}

fn nonempty(text: &Option<String>) -> bool {
    matches!(text, Some(t) if !t.is_empty())
}

fn expired(text: &str, now: i64) -> bool {
    matches!(parse_ms(text), Some(at) if at <= now)
}

fn invite_state_of(invite: &Invite, now: i64) -> InviteState {
    if nonempty(&invite.used_at) { return InviteState::Used; }
    if nonempty(&invite.revoked_at) { return InviteState::Revoked; }
    if expired(&invite.expires_at, now) { return InviteState::Expired; }
    InviteState::Open
}

pub fn invite_state(invite: &Invite, now: i64) -> InviteState {
    invite_state_of(invite, now)
}

pub fn invite_states(invites: &[Invite], now: i64) -> Vec<IState> {
    invites.iter().map(|i| IState { state: invite_state_of(i, now) }).collect()
}

// `now - Date.parse(text) > keep`; an unparsable text is NaN and never older
fn older(text: &str, now: i64, keep: i64) -> bool {
    matches!(parse_ms(text), Some(at) if now - at > keep)
}

fn text_older(text: &Option<String>, now: i64, keep: i64) -> bool {
    matches!(text, Some(t) if !t.is_empty() && older(t, now, keep))
}

// the end of an invite is usedAt ?? revokedAt ?? (expiresAt once it has passed); it is dropped when that end is older than the keep time
fn invite_gone(invite: &Invite, now: i64) -> bool {
    if let Some(used) = &invite.used_at { return !used.is_empty() && older(used, now, INVITE_KEEP_MS); }
    if let Some(revoked) = &invite.revoked_at { return !revoked.is_empty() && older(revoked, now, INVITE_KEEP_MS); }
    if expired(&invite.expires_at, now) { return older(&invite.expires_at, now, INVITE_KEEP_MS); }
    false
}

pub fn prune(devices: &[Dev], invites: &[Invite], people: &[Person], now: i64) -> Pruned {
    let kept_devices: Vec<usize> = (0..devices.len()).filter(|&i| !text_older(&devices[i].revoked_at, now, DEVICE_KEEP_MS)).collect();
    let kept_invites: Vec<usize> = (0..invites.len()).filter(|&j| !invite_gone(&invites[j], now)).collect();
    let kept_people: Vec<usize> = (0..people.len()).filter(|&k| !text_older(&people[k].removed_at, now, INVITE_KEEP_MS)).collect();
    let changed = kept_devices.len() < devices.len() || kept_invites.len() < invites.len() || kept_people.len() < people.len();
    Pruned { changed, devices: kept_devices, invites: kept_invites, people: kept_people }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role { Editor, Viewer }
pub struct Access { pub role: Role, pub run: bool }
pub struct PersonIn { pub id: String, pub access: Vec<Access>, pub has_identity: bool, pub subject: String }
pub struct DevSeen { pub person_id: Option<String>, pub revoked: bool, pub last_seen: Option<String> }
pub struct PersonOut { pub devices: Vec<usize>, pub last_seen: Option<usize>, pub runs: Vec<bool>, pub subject_tail: Option<String> }

// UTF-16 length of a UTF-8 text, as `String.prototype.length` counts it
fn units(text: &str) -> usize {
    let mut n = 0;
    for c in text.chars() {
        n += 1;
        if (c as u32) >= 65536 { n += 1; }
    }
    n
}

// `text.slice(-keep)` over UTF-16 units; a cut inside a surrogate pair leaves a lone low surrogate, which UTF-8 shows as U+FFFD (KD-TP1)
fn tail_units(text: &str, keep: usize) -> String {
    let size = units(text);
    if size <= keep { return text.to_string(); }
    let skip = size - keep;
    let mut used = 0;
    let mut offset = 0;
    let mut split = false;
    for c in text.chars() {
        if used >= skip { break; }
        used += 1;
        let w = c.len_utf8();
        if w == 4 {
            used += 1;
            if used > skip { split = true; }
        }
        offset += w;
    }
    let mut out = String::new();
    if split { out.push('\u{FFFD}'); }
    out.push_str(&text[offset..]);
    out
}

pub fn person_view(person: &PersonIn, devices: &[DevSeen]) -> PersonOut {
    let mut mine: Vec<usize> = Vec::new();
    let mut newest: Option<usize> = None;
    for (i, d) in devices.iter().enumerate() {
        let owned = matches!(&d.person_id, Some(owner) if *owner == person.id);
        if !owned || d.revoked { continue; }
        mine.push(i);
        if let Some(seen) = &d.last_seen {
            if !seen.is_empty() {
                match newest {
                    Some(at) => {
                        if let Some(best) = &devices[at].last_seen {
                            if seen.as_str() > best.as_str() { newest = Some(i); }
                        }
                    }
                    None => newest = Some(i),
                }
            }
        }
    }
    let runs: Vec<bool> = person.access.iter().map(|a| a.run && a.role == Role::Editor).collect();
    let subject_tail = if person.has_identity { Some(tail_units(&person.subject, 8)) } else { None };
    PersonOut { devices: mine, last_seen: newest, runs, subject_tail }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tunnel { Tailscale, Cloudflare }
pub struct PickIn { pub admission: bool, pub web_credential: bool, pub web_origin: Option<String>, pub web_origin_id: Option<i64>, pub person_id: Option<String>, pub sign_in: bool, pub seen_tunnel: Option<Tunnel>, pub device_tunnel: Option<Tunnel> }
pub struct Pick { pub admission: bool, pub web_credential: bool, pub web_origin: bool, pub web_origin_id: bool, pub person_id: bool, pub sign_in: bool, pub tunnel: Option<Tunnel> }

// deviceView: which optional fields are carried (a JS truthiness test each) and `seen?.lastTunnel ?? device.tunnel`
pub fn device_pick(d: &PickIn) -> Pick {
    Pick {
        admission: d.admission,
        web_credential: d.web_credential,
        web_origin: nonempty(&d.web_origin),
        web_origin_id: matches!(d.web_origin_id, Some(n) if n != 0),
        person_id: nonempty(&d.person_id),
        sign_in: d.sign_in,
        tunnel: d.seen_tunnel.or(d.device_tunnel),
    }
}

// the UUID regex of registry.ts:246, `/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i`
fn hex_digit(c: u8) -> bool { c.is_ascii_hexdigit() }

fn uuid_ok(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() != 36 { return false; }
    b.iter().enumerate().all(|(i, &c)| if matches!(i, 8 | 13 | 18 | 23) { c == b'-' } else { hex_digit(c) })
}

pub struct Spent { pub id: String, pub until: String }
pub struct V1Out { pub kept: Vec<usize>, pub moved: Vec<usize>, pub until: String }

// migrateV1 spent part: unexpired kept ids (until > now) minus those a moved reissue id repeats, then the valid reissue ids, last 1000
pub fn v1_spent(kept: &[Spent], reissue_ids: &[String], now: i64) -> V1Out {
    let moved: Vec<usize> = (0..reissue_ids.len()).filter(|&i| uuid_ok(&reissue_ids[i])).collect();
    let live: Vec<usize> = (0..kept.len())
        .filter(|&j| matches!(parse_ms(&kept[j].until), Some(at) if at > now) && !moved.iter().any(|&m| reissue_ids[m] == kept[j].id))
        .collect();
    let total = live.len() + moved.len();
    let skip = total.saturating_sub(SPENT_MAX);
    let first_kept = skip.min(live.len());
    let first_moved = skip.saturating_sub(live.len());
    V1Out { kept: live[first_kept..].to_vec(), moved: moved[first_moved..].to_vec(), until: isotime::iso_text(now + SPENT_MS) }
}
