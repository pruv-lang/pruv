#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorKind { OwnerWindow, OwnerDevice, Participant, System, Anonymous }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via { Web, Desktop }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelKind { Raw, PersonName, PersonAnon, DeviceId, DeviceAnon, ProjectId, ProjectAnon, Editor, Viewer, Yes, No, Whole, KeyKnown, KeyUnknown }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultKind { Unrecognized, Completed, Failed, Stopped, Unknown }

#[derive(Debug, Clone)]
pub struct ProviderIn {
    pub has_oidc: bool,
    pub saved_issuer: String,
    pub saved_revision: String,
    pub saved_label: String,
    pub domains: Vec<String>,
    pub issuer: String,
    pub client_id: String,
    pub secret: String,
    pub label: String,
    pub domains_text: String,
    pub form_for_matches: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceRow {
    pub revoked: bool,
    pub person: bool,
    pub sign_in: bool,
}

#[derive(Debug, Clone)]
pub struct ActorIn {
    pub kind: ActorKind,
    pub id: String,
    pub via: Via,
    pub actor_name: Option<String>,
    pub device_name: Option<String>,
    pub person_name: Option<String>,
    pub project_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuditIn {
    pub person_name: Option<String>,
    pub device_name: Option<String>,
    pub project_name: Option<String>,
    pub person_id: Option<String>,
    pub device_id: Option<String>,
    pub project_id: Option<String>,
    pub from: Option<String>,
    pub before: Option<String>,
    pub to: Option<String>,
    pub after: Option<String>,
    pub role: Option<String>,
    pub run: Option<String>,
    pub changed: Option<String>,
    pub reason: Option<String>,
    pub result: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Label {
    pub kind: LabelKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy)]
pub struct ResultLabel {
    pub kind: ResultKind,
}

#[derive(Debug)]
pub enum LimitValue {
    Unset,
    Value(i64),
    Bad,
}

#[derive(Debug)]
pub enum ActorText {
    Window,
    Name(String),
    DeviceId(String),
    ParticipantId(String),
    App,
    UnknownBrowser,
    UnknownDevice,
}

#[derive(Debug)]
pub enum ActionLine {
    RemoteEnable,
    RemoteDisable,
    DeviceRegister(Label),
    DeviceRevoke(Label),
    DeviceRevokeAll,
    DeviceRename(Label),
    DevicePermission(Label),
    DeviceExpire(Label),
    InviteDevice(Label),
    InviteProject(Label),
    InviteRevoke,
    InviteUse,
    RoleChange(Label, Label, Label, Label),
    RoleChangeShort(Label, Label),
    RunOn(Label, Label),
    RunOff(Label, Label),
    RunChanged(Label, Label),
    PersonRemoveProject(Label, Label),
    PersonRemove(Label),
    IdentityBind(Label),
    IdentityClear(Label),
    PolicyChangeWith(String),
    PolicyChange,
    OidcConfigure,
    OidcUpdate,
    OidcRemove,
    SigninOk(Label),
    SigninFailWith(String),
    SigninFail,
    RunStart(Label, Label),
    RunEndWith(Label, Label, ResultLabel),
    RunEnd(Label, Label),
    ShareCreate,
    ShareRevoke,
    ShareExpire,
    ShareRemove,
    Fallback(String),
}


pub fn tail6(id: &str) -> String {
    let mut start = id.len();
    let mut chars = 0;
    while start > 0 && chars < 6 {
        start -= 1;
        let byte = id.as_bytes()[start];
        if byte < 128 || byte >= 192 {
            chars += 1;
        }
    }
    id[start..].to_owned()
}

fn trim(value: &str) -> &str {
    value.trim_matches(|ch| matches!(ch, '\t'..='\r' | ' '))
}

pub fn limit_value(value: &str) -> LimitValue {
    if value.is_empty() { return LimitValue::Unset; }
    let clean = trim(value);
    if clean.is_empty() { return LimitValue::Value(0); }
    const MAX: i64 = 9_007_199_254_740_991;
    let number = if let Some((base, exponent)) = clean.split_once(['e', 'E']) {
        let (Ok(mut number), Ok(exponent)) = (base.parse::<i64>(), exponent.parse::<i64>()) else {
            return LimitValue::Bad;
        };
        if !(0..=15).contains(&exponent) { return LimitValue::Bad; }
        for _ in 0..exponent {
            if !(-MAX / 10..=MAX / 10).contains(&number) { return LimitValue::Bad; }
            number *= 10;
        }
        number
    } else {
        let Ok(number) = clean.parse::<i64>() else { return LimitValue::Bad; };
        number
    };
    if (-MAX..=MAX).contains(&number) { LimitValue::Value(number) } else { LimitValue::Bad }
}

pub fn limit_text(value: Option<i64>) -> String {
    value.map_or_else(String::new, |number| number.to_string())
}

pub fn provider_key(has_oidc: bool, issuer: &str, revision: &str) -> String {
    if has_oidc { format!("{issuer}:{revision}") } else { "none".to_owned() }
}

pub fn provider_dirty(p: &ProviderIn) -> bool {
    if !p.form_for_matches { return false; }
    if !p.has_oidc {
        return !trim(&p.issuer).is_empty() || !trim(&p.client_id).is_empty() || !p.secret.is_empty()
            || !trim(&p.label).is_empty() || !trim(&p.domains_text).is_empty();
    }
    !p.secret.is_empty() || p.label != p.saved_label || p.domains_text != p.domains.join(", ")
}

pub fn non_sign_in_devices(devices: &[DeviceRow]) -> usize {
    devices.iter().filter(|row| !row.revoked && row.person && !row.sign_in).count()
}

pub fn actor_text(a: &ActorIn) -> ActorText {
    match a.kind {
        ActorKind::OwnerWindow => ActorText::Window,
        ActorKind::System => ActorText::App,
        ActorKind::OwnerDevice => a.actor_name.as_ref().or(a.device_name.as_ref())
            .map_or_else(|| ActorText::DeviceId(tail6(&a.id)), |name| ActorText::Name(name.clone())),
        ActorKind::Participant => a.actor_name.as_ref().or(a.person_name.as_ref())
            .map_or_else(|| ActorText::ParticipantId(tail6(&a.id)), |name| ActorText::Name(name.clone())),
        ActorKind::Anonymous if a.via == Via::Web => ActorText::UnknownBrowser,
        ActorKind::Anonymous => ActorText::UnknownDevice,
    }
}

fn label(kind: LabelKind) -> Label {
    Label { kind, text: String::new() }
}

fn text_label(kind: LabelKind, text: String) -> Label {
    Label { kind, text }
}

fn person_label(row: &AuditIn) -> Label {
    let suffix;
    let raw = match row.person_name.as_deref() {
        Some(name) => name,
        None => {
            suffix = tail6(row.person_id.as_deref().unwrap_or_default());
            &suffix
        }
    };
    let clean = trim(raw);
    if clean.is_empty() { label(LabelKind::PersonAnon) }
    else { text_label(LabelKind::PersonName, clean.to_owned()) }
}

fn device_label(row: &AuditIn) -> Label {
    if let Some(name) = &row.device_name {
        return text_label(LabelKind::Raw, name.clone());
    }
    match row.device_id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => text_label(LabelKind::DeviceId, tail6(id)),
        None => label(LabelKind::DeviceAnon),
    }
}

fn project_label(row: &AuditIn) -> Label {
    if let Some(name) = &row.project_name {
        return text_label(LabelKind::Raw, name.clone());
    }
    match row.project_id.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => text_label(LabelKind::ProjectId, tail6(id)),
        None => label(LabelKind::ProjectAnon),
    }
}

fn role_name(raw: &str) -> Label {
    match raw {
        "editor" => label(LabelKind::Editor),
        "viewer" => label(LabelKind::Viewer),
        _ => text_label(LabelKind::Raw, raw.to_owned()),
    }
}

pub fn result_name(raw: &str) -> ResultKind {
    match raw {
        "completed" => ResultKind::Completed,
        "failed" => ResultKind::Failed,
        "stopped" => ResultKind::Stopped,
        "interrupted" | "unknown" => ResultKind::Unknown,
        _ => ResultKind::Unrecognized,
    }
}

pub fn action_line(category: &str, action: &str, row: &AuditIn) -> ActionLine {
    use ActionLine::*;
    match (category, action) {
        ("remote", "enable") => RemoteEnable,
        ("remote", "disable") => RemoteDisable,
        ("device", "register") => DeviceRegister(device_label(row)),
        ("device", "revoke") => DeviceRevoke(device_label(row)),
        ("device", "revoke-all") => DeviceRevokeAll,
        ("device", "rename") => DeviceRename(device_label(row)),
        ("device", "permission") => DevicePermission(device_label(row)),
        ("device", "expire") => DeviceExpire(device_label(row)),
        ("invite", "revoke") => InviteRevoke,
        ("invite", "use") => InviteUse,
        ("person", "remove-project") => PersonRemoveProject(person_label(row), project_label(row)),
        ("person", "remove") => PersonRemove(person_label(row)),
        ("person", "identity-bind") => IdentityBind(person_label(row)),
        ("person", "identity-clear") => IdentityClear(person_label(row)),
        ("oidc", "configure") => OidcConfigure,
        ("oidc", "update") => OidcUpdate,
        ("oidc", "remove") => OidcRemove,
        ("signin", "oidc") => SigninOk(person_label(row)),
        ("run", "start") => RunStart(person_label(row), project_label(row)),
        ("share", "create") => ShareCreate,
        ("share", "revoke") => ShareRevoke,
        ("share", "expire") => ShareExpire,
        ("share", "remove") => ShareRemove,
        ("invite", "create") => {
            if row.person_id.as_deref().is_some_and(|id| !id.is_empty()) {
                InviteDevice(person_label(row))
            } else {
                InviteProject(project_label(row))
            }
        }
        ("person", "set-role") => {
            let from = [row.from.as_deref(), row.before.as_deref()]
                .into_iter().flatten().find(|s| !s.is_empty());
            let to = [row.to.as_deref(), row.after.as_deref(), row.role.as_deref()]
                .into_iter().flatten().find(|s| !s.is_empty());
            let (person, project) = (person_label(row), project_label(row));
            match (from, to) {
                (Some(from), Some(to)) => RoleChange(person, project, role_name(from), role_name(to)),
                _ => RoleChangeShort(person, project),
            }
        }
        ("person", "set-run") => {
            let (person, project) = (person_label(row), project_label(row));
            match row.run.as_deref() {
                Some("true") => RunOn(person, project),
                Some("false") => RunOff(person, project),
                _ => RunChanged(person, project),
            }
        }
        ("policy", "change") => match row.changed.as_ref().filter(|text| !text.is_empty()) {
            Some(changed) => PolicyChangeWith(changed.clone()),
            None => PolicyChange,
        },
        ("signin", "failed") => match row.reason.as_ref().filter(|text| !text.is_empty()) {
            Some(reason) => SigninFailWith(reason.clone()),
            None => SigninFail,
        },
        ("run", "end") => {
            let kind = result_name(row.result.as_deref().unwrap_or_default());
            let (person, project) = (person_label(row), project_label(row));
            if kind == ResultKind::Unrecognized { RunEnd(person, project) }
            else { RunEndWith(person, project, ResultLabel { kind }) }
        }
        _ => Fallback(format!("{category} {action}")),
    }
}

fn known_key(key: &str) -> bool {
    matches!(key,
        "reason" | "role" | "path" | "permission" | "engine" | "via"
        | "turns" | "run" | "retryAt" | "purpose" | "mode" | "masked"
        | "kind" | "issuer" | "hasSecret" | "files" | "email" | "domains"
        | "days" | "count" | "clientId" | "before" | "changed" | "result"
        | "person" | "project"
    )
}

pub fn detail_line(key: &str, values: &[String]) -> Vec<Label> {
    let known = known_key(key);
    if !known {
        let mut raw = format!("{key}: ");
        let mut plain = true;
        for (i, value) in values.iter().enumerate() {
            if matches!(value.as_str(), "true" | "false") {
                plain = false;
                break;
            }
            if i != 0 { raw.push_str(", "); }
            raw.push_str(value);
        }
        if plain { return vec![text_label(LabelKind::Whole, raw)]; }
    }
    let mut out = Vec::with_capacity(values.len() + 1);
    out.push(if known { text_label(LabelKind::KeyKnown, key.to_owned()) } else { text_label(LabelKind::KeyUnknown, key.to_owned()) });
    for value in values {
        out.push(match value.as_str() {
            "true" => label(LabelKind::Yes),
            "false" => label(LabelKind::No),
            raw if key == "role" => role_name(raw),
            raw => text_label(LabelKind::Raw, raw.to_owned()),
        });
    }
    out
}
