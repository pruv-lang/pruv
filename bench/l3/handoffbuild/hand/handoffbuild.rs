// Hand Rust for the pure text parts of Lair src/backend/handoff.ts (Lair commit 5f14b25b), written the way a Rust
// programmer would write it: enums, structs in Vec, Option, borrowed &str / &[T], usize. The host keeps existsSync
// (`gone`), asyncReplyDisplay (display text in), clipNotice (`clip_notice` text in), engine labels and the language
// choice (one borrowed `Labels`). Text is UTF-8 and every length is bytes (README KD-1); cuts land on char boundaries.
use std::collections::HashSet;

pub const HANDOFF_LIMIT: usize = 80_000;
pub const RETAIN_LINE_CHARS: usize = 500;
pub const TOOL_COUNT: usize = 20;
pub const TOOL_RESULT_CHARS: usize = 300;
pub const FILE_COUNT: usize = 20;
pub const NOTE_RESERVE: usize = 160;
pub const SUMMARY_LIMIT: usize = 16_000;
pub const SUMMARY_MIN_RECENT: usize = 10_000;
pub const SUMMARY_HEAD: usize = 120;
pub const CLIP_HEAD: usize = 2_000;
pub const ASKED_CHARS: usize = 300;
pub const ASKED_COUNT: usize = 10;
pub const RESTART_LAST_LIMIT: usize = 4_000;
pub const RESTART_DOCS: usize = 120;
pub const OPEN: &str = "<lair-context>";
pub const CLOSE: &str = "</lair-context>";
const TOOL_KINDS: [&str; 6] = ["command", "file-change", "tool", "web-search", "image", "agent"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Full, Delta }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status { Completed, Interrupted, Failed, Unknown, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SteerStatus { Sending, Accepted, Delivered, Unknown, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolStatus { Done, Declined, Failed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApprovalKind { Question, Command, BrowserOrigin, BrowserHandoff, McpTool, Elicitation, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApprovalStatus { Pending, Accepted, Declined, Expired, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChangeKind { Added, Deleted, Renamed, Modified }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileMode { Copy, Reference }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DocSource { Result, Attachment }

#[derive(Clone, Debug)]
pub struct Attachment<'a> { pub name: &'a str, pub path: &'a str, pub mode: FileMode, pub gone: bool }
#[derive(Clone, Debug)]
pub struct ChatRef<'a> { pub title: &'a str, pub missing: bool }
#[derive(Clone, Debug)]
pub struct Steer<'a> { pub status: SteerStatus, pub cancelled: bool, pub delivery: bool, pub text: &'a str, pub clip_notice: &'a str }
#[derive(Clone, Debug)]
pub struct Question<'a> { pub question: &'a str, pub answer: Option<&'a str> }
/// `target` is the field the host picked for the kind (command, origin ?? url, reason, `${server} ${message}`,
/// reason ?? details ?? cwd; empty when absent); `name` is the kind string for the `|| item.kind` fallback.
#[derive(Clone, Debug)]
pub struct Approval<'a> {
    pub kind: ApprovalKind, pub name: &'a str, pub status: ApprovalStatus, pub auto: bool, pub target: &'a str,
    pub questions: Vec<Question<'a>>,
}
#[derive(Clone, Debug)]
pub struct Tool<'a> { pub kind: &'a str, pub title: &'a str, pub status: ToolStatus, pub detail: Option<&'a str> }
#[derive(Clone, Debug)]
pub struct Change<'a> { pub path: &'a str, pub kind: ChangeKind, pub added: u64, pub removed: u64 }
#[derive(Clone, Debug, Default)]
pub struct Report<'a> { pub verified: Vec<&'a str>, pub unverified: Vec<&'a str>, pub remaining: Vec<&'a str> }

#[derive(Clone, Debug)]
pub struct Turn<'a> {
    pub prompt: &'a str,
    pub attachments: Vec<Attachment<'a>>,
    pub clip_notice: &'a str,
    pub delivery: Option<usize>,
    pub chat_refs: Vec<ChatRef<'a>>,
    pub steers: Vec<Steer<'a>>,
    pub app_exit: bool,
    pub dispatch_pending: bool,
    pub status: Status,
    pub error: Option<&'a str>,
    pub reply: &'a str,
    pub engine: Option<&'a str>,
    pub approvals: Vec<Approval<'a>>,
    pub activity: Vec<Tool<'a>>,
    pub changes: Vec<Change<'a>>,
    pub changes_dropped: usize,
    pub report: Option<Report<'a>>,
}

/// A summary to carry when older turns are left out (HandoffSummarySource; `engine` is the host's label).
#[derive(Clone, Debug)]
pub struct Source<'a> { pub engine: &'a str, pub after_index: usize, pub text: &'a str, pub summary: bool, pub skipped: usize }

#[derive(Clone, Debug)]
pub struct Doc<'a> { pub name: &'a str, pub path: &'a str, pub source: DocSource, pub mode: FileMode, pub gone: bool }

/// The language's fixed text (engine-text.ts `handoff`), template functions split into the pieces around their holes.
#[derive(Clone, Debug)]
pub struct Labels<'a> {
    pub intro: &'a str, pub delta_intro: &'a str, pub retained_head: &'a str,
    pub status_app_exit: &'a str, pub status_not_sent: &'a str, pub status_failed: &'a str, pub reason_sep: &'a str,
    pub status_close: &'a str, pub status_interrupted: &'a str, pub status_unknown: &'a str,
    pub tool_declined: &'a str, pub tool_failed: &'a str, pub more_pre: &'a str, pub more_post: &'a str,
    pub attached_pre: &'a str, pub refs_pre: &'a str, pub paren_close: &'a str,
    pub delivered_pre: &'a str, pub delivered_post: &'a str,
    pub user_line: &'a str, pub no_text_attach_only: &'a str,
    pub steer_pre: &'a str, pub steer_unknown: &'a str, pub steer_sep: &'a str,
    pub assistant_pre: &'a str, pub assistant_sep: &'a str, pub no_reply: &'a str,
    pub tool_summary_head: &'a str, pub changed_files_head: &'a str, pub report_head: &'a str,
    pub clip_pre: &'a str, pub clip_post: &'a str,
    pub file_copy: &'a str, pub file_reference: &'a str, pub file_result: &'a str, pub file_gone: &'a str,
    pub attached_line: &'a str, pub doc_line: &'a str,
    pub change_added: &'a str, pub change_deleted: &'a str, pub change_renamed: &'a str, pub change_modified: &'a str,
    pub verified: &'a str, pub unverified: &'a str, pub remaining: &'a str,
    pub asked_head: &'a str, pub approved_head: &'a str, pub ask_closed_no_answer: &'a str, pub ask_not_answered: &'a str,
    pub browser_handoff: &'a str, pub approval_allowed_auto: &'a str, pub approval_allowed: &'a str,
    pub approval_declined: &'a str, pub approval_closed: &'a str,
    pub summary_head_pre: &'a str, pub summary_head_close: &'a str, pub made_by_summary: &'a str, pub made_by_compact: &'a str,
    pub gap_pre: &'a str, pub gap_post: &'a str,
    pub omitted_pre: &'a str, pub omitted_post: &'a str,
    pub all_pre: &'a str, pub all_mid: &'a str, pub all_by: &'a str, pub all_dot: &'a str,
    pub part_pre: &'a str, pub part_mid: &'a str, pub part_end: &'a str,
}

/// The retained zone alone is over the handoff limit (HandoffTooLargeError).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TooLarge;

// ---------------------------------------------------------------- text helpers (bytes; README KD-1, KD-2)
fn is_space(b: u8) -> bool { matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') }

fn trim(s: &str) -> &str { s.trim_matches(|c: char| c.is_ascii() && is_space(c as u8)) }

/// `text.replace(/\s+/g, ' ').trim()`
fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for word in s.split(|c: char| c.is_ascii() && is_space(c as u8)).filter(|w| !w.is_empty()) {
        if !out.is_empty() { out.push(' '); }
        out.push_str(word);
    }
    out
}

/// the first `n` bytes, floored to a char boundary
fn head(s: &str, n: usize) -> &str {
    if n >= s.len() { return s; }
    let mut i = n;
    while !s.is_char_boundary(i) { i -= 1; }
    &s[..i]
}

/// the last `n` bytes, the start raised to a char boundary
fn tail(s: &str, n: usize) -> &str {
    if n >= s.len() { return s; }
    let mut i = s.len() - n;
    while !s.is_char_boundary(i) { i += 1; }
    &s[i..]
}

/// `text.slice(0, limit - 1) + '…'` when longer than `limit`
fn ellipsis(s: &str, limit: usize) -> String {
    if s.len() > limit { format!("{}…", head(s, limit - 1)) } else { s.to_string() }
}

/// `n.toLocaleString('en-US')`
fn grouped(out: &mut String, n: usize) {
    let digits = n.to_string();
    for (i, d) in digits.bytes().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 { out.push(','); }
        out.push(d as char);
    }
}

/// ASCII-case-insensitive `needle` at `at`
fn ci_at(s: &[u8], at: usize, needle: &[u8]) -> bool {
    at + needle.len() <= s.len() && s[at..at + needle.len()].eq_ignore_ascii_case(needle)
}

/// `/^\s*<lair-context>[\s\S]*?<\/lair-context>\s*/i` removed
pub fn strip(text: &str) -> &str {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() && is_space(b[i]) { i += 1; }
    if !ci_at(b, i, OPEN.as_bytes()) { return text; }
    let mut j = i + OPEN.len();
    while j < b.len() && !ci_at(b, j, CLOSE.as_bytes()) { j += 1; }
    if j >= b.len() { return text; }
    j += CLOSE.len();
    while j < b.len() && is_space(b[j]) { j += 1; }
    &text[j..]
}

/// RETAIN: `DECISION:|로 (?:정함|확정)|명시.{0,10}(?:금지|제약)|(?:하지 마|금지)`
pub fn retain(line: &str) -> bool {
    if line.contains("DECISION:") || line.contains("로 정함") || line.contains("로 확정") || line.contains("하지 마")
        || line.contains("금지") {
        return true;
    }
    // `명시.{0,10}금지` is covered by `금지`; `.{0,10}` counts UTF-16 units and stops at line terminators
    for (at, _) in line.match_indices("명시") {
        let rest = &line[at + "명시".len()..];
        let mut units = 0;
        for (k, c) in rest.char_indices() {
            if rest[k..].starts_with("제약") { return true; }
            if units == 10 || matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') { break; }
            units += c.len_utf16();
            if units > 10 { break; }
        }
    }
    false
}

fn sent(turn: &Turn) -> bool { !turn.app_exit && !turn.dispatch_pending }

fn first_line(text: Option<&str>) -> String {
    let line = trim(text.unwrap_or("")).split('\n').next().unwrap_or("");
    ellipsis(line, 200)
}

fn status_line(turn: &Turn, l: &Labels, out: &mut Vec<String>) {
    let with_reason = |pre: &str| {
        let reason = first_line(turn.error);
        if reason.is_empty() { format!("{pre}{}", l.status_close) } else { format!("{pre}{}{reason}{}", l.reason_sep, l.status_close) }
    };
    let line = if turn.app_exit { l.status_app_exit.to_string() }
        else if turn.dispatch_pending { with_reason(l.status_not_sent) }
        else if turn.status == Status::Interrupted { l.status_interrupted.to_string() }
        else if turn.status == Status::Failed { with_reason(l.status_failed) }
        else if turn.status == Status::Unknown { l.status_unknown.to_string() }
        else { return };
    out.push(line);
}

fn tool_summary(turn: &Turn, l: &Labels) -> String {
    turn.activity.iter().filter(|t| TOOL_KINDS.contains(&t.kind)).take(TOOL_COUNT).map(|t| {
        let state = match t.status { ToolStatus::Declined => l.tool_declined, ToolStatus::Failed => l.tool_failed, ToolStatus::Done => "" };
        let mut s = collapse(t.title);
        s.push_str(state);
        if let Some(d) = t.detail.filter(|d| !d.is_empty()) {
            s.push_str(": ");
            s.push_str(head(&collapse(d), TOOL_RESULT_CHARS));
        }
        s
    }).collect::<Vec<_>>().join(" / ")
}

fn changed_files(turn: &Turn, l: &Labels) -> String {
    if turn.changes.is_empty() { return String::new(); }
    let shown: Vec<String> = turn.changes.iter().take(FILE_COUNT).map(|c| {
        let label = match c.kind {
            ChangeKind::Added => l.change_added, ChangeKind::Deleted => l.change_deleted,
            ChangeKind::Renamed => l.change_renamed, ChangeKind::Modified => l.change_modified,
        };
        format!("{} ({} +{} -{})", c.path, label, c.added, c.removed)
    }).collect();
    let more = turn.changes.len() - shown.len() + turn.changes_dropped;
    let mut s = shown.join(" / ");
    if more > 0 { s.push_str(&format!("{}{}{}", l.more_pre, more, l.more_post)); }
    s
}

fn report_line(turn: &Turn, l: &Labels) -> String {
    let Some(r) = &turn.report else { return String::new() };
    [(l.verified, &r.verified), (l.unverified, &r.unverified), (l.remaining, &r.remaining)].iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(h, items)| format!("{h}: {}", items.join("; ")))
        .collect::<Vec<_>>().join(" / ")
}

fn one_line(text: &str) -> String { ellipsis(&collapse(text), ASKED_CHARS) }

fn asked_lines(turn: &Turn, l: &Labels, out: &mut Vec<String>) {
    let mut questions: Vec<String> = Vec::new();
    let mut approvals: Vec<String> = Vec::new();
    for item in &turn.approvals {
        if item.status == ApprovalStatus::Pending { continue; }
        if item.kind == ApprovalKind::Question {
            for q in &item.questions {
                let answer = match (item.status, q.answer) {
                    (ApprovalStatus::Accepted, Some(a)) => one_line(a),
                    (ApprovalStatus::Expired, _) => l.ask_closed_no_answer.to_string(),
                    _ => l.ask_not_answered.to_string(),
                };
                questions.push(format!("{} → {answer}", one_line(q.question)));
            }
            continue;
        }
        let target = match item.kind {
            ApprovalKind::BrowserHandoff => format!("{}{}", l.browser_handoff, one_line(item.target)),
            _ => one_line(item.target),
        };
        let result = match item.status {
            ApprovalStatus::Accepted => if item.auto { l.approval_allowed_auto } else { l.approval_allowed },
            ApprovalStatus::Declined => l.approval_declined,
            _ => l.approval_closed,
        };
        approvals.push(format!("{} → {result}", if target.is_empty() { item.name } else { &target }));
    }
    let mut left = ASKED_COUNT;
    if !questions.is_empty() {
        let shown = &questions[..questions.len().min(left)];
        left -= shown.len();
        out.push(format!("{}{}", l.asked_head, shown.join(" / ")));
    }
    if !approvals.is_empty() && left > 0 {
        out.push(format!("{}{}", l.approved_head, approvals[..approvals.len().min(left)].join(" / ")));
    }
}

/// One turn's record: delivery mark, user line, clip notices, steers, the assistant line, status, asked, tools, files, report.
pub fn turn_block(turn: &Turn, unknown: &str, l: &Labels) -> String {
    let mut files = String::new();
    if !turn.attachments.is_empty() {
        files.push_str(l.attached_pre);
        for (i, a) in turn.attachments.iter().enumerate() {
            if i > 0 { files.push_str(", "); }
            files.push_str(a.name);
        }
        files.push_str(l.paren_close);
    }
    let prompt = trim(strip(turn.prompt));
    let titles: Vec<&str> = turn.chat_refs.iter().filter(|r| !r.missing).map(|r| r.title).collect();
    let mut lines: Vec<String> = Vec::new();
    if let Some(n) = turn.delivery {
        lines.push(format!("{}{n}{}", l.delivered_pre, l.delivered_post));
    }
    if !prompt.is_empty() || !files.is_empty() || turn.delivery.is_none() {
        let mut s = String::from(l.user_line);
        s.push_str(if prompt.is_empty() { l.no_text_attach_only } else { prompt });
        s.push_str(&files);
        if !titles.is_empty() {
            s.push_str(l.refs_pre);
            s.push_str(&titles.join(", "));
            s.push_str(l.paren_close);
        }
        lines.push(s);
    }
    if !turn.clip_notice.is_empty() { lines.push(turn.clip_notice.to_string()); }
    for steer in turn.steers.iter().filter(|s| s.status != SteerStatus::Sending) {
        let unknown_mark = if steer.status == SteerStatus::Unknown || steer.cancelled { l.steer_unknown } else { "" };
        lines.push(format!("{}{unknown_mark}{}{}", l.steer_pre, l.steer_sep, trim(steer.text)));
        if !steer.clip_notice.is_empty() { lines.push(steer.clip_notice.to_string()); }
    }
    if sent(turn) {
        let reply = trim(strip(turn.reply));
        let engine = turn.engine.unwrap_or(unknown);
        if !reply.is_empty() {
            lines.push(format!("{}{engine}{}{reply}", l.assistant_pre, l.assistant_sep));
        } else if turn.status == Status::Completed {
            lines.push(format!("{}{engine}{}{}", l.assistant_pre, l.assistant_sep, l.no_reply));
        }
    }
    status_line(turn, l, &mut lines);
    asked_lines(turn, l, &mut lines);
    let tools = tool_summary(turn, l);
    if !tools.is_empty() { lines.push(format!("{}{tools}", l.tool_summary_head)); }
    let changed = changed_files(turn, l);
    if !changed.is_empty() { lines.push(format!("{}{changed}", l.changed_files_head)); }
    let report = report_line(turn, l);
    if !report.is_empty() { lines.push(format!("{}{report}", l.report_head)); }
    lines.join("\n")
}

fn clip_note(out: &mut String, cut: usize, l: &Labels) {
    out.push_str(l.clip_pre);
    grouped(out, cut);
    out.push_str(l.clip_post);
}

fn digits_grouped(n: usize) -> usize { let d = n.to_string().len(); d + (d - 1) / 3 }

/// Over `limit`: keep the head and the tail, note the cut count in the middle.
pub fn clip(block: &str, limit: usize, l: &Labels) -> String {
    let head_len = CLIP_HEAD.min(limit / 3);
    let note_len = l.clip_pre.len() + digits_grouped(block.len()) + l.clip_post.len();
    if head_len + note_len >= limit { return head(block, limit).to_string(); }
    let tail_len = limit - head_len - note_len;
    let mut out = String::with_capacity(limit);
    out.push_str(head(block, head_len));
    clip_note(&mut out, block.len().saturating_sub(head_len + tail_len), l);
    out.push_str(tail(block, tail_len));
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Retained { pub decisions: Vec<String>, pub files: Vec<String> }

/// Decision / constraint lines of every turn (insertion order, deduplicated) and the attachment list (first per path).
pub fn retained_lines(turns: &[Turn], l: &Labels) -> Retained {
    let mut seen: HashSet<(bool, &str)> = HashSet::new();
    let mut decisions = Vec::new();
    for turn in turns {
        let texts = std::iter::once(turn.prompt)
            .chain(turn.steers.iter().filter(|s| s.status != SteerStatus::Sending).map(|s| s.text))
            .chain(std::iter::once(turn.reply));
        for text in texts {
            for raw in strip(text).split('\n') {
                let line = trim(raw);
                if line.is_empty() || !retain(line) { continue; }
                // the Set holds final strings: a kept line that already ends in `…` is the same string as a cut
                // line with that prefix, so both key as (true, prefix)
                let key = if line.len() > RETAIN_LINE_CHARS { (true, head(line, RETAIN_LINE_CHARS - 1)) }
                    else if let Some(p) = line.strip_suffix('…') { (true, p) } else { (false, line) };
                if seen.insert(key) {
                    decisions.push(if key.0 && line.len() > RETAIN_LINE_CHARS { format!("{}…", key.1) } else { line.to_string() });
                }
            }
        }
    }
    let mut paths: HashSet<&str> = HashSet::new();
    let mut files = Vec::new();
    for turn in turns {
        for f in &turn.attachments {
            if !paths.insert(f.path) { continue; }
            let kind = if f.mode == FileMode::Copy { l.file_copy } else { l.file_reference };
            files.push(file_line(l.attached_line, f.name, f.path, kind, f.gone, l));
        }
    }
    Retained { decisions, files }
}

fn file_line(pre: &str, name: &str, path: &str, kind: &str, gone: bool, l: &Labels) -> String {
    format!("{pre}{name}: {path} ({kind}{}{}", if gone { l.file_gone } else { "" }, l.paren_close)
}

/// turnUserText: the prompt and the steers the engine reported as received, blank-line joined.
pub fn turn_user_text(prompt: &str, steers: &[Steer]) -> String {
    let parts: Vec<&str> = std::iter::once(trim(prompt))
        .chain(steers.iter()
            .filter(|s| !s.delivery && !s.cancelled && matches!(s.status, SteerStatus::Accepted | SteerStatus::Delivered))
            .map(|s| trim(s.text)))
        .filter(|s| !s.is_empty()).collect();
    parts.join("\n\n")
}

pub fn restart_doc_lines(docs: &[Doc], l: &Labels) -> Vec<String> {
    docs.iter().take(RESTART_DOCS).map(|d| {
        let kind = if d.source == DocSource::Result { l.file_result } else if d.mode == FileMode::Copy { l.file_copy } else { l.file_reference };
        file_line(l.doc_line, d.name, d.path, kind, d.gone, l)
    }).collect()
}

/// Do the chosen documents fit in the restart field (sized with the longest summary)?
pub fn restart_documents_fit(docs: &[Doc], new_work: bool, l: &Labels) -> bool {
    if docs.is_empty() { return true; }
    let prefix = OPEN.len() + 1 + l.intro.len();
    let lines = restart_doc_lines(docs, l);
    let doc_len = lines.iter().map(|s| s.len()).sum::<usize>() + lines.len() - 1;
    let block = if new_work { doc_len + 400 } else { SUMMARY_LIMIT + doc_len + 400 + 2 * RESTART_LAST_LIMIT + 600 };
    block + NOTE_RESERVE + prefix + CLOSE.len() + 2 < HANDOFF_LIMIT
}

/// `picked` holds the kept blocks newest first (Lair pushes them that way and reverses); `turns[omitted..]` are kept.
struct Recent { omitted: usize, picked: Vec<String> }

/// pickRecent: newest turns first up to `limit`, each block built only when reached; the first one is clipped when it
/// alone is over.
fn pick_recent(turns: &[Turn], limit: usize, unknown: &str, l: &Labels) -> Recent {
    let mut picked: Vec<String> = Vec::new();
    let mut used = 0;
    for (index, turn) in turns.iter().enumerate().rev() {
        let mut block = turn_block(turn, unknown, l);
        if !picked.is_empty() && used + block.len() + 2 > limit { return Recent { omitted: index + 1, picked }; }
        if block.len() > limit { block = clip(&block, limit, l); }
        used += block.len() + 2;
        picked.push(block);
    }
    Recent { omitted: 0, picked }
}

/// Text of the handoff for `turns` (non-empty; an empty list is the host's `undefined`). Err when the retained zone
/// alone is over the limit. `source` is the summary to carry when older turns are left out.
pub fn build_handoff(turns: &[Turn], mode: Mode, l: &Labels, source: Option<&Source>, unknown: &str) -> Result<String, TooLarge> {
    let mut prefix = format!("{OPEN}\n{}", l.intro);
    if mode == Mode::Delta { prefix.push('\n'); prefix.push_str(l.delta_intro); }
    let body_limit = HANDOFF_LIMIT.checked_sub(prefix.len() + CLOSE.len() + 2).ok_or(TooLarge)?;
    let Retained { decisions, files } = retained_lines(turns, l);
    let mut retained = String::new();
    if !decisions.is_empty() || !files.is_empty() {
        retained.push_str(l.retained_head);
        retained.push('\n');
        retained.push_str(&decisions.iter().chain(files.iter()).map(String::as_str).collect::<Vec<_>>().join("\n"));
        retained.push_str("\n\n");
    }
    if retained.len() + NOTE_RESERVE >= body_limit { return Err(TooLarge); }
    let room = body_limit - retained.len() - NOTE_RESERVE;
    let mut recent = pick_recent(turns, room, unknown, l);
    let mut summary_block = String::new();
    let mut covers: Option<usize> = None;
    if let Some(src) = source {
        let body = trim(src.text);
        if recent.omitted > 0 && !body.is_empty() {
            let made_by = if src.summary { l.made_by_summary } else { l.made_by_compact };
            let mut block = format!("{}{} {made_by}{}\n", l.summary_head_pre, src.engine, l.summary_head_close);
            if body.len() > SUMMARY_LIMIT { block.push_str(&clip(body, SUMMARY_LIMIT, l)); } else { block.push_str(body); }
            block.push_str("\n\n");
            if room >= block.len() + SUMMARY_MIN_RECENT {
                recent = pick_recent(turns, room - block.len(), unknown, l);
                covers = Some(recent.omitted.min(src.after_index + 1));
                summary_block = block;
            }
        }
    }
    let omitted = recent.omitted;
    let mut note = String::new();
    if omitted > 0 {
        match (covers, source) {
            (Some(c), Some(src)) => {
                let gap = if src.skipped > 0 { format!("{}{}{}", l.gap_pre, src.skipped, l.gap_post) } else { String::new() };
                if c >= omitted {
                    let made_by = if src.summary { l.made_by_summary } else { l.made_by_compact };
                    note = format!("{}{omitted}{}{made_by}{}{}{}{gap}{}", l.all_pre, l.all_mid, l.all_by, src.engine, l.all_dot, l.paren_close);
                } else {
                    note = format!("{}{omitted}{}{c}{}{gap}{}", l.part_pre, l.part_mid, l.part_end, l.paren_close);
                }
            }
            _ => note = format!("{}{omitted}{}", l.omitted_pre, l.omitted_post),
        }
        note.push_str("\n\n");
    }
    let mut text = String::with_capacity(prefix.len() + retained.len() + note.len() + summary_block.len() + room + 32);
    text.push_str(&prefix);
    text.push('\n');
    text.push_str(&retained);
    text.push_str(&note);
    text.push_str(&summary_block);
    for (k, b) in recent.picked.iter().rev().enumerate() {
        if k > 0 { text.push_str("\n\n"); }
        text.push_str(b);
    }
    text.push('\n');
    text.push_str(CLOSE);
    Ok(text)
}
