pub const BODY_MAX: usize = 4000;
pub const QUOTE_MAX: usize = 500;
pub const CONTEXT_MAX: usize = 32;

pub fn id_ok(value: &str) -> bool {
    value.len() == 36 && value.bytes().enumerate().all(|(i, byte)| {
        if matches!(i, 8 | 13 | 18 | 23) { byte == b'-' } else { byte.is_ascii_hexdigit() }
    })
}

pub fn text_ok(value: &str, max: usize) -> bool {
    value.len() <= max || value.encode_utf16().take(max.saturating_add(1)).count() <= max
}

pub fn count_ok(value: usize) -> bool { value <= 1_000_000_000 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role { Editor, Viewer }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Access<'a> { pub project_id: &'a str, pub role: Role }

pub struct RawAccess<'a> { pub project_id: Option<&'a str>, pub role: Option<Role> }

pub enum Origin<'a> {
    Owner { place: Option<&'a str>, read_only: bool },
    Participant { person_id: Option<&'a str>, name: Option<&'a str>, access: Option<&'a [RawAccess<'a>]> },
}

#[derive(Debug, PartialEq)]
pub enum Actor<'a> {
    Owner { key: &'a str, place: &'a str, read_only: bool },
    Participant { key: &'a str, person_id: &'a str, name: &'a str, access: Vec<Access<'a>> },
}

#[derive(Debug, PartialEq)]
pub enum Reject { OriginUnknown, AnchorUnknown, BodyEmpty, BodyTooLong, ViewOnlyDevice, PolicyViewer }

pub fn actor_check<'a>(key: Option<&'a str>, origin: Option<Origin<'a>>) -> Result<Actor<'a>, Reject> {
    let key = key.filter(|key| !key.is_empty() && text_ok(key, 100)).ok_or(Reject::OriginUnknown)?;
    match origin.ok_or(Reject::OriginUnknown)? {
        Origin::Owner { place, read_only } => {
            let place = place.filter(|place| text_ok(place, 200)).ok_or(Reject::OriginUnknown)?;
            Ok(Actor::Owner { key, place, read_only })
        }
        Origin::Participant { person_id, name, access } => {
            let person_id = person_id.filter(|id| !id.is_empty() && text_ok(id, 200)).ok_or(Reject::OriginUnknown)?;
            let name = name.filter(|name| text_ok(name, 200)).ok_or(Reject::OriginUnknown)?;
            let raw = access.ok_or(Reject::OriginUnknown)?;
            let mut access = Vec::with_capacity(raw.len().min(1000));
            for item in raw.iter().take(1000) {
                let project_id = item.project_id.filter(|id| id_ok(id)).ok_or(Reject::OriginUnknown)?;
                let role = item.role.ok_or(Reject::OriginUnknown)?;
                access.push(Access { project_id, role });
            }
            Ok(Actor::Participant { key, person_id, name, access })
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Quote<'a> { pub quote: &'a str, pub prefix: &'a str, pub suffix: &'a str }
pub struct RawQuote<'a> { pub quote: Option<&'a str>, pub prefix: Option<&'a str>, pub suffix: Option<&'a str> }

impl<'a> RawQuote<'a> {
    fn check(self) -> Result<Quote<'a>, Reject> {
        let quote = self.quote.filter(|s| text_ok(s, QUOTE_MAX)).ok_or(Reject::AnchorUnknown)?;
        let prefix = self.prefix.filter(|s| text_ok(s, CONTEXT_MAX)).ok_or(Reject::AnchorUnknown)?;
        let suffix = self.suffix.filter(|s| text_ok(s, CONTEXT_MAX)).ok_or(Reject::AnchorUnknown)?;
        Ok(Quote { quote, prefix, suffix })
    }
}

pub struct RawDocument<'a> {
    pub version: Option<Version<'a>>,
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub quote: RawQuote<'a>,
    pub line: Option<usize>,
    pub buffer_version: Option<Option<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Version<'a> { Null, Hash(&'a str) }

#[derive(Debug, PartialEq)]
pub enum Anchor<'a> {
    Message(Quote<'a>),
    Document { version: Version<'a>, from: usize, to: usize, quote: Quote<'a>, line: usize, buffer_version: Option<usize> },
}

pub fn message_anchor(value: Option<RawQuote<'_>>) -> Result<Option<Anchor<'_>>, Reject> {
    value.map(|raw| raw.check().map(Anchor::Message)).transpose()
}

pub fn document_anchor(value: Option<RawDocument<'_>>) -> Result<Option<Anchor<'_>>, Reject> {
    let Some(raw) = value else { return Ok(None) };
    let version = raw.version.ok_or(Reject::AnchorUnknown)?;
    if let Version::Hash(hash) = version {
        if !hash_ok(hash) { return Err(Reject::AnchorUnknown); }
    }
    let from = raw.from.filter(|n| count_ok(*n)).ok_or(Reject::AnchorUnknown)?;
    let to = raw.to.filter(|n| count_ok(*n) && *n >= from).ok_or(Reject::AnchorUnknown)?;
    let quote = raw.quote.check()?;
    let line = raw.line.filter(|n| count_ok(*n)).ok_or(Reject::AnchorUnknown)?;
    let buffer_version = raw.buffer_version.map(|n| n.filter(|n| count_ok(*n)).ok_or(Reject::AnchorUnknown)).transpose()?;
    Ok(Some(Anchor::Document { version, from, to, quote, line: line.max(1), buffer_version }))
}

pub fn hash_ok(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn js_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' |
        '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub fn body_check(value: Option<&str>) -> Result<&str, Reject> {
    let body = value.filter(|s| s.chars().any(|c| !js_space(c))).ok_or(Reject::BodyEmpty)?;
    if !text_ok(body, BODY_MAX) { return Err(Reject::BodyTooLong); }
    Ok(body)
}

pub fn need_write(writable: bool) -> Result<(), Reject> {
    if writable { Ok(()) } else { Err(Reject::ViewOnlyDevice) }
}

pub fn viewer_blocked(actor: &Actor<'_>, project: Option<&str>, viewer_comment: Option<bool>) -> bool {
    let Actor::Participant { access, .. } = actor else { return false };
    let Some(project) = project.filter(|project| !project.is_empty()) else { return false };
    viewer_comment == Some(false) &&
        access.iter().find(|item| item.project_id == project).is_some_and(|item| item.role == Role::Viewer)
}

pub fn need_policy(actor: &Actor<'_>, project: Option<&str>, viewer_comment: Option<bool>) -> Result<(), Reject> {
    if viewer_blocked(actor, project, viewer_comment) { Err(Reject::PolicyViewer) } else { Ok(()) }
}

pub enum Author<'a> { Owner, Participant(&'a str) }

pub fn same_author(actor: &Actor<'_>, author: Author<'_>) -> bool {
    match (actor, author) {
        (Actor::Owner { .. }, Author::Owner) => true,
        (Actor::Participant { person_id, .. }, Author::Participant(author_id)) => *person_id == author_id,
        _ => false,
    }
}

pub fn renamed_path(from: &str, renamed_to: &str) -> String {
    let dir = from.rfind('/').map_or("", |slash| &from[..=slash]);
    let basename = renamed_to.rsplit('/').next().unwrap_or("");
    let mut out = String::with_capacity(dir.len() + basename.len());
    out.push_str(dir);
    out.push_str(basename);
    out
}

pub fn summary_read_more(index: usize, total: usize, used: usize, budget: usize) -> bool {
    index < total && used <= budget
}

pub fn next_offset(total: usize, offset: usize, picked: usize) -> Option<usize> {
    offset.checked_add(picked).filter(|&next| next < total)
}

pub fn needs_body_clip(units: usize, limit: usize) -> bool { units > limit }

pub struct CommentFact<'a> {
    pub created: &'a str,
    pub edited: Option<&'a str>,
    pub deleted: Option<&'a str>,
}
pub struct VisibleComment<'a> { pub body: &'a str, pub deleted: bool }

#[derive(Debug, PartialEq)]
pub struct Summary<'a> {
    pub updated_at: &'a str,
    pub preview_body: &'a str,
    pub comment_count: usize,
}

pub fn summary<'a>(created: &'a str, resolved: Option<&'a str>, rows: &[CommentFact<'a>], visible: &[VisibleComment<'a>]) -> Summary<'a> {
    let mut updated_at = later_stamp(created, resolved.unwrap_or(""));
    for row in rows {
        for stamp in [Some(row.created), row.edited, row.deleted].into_iter().flatten() {
            updated_at = later_stamp(updated_at, stamp);
        }
    }
    Summary {
        updated_at,
        preview_body: visible.iter().find(|item| !item.deleted).map_or("", |item| item.body),
        comment_count: visible.len(),
    }
}

fn later_stamp<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.encode_utf16().cmp(b.encode_utf16()).is_lt() { b } else { a }
}
