#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalStatus {
    Pending,
    Accepted,
    Declined,
    Expired,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Pending,
    Accepted,
    Declined,
    Expired,
    Agent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Once,
    Project,
    ProjectAll,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeLabel {
    Once,
    Project,
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RememberFlag {
    Absent,
    True,
    False,
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillSummary {
    CodeKinds,
    CodeDefault,
    KindsSectionCount,
    LoginDefaultSectionCount,
    KindsCount,
    LoginDefaultCount,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    B,
    KB,
    MB,
    GB,
}
#[derive(Clone, Copy)]
pub struct Size {
    pub value: u64,
    pub unit: Unit,
}

pub fn handoff_status(status: ApprovalStatus, next_agent: bool) -> StatusKind {
    if status == ApprovalStatus::Accepted && next_agent {
        return StatusKind::Agent;
    }
    match status {
        ApprovalStatus::Pending => StatusKind::Pending,
        ApprovalStatus::Accepted => StatusKind::Accepted,
        ApprovalStatus::Declined => StatusKind::Declined,
        ApprovalStatus::Expired => StatusKind::Expired,
    }
}

pub fn action_scope_label(scope: Scope) -> ScopeLabel {
    match scope {
        Scope::Once => ScopeLabel::Once,
        Scope::Project => ScopeLabel::Project,
        Scope::ProjectAll => ScopeLabel::Other,
    }
}

pub fn remember_of(remember: RememberFlag) -> bool {
    remember == RememberFlag::True
}

pub fn fill_summary(part_code: bool, kinds_empty: bool, has_section: bool) -> FillSummary {
    match (part_code, kinds_empty, has_section) {
        (true, true, _) => FillSummary::CodeDefault,
        (true, false, _) => FillSummary::CodeKinds,
        (false, true, true) => FillSummary::LoginDefaultSectionCount,
        (false, false, true) => FillSummary::KindsSectionCount,
        (false, true, false) => FillSummary::LoginDefaultCount,
        (false, false, false) => FillSummary::KindsCount,
    }
}

pub fn approval_file_size(bytes: u64) -> Size {
    assert!(bytes < (1 << 53));
    if bytes < 1024 {
        return Size { value: bytes, unit: Unit::B };
    }
    if bytes < 1048576 {
        return Size { value: (bytes + 512) / 1024, unit: Unit::KB };
    }
    if bytes < 1073741824 {
        return Size { value: (bytes * 10 + 524288) / 1048576, unit: Unit::MB };
    }
    Size { value: (bytes * 10 + 536870912) / 1073741824, unit: Unit::GB }
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn unit(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    value.min(1.0)
}

fn cap(value: f64, limit: f64) -> f64 {
    value.min(limit)
}

pub fn clamp_rect(r: Rect) -> Rect {
    let x = unit(r.x);
    let y = unit(r.y);
    Rect {
        x,
        y,
        width: cap(unit(r.width), 1.0 - x),
        height: cap(unit(r.height), 1.0 - y),
    }
}
