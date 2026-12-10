use std::collections::HashSet;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DownloadState { Progress, Paused, Interrupted, Done, Failed, Cancelled }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DownloadAction { Pause, Resume, Cancel, Show, Remove, ClearFinished }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NumberKind { NotNumber, NonFinite, Negative, Count }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FinishEvent { Completed, Cancelled, Interrupted }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Notice { Changed, Moved }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ControlVerdict { Done, Gone, Busy, Missing, Refused }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StateLabel { Progress, ProgressNoTotal, Paused, InterruptedResume, InterruptedNoResume, Done, Missing, Failed, Cancelled }

pub struct RawEntry {
    pub state: Option<DownloadState>,
    pub id: bool,
    pub name: bool,
    pub received: bool,
    pub started: bool,
    pub origin: bool,
    pub url_string: bool,
    pub url: String,
    pub path: bool,
    pub total: bool,
    pub ended: bool,
    pub session: bool,
    pub tab: bool,
}

pub struct Entry {
    pub state: DownloadState,
    pub origin: bool,
    pub url: bool,
    pub path: bool,
    pub total: bool,
    pub ended: bool,
    pub session: bool,
    pub tab: bool,
}

pub struct ControlFacts {
    pub action: DownloadAction,
    pub disposed: bool,
    pub found: bool,
    pub entry_live: bool,
    pub record_present: bool,
    pub state: DownloadState,
    pub has_path: bool,
    pub file_ok: bool,
    pub disposed_after: bool,
    pub can_resume: bool,
    pub item_ok: bool,
}

pub struct RowFacts {
    pub state: DownloadState,
    pub live: bool,
    pub can_resume: bool,
    pub missing: bool,
    pub web: bool,
    pub receive: bool,
}

pub struct RowButtons {
    pub pause: bool,
    pub resume: bool,
    pub cancel: bool,
    pub show: bool,
    pub remove: bool,
    pub receive: bool,
}

pub struct DlRow {
    pub scope: usize,
    pub id: i64,
    pub live: bool,
    pub started: i64,
}

pub fn version() -> i64 {
    1
}

pub fn save_ms() -> i64 {
    250
}

pub fn scope_limit() -> usize {
    100
}

pub fn total_limit() -> usize {
    2000
}

pub fn url_limit() -> usize {
    8192
}

pub fn is_state(state: Option<DownloadState>) -> bool {
    match state {
        Some(_) => true,
        None => false,
    }
}

pub fn is_count(kind: NumberKind) -> bool {
    kind == NumberKind::Count
}

fn url_fits(url: &str) -> bool {
    let bytes = url.as_bytes();
    let mut units = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 128 || byte >= 192 {
            units += 1;
        }
        if byte >= 240 {
            units += 1;
        }
        if units > url_limit() {
            return false;
        }
        i += 1;
    }
    true
}

fn stored_state(state: DownloadState) -> DownloadState {
    if state == DownloadState::Progress || state == DownloadState::Paused || state == DownloadState::Interrupted {
        return DownloadState::Interrupted;
    }
    state
}

pub fn read_entry(raw: &RawEntry) -> Option<Entry> {
    match raw.state {
        None => None,
        Some(state) => {
            if !raw.id || !raw.name || !raw.received || !raw.started {
                return None;
            }
            let url = raw.url_string && url_fits(&raw.url);
            Some(Entry {
                state: stored_state(state),
                origin: raw.origin,
                url,
                path: raw.path,
                total: raw.total,
                ended: raw.ended,
                session: raw.session,
                tab: raw.tab,
            })
        }
    }
}

pub fn total_of(bytes: i64) -> Option<i64> {
    if bytes > 0 {
        return Some(bytes);
    }
    None
}

pub fn refresh_state(interrupted: bool, paused: bool) -> DownloadState {
    if interrupted {
        return DownloadState::Interrupted;
    }
    if paused {
        return DownloadState::Paused;
    }
    DownloadState::Progress
}

pub fn refresh_notice(
    old_state: DownloadState,
    new_state: DownloadState,
    old_resume: bool,
    new_resume: bool,
    moved: bool,
    due: bool,
) -> Option<Notice> {
    if old_state != new_state || old_resume != new_resume {
        return Some(Notice::Changed);
    }
    if moved && due {
        return Some(Notice::Moved);
    }
    None
}

pub fn finish_state(event: FinishEvent) -> DownloadState {
    if event == FinishEvent::Completed {
        return DownloadState::Done;
    }
    if event == FinishEvent::Cancelled {
        return DownloadState::Cancelled;
    }
    DownloadState::Failed
}

pub fn finish_received(event: FinishEvent, previous: i64, item: i64) -> i64 {
    if event == FinishEvent::Completed || item >= previous {
        return item;
    }
    previous
}

pub fn control_code(f: &ControlFacts) -> ControlVerdict {
    if f.disposed {
        return ControlVerdict::Gone;
    }
    if f.action == DownloadAction::ClearFinished {
        return ControlVerdict::Done;
    }
    if !f.found {
        return ControlVerdict::Gone;
    }
    if f.action == DownloadAction::Remove {
        if f.entry_live {
            return ControlVerdict::Busy;
        }
        return ControlVerdict::Done;
    }
    if f.action == DownloadAction::Show {
        if f.state != DownloadState::Done || !f.has_path {
            return ControlVerdict::Refused;
        }
        if !f.file_ok {
            return ControlVerdict::Missing;
        }
        if f.disposed_after {
            return ControlVerdict::Gone;
        }
        return ControlVerdict::Done;
    }
    if !f.record_present || !f.entry_live {
        return ControlVerdict::Refused;
    }
    if f.action == DownloadAction::Pause && f.state != DownloadState::Progress {
        return ControlVerdict::Refused;
    }
    if f.action == DownloadAction::Resume && ((f.state != DownloadState::Paused && f.state != DownloadState::Interrupted) || !f.can_resume) {
        return ControlVerdict::Refused;
    }
    if !f.item_ok {
        return ControlVerdict::Refused;
    }
    ControlVerdict::Done
}

pub fn download_action_allowed(f: &RowFacts, a: DownloadAction) -> bool {
    if a == DownloadAction::Pause {
        return f.live && f.state == DownloadState::Progress;
    }
    if a == DownloadAction::Resume {
        return f.live && (f.state == DownloadState::Paused || f.state == DownloadState::Interrupted) && f.can_resume;
    }
    if a == DownloadAction::Cancel {
        return f.live;
    }
    if a == DownloadAction::Show {
        return f.state == DownloadState::Done && !f.missing;
    }
    if a == DownloadAction::Remove {
        return !f.live;
    }
    a == DownloadAction::ClearFinished
}

pub fn row_buttons(f: &RowFacts) -> RowButtons {
    let show = download_action_allowed(f, DownloadAction::Show);
    RowButtons {
        pause: download_action_allowed(f, DownloadAction::Pause),
        resume: download_action_allowed(f, DownloadAction::Resume),
        cancel: download_action_allowed(f, DownloadAction::Cancel),
        show: show && !f.web,
        remove: download_action_allowed(f, DownloadAction::Remove),
        receive: show && f.web && f.receive,
    }
}

pub fn finished(state: DownloadState) -> bool {
    state == DownloadState::Done || state == DownloadState::Failed || state == DownloadState::Cancelled
}

const KB: i64 = 1024;
const MB: i64 = 1024 * KB;
const MAX_BYTES: i64 = 9_007_199_254_740_991;

fn rounded_units(bytes: i64, unit: i64) -> i64 {
    (bytes + unit / 2) / unit
}

fn sized_text(bytes: i64) -> String {
    if bytes < 0 || bytes > MAX_BYTES {
        return String::from("invalid");
    }
    let mut out = String::new();
    if bytes < KB {
        write!(out, "{bytes}").unwrap();
    } else if bytes < MB {
        write!(out, "{}", rounded_units(bytes, KB)).unwrap();
        out.push_str("KB");
    } else if bytes < 10 * MB {
        let tenths = rounded_units(bytes * 10, MB);
        write!(out, "{}", tenths / 10).unwrap();
        out.push('.');
        out.push(char::from(b'0' + (tenths % 10) as u8));
        out.push_str("MB");
    } else {
        write!(out, "{}", rounded_units(bytes, MB)).unwrap();
        out.push_str("MB");
    }
    out
}

pub fn bytes_text(bytes: Option<i64>) -> String {
    match bytes {
        None => String::from("invalid"),
        Some(value) => sized_text(value),
    }
}

pub fn state_label(state: DownloadState, live: bool, can_resume: bool, missing: bool, has_total: bool) -> StateLabel {
    if state == DownloadState::Progress {
        if has_total {
            return StateLabel::Progress;
        }
        return StateLabel::ProgressNoTotal;
    }
    if state == DownloadState::Paused {
        return StateLabel::Paused;
    }
    if state == DownloadState::Interrupted {
        if live && can_resume {
            return StateLabel::InterruptedResume;
        }
        return StateLabel::InterruptedNoResume;
    }
    if state == DownloadState::Done {
        if missing {
            return StateLabel::Missing;
        }
        return StateLabel::Done;
    }
    if state == DownloadState::Failed {
        return StateLabel::Failed;
    }
    StateLabel::Cancelled
}

pub fn percent(received: f64, total: f64) -> f64 {
    let value = ((received / total) * 100.0).floor();
    if value > 100.0 {
        return 100.0;
    }
    value
}

// Row eviction.
fn scope_end(rows: &[DlRow], head: usize) -> usize {
    let mut end = head + 1;
    while end < rows.len() && rows[end].scope == rows[head].scope {
        end += 1;
    }
    end
}

fn scope_start(rows: &[DlRow], target: usize) -> usize {
    let mut head = 0;
    while head < rows.len() && rows[head].scope != target {
        head += 1;
    }
    head
}

fn started_no_later(rows: &[DlRow], a: usize, b: usize) -> bool {
    rows[a].started <= rows[b].started
}

fn stable_order(mut src: Vec<usize>, rows: &[DlRow]) -> Vec<usize> {
    let n = src.len();
    let mut width = 1;
    while width < n {
        let mut dst = Vec::with_capacity(n);
        let mut lo = 0;
        while lo < n {
            let mut mid = n;
            if lo + width < n {
                mid = lo + width;
            }
            let mut hi = n;
            if mid + width < n {
                hi = mid + width;
            }
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && started_no_later(rows, src[i], src[j])) {
                    dst.push(src[i]);
                    i += 1;
                } else {
                    dst.push(src[j]);
                    j += 1;
                }
            }
            lo = hi;
        }
        src = dst;
        width *= 2;
    }
    src
}

// Scopes are contiguous in insertion order. Each ID index identifies one (scope, ID) pair.
pub fn enforce_limits(rows: &[DlRow], target: usize, per_scope: usize, total_max: usize) -> Vec<usize> {
    let n = rows.len();
    let mut out = Vec::new();
    // Select rows first, then remove every row with a selected ID in original list order.
    let mut local = HashSet::new();
    let target_head = scope_start(rows, target);
    if target_head < n {
        let end = scope_end(rows, target_head);
        if end - target_head > per_scope {
            let mut excess = end - target_head - per_scope;
            let mut i = target_head;
            while i < end && excess > 0 {
                if !rows[i].live {
                    local.insert(rows[i].id);
                    excess -= 1;
                }
                i += 1;
            }
            i = target_head;
            while i < end {
                if local.contains(&rows[i].id) {
                    out.push(i);
                }
                i += 1;
            }
        }
    }
    if n - out.len() <= total_max {
        return out;
    }
    let excess = n - out.len() - total_max;

    let mut heads = Vec::with_capacity(n);
    let mut candidates = Vec::with_capacity(n);
    let mut head = 0;
    while head < n {
        let end = scope_end(rows, head);
        let mut i = head;
        while i < end {
            heads.push(head);
            if !rows[i].live && !local.contains(&rows[i].id) {
                candidates.push(i);
            }
            i += 1;
        }
        head = end;
    }
    let order = stable_order(candidates, rows);
    let mut selected = order.len();
    if excess < selected {
        selected = excess;
    }
    let mut global = HashSet::new();
    let mut i = 0;
    while i < selected {
        global.insert(rows[order[i]].id);
        i += 1;
    }
    // The first selected candidate for each scope determines its notification order.
    let mut notified = HashSet::new();
    i = 0;
    while i < selected {
        let start = heads[order[i]];
        if !notified.contains(&(start as i64)) {
            notified.insert(start as i64);
            let mut row = start;
            let end = scope_end(rows, row);
            while row < end {
                if global.contains(&rows[row].id) {
                    out.push(row);
                }
                row += 1;
            }
        }
        i += 1;
    }
    out
}
