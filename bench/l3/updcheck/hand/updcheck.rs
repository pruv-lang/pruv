//! LMAP-TV hand Rust: Lair src/server/update.ts (813f560de) history merge, failed-release lookup, flag verdicts, check
//! message, supplement test, settle / stuck picks. Same types, entries and loops as root.pruv. Texts are UTF-8; JS
//! `.length` units are counted from the bytes. Bytes are u8, positions usize.

#[derive(Clone, Copy, PartialEq)]
pub enum Res { Healthy, Switched, RolledBack, Stuck, Aborted }
#[derive(Clone, Copy, PartialEq)]
pub enum Phase { Prepared, Draining, BackedUp, Switched, Restarting, Healthy, RolledBack, Stuck, Aborted }
pub struct HEntry { pub id: Option<String>, pub at: String, pub to_release: i64, pub to_build: String }
pub struct Failed { pub release: i64, pub build: String }
pub struct HistPlan { pub keep: Vec<usize>, pub add_failed: bool }
#[derive(Clone, Copy, PartialEq)]
pub enum HistSource { Read, Fresh }
#[derive(Clone, Copy, PartialEq)]
pub enum Supplement { Skip, Add, AddFailed }
pub enum FlagVal { Absent, True, Text(String) }
pub enum FlagOut { Absent, Given(String), Bad }
#[derive(Clone, Copy, PartialEq)]
pub enum CheckMsg { Latest, NoAsset, Skipped, Newer }
#[derive(Clone, Copy, PartialEq)]
pub enum Prune { Skip, ToAndFrom, FromOnly }
pub struct SettlePick { pub phase: Phase, pub prune: Prune }
#[derive(Clone, Copy, PartialEq)]
pub enum Backup { Recorded, Missing }
#[derive(Clone, Copy, PartialEq)]
pub enum Service { Left, Stopped }
pub struct StuckPick { pub backup: Backup, pub service: Service, pub failed_reason: String }
#[derive(Clone, Copy, PartialEq)]
pub enum JState { Absent, Open, Settled }
pub struct Describe { pub last: Option<usize>, pub unfinished: bool }
#[derive(Clone, Copy, PartialEq)]
pub enum Sub { Check, Apply, Recover, Usage }

/// HISTORY_KEEP: the new entry is appended after the kept rows, so at most this many old rows stay.
fn keep_old() -> usize { 49 }

/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
}

/// Byte length of a JS white space / line terminator char starting at k, 0 if none.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

/// JS `trim()`.
fn trimmed(t: &str) -> &str {
    let b = t.as_bytes();
    let mut lo = 0;
    while lo < b.len() {
        let w = space_at(b, lo);
        if w == 0 { break; }
        lo += w;
    }
    let mut hi = b.len();
    while hi > lo {
        let w = space_before(b, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    &t[lo..hi]
}

// ------------------------------------------------------------------ node:path posix resolve of an absolute path
// (bench/l3/relocrows, copied with the helpers it calls)
fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

fn seg_end(p: &[u8], windows: bool, i: usize) -> usize {
    let mut j = i;
    while j < p.len() && !is_sep(windows, p[j]) {
        j += 1;
    }
    j
}

fn is_dotdot(p: &[u8], a: usize, b: usize) -> bool {
    b - a == 2 && p[a] == b'.' && p[a + 1] == b'.'
}

fn norm_spans(p: &[u8], above_root: bool, lo: &mut Vec<usize>, hi: &mut Vec<usize>) {
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = lo.len();
            if k > 0 && !is_dotdot(p, lo[k - 1], hi[k - 1]) {
                lo.truncate(k - 1);
                hi.truncate(k - 1);
            } else if above_root {
                lo.push(i);
                hi.push(e);
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            lo.push(i);
            hi.push(e);
        }
        i = e + 1;
    }
}

fn push_spans(mut out: String, p: &str, lo: &[usize], hi: &[usize]) -> String {
    let mut k = 0;
    while k < lo.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[lo[k]..hi[k]]);
        k += 1;
    }
    out
}

/// posix.resolve of an absolute path: '/' and the normalized segments, no trailing '/'.
fn resolve_abs(p: &str) -> String {
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(p.as_bytes(), false, &mut lo, &mut hi);
    let out = String::from("/");
    push_spans(out, p, &lo, &hi)
}

// ------------------------------------------------------------------ readHistory / recordHistory / isFailedRelease
/// readHistory: the file value is used only when `entries` and `failed` are both arrays.
pub fn history_source(has_value: bool, entries_array: bool, failed_array: bool) -> HistSource {
    if has_value && entries_array && failed_array { HistSource::Read } else { HistSource::Fresh }
}

/// recordHistory filter: the new entry replaces an old row of the same id (a new entry without an id replaces none).
/// An empty new id counts as absent (`!entry.id`).
fn replaced(entries: &[HEntry], i: usize, entry_id: &Option<String>) -> bool {
    match entry_id {
        Some(id) => !id.is_empty() && entries[i].id.as_deref() == Some(id.as_str()),
        None => false,
    }
}

/// recordHistory: old rows to keep (same id as the new entry dropped, last HISTORY_KEEP - 1 rows) and whether the
/// failed row (0 or 1 rows in `new_failed`) is added (no row with the same release and build yet).
pub fn history_plan(entries: &[HEntry], entry_id: &Option<String>, failed: &[Failed], new_failed: &[Failed]) -> HistPlan {
    let mut kept: usize = 0;
    let mut i = 0;
    while i < entries.len() {
        if !replaced(entries, i, entry_id) { kept += 1; }
        i += 1;
    }
    let skip = kept.saturating_sub(keep_old());
    let mut keep: Vec<usize> = Vec::with_capacity(kept - skip);
    let mut seen: usize = 0;
    i = 0;
    while i < entries.len() {
        if !replaced(entries, i, entry_id) {
            if seen >= skip { keep.push(i); }
            seen += 1;
        }
        i += 1;
    }
    let mut add_failed = false;
    if let Some(row) = new_failed.first() {
        let mut dup = false;
        let mut k = 0;
        while k < failed.len() {
            if failed[k].release == row.release && failed[k].build == row.build { dup = true; break; }
            k += 1;
        }
        add_failed = !dup;
    }
    HistPlan { keep, add_failed }
}

/// isFailedRelease: first failed row of that release (and build, when given).
pub fn failed_release(failed: &[Failed], release: i64, build: &Option<String>) -> Option<usize> {
    let mut i = 0;
    while i < failed.len() {
        if failed[i].release == release {
            match build {
                Some(b) => { if failed[i].build == *b { return Some(i); } }
                None => return Some(i),
            }
        }
        i += 1;
    }
    None
}

/// describeUpdateState: last history row and whether a journal is still open.
pub fn describe_pick(entries: usize, journal: JState) -> Describe {
    Describe { last: entries.checked_sub(1), unfinished: journal == JState::Open }
}

/// shq: single-quoted for a shell; an inner `'` becomes `'\''` (runs between quotes are copied whole).
pub fn shq(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::from("'");
    let mut run = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\'' {
            out.push_str(&s[run..i]);
            out.push_str("'\\''");
            run = i + 1;
        }
        i += 1;
    }
    out.push_str(&s[run..]);
    out.push('\'');
    out
}

/// The recover command text of an open journal.
pub fn recover_text(data_dir: &str) -> String {
    let mut out = String::from("lair host update recover --data-dir=");
    out.push_str(&shq(data_dir));
    out
}

// ------------------------------------------------------------------ flags
fn is_absolute(t: &str) -> bool {
    t.as_bytes().first() == Some(&b'/')
}

/// requireDataDir: a non-blank absolute path, trimmed. No flag, `true` or blank text is refused.
pub fn data_dir_flag(v: &FlagVal) -> FlagOut {
    match v {
        FlagVal::Text(t) => {
            let trimmed = trimmed(t);
            if trimmed.is_empty() || !is_absolute(t) { return FlagOut::Bad; }
            FlagOut::Given(trimmed.to_string())
        }
        _ => FlagOut::Bad,
    }
}

/// feedFlag: absent stays absent; `true` or blank text is refused; else the trimmed text.
pub fn feed_flag(v: &FlagVal) -> FlagOut {
    match v {
        FlagVal::Absent => FlagOut::Absent,
        FlagVal::True => FlagOut::Bad,
        FlagVal::Text(t) => {
            let trimmed = trimmed(t);
            if trimmed.is_empty() { return FlagOut::Bad; }
            FlagOut::Given(trimmed.to_string())
        }
    }
}

/// absoluteFlag: absent stays absent; `true` or a relative path is refused; else the resolved path.
/// A path longer than 4,000,000 bytes is refused (KD-TV3: far above any argv limit).
pub fn absolute_flag(v: &FlagVal) -> FlagOut {
    match v {
        FlagVal::Absent => FlagOut::Absent,
        FlagVal::True => FlagOut::Bad,
        FlagVal::Text(t) => {
            if t.len() > 4_000_000 || !is_absolute(t) { return FlagOut::Bad; }
            FlagOut::Given(resolve_abs(t))
        }
    }
}

// ------------------------------------------------------------------ check / settle / stuck / supplement / dispatch
/// cmdCheck message pick.
pub fn check_message(has_asset: bool, key_listed: bool, failed: bool) -> CheckMsg {
    if !has_asset {
        if key_listed { CheckMsg::Latest } else { CheckMsg::NoAsset }
    } else if failed {
        CheckMsg::Skipped
    } else {
        CheckMsg::Newer
    }
}

/// settle: the journal phase of a result and which release folders the prune keeps.
pub fn settle_pick(result: Res) -> SettlePick {
    match result {
        Res::Healthy => SettlePick { phase: Phase::Healthy, prune: Prune::ToAndFrom },
        Res::Switched => SettlePick { phase: Phase::Switched, prune: Prune::Skip },
        Res::RolledBack => SettlePick { phase: Phase::RolledBack, prune: Prune::FromOnly },
        Res::Stuck => SettlePick { phase: Phase::Stuck, prune: Prune::Skip },
        Res::Aborted => SettlePick { phase: Phase::Aborted, prune: Prune::Skip },
    }
}

/// reason.slice(0, 200) in UTF-16 units. A cut inside a surrogate pair gives U+FFFD (KD-TV2).
fn slice_200(text: &str) -> String {
    let b = text.as_bytes();
    let (mut used, mut off, mut split) = (0, 0, false);
    while off < b.len() {
        if used == 200 { break; }
        let w = width(b[off], b.len() - off);
        if w == 4 {
            if used + 1 == 200 { split = true; break; }
            used += 2;
        } else { used += 1; }
        off += w;
    }
    let mut out = text[..off].to_string();
    if split { out.push('\u{FFFD}'); }
    out
}

/// stuck: whether the journal has a backup, whether the service was left running, and the failed-row reason.
pub fn stuck_pick(has_backup: bool, left: bool, reason: &str) -> StuckPick {
    StuckPick {
        backup: if has_backup { Backup::Recorded } else { Backup::Missing },
        service: if left { Service::Left } else { Service::Stopped },
        failed_reason: slice_200(reason),
    }
}

/// supplementHistory test: a settled journal phase with no history row of that id (or an id-less legacy row of the
/// same release and build from `started_at` on) is added; only a rolled-back one also adds the failed row.
pub fn supplement(phase: Phase, id: &str, to_release: i64, to_build: &str, started_at: &str, entries: &[HEntry]) -> Supplement {
    if !matches!(phase, Phase::Healthy | Phase::Switched | Phase::RolledBack | Phase::Aborted) { return Supplement::Skip; }
    let mut has = false;
    let mut i = 0;
    while i < entries.len() {
        let e = &entries[i];
        let same = match &e.id {
            Some(x) => x == id,
            None => e.to_release == to_release && e.to_build == to_build && e.at.as_str() >= started_at,
        };
        if same { has = true; break; }
        i += 1;
    }
    if has { return Supplement::Skip; }
    if phase == Phase::RolledBack { Supplement::AddFailed } else { Supplement::Add }
}

/// cmdUpdate subcommand pick.
pub fn subcommand(s: &Option<String>) -> Sub {
    match s.as_deref() {
        Some("check") => Sub::Check,
        Some("apply") => Sub::Apply,
        Some("recover") => Sub::Recover,
        _ => Sub::Usage,
    }
}
