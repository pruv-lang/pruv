#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compare {
    Newer,
    Same,
    Older,
    Unknown,
}

#[derive(Clone, Copy)]
pub struct CompareFacts {
    pub has_latest: bool,
    pub tag: Option<Compare>,
    pub newer: bool,
}

pub fn compare_of(f: CompareFacts) -> Compare {
    if !f.has_latest {
        return Compare::Unknown;
    }
    f.tag.unwrap_or(if f.newer { Compare::Newer } else { Compare::Unknown })
}

pub fn path_needed(missing: bool, from_setting: bool, explicit_unusable: bool) -> bool {
    missing || (from_setting && explicit_unusable)
}

#[derive(Clone, Copy)]
pub struct SwitchFacts {
    pub on: bool,
    pub tools_open: bool,
    pub busy: bool,
    pub backend_unavailable: bool,
    pub only_engine_on: bool,
}

pub struct SwitchState {
    pub on: bool,
    pub can_toggle: bool,
}

pub fn switch_state(f: SwitchFacts) -> SwitchState {
    SwitchState {
        on: f.on,
        can_toggle: f.tools_open && !f.busy && !f.backend_unavailable && !f.only_engine_on,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IncludedFlag {
    Absent,
    True,
    False,
}

pub struct AutoState {
    pub show: bool,
    pub included: bool,
}

pub fn auto_state(
    by_app: bool,
    auto_on: bool,
    update_open: bool,
    included_flag: IncludedFlag,
) -> AutoState {
    AutoState {
        show: by_app && auto_on && update_open,
        included: included_flag != IncludedFlag::False,
    }
}

#[derive(Clone, Copy)]
pub enum ItemState {
    Updated,
    Latest,
    Failed,
    Cancelled,
    Unverified,
    Other,
}

pub struct Item {
    pub state: ItemState,
}

#[derive(Default)]
pub struct Summary {
    pub updated: u32,
    pub latest: u32,
    pub failed: u32,
    pub cancelled: u32,
    pub unverified: u32,
}

pub fn batch_summary(states: Vec<Item>) -> Summary {
    let mut summary = Summary::default();
    for Item { state } in states {
        match state {
            ItemState::Updated => summary.updated += 1,
            ItemState::Latest => summary.latest += 1,
            ItemState::Failed => summary.failed += 1,
            ItemState::Cancelled => summary.cancelled += 1,
            ItemState::Unverified => summary.unverified += 1,
            ItemState::Other => {}
        }
    }
    summary
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UpdateBy {
    Guide,
    App,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyKind {
    NoCommand,
    Guide,
    App,
    Manual,
}

#[derive(Clone, Copy)]
pub struct MenuFacts {
    pub by: UpdateBy,
    pub install: bool,
    pub tools_open: bool,
    pub open_batch: bool,
    pub update_open: bool,
    pub table_command_present: bool,
    pub table_command_nonempty: bool,
    pub update_command_nonempty: bool,
    pub missing: bool,
    pub manual_command_nonempty: bool,
}

pub struct MenuState {
    pub can_recheck: bool,
    pub can_update: bool,
    pub copy_kind: CopyKind,
}

fn copy_kind(f: MenuFacts) -> CopyKind {
    let guide_command = if f.table_command_present {
        f.table_command_nonempty
    } else {
        f.update_command_nonempty
    };
    match f.by {
        UpdateBy::Guide if guide_command => CopyKind::Guide,
        UpdateBy::App if f.update_command_nonempty => CopyKind::App,
        UpdateBy::Other if f.missing && f.manual_command_nonempty => CopyKind::Manual,
        _ => CopyKind::NoCommand,
    }
}

pub fn menu_state(f: MenuFacts) -> MenuState {
    MenuState {
        can_recheck: !f.install && f.tools_open,
        can_update: f.by == UpdateBy::App && !f.install && !f.open_batch && f.update_open,
        copy_kind: copy_kind(f),
    }
}
