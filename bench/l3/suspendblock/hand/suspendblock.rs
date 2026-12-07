// Hand Rust for Lair tab-revive.ts suspendBlock (5f14b25b): the first block reason, in the TS check order.
// The host (Electron side) reads the tab and its WebContents and passes plain facts by value; every fact is one
// operand of the TS conditions, in TS order. Counts are u32 (Pruv has no usize in an entry record).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuspendBlock { Gone, Visible, Opening, AgentCall, HumanTurn, RemoteLease, Capture, PageBusy, Input }

#[derive(Clone, Copy, Debug)]
pub struct TabFacts {
    pub closed: bool,
    pub suspended: bool,
    pub contents_gone: bool,
    pub shown: bool,
    pub visible: bool,
    pub last_shown: bool,
    pub starting: bool,
    pub reviving: bool,
    pub opening: bool,
    pub not_web_url: bool,
    pub calls: u32,
    pub active: u32,
    pub running: u32,
    pub has_run: bool,
    pub has_guard: bool,
    pub human: bool,
    pub takeover: bool,
    pub user_turn: bool,
    pub handoff: bool,
    pub dialog: bool,
    pub dialog_callback: bool,
    pub certificate: bool,
    pub picking: bool,
    pub pick_busy: bool,
    pub pick_timer: bool,
    pub board_area: bool,
    pub remote_lease: bool,
    pub parked: bool,
    pub parking: bool,
    pub capturing: u32,
    pub downloads: u32,
    pub loading: bool,
    pub contents_loading: bool,
    pub audible: bool,
    pub contents_audible: bool,
    pub media: bool,
    pub dispatching: u32,
    pub focused: bool,
    pub has_typed: bool,
    pub typed_doc: u32,
    pub doc: u32,
}

pub fn suspend_block(f: TabFacts) -> Option<SuspendBlock> {
    if f.closed || f.suspended || f.contents_gone {
        return Some(SuspendBlock::Gone);
    }
    if f.shown || f.visible || f.last_shown {
        return Some(SuspendBlock::Visible);
    }
    if f.starting || f.reviving || f.opening || f.not_web_url {
        return Some(SuspendBlock::Opening);
    }
    if f.calls > 0 || f.active > 0 || f.running > 0 || f.has_run || f.has_guard {
        return Some(SuspendBlock::AgentCall);
    }
    if f.human || f.takeover || f.user_turn || f.handoff || f.dialog || f.dialog_callback || f.certificate
        || f.picking || f.pick_busy || f.pick_timer || f.board_area
    {
        return Some(SuspendBlock::HumanTurn);
    }
    if f.remote_lease {
        return Some(SuspendBlock::RemoteLease);
    }
    if f.parked || f.parking || f.capturing > 0 {
        return Some(SuspendBlock::Capture);
    }
    if f.downloads > 0 || f.loading || f.contents_loading || f.audible || f.contents_audible || f.media {
        return Some(SuspendBlock::PageBusy);
    }
    if f.dispatching > 0 || f.focused || (f.has_typed && f.typed_doc == f.doc) {
        return Some(SuspendBlock::Input);
    }
    None
}
