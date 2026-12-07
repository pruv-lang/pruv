//! LMAP-TN hand Rust: Lair src/remote/phone-shapes.ts (0e7fe6e4b) text decisions. Same types, entries and loops as
//! root.pruv. Texts are UTF-8; JS `.length` units are counted from the bytes. Bytes are u8, positions usize.

pub enum StepStatus { Pending, Running, Done, Failed, Skipped, NotRun, Other(String) }
pub struct StepLine {
    pub number: usize, pub title: String, pub target: Option<String>, pub status: StepStatus, pub irreversible: bool,
    pub problem: Option<String>, pub result: Option<String>,
}
pub struct PreviewOut { pub lines: Vec<String>, pub used: usize }
pub enum RowStatus { Idle, Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown, Asking, Other(String) }
#[derive(Clone, Copy)]
pub enum WaitKind { Folder, Prep, Admin, EngineUpdate, Children }
#[derive(Clone, Copy)]
pub enum MemScope { Global, Project, Session }
#[derive(Clone, Copy)]
pub enum ResultKind { Failed, List, ListLog, Changed, ReadRevisions, ListCandidates, Other }
pub struct MemRef { pub source: Option<String>, pub owner: Option<String> }
#[derive(Clone, Copy)]
pub enum AKind { Approval, Question, Failed, Unknown, Held, Result, Delegation, Plan, Checks, Schedule, Sync, Budget, BrowserWait }
#[derive(Clone, Copy)]
pub enum SyncKind { Conflict, Failing }
pub struct KindRow { pub kind: AKind }
pub struct PItem { pub kind: AKind, pub schedule_id: Option<String>, pub sync: Option<SyncKind>, pub session_id: Option<String>, pub app_action: bool }
pub enum Branch { Schedule(String), SyncConflict(String), SyncFailing }
pub struct Problem { pub at: usize, pub branch: Branch, pub scrub: bool }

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

/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
}

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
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

/// text.length > max ? `${text.slice(0, max - 1)}…` : text. A cut inside a surrogate pair gives U+FFFD (KD-TN1).
fn cut(text: &str, max: usize) -> String {
    if units(text) <= max { return text.to_string(); }
    let b = text.as_bytes();
    let end = max - 1;
    let (mut used, mut off, mut split) = (0, 0, false);
    while off < b.len() {
        if used == end { break; }
        let w = width(b[off], b.len() - off);
        if w == 4 {
            if used + 1 == end { split = true; break; }
            used += 2;
        } else { used += 1; }
        off += w;
    }
    let mut out = text[..off].to_string();
    if split { out.push('\u{FFFD}'); }
    out.push('…');
    out
}

fn has_bold(t: &str) -> bool {
    t.as_bytes().windows(2).any(|w| w == b"**")
}

/// Copy of t without every non-overlapping `**` (left to right).
fn unbold(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::new();
    let (mut run, mut i) = (0, 0);
    while i < b.len() {
        if i + 1 < b.len() && b[i] == b'*' && b[i + 1] == b'*' {
            out.push_str(&t[run..i]);
            i += 2;
            run = i;
        } else { i += 1; }
    }
    out.push_str(&t[run..]);
    out
}

/// Byte count of the markdown prefix `#{1,6}\s+`, `[-*>]\s+` or `\d+\.\s+` of a trimmed line, 0 if none.
fn md_prefix(t: &[u8]) -> usize {
    let n = t.len();
    if n == 0 { return 0; }
    let c = t[0];
    let mut k = 0;
    if c == b'#' {
        while k < n && k < 7 && t[k] == b'#' { k += 1; }
        if k > 6 { return 0; }
    } else if c == b'-' || c == b'*' || c == b'>' {
        k = 1;
    } else if c.is_ascii_digit() {
        while k < n && t[k].is_ascii_digit() { k += 1; }
        if k >= n || t[k] != b'.' { return 0; }
        k += 1;
    } else { return 0; }
    if k >= n { return 0; }
    if space_at(t, k) == 0 { return 0; }
    while k < n {
        let w = space_at(t, k);
        if w == 0 { break; }
        k += w;
    }
    k
}

fn stripped(line: &str) -> &str {
    &line[md_prefix(line.as_bytes())..]
}

/// firstLine: the first non-blank line without its markdown mark and `**`, cut to max units.
pub fn first_line(text: &str, max: usize) -> String {
    for raw in text.split('\n') {
        let line = trimmed(raw);
        if !line.is_empty() {
            let body = stripped(line);
            if has_bold(body) { return cut(trimmed(&unbold(body)), max); }
            return cut(trimmed(body), max);
        }
    }
    String::new()
}

pub fn plan_step_line(step: &StepLine, ko: bool) -> String {
    let pick = |a: &'static str, b: &'static str| if ko { a } else { b };
    let mut out = format!("{}. {}", step.number, step.title);
    if let Some(target) = &step.target {
        if !target.is_empty() { out.push_str(" · "); out.push_str(target); }
    }
    out.push_str(" · ");
    match &step.status {
        StepStatus::Pending => out.push_str(pick("대기", "waiting")),
        StepStatus::Running => out.push_str(pick("실행 중", "running")),
        StepStatus::Done => out.push_str(pick("완료", "done")),
        StepStatus::Failed => out.push_str(pick("실패", "failed")),
        StepStatus::Skipped => out.push_str(pick("건너뜀", "skipped")),
        StepStatus::NotRun => out.push_str(pick("실행 안 함", "not run")),
        StepStatus::Other(raw) => if raw.len() <= 100000 { out.push_str(raw) },
    }
    if step.irreversible {
        out.push_str(" · ");
        out.push_str(pick("되돌릴 수 없음", "cannot be undone"));
    }
    if let Some(problem) = &step.problem {
        if !problem.is_empty() {
            out.push_str(" · ");
            out.push_str(pick("문제", "problem"));
            out.push_str(": ");
            out.push_str(&first_line(problem, 160));
        }
    }
    if let Some(result) = &step.result {
        if !result.is_empty() {
            out.push_str(" · ");
            out.push_str(&first_line(result, 160));
        }
    }
    cut(&out, 300)
}

/// Does the word occur at byte i of t (fold: ASCII case-insensitive, the word is given in lower case)?
fn word_at(t: &[u8], i: usize, w: &str, fold: bool) -> bool {
    let w = w.as_bytes();
    if w.len() > t.len() - i { return false; }
    w.iter().enumerate().all(|(k, &want)| (if fold { t[i + k].to_ascii_lowercase() } else { t[i + k] }) == want)
}

/// PLAN_PREVIEW_KEEP: /커밋|commit|방식|method|message|기준|base|원본|source|경로|path|→|버립니다|지웁니다|discard|delete/i
fn keep_word(raw: &str) -> bool {
    const WORDS: [(&str, bool); 16] = [
        ("커밋", false), ("commit", true), ("방식", false), ("method", true), ("message", true), ("기준", false),
        ("base", true), ("원본", false), ("source", true), ("경로", false), ("path", true), ("→", false),
        ("버립니다", false), ("지웁니다", false), ("discard", true), ("delete", true),
    ];
    let b = raw.as_bytes();
    (0..b.len()).any(|i| WORDS.iter().any(|&(w, fold)| word_at(b, i, w, fold)))
}

pub fn keeps_line(action: &str, raw: &str) -> bool {
    (action == "request.worktree-merge" || action == "request.add-project") && keep_word(raw)
}

/// Units of a preview line `   ` + firstLine(raw, keep ? 120 : 200), plus the newline.
fn preview_size(raw: &str, keep: bool) -> usize {
    let line = first_line(raw, if keep { 120 } else { 200 });
    (units(&line) + 4).min(1000000)
}

pub fn plan_preview_keep_size(action: &str, preview: &[String]) -> usize {
    preview.iter().filter(|raw| raw.len() <= 1000000 && keeps_line(action, raw)).map(|raw| preview_size(raw, true)).sum()
}

/// planPreviewLines: keep lines always; other lines while the room (min(600, budget)) lasts; a note when any was dropped.
pub fn plan_preview_lines(action: &str, preview: &[String], budget: i64, ko: bool) -> PreviewOut {
    let room = budget.clamp(0, 600) as usize;
    let (mut lines, mut used, mut trimmed) = (Vec::new(), 0, false);
    for raw in preview {
        if raw.len() > 1000000 { continue; }
        let keep = keeps_line(action, raw);
        let line = format!("   {}", first_line(raw, if keep { 120 } else { 200 }));
        let size = units(&line) + 1;
        if keep { lines.push(line); }
        else if size <= room - used { lines.push(line); used += size; }
        else { trimmed = true; }
    }
    if trimmed { lines.push((if ko { "   … (미리보기 줄임)" } else { "   … (preview shortened)" }).to_string()); }
    PreviewOut { lines, used }
}

/// phoneCommandText: join lines with \n while 1420 units last, then an ending line with the rest count.
pub fn phone_command_text(lines: &[String], ko: bool) -> String {
    let mut out = String::new();
    let mut size = 0;
    for (i, line) in lines.iter().enumerate() {
        let u = if line.len() <= 5000 { units(line) } else { 2000 };
        if line.len() > 5000 || u > 1419 || size + u + 1 > 1420 {
            let rest = lines.len() - i;
            if i > 0 { out.push('\n'); }
            if ko { out.push_str(&format!("… {rest}줄 더 있습니다. PC 의 Lair 앱에서 확인하세요.")); }
            else { out.push_str(&format!("… {rest} more {}. Check them in the Lair app on the PC.", if rest == 1 { "line" } else { "lines" })); }
            return out;
        }
        if i > 0 { out.push('\n'); }
        out.push_str(line);
        size += u + 1;
    }
    out
}

/// statusText: the closed status words, `waiting-approval` with a pending question is Asking, anything else stays raw.
pub fn status_word(status: &str, asking: bool) -> RowStatus {
    match status {
        "waiting-approval" if asking => RowStatus::Asking,
        "idle" => RowStatus::Idle,
        "running" => RowStatus::Running,
        "waiting-approval" => RowStatus::WaitingApproval,
        "stopping" => RowStatus::Stopping,
        "completed" => RowStatus::Completed,
        "failed" => RowStatus::Failed,
        "interrupted" => RowStatus::Interrupted,
        "unknown" => RowStatus::Unknown,
        other => RowStatus::Other(other.to_string()),
    }
}

/// waitKindOf: prep, children, engine update, admin, then the folder wait.
pub fn wait_kind(prep: bool, children: bool, engine_update: bool, admin: bool) -> WaitKind {
    if prep { WaitKind::Prep }
    else if children { WaitKind::Children }
    else if engine_update { WaitKind::EngineUpdate }
    else if admin { WaitKind::Admin }
    else { WaitKind::Folder }
}

fn in_hidden(hidden: &[String], id: &str) -> bool {
    hidden.iter().any(|h| h == id)
}

/// ownedByHidden: a session-scoped memory whose owner session is hidden on the phone.
pub fn owned_by_hidden(scope: MemScope, session_id: &Option<String>, hidden: &[String]) -> bool {
    match (scope, session_id) {
        (MemScope::Session, Some(id)) => in_hidden(hidden, id),
        _ => false,
    }
}

/// memoryOwnerOf: the owner session id unless it is hidden (hidden ids are never sent).
pub fn memory_owner(session_id: &Option<String>, hidden: &[String]) -> Option<String> {
    session_id.as_ref().filter(|id| !in_hidden(hidden, id)).cloned()
}

/// memorySessionIds: the session ids a common-memory result points at (source then owner per row; the two
/// id-only kinds carry just the owner; other results carry none).
pub fn memory_session_ids(kind: ResultKind, rows: &[MemRef]) -> Vec<String> {
    let full = matches!(kind, ResultKind::Failed | ResultKind::List | ResultKind::ListLog | ResultKind::Changed);
    let owner_only = matches!(kind, ResultKind::ReadRevisions | ResultKind::ListCandidates);
    let mut out = Vec::new();
    for row in rows {
        if full { out.extend(row.source.iter().cloned()); }
        if full || owner_only { out.extend(row.owner.iter().cloned()); }
    }
    out
}

/// phoneAttention: positions of the items the phone sees (no schedule, no sync, browser waits only when asked).
pub fn phone_attention(kinds: &[KindRow], browser: bool) -> Vec<usize> {
    kinds.iter().enumerate().filter(|(_, row)| match row.kind {
        AKind::Schedule | AKind::Sync => false,
        AKind::BrowserWait => browser,
        _ => true,
    }).map(|(i, _)| i).collect()
}

/// attentionProblemsOf: schedule failures and sync problems the phone shows as problems (input order kept).
pub fn attention_problems(items: &[PItem]) -> Vec<Problem> {
    let mut out = Vec::new();
    for (at, item) in items.iter().enumerate() {
        match (&item.kind, &item.sync) {
            (AKind::Schedule, _) => if let Some(id) = item.schedule_id.as_ref().filter(|id| !id.is_empty()) {
                out.push(Problem { at, branch: Branch::Schedule(id.clone()), scrub: false });
            },
            (AKind::Sync, Some(SyncKind::Conflict)) => if let Some(id) = item.session_id.as_ref().filter(|id| !id.is_empty()) {
                out.push(Problem { at, branch: Branch::SyncConflict(id.clone()), scrub: true });
            },
            (AKind::Sync, Some(SyncKind::Failing)) => out.push(Problem { at, branch: Branch::SyncFailing, scrub: true }),
            _ => {}
        }
    }
    out
}

/// attentionDiffers: any waiting app-action approval makes the structured and plain texts differ.
pub fn attention_differs(items: &[PItem]) -> bool {
    items.iter().any(|item| item.app_action)
}

/// PATH_START lookbehind: start of text or one of white space, " ' ( : = [ , right before p.
fn behind_ok(t: &[u8], p: usize) -> bool {
    p == 0 || matches!(t[p - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') || space_before(t, 0, p) > 0
}

/// [A-Za-z][A-Za-z0-9+.-]*:// starting at p.
fn scheme_at(t: &[u8], p: usize) -> bool {
    if !t[p].is_ascii_alphabetic() { return false; }
    let mut j = p + 1;
    while j < t.len() && (t[j].is_ascii_alphanumeric() || matches!(t[j], b'+' | b'.' | b'-')) { j += 1; }
    j + 2 < t.len() && &t[j..j + 3] == b"://"
}

/// One of: scheme://, X:/ or X:\, two backslashes, ~/, or / followed by a non-space.
fn path_at(t: &[u8], p: usize) -> bool {
    let c = t[p];
    if c.is_ascii_alphabetic() {
        return scheme_at(t, p) || (p + 2 < t.len() && t[p + 1] == b':' && matches!(t[p + 2], b'/' | b'\\'));
    }
    match c {
        b'\\' => p + 1 < t.len() && t[p + 1] == b'\\',
        b'~' => p + 1 < t.len() && t[p + 1] == b'/',
        b'/' => p + 1 < t.len() && space_at(t, p + 1) == 0,
        _ => false,
    }
}

fn find_start(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    (0..b.len()).find(|&p| behind_ok(b, p) && path_at(b, p))
}

/// Index of the closing char for a path that starts at p inside ( ) with nesting, or inside matching quotes.
fn close_end(t: &str, p: usize, q: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &c) in t.as_bytes().iter().enumerate().skip(p) {
        if q == b')' {
            if c == b'(' { depth += 1; }
            else if c == b')' {
                if depth == 0 { return Some(i); }
                depth -= 1;
            }
        } else if c == q { return Some(i); }
    }
    None
}

/// head = text before p with trailing white space and " ' ( : = [ , removed.
fn head_end(t: &[u8], p: usize) -> usize {
    let mut e = p;
    while e > 0 {
        let sb = space_before(t, 0, e);
        if sb > 0 { e -= sb; }
        else if matches!(t[e - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') { e -= 1; }
        else { return e; }
    }
    e
}

/// scrub: cut paths and addresses out of free text (at most 20 passes).
pub fn scrub(text: &str) -> String {
    let mut out = text.to_string();
    for _ in 0..20 {
        let Some(p) = find_start(&out) else { return out };
        let q = match p.checked_sub(1).map(|i| out.as_bytes()[i]) {
            Some(b'(') => Some(b')'),
            Some(b @ (b'"' | b'\'')) => Some(b),
            _ => None,
        };
        if let Some(end) = q.and_then(|q| close_end(&out, p, q)) {
            out = format!("{}경로는 그 컴퓨터에서 확인{}", &out[..p], &out[end..]);
            continue;
        }
        let h = head_end(out.as_bytes(), p);
        let sep = if h > 0 { " " } else { "" };
        return format!("{}{sep}(경로·주소는 그 컴퓨터에서 확인해 줘)", &out[..h]);
    }
    out
}
