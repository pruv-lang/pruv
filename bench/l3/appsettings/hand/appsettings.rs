#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval { Full, Ask, Plan }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MentionKind { File, Chat, Tab, Mcp, Changes, Terminal, Note, Board, Clipboard }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyPaneOpen { Grow, Sidebar, NewSet }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnableVerdict { Same, LastEngine, Save }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsentPlan { ForgetOnly, ClearAndAsk, Clear, Record, KeepAndSave, KeepOnly }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit { Keep, Set, Delete }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatVerdict { Save, EngineOff, AccountUnavailable, RemovedLogin }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountEdit { Keep, Set, Delete }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineFlag { pub engine: Engine, pub on: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick { pub engine: Engine, pub saved: bool }
pub struct AcctPick { pub engine: Engine, pub account: Option<String>, pub account_engine: Option<Engine> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoIn { pub cur_on: bool, pub has_on: bool, pub on: bool, pub has_engine: bool, pub engine: Engine, pub has_enabled: bool, pub enabled: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoPlan { pub noop: bool, pub delete: bool, pub on: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApprovalIn { pub approval: Approval, pub consent: bool, pub has_consent: bool, pub saved: Option<Approval>, pub answered: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApprovalPlan { pub keep_user_consent: bool, pub noop: bool, pub consent_now: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenRow { pub kind: MentionKind }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewIn { pub change_marks: Option<bool>, pub empty_pane_open: Option<EmptyPaneOpen>, pub has_hidden: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Views { pub change_marks: bool, pub empty_pane_open: EmptyPaneOpen, pub auto_compact: Option<i64>, pub phone: Option<i64>, pub output_folder_off: bool }
struct ViewDefaults { change_marks: bool, empty_pane_open: EmptyPaneOpen }
pub struct ViewOptions { pub change_marks: bool, pub empty_pane_open: EmptyPaneOpen, pub hidden: Vec<HiddenRow> }
pub struct AppViews { pub view: Views, pub engine_enabled: Vec<bool>, pub output_root: bool, pub worktree_root: bool, pub answer_detail: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewPlan { pub change_marks: Edit, pub empty_pane_open: Edit, pub hidden: Edit }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatIn { pub engine_on: bool, pub account_edit: AccountEdit, pub account_pickable: bool, pub account_matches: bool, pub account_nonempty: bool, pub had_account: bool, pub removed_login: bool, pub keep_effort: bool, pub keep_speed: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatPlan { pub verdict: ChatVerdict, pub account: Edit, pub effort: Edit, pub speed: Edit }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReleasePlan { pub record: Edit, pub show_after_update: Edit }

fn engines(i: usize) -> Engine {
    if i == 0 { return Engine::Codex; }
    if i == 1 { return Engine::Claude; }
    if i == 2 { return Engine::Agy; }
    if i == 3 { return Engine::Grok; }
    if i == 4 { return Engine::Opencode; }
    if i == 5 { return Engine::Kiro; }
    if i == 6 { return Engine::Qwen; }
    if i == 7 { return Engine::Gemini; }
    if i == 8 { return Engine::Copilot; }
    return Engine::Cursor;
}

fn engine_index(engine: Engine) -> usize {
    let mut i: usize = 0;
    while i < 10 {
        if engines(i) == engine { return i; }
        i = i + 1;
    }
    return 0;
}

pub fn engine_enabled_map(saved: &[EngineFlag]) -> Vec<bool> {
    let mut out: Vec<bool> = Vec::new();
    let mut i: usize = 0;
    while i < 10 {
        let mut on: bool = i < 4;
        let mut j: usize = 0;
        while j < saved.len() {
            if saved[j].engine == engines(i) {
                on = saved[j].on;
            }
            j = j + 1;
        }
        out.push(on);
        i = i + 1;
    }
    return out;
}

pub fn new_chat_engine(saved: Option<Engine>, on: &[bool]) -> Pick {
    match saved {
        Some(e) => { if on[engine_index(e)] { return Pick { engine: e, saved: true }; } },
        None => {},
    }
    let mut i: usize = 0;
    while i < 10 {
        if on[i] { return Pick { engine: engines(i), saved: false }; }
        i = i + 1;
    }
    return Pick { engine: Engine::Codex, saved: false };
}

pub fn kept_accounts(rows: &[AcctPick]) -> Vec<bool> {
    let mut out: Vec<bool> = Vec::new();
    let mut i: usize = 0;
    while i < rows.len() {
        let keep: bool = rows[i].account.is_none() || rows[i].account_engine == Some(rows[i].engine);
        out.push(keep);
        i = i + 1;
    }
    return out;
}

pub fn set_engine_enabled(on: &[bool], engine: Engine, enabled: bool) -> EnableVerdict {
    let at: usize = engine_index(engine);
    if on[at] == enabled { return EnableVerdict::Same; }
    if enabled { return EnableVerdict::Save; }
    let mut i: usize = 0;
    while i < 10 {
        if i != at && on[i] { return EnableVerdict::Save; }
        i = i + 1;
    }
    return EnableVerdict::LastEngine;
}

fn update_off_at(input: AutoIn, at: usize, i: usize, old: bool) -> bool {
    if input.has_engine && input.has_enabled && i == at { return !input.enabled; }
    return old;
}

pub fn auto_update(input: AutoIn, cur_off: &[bool]) -> AutoPlan {
    let mut on: bool = input.cur_on;
    if input.has_on { on = input.on; }
    let at: usize = engine_index(input.engine);
    let mut same: bool = on == input.cur_on;
    let mut any_off: bool = false;
    let mut i: usize = 0;
    while i < 10 {
        let old: bool = cur_off[i];
        let next: bool = update_off_at(input, at, i, old);
        same = same && old == next;
        any_off = any_off || next;
        i = i + 1;
    }
    return AutoPlan { noop: same, delete: !on && !any_off, on: on };
}

pub fn auto_update_off(input: AutoIn, cur_off: &[bool]) -> Vec<bool> {
    let at: usize = engine_index(input.engine);
    let mut out: Vec<bool> = Vec::new();
    let mut i: usize = 0;
    while i < 10 {
        out.push(update_off_at(input, at, i, cur_off[i]));
        i = i + 1;
    }
    return out;
}

pub fn approval_plan(input: ApprovalIn) -> ApprovalPlan {
    let consent_now: bool = input.consent && !input.has_consent;
    let keep: bool = input.approval == Approval::Full && input.consent && input.has_consent;
    let mut same: bool = false;
    match input.saved {
        Some(a) => { same = a == input.approval; },
        None => {},
    }
    return ApprovalPlan { keep_user_consent: keep, noop: same && !consent_now && input.answered, consent_now: consent_now };
}

pub fn consent_plan(on: bool, has_consent: bool, saved: Option<Approval>, answered: bool) -> ConsentPlan {
    if !on {
        let mut full: bool = true;
        match saved {
            Some(a) => { full = a == Approval::Full; },
            None => {},
        }
        if full { return ConsentPlan::ClearAndAsk; }
        if has_consent { return ConsentPlan::Clear; }
        return ConsentPlan::ForgetOnly;
    }
    if !has_consent { return ConsentPlan::Record; }
    if answered { return ConsentPlan::KeepOnly; }
    return ConsentPlan::KeepAndSave;
}

fn mention_kinds(i: usize) -> MentionKind {
    if i == 0 { return MentionKind::File; }
    if i == 1 { return MentionKind::Chat; }
    if i == 2 { return MentionKind::Tab; }
    if i == 3 { return MentionKind::Mcp; }
    if i == 4 { return MentionKind::Changes; }
    if i == 5 { return MentionKind::Terminal; }
    if i == 6 { return MentionKind::Note; }
    if i == 7 { return MentionKind::Board; }
    return MentionKind::Clipboard;
}

fn mention_name(kind: MentionKind) -> &'static str {
    match kind {
        MentionKind::File => { return "file"; },
        MentionKind::Chat => { return "chat"; },
        MentionKind::Tab => { return "tab"; },
        MentionKind::Mcp => { return "mcp"; },
        MentionKind::Changes => { return "changes"; },
        MentionKind::Terminal => { return "terminal"; },
        MentionKind::Note => { return "note"; },
        MentionKind::Board => { return "board"; },
        MentionKind::Clipboard => { return "clipboard"; },
    }
}

pub fn hidden_kinds(given: &[String]) -> Vec<HiddenRow> {
    let mut out: Vec<HiddenRow> = Vec::new();
    let mut i: usize = 0;
    while i < 9 {
        let name: &str = mention_name(mention_kinds(i));
        let mut j: usize = 0;
        let mut found: bool = false;
        while j < given.len() {
            if given[j] == name {
                found = true;
                break;
            }
            j = j + 1;
        }
        if found { out.push(HiddenRow { kind: mention_kinds(i) }); }
        i = i + 1;
    }
    return out;
}

pub fn auto_compact_default() -> i64 { 150000 }
pub fn legacy_percent_0() -> i64 { 50 }
pub fn legacy_tokens_0() -> i64 { 150000 }
pub fn legacy_percent_1() -> i64 { 70 }
pub fn legacy_tokens_1() -> i64 { 250000 }

pub fn effective_auto_compact(stored: Option<i64>) -> Option<i64> {
    match stored {
        Some(tokens) => {
            if tokens == 0 { return None; }
            return Some(tokens);
        },
        None => { return Some(auto_compact_default()); },
    }
}

pub fn auto_compact_to_phone(tokens: Option<i64>) -> Option<i64> {
    match tokens {
        Some(n) => {
            if n == legacy_tokens_0() { return Some(legacy_percent_0()); }
            if n == legacy_tokens_1() { return Some(legacy_percent_1()); }
            return Some(legacy_percent_0());
        },
        None => { return None; },
    }
}

fn view_defaults(input: ViewIn) -> ViewDefaults {
    let mut marks: bool = true;
    let mut pane: EmptyPaneOpen = EmptyPaneOpen::Grow;
    match input.change_marks {
        Some(on) => { marks = on; },
        None => {},
    }
    match input.empty_pane_open {
        Some(value) => { pane = value; },
        None => {},
    }
    return ViewDefaults { change_marks: marks, empty_pane_open: pane };
}

pub fn view_options_of(input: ViewIn, hidden: &[HiddenRow]) -> ViewOptions {
    let defaults = view_defaults(input);
    let mut rows = Vec::new();
    let mut i = 0;
    while i < hidden.len() {
        rows.push(HiddenRow { kind: hidden[i].kind });
        i += 1;
    }
    ViewOptions { change_marks: defaults.change_marks, empty_pane_open: defaults.empty_pane_open, hidden: rows }
}

pub fn view_options(input: ViewIn, stored_tokens: Option<i64>, off: bool) -> Views {
    let defaults: ViewDefaults = view_defaults(input);
    let tokens: Option<i64> = effective_auto_compact(stored_tokens);
    return Views { change_marks: defaults.change_marks, empty_pane_open: defaults.empty_pane_open, auto_compact: tokens, phone: auto_compact_to_phone(tokens), output_folder_off: off };
}

pub fn app_setting_views(input: ViewIn, stored_tokens: Option<i64>, off: bool, saved: &[EngineFlag], output_root: &str, worktree_root: &str, answer_detail: &str) -> AppViews {
    let view = view_options(input, stored_tokens, off);
    let enabled = engine_enabled_map(saved);
    AppViews { view, engine_enabled: enabled, output_root: !output_root.is_empty(),
        worktree_root: !worktree_root.is_empty(), answer_detail: !answer_detail.is_empty() }
}

pub fn set_view_options(input: ViewIn, hidden: &[HiddenRow]) -> ViewPlan {
    let mut marks: Edit = Edit::Keep;
    let mut pane: Edit = Edit::Keep;
    let mut kinds: Edit = Edit::Keep;
    match input.change_marks {
        Some(on) => {
            marks = Edit::Set;
            if on { marks = Edit::Delete; }
        },
        None => {},
    }
    match input.empty_pane_open {
        Some(value) => {
            pane = Edit::Set;
            if value == EmptyPaneOpen::Grow { pane = Edit::Delete; }
        },
        None => {},
    }
    if input.has_hidden {
        kinds = Edit::Set;
        if hidden.len() == 0 { kinds = Edit::Delete; }
    }
    return ViewPlan { change_marks: marks, empty_pane_open: pane, hidden: kinds };
}

pub fn set_new_chat_default(input: ChatIn) -> ChatPlan {
    let mut verdict: ChatVerdict = ChatVerdict::Save;
    let mut account: Edit = Edit::Keep;
    let mut present: bool = input.had_account;
    if !input.engine_on { verdict = ChatVerdict::EngineOff; }
    else if input.account_edit == AccountEdit::Set && (!input.account_pickable || !input.account_matches) {
        verdict = ChatVerdict::AccountUnavailable;
    } else {
        if input.account_edit == AccountEdit::Delete {
            account = Edit::Delete;
            present = false;
        } else if input.account_edit == AccountEdit::Set && input.account_nonempty {
            account = Edit::Set;
            present = true;
        }
        if !present && input.removed_login { verdict = ChatVerdict::RemovedLogin; }
    }
    if verdict != ChatVerdict::Save {
        return ChatPlan { verdict: verdict, account: Edit::Keep, effort: Edit::Keep, speed: Edit::Keep };
    }
    let mut effort: Edit = Edit::Delete;
    let mut speed: Edit = Edit::Delete;
    if input.keep_effort { effort = Edit::Set; }
    if input.keep_speed { speed = Edit::Set; }
    return ChatPlan { verdict: verdict, account: account, effort: effort, speed: speed };
}

pub fn set_release_notes_seen(current: &Option<String>, version: &str) -> Edit {
    match current {
        Some(value) => { if value == version { return Edit::Keep; } },
        None => {},
    }
    return Edit::Set;
}

pub fn set_release_notes_after_update(enabled: bool, has_rest: bool) -> ReleasePlan {
    if !enabled { return ReleasePlan { record: Edit::Set, show_after_update: Edit::Set }; }
    if has_rest { return ReleasePlan { record: Edit::Set, show_after_update: Edit::Delete }; }
    return ReleasePlan { record: Edit::Delete, show_after_update: Edit::Delete };
}

fn space_width(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    return 0;
}

fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    if space_width(text, hi - 1) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3) == 3 { return 3; }
    return 0;
}

fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start = start + width;
    }
    return start;
}

fn trim_end(text: &str, lo: usize, hi: usize) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end);
        if width == 0 { break; }
        end = end - width;
    }
    return end;
}

pub fn consent_by(by: &str) -> String {
    let n: usize = by.len();
    let start: usize = trim_start(by, 0, n);
    let end: usize = trim_end(by, start, n);
    if start == end { return "이 컴퓨터".to_owned(); }
    let bytes: &[u8] = by.as_bytes();
    let mut cut: usize = start;
    let mut i: usize = start;
    let mut units: usize = 0;
    while i < end {
        let b: u8 = bytes[i];
        if b < 128 || b >= 192 {
            let mut width: usize = 1;
            if b >= 240 { width = 2; }
            if units + width > 80 { break; }
            units = units + width;
        }
        i = i + 1;
        if by.is_char_boundary(i) { cut = i; }
    }
    if cut == start { return "이 컴퓨터".to_owned(); }
    return by[start..cut].to_owned();
}
