#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EmptyPaneOpen { Sidebar, NewSet, Grow }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeptReason { Setting, Room, Terminal }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Focused,
    Opened,
    Kept(KeptReason),
    Full,
    Changed,
    Elsewhere,
    Open,
    PlaceQuietly,
    Grow,
    CreateSet,
    CreateAndSwitch,
    FocusExisting,
    LookUp,
    PlaceInSet,
    SwitchSets,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlaceResult { Focused, Opened, Kept, Full }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Grown { Ok, Max, Room }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SetStep { Here, NoSet, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Removed { Missing, Ok, Last }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CloseResult { Ok, Last, None }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DropStep { Here, Kept, Focused, PlaceInSet }

pub struct Pane {
    pub terminal: bool,
    pub showing_new: bool,
    pub focused: bool,
    pub typed: bool,
    pub budget: bool,
    pub shows: bool,
}
pub struct SetPlace { pub set: usize, pub pane: usize }
pub struct NamedFacts {
    pub valid: bool,
    pub here: bool,
    pub elsewhere: bool,
    pub terminal: bool,
    pub current: bool,
    pub available: bool,
}
pub struct SavedLeaf { pub chat: bool, pub terminal: bool }

pub fn max_leaves() -> usize {
    16
}

pub fn empty_pane_setting(setting: Option<EmptyPaneOpen>) -> EmptyPaneOpen {
    match setting {
        Some(mode) => mode,
        None => EmptyPaneOpen::Grow,
    }
}

pub fn first_empty(panes: &[Pane], quiet: bool, protect_draft: bool) -> Option<usize> {
    let mut i = 0;
    while i < panes.len() {
        let p = &panes[i];
        if !p.terminal && p.showing_new && !(quiet && (p.focused || p.typed)) && !(protect_draft && (p.typed || p.budget)) {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub fn shown_here(panes: &[Pane]) -> bool {
    let mut i = 0;
    while i < panes.len() {
        if panes[i].shows {
            return true;
        }
        i += 1;
    }
    false
}

pub fn sets_showing(ends: &[usize], leaves: &[bool]) -> Vec<SetPlace> {
    let mut out = Vec::new();
    let mut set = 0;
    let mut start = 0;
    while set < ends.len() {
        let end = ends[set];
        if end < start || end > leaves.len() {
            return out;
        }
        let mut i = start;
        while i < end {
            if leaves[i] {
                out.push(SetPlace { set, pane: i - start + 1 });
                break;
            }
            i += 1;
        }
        start = end;
        set += 1;
    }
    out
}

pub fn open_in_empty(quiet: bool) -> bool {
    !quiet
}

pub fn place_start(shown: bool, quiet: bool) -> Step {
    if !shown {
        return Step::LookUp;
    }
    if quiet {
        return Step::Focused;
    }
    Step::FocusExisting
}

pub fn place_terminal(terminal: bool, quiet: bool) -> Step {
    if !terminal {
        return Step::LookUp;
    }
    if quiet {
        return Step::Kept(KeptReason::Terminal);
    }
    Step::Open
}

pub fn place_empty(empty: Option<usize>, quiet: bool) -> Step {
    match empty {
        None => Step::LookUp,
        Some(_) => {
            if quiet {
                return Step::PlaceQuietly;
            }
            Step::Open
        }
    }
}

pub fn place_mode(drop_grow: bool, setting: EmptyPaneOpen, pane_count: usize, quiet: bool) -> Step {
    let mode = if drop_grow { EmptyPaneOpen::Grow } else { setting };
    if mode == EmptyPaneOpen::Sidebar {
        return Step::Kept(KeptReason::Setting);
    }
    if mode == EmptyPaneOpen::NewSet {
        if quiet {
            return Step::CreateSet;
        }
        return Step::CreateAndSwitch;
    }
    if drop_grow && pane_count >= max_leaves() {
        return Step::Full;
    }
    Step::Grow
}

pub fn place_created(created: bool, quiet: bool) -> Step {
    if !created {
        return Step::Full;
    }
    if quiet {
        return Step::Opened;
    }
    Step::Open
}

pub fn place_grown(grown: Grown) -> Step {
    if grown == Grown::Max {
        return Step::Full;
    }
    if grown != Grown::Ok {
        return Step::Kept(KeptReason::Room);
    }
    Step::LookUp
}

pub fn place_added(added: Option<usize>, quiet: bool) -> Step {
    match added {
        None => Step::Kept(KeptReason::Room),
        Some(_) => {
            if quiet {
                return Step::PlaceQuietly;
            }
            Step::Open
        }
    }
}

pub fn open_in_set(current: bool, any: bool) -> SetStep {
    if current {
        return SetStep::Here;
    }
    if !any {
        return SetStep::NoSet;
    }
    SetStep::Other
}

pub fn open_other(already: bool, terminal: bool) -> Step {
    if already {
        return Step::Focused;
    }
    if terminal {
        return Step::Kept(KeptReason::Terminal);
    }
    Step::PlaceInSet
}

pub fn open_other_done(placed: PlaceResult, mode: EmptyPaneOpen) -> Step {
    if placed == PlaceResult::Focused {
        return Step::Focused;
    }
    if placed == PlaceResult::Opened {
        return Step::Opened;
    }
    if placed == PlaceResult::Full {
        return Step::Full;
    }
    if mode == EmptyPaneOpen::Sidebar {
        return Step::Kept(KeptReason::Setting);
    }
    Step::Kept(KeptReason::Room)
}

pub fn find_set(current_flags: &[bool], current: bool) -> Option<usize> {
    let mut i = 0;
    while i < current_flags.len() {
        if current_flags[i] == current {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub fn close_done(removed: Removed) -> CloseResult {
    if removed == Removed::Missing {
        return CloseResult::None;
    }
    if removed == Removed::Last {
        return CloseResult::Last;
    }
    CloseResult::Ok
}

pub fn quiet_here(opened: bool, created: bool) -> bool {
    opened && !created
}

pub fn quiet_brief(new_set: Option<usize>, current_set: usize) -> usize {
    match new_set {
        Some(id) => id,
        None => current_set,
    }
}

pub fn named_start(facts: &NamedFacts) -> Step {
    if !facts.valid {
        return Step::Changed;
    }
    if facts.here {
        return Step::Focused;
    }
    if facts.elsewhere {
        return Step::Elsewhere;
    }
    if facts.terminal {
        return Step::Kept(KeptReason::Terminal);
    }
    if !facts.current {
        return Step::PlaceInSet;
    }
    if !facts.available {
        return Step::Changed;
    }
    Step::PlaceQuietly
}

pub fn named_available(panes: &[Pane], at: Option<usize>) -> bool {
    match at {
        None => false,
        Some(i) => {
            if i >= panes.len() {
                return false;
            }
            let p = &panes[i];
            !p.terminal && p.showing_new && !p.focused && !p.typed && !p.budget
        }
    }
}

pub fn named_done(placed: bool) -> Step {
    if placed {
        return Step::Opened;
    }
    Step::Changed
}

pub fn brief_field(current: bool, live: usize, saved: usize) -> usize {
    if current {
        return live;
    }
    saved
}

pub fn leaf_shown(leaves: &[SavedLeaf]) -> bool {
    let mut i = 0;
    while i < leaves.len() {
        if leaves[i].chat || leaves[i].terminal {
            return true;
        }
        i += 1;
    }
    false
}

pub fn drop_start(current: bool, has_layout: bool, shown: bool) -> DropStep {
    if current {
        return DropStep::Here;
    }
    if !has_layout {
        return DropStep::Kept;
    }
    if shown {
        return DropStep::Focused;
    }
    DropStep::PlaceInSet
}

pub fn reveal_start(place_current: Option<bool>, terminal: bool) -> Step {
    match place_current {
        Some(current) => {
            if current {
                return Step::Open;
            }
            Step::SwitchSets
        }
        None => {
            if terminal {
                return Step::Open;
            }
            Step::LookUp
        }
    }
}
