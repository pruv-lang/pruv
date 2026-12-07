#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TsPhase {
    Missing,
    Stopped,
    NeedsLogin,
    NeedsMachineAuth,
    Ready,
    On,
    Conflict,
    NeedsApproval,
    Denied,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Known,
    Reading,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyKind {
    Nothing,
    Command,
    OffCommand,
    Hint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    Blocked,
    Allowed,
    Force,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Free,
    Locked,
    Waiting,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Missing,
    Stopped,
    NeedsLogin,
    NeedsMachineAuth,
    Ready,
    ReadyAddress,
    On,
    OnNoAddress,
    NotOwned,
    Detail,
    Conflict,
    CommandBox,
    NeedsApproval,
    Denied,
    DeniedNoHint,
    Error,
    ErrorDetail,
    HumanBox,
    Download,
    Start,
    SignIn,
    Admin,
    TurnOn,
    TurnOff,
    OpenOnPort,
    Approval,
    Reopen,
    Quit,
    Copy,
    Reread,
}

pub struct TsState {
    pub has: bool,
    pub phase: TsPhase,
    pub serve_port: Option<i64>,
    pub owned: Option<bool>,
    pub suggested_port: Option<i64>,
    pub https_allowed: Option<bool>,
    pub address: Option<String>,
    pub command: String,
    pub off_command: String,
    pub existing_proxy: Option<String>,
    pub approval_url: Option<String>,
    pub hint: Option<String>,
    pub detail: Option<String>,
}

pub struct GateIn {
    pub has_deps: bool,
    pub has_state: bool,
    pub confirming: bool,
    pub flowing: bool,
    pub busy: bool,
    pub locked: bool,
}

pub struct UiIn {
    pub phase: TsPhase,
    pub locked: bool,
    pub flowing: bool,
    pub busy: bool,
    pub waiting: bool,
    pub has_box: bool,
    pub has_hint: bool,
    pub reading: bool,
    pub confirming: bool,
    pub has_address: bool,
    pub not_owned: bool,
    pub has_detail: bool,
    pub has_port: bool,
    pub has_approval: bool,
    pub has_up_hint: bool,
}

pub struct Wait {
    pub present: bool,
    pub expired: bool,
    pub can_reopen: bool,
}

pub struct Item {
    pub kind: ItemKind,
    pub disabled: bool,
    pub why: Why,
}

pub struct CopyTarget {
    pub kind: CopyKind,
    pub text: String,
}

use std::fmt::Write;

pub fn ts_phase(state: &TsState) -> Option<TsPhase> {
    if state.has { return Some(state.phase); }
    return None;
}

pub fn ts_is_on(state: &TsState) -> bool {
    return state.has && state.phase == TsPhase::On;
}

pub fn ts_address(state: TsState) -> Option<String> {
    if !state.has || state.phase != TsPhase::On { return None; }
    match state.address {
        Some(address) => {
            if !address.is_empty() { return Some(address); }
            return None;
        }
        None => { return None; }
    }
}

pub fn ts_suggested_port(state: &TsState) -> Option<i64> {
    if state.has && state.phase == TsPhase::Conflict { return state.suggested_port; }
    return None;
}

pub fn port_address(original: &str, origin: &str, parsed: bool, default_port: Option<i64>, port: i64) -> String {
    if !parsed || port < 0 || port > 65535 { return original.to_owned(); }
    let is_default;
    match default_port {
        Some(value) => { is_default = value == port; }
        None => { return original.to_owned(); }
    }
    let mut out = origin.to_owned();
    if !is_default {
        out.push_str(":");
        write!(out, "{port}").unwrap();
    }
    return out;
}

pub fn open_guard(gate: GateIn) -> Guard {
    if !gate.has_deps || !gate.has_state || gate.confirming || gate.flowing || gate.busy || gate.locked {
        return Guard::Blocked;
    }
    return Guard::Allowed;
}

pub fn off_guard(gate: GateIn, owned: Option<bool>) -> Guard {
    if open_guard(gate) == Guard::Blocked { return Guard::Blocked; }
    if owned == Some(false) { return Guard::Force; }
    return Guard::Allowed;
}

pub fn resume_human(has: bool, phase: TsPhase, same_generation: bool) -> Option<TsPhase> {
    if has && same_generation && (phase == TsPhase::Missing || phase == TsPhase::NeedsMachineAuth) {
        return Some(phase);
    }
    return None;
}

pub fn copy_target(state: TsState) -> CopyTarget {
    if state.has {
        match state.phase {
            TsPhase::Ready => { return CopyTarget { kind: CopyKind::Command, text: state.command }; }
            TsPhase::Conflict => { return CopyTarget { kind: CopyKind::Command, text: state.command }; }
            TsPhase::NeedsApproval => { return CopyTarget { kind: CopyKind::Command, text: state.command }; }
            TsPhase::On => { return CopyTarget { kind: CopyKind::OffCommand, text: state.off_command }; }
            TsPhase::Denied => {
                match state.hint {
                    Some(hint) => { return CopyTarget { kind: CopyKind::Hint, text: hint }; }
                    None => { return CopyTarget { kind: CopyKind::Command, text: state.command }; }
                }
            }
            _ => {}
        }
    }
    return CopyTarget { kind: CopyKind::Nothing, text: String::new() };
}

fn item(kind: ItemKind, why: Why) -> Item {
    return Item { kind, disabled: why != Why::Free, why };
}

pub fn row_kind(has: bool, reading: bool) -> RowKind {
    if has { return RowKind::Known; }
    if reading { return RowKind::Reading; }
    return RowKind::Unknown;
}

pub fn refresh_item(reading: bool) -> Item {
    let mut why = Why::Free;
    if reading { why = Why::Waiting; }
    return item(ItemKind::Reread, why);
}

pub fn describe(ui: UiIn) -> Vec<Item> {
    let mut out = Vec::new();
    let mut hold = Why::Free;
    if ui.locked || ui.flowing || (ui.waiting && !ui.has_box) { hold = Why::Held; }
    match ui.phase {
        TsPhase::Missing => { out.push(item(ItemKind::Missing, Why::Free)); }
        TsPhase::Stopped => { out.push(item(ItemKind::Stopped, Why::Free)); }
        TsPhase::NeedsLogin => { out.push(item(ItemKind::NeedsLogin, Why::Free)); }
        TsPhase::NeedsMachineAuth => { out.push(item(ItemKind::NeedsMachineAuth, Why::Free)); }
        TsPhase::Ready => {
            let mut kind = ItemKind::Ready;
            if ui.has_address { kind = ItemKind::ReadyAddress; }
            out.push(item(kind, Why::Free));
        }
        TsPhase::On => {
            let mut kind = ItemKind::OnNoAddress;
            if ui.has_address { kind = ItemKind::On; }
            out.push(item(kind, Why::Free));
            if ui.not_owned { out.push(item(ItemKind::NotOwned, Why::Free)); }
            if ui.has_detail { out.push(item(ItemKind::Detail, Why::Free)); }
        }
        TsPhase::Conflict => {
            out.push(item(ItemKind::Conflict, Why::Free));
            out.push(item(ItemKind::CommandBox, Why::Free));
        }
        TsPhase::NeedsApproval => { out.push(item(ItemKind::NeedsApproval, Why::Free)); }
        TsPhase::Denied => {
            let mut kind = ItemKind::DeniedNoHint;
            if ui.has_hint { kind = ItemKind::Denied; }
            out.push(item(kind, Why::Free));
            if ui.has_hint { out.push(item(ItemKind::CommandBox, Why::Free)); }
        }
        TsPhase::Error => {
            let mut kind = ItemKind::Error;
            if ui.has_detail { kind = ItemKind::ErrorDetail; }
            out.push(item(kind, Why::Free));
        }
    }
    if ui.has_up_hint && !ui.has_box && (ui.phase == TsPhase::Stopped || ui.phase == TsPhase::NeedsLogin) {
        out.push(item(ItemKind::Denied, Why::Free));
        out.push(item(ItemKind::CommandBox, Why::Free));
    }
    if ui.has_box { out.push(item(ItemKind::HumanBox, Why::Free)); }
    match ui.phase {
        TsPhase::Missing => { if !ui.has_box { out.push(item(ItemKind::Download, hold)); } }
        TsPhase::Stopped => { if !ui.has_box { out.push(item(ItemKind::Start, hold)); } }
        TsPhase::NeedsLogin => { if !ui.has_box { out.push(item(ItemKind::SignIn, hold)); } }
        TsPhase::NeedsMachineAuth => { if !ui.has_box { out.push(item(ItemKind::Admin, hold)); } }
        TsPhase::Ready => { out.push(item(ItemKind::TurnOn, hold)); }
        TsPhase::On => { out.push(item(ItemKind::TurnOff, hold)); }
        TsPhase::Conflict => { if ui.has_port { out.push(item(ItemKind::OpenOnPort, hold)); } }
        TsPhase::NeedsApproval => {
            if !ui.has_box {
                if ui.has_approval { out.push(item(ItemKind::Approval, Why::Free)); }
                out.push(item(ItemKind::Reopen, hold));
            }
        }
        _ => {}
    }
    return out;
}

pub fn menu_groups(ui: UiIn, has_deps: bool, has_state: bool, wait: Wait, copy_has_text: bool) -> Vec<Item> {
    let mut out = Vec::new();
    if !has_deps { return out; }
    let mut lock = Why::Free;
    if ui.busy || ui.reading || ui.confirming || ui.flowing { lock = Why::Waiting; }
    if ui.locked { lock = Why::Locked; }
    if wait.present {
        if !wait.expired && wait.can_reopen { out.push(item(ItemKind::Reopen, Why::Free)); }
        out.push(item(ItemKind::Quit, Why::Free));
    } else if has_state {
        let mut other = lock;
        if ui.waiting { other = Why::Waiting; }
        match ui.phase {
            TsPhase::Missing => { out.push(item(ItemKind::Download, other)); }
            TsPhase::Stopped => { out.push(item(ItemKind::Start, other)); }
            TsPhase::NeedsLogin => { out.push(item(ItemKind::SignIn, other)); }
            TsPhase::NeedsMachineAuth => { out.push(item(ItemKind::Admin, other)); }
            TsPhase::Ready => { out.push(item(ItemKind::TurnOn, other)); }
            TsPhase::NeedsApproval => { out.push(item(ItemKind::Reopen, other)); }
            TsPhase::On => { out.push(item(ItemKind::TurnOff, lock)); }
            TsPhase::Conflict => { if ui.has_port { out.push(item(ItemKind::OpenOnPort, other)); } }
            _ => {}
        }
        if copy_has_text { out.push(item(ItemKind::Copy, Why::Free)); }
    }
    out.push(refresh_item(ui.reading));
    return out;
}
