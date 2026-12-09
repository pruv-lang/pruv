//! LMAP-XF hand Rust: same types, fns and loops as root.pruv.

// `Approval.kind`; `AppCall` is "app-action".
#[derive(Clone, Copy)]
pub enum Kind { Command, FileChange, Question, Elicitation, BrowserOrigin, BrowserHandoff, BrowserAction, McpTool, AppCall }
#[derive(Clone, Copy)]
pub enum Tool { Bash, Powershell, Exec }
#[derive(Clone, Copy)]
pub enum Act { Accept, Decline, Cancel }
pub struct More { pub can_raise: Option<bool>, pub browser: bool }
pub struct Mcp { pub label: String, pub tool: String }
pub struct Opt { pub label: String, pub description: String }
pub struct Question { pub question: String, pub header: String, pub multi_select: bool, pub options: Vec<Opt> }
pub struct Pair { pub key: String, pub value: String }
// `questions` / `answers` are `Option<Vec<_>>` in Rust; the `has_*` flags mirror root.pruv (GAPFIX11-D1).
pub struct Item {
    pub id: String, pub attempt_id: String, pub item_id: Option<String>, pub kind: Kind, pub command: Option<String>, pub repeat: Option<Tool>,
    pub allowed_for: bool, pub allowed_by: bool, pub app_action: Option<AppAction>, pub mcp: Option<Mcp>, pub cwd: String, pub origin: Option<String>,
    pub url: Option<String>, pub reason: Option<String>, pub reason_i18n: Option<WireText>, pub details: Option<String>, pub questions: Vec<Question>,
    pub has_questions: bool, pub answers: Vec<Pair>, pub has_answers: bool, pub elicitation_json: Option<String>, pub elicitation_message: Option<String>,
    pub content_json: Option<String>, pub action: Option<Act>, pub status: AStatus, pub answered: Answered, pub created_at: String,
    pub resolved_at: Option<String>, pub browser: BApproval,
}

// ==== copied from bench/l3/phonefold ====

#[derive(Clone, Copy)]
pub enum Lang { Ko, En }

#[derive(Clone, Copy)]
pub enum AStatus { Pending, Accepted, Declined, Expired }

pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

pub enum SStatus { Pending, Running, Done, Failed, Skipped, NotRun }

pub enum PState { Waiting, Running, Stopped, Finished, Rejected }

// `fromI18n` / `toI18n` / `undoI18n` / `detailsI18n` are host JSON texts; the fold never reads them.
pub struct Change { pub from: String, pub to: String, pub from_i18n_json: Option<String>, pub to_i18n_json: Option<String> }

pub struct Step {
    pub action: String, pub title: String, pub target: Option<String>, pub preview: Vec<String>, pub irreversible: Option<bool>,
    pub problem: Option<String>, pub problem_i18n: Option<WireText>, pub status: SStatus, pub result: Option<String>,
    pub result_i18n: Option<WireText>,
}

pub struct Plan { pub id: String, pub title: String, pub steps: Vec<Step>, pub state: PState, pub stop_requested: Option<bool>, pub summary: Option<String> }

// Hand Rust keeps `targets: Option<Vec<String>>` and `path: Vec<String>`; Pruv wraps them in one-field records (GAPFIX11-D1, PLAN-121).
pub struct Chain { pub count: usize, pub limit: usize, pub extend: usize, pub path: Vec<String>, pub next: Option<String> }

pub struct AppAction {
    pub action: String, pub title: String, pub targets: Option<Vec<String>>, pub change: Option<Change>, pub undo: Option<String>,
    pub undo_i18n_json: Option<String>, pub irreversible: Option<bool>, pub external: Option<bool>, pub details: Option<String>,
    pub details_i18n_json: Option<String>, pub plan: Option<Plan>, pub chain: Option<Chain>,
}

/// The folded texts of one app-action approval: `summary`, the phone `command`, `reason` (the reason lines joined by `\n`) and `details`.
pub struct Fold { pub summary: String, pub command: String, pub reason: String, pub details: Option<String> }

struct PreviewOut { lines: Vec<String>, used: usize }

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
fn first_line(text: &str, max: usize) -> String {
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

fn pick(ko: bool, a: &'static str, b: &'static str) -> &'static str {
    if ko { a } else { b }
}

/// Texts over 100000 bytes read as "" (outside the judged range; the same guard is in root.pruv).
fn lim(s: &str) -> &str {
    if s.len() <= 100000 { s } else { "" }
}

fn lit(out: &mut String, s: &str) {
    if out.len() + s.len() <= CAP { out.push_str(s); }
}

// Decimal digits of a count through a 20-byte stack buffer.
fn uint_val(out: &mut String, n: usize) {
    if out.len() + 20 > CAP { return; }
    let mut buf = [0u8; 20];
    let mut k = buf.len();
    let mut v = n;
    loop {
        k -= 1;
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    out.push_str(std::str::from_utf8(&buf[k..]).unwrap());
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

fn keeps_line(action: &str, raw: &str) -> bool {
    (action == "request.worktree-merge" || action == "request.add-project") && keep_word(raw)
}

/// Units of a preview line `   ` + firstLine(raw, keep ? 120 : 200), plus the newline.
fn preview_size(raw: &str, keep: bool) -> usize {
    let line = first_line(raw, if keep { 120 } else { 200 });
    (units(&line) + 4).min(1000000)
}

/// Plan step line (phoneCommandText input): number, title, target, status, marks, problem and result joined by ' · ', cut at 300 units.
fn plan_step_line(step: &Step, number: usize, ko: bool) -> String {
    let mut out = format!("{}. {}", number, lim(&step.title));
    if let Some(target) = &step.target {
        let target = lim(target);
        if !target.is_empty() { out.push_str(" · "); out.push_str(target); }
    }
    out.push_str(" · ");
    match step.status {
        SStatus::Pending => out.push_str(pick(ko, "대기", "waiting")),
        SStatus::Running => out.push_str(pick(ko, "실행 중", "running")),
        SStatus::Done => out.push_str(pick(ko, "완료", "done")),
        SStatus::Failed => out.push_str(pick(ko, "실패", "failed")),
        SStatus::Skipped => out.push_str(pick(ko, "건너뜀", "skipped")),
        SStatus::NotRun => out.push_str(pick(ko, "실행 안 함", "not run")),
    }
    if step.irreversible == Some(true) {
        out.push_str(" · ");
        out.push_str(pick(ko, "되돌릴 수 없음", "cannot be undone"));
    }
    if let Some(problem) = &step.problem {
        let problem = lim(problem);
        if !problem.is_empty() {
            out.push_str(" · ");
            out.push_str(pick(ko, "문제", "problem"));
            out.push_str(": ");
            out.push_str(&first_line(problem, 160));
        }
    }
    if let Some(result) = &step.result {
        let result = lim(result);
        if !result.is_empty() {
            out.push_str(" · ");
            out.push_str(&first_line(result, 160));
        }
    }
    cut(&out, 300)
}

/// Preview lines are read up to the first 100000 of a step (outside the judged range beyond that).
fn plan_preview_keep_size(step: &Step) -> usize {
    step.preview.iter().take(100000).filter(|raw| raw.len() <= 1000000 && keeps_line(&step.action, raw)).map(|raw| preview_size(raw, true)).sum()
}

/// planPreviewLines: keep lines always; other lines while the room (min(600, budget)) lasts; a note when any was dropped.
fn plan_preview_lines(step: &Step, budget: i64, ko: bool) -> PreviewOut {
    let room = budget.clamp(0, 600) as usize;
    let (mut lines, mut used, mut trimmed) = (Vec::new(), 0, false);
    for raw in step.preview.iter().take(100000) {
        if raw.len() > 1000000 { continue; }
        let keep = keeps_line(&step.action, raw);
        let line = format!("   {}", first_line(raw, if keep { 120 } else { 200 }));
        let size = units(&line) + 1;
        if keep { lines.push(line); }
        else if size <= room - used { lines.push(line); used += size; }
        else { trimmed = true; }
    }
    if trimmed { lines.push(pick(ko, "   … (미리보기 줄임)", "   … (preview shortened)").to_string()); }
    PreviewOut { lines, used }
}

/// phoneCommandText: join lines with \n while 1420 units last, then an ending line with the rest count.
fn phone_command_text(lines: &[String], ko: bool) -> String {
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

fn push_line(out: &mut String, first: &mut bool, line: &str) {
    if !*first { out.push('\n'); }
    *first = false;
    out.push_str(line);
}

/// `   ` + firstLine(raw, 120): a required preview line on the phone.
fn keep_preview_line(raw: &str) -> String {
    format!("   {}", first_line(raw, 120))
}

fn more_line(extra: usize, ko: bool) -> String {
    if ko { format!("… 외 {extra}단계") } else { format!("… and {extra} more steps") }
}

/// `Command approval <word>: <command first line (150)>`, cut to 200 units.
fn summary_of(status: AStatus, command: &str, ko: bool) -> String {
    let mut summary = String::from(pick(ko, "명령 승인", "Command approval"));
    summary.push(' ');
    summary.push_str(match status {
        AStatus::Pending => pick(ko, "기다리는 중", "waiting"),
        AStatus::Accepted => pick(ko, "허용함", "allowed"),
        AStatus::Declined => pick(ko, "거절함", "declined"),
        AStatus::Expired => pick(ko, "만료됨", "expired"),
    });
    summary.push_str(": ");
    summary.push_str(&first_line(command, 150));
    cut(&summary, 200)
}

/// The plan card's details text: every shown step line with the previews that fit the budget, then the more line.
fn plan_text(p: &Plan, base_lines: &[String], shown: usize, budget0: i64, more: &str, ko: bool) -> String {
    let mut budget = budget0;
    let mut text = String::new();
    let mut first = true;
    for i in 0..shown {
        push_line(&mut text, &mut first, &base_lines[i]);
        let preview = plan_preview_lines(&p.steps[i], budget, ko);
        push_lines(&mut text, &preview.lines);
        budget -= preview.used as i64;
    }
    if !more.is_empty() { push_line(&mut text, &mut first, more); }
    text
}

fn push_lines(out: &mut String, lines: &[String]) {
    for line in lines { push_line(out, &mut false, line); }
}

/// `App action plan · <title> · <n> steps`.
fn plan_command(title: &str, steps: usize, ko: bool) -> String {
    let mut command = String::from(pick(ko, "앱 기능 계획", "App action plan"));
    command.push_str(" · ");
    command.push_str(lim(title));
    command.push_str(" · ");
    command.push_str(&uint_text(steps));
    command.push_str(pick(ko, "단계", " steps"));
    command
}

/// `Plan state: <label>[ · stop requested ...]`.
fn plan_state_line(p: &Plan, ko: bool) -> String {
    let mut state = String::from(pick(ko, "계획 상태", "Plan state"));
    state.push_str(": ");
    state.push_str(match p.state {
        PState::Waiting => pick(ko, "허용 기다리는 중", "Waiting for approval"),
        PState::Running => pick(ko, "실행 중", "Running"),
        PState::Finished => pick(ko, "끝남", "Finished"),
        PState::Stopped => pick(ko, "멈춤", "Stopped"),
        PState::Rejected => pick(ko, "거절·취소됨", "Declined or cancelled"),
    });
    if p.stop_requested == Some(true) && matches!(p.state, PState::Running) {
        state.push_str(pick(ko, " · 멈추기 요청함(지금 단계가 끝나면 멈춥니다)", " · stop requested (stops when the current step ends)"));
    }
    state
}

fn any_irreversible_step(p: &Plan) -> bool {
    p.steps.iter().any(|s| s.irreversible == Some(true))
}

fn any_problem_step(p: &Plan) -> bool {
    p.steps.iter().any(|s| s.problem.as_deref().is_some_and(|x| !lim(x).is_empty()))
}

/// The head line and the reason lines (at most five).
fn plan_reasons(a: &AppAction, p: &Plan, command: &str, ko: bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    lines.push(first_line(command, 300));
    lines.push(plan_state_line(p, ko));
    push_summary(&mut lines, p.summary.as_deref());
    if a.irreversible == Some(true) || any_irreversible_step(p) {
        lines.push(pick(ko, "되돌리기: 되돌릴 수 없는 단계가 있습니다", "Undo: some steps cannot be undone").to_string());
    }
    if any_problem_step(p) {
        lines.push(pick(ko, "문제가 있는 단계가 있어 허용해도 실행되지 않습니다", "Some steps have problems, so allowing will not run them").to_string());
    }
    if a.external == Some(true) {
        lines.push(pick(ko, "이 요청에서 AI 가 바깥 웹 자료를 읽었습니다", "The AI read outside web material in this request").to_string());
    }
    lines
}

fn push_summary(lines: &mut Vec<String>, summary: Option<&str>) {
    if let Some(summary) = summary {
        let summary = lim(summary);
        if !summary.is_empty() {
            let line = first_line(summary, 300);
            if !line.is_empty() { lines.push(line); }
        }
    }
}

/// The details: the step text, then the first line of the argument summary.
fn plan_details(mut text: String, details: Option<&str>) -> Option<String> {
    if let Some(d) = details {
        let d = lim(d);
        if !d.is_empty() {
            text.push('\n');
            text.push_str(&first_line(d, 300));
        }
    }
    if text.is_empty() { None } else { Some(text) }
}

/// The step width on the phone: what the head, reasons, more line and required previews leave, shared by the shown steps (16..200).
fn plan_width(lines: &[String], more: &str, keeps: usize, shown: usize) -> usize {
    let mut reserved = 0;
    for r in lines { reserved += units(r) + 1; }
    reserved += units(more) + 1 + keeps;
    ((1420 - reserved as i64).div_euclid(shown.max(1) as i64) - 1).clamp(16, 200) as usize
}

/// The required preview lines of one step.
fn push_keep_lines(lines: &mut Vec<String>, step: &Step) {
    for raw in step.preview.iter().take(100000) {
        if raw.len() <= 1000000 && keeps_line(&step.action, raw) { lines.push(keep_preview_line(raw)); }
    }
}

/// The phone lines: each shown step line cut to the width with its required previews, then the more line.
fn plan_phone_lines(mut lines: Vec<String>, p: &Plan, base_lines: &[String], shown: usize, width: usize, more: &str) -> Vec<String> {
    for i in 0..shown {
        lines.push(cut(&base_lines[i], width));
        push_keep_lines(&mut lines, &p.steps[i]);
    }
    if !more.is_empty() { lines.push(more.to_string()); }
    lines
}

/// Plan card: step lines with the previews that fit, the reason lines and the phone lines (steps cut to a shared width).
fn plan_fold(a: &AppAction, p: &Plan, status: AStatus, ko: bool) -> Fold {
    let shown = p.steps.len().min(30);
    let mut base_lines: Vec<String> = Vec::new();
    let (mut base_size, mut keeps) = (0usize, 0usize);
    for i in 0..shown {
        let line = plan_step_line(&p.steps[i], i + 1, ko);
        base_size += units(&line) + 1;
        keeps += plan_preview_keep_size(&p.steps[i]);
        base_lines.push(line);
    }
    let more = if p.steps.len() > shown { more_line(p.steps.len() - shown, ko) } else { String::new() };
    let text = plan_text(p, &base_lines, shown, 9000 - base_size as i64 - keeps as i64, &more, ko);
    let command = plan_command(&a.title, p.steps.len(), ko);
    let head = plan_reasons(a, p, &command, ko);
    let n_reasons = head.len() - 1;
    let details = plan_details(text, a.details.as_deref());
    let width = plan_width(&head, &more, keeps, shown);
    let lines = plan_phone_lines(head, p, &base_lines, shown, width, &more);
    finish(summary_of(status, &command, ko), lines, n_reasons, details, ko)
}

/// Chain card: count, added count, chats passed and the text to send.
fn chain_fold(a: &AppAction, c: &Chain, status: AStatus, ko: bool) -> Fold {
    let mut command = String::from(pick(ko, "앱 기능", "App action"));
    command.push_str(" · ");
    command.push_str(lim(&a.title));
    let mut lines: Vec<String> = vec![first_line(&command, 300)];
    lines.push(format!("{}: {}/{}", pick(ko, "횟수", "Count"), uint_text(c.count), uint_text(c.limit)));
    lines.push(format!("{}: {}", pick(ko, "허용하면 늘어날 횟수", "Added if allowed"), uint_text(c.extend)));
    if !c.path.is_empty() {
        let mut line = String::from(pick(ko, "지나온 대화", "Chats passed"));
        line.push_str(": ");
        for (i, name) in c.path.iter().take(100000).enumerate() {
            if i > 0 { line.push_str(" → "); }
            line.push_str(&cut(lim(name), 80));
        }
        lines.push(line);
    }
    if let Some(next) = &c.next {
        let next = lim(next);
        if !next.is_empty() {
            let mut line = String::from(pick(ko, "보내려던 글", "Text to send"));
            line.push_str(": ");
            line.push_str(&first_line(next, 300));
            lines.push(line);
        }
    }
    let n_reasons = lines.len() - 1;
    finish(summary_of(status, &command, ko), lines, n_reasons, None, ko)
}

/// Single action: title (action), targets, change, undo, external, and the first six lines of the argument summary.
fn single_fold(a: &AppAction, status: AStatus, ko: bool) -> Fold {
    let mut command = String::from(pick(ko, "앱 기능", "App action"));
    command.push_str(" · ");
    command.push_str(lim(&a.title));
    let action = lim(&a.action);
    if !action.is_empty() {
        command.push_str(" (");
        command.push_str(action);
        command.push(')');
    }
    let mut lines: Vec<String> = vec![first_line(&command, 300)];
    if let Some(targets) = &a.targets {
        if !targets.is_empty() {
            let mut line = String::from(pick(ko, "대상", "Target"));
            line.push_str(": ");
            for (i, target) in targets.iter().take(100000).enumerate() {
                if i > 0 { line.push_str(", "); }
                line.push_str(lim(target));
            }
            lines.push(line);
        }
    }
    if let Some(change) = &a.change {
        let mut line = String::from(pick(ko, "바뀌는 값", "Change"));
        line.push_str(": ");
        line.push_str(lim(&change.from));
        line.push_str(" → ");
        line.push_str(lim(&change.to));
        lines.push(line);
    }
    let undo = a.undo.as_deref().map(lim).unwrap_or("");
    if a.irreversible == Some(true) || undo.is_empty() {
        lines.push(pick(ko, "되돌리기: 되돌릴 수 없습니다", "Undo: cannot be undone").to_string());
    } else {
        let mut line = String::from(pick(ko, "되돌리기", "Undo"));
        line.push_str(": ");
        line.push_str(undo);
        lines.push(line);
    }
    if a.external == Some(true) {
        lines.push(pick(ko, "이 요청에서 AI 가 바깥 웹 자료를 읽었습니다", "The AI read outside web material in this request").to_string());
    }
    let n_reasons = lines.len() - 1;
    let mut details = None;
    let d = a.details.as_deref().map(lim).unwrap_or("");
    if !d.is_empty() {
        details = Some(cut(d, 2000));
        for line in d.split('\n').take(6) { lines.push(first_line(line, 200)); }
    }
    finish(summary_of(status, &command, ko), lines, n_reasons, details, ko)
}

/// Decimal digits of a count; a count past i64::MAX writes nothing (out of the judged range; the same guard is in root.pruv).
fn uint_text(n: usize) -> String {
    if n <= i64::MAX as usize { n.to_string() } else { String::new() }
}

/// The reason lines (lines 1..=n_reasons) joined by `\n`.
fn reason_of(lines: &[String], n_reasons: usize) -> String {
    lines[1..=n_reasons].join("\n")
}

/// The phone command, the reason lines joined and the details, with the summary: the folded texts of one approval.
fn finish(summary: String, lines: Vec<String>, n_reasons: usize, details: Option<String>, ko: bool) -> Fold {
    let command = phone_command_text(&lines, ko);
    let reason = reason_of(&lines, n_reasons);
    Fold { summary, command, reason, details }
}

/// The folded text of an app-action approval: plan first, else chain, else a single action (a missing `appAction` arrives as a default one).
fn fold_of(a: &AppAction, status: AStatus, lang: Lang) -> Fold {
    let ko = matches!(lang, Lang::Ko);
    if let Some(p) = &a.plan { return plan_fold(a, p, status, ko); }
    if let Some(c) = &a.chain { return chain_fold(a, c, status, ko); }
    single_fold(a, status, ko)
}

// ==== copied from bench/l3/actview ====

// answeredSource: `answeredFrom` is local / device, or absent on an old record.
pub enum AFrom { Local, Device }

pub struct Answered { pub from: Option<AFrom>, pub by: Option<String>, pub device: Option<String> }

fn hex_digit(v: u8) -> char { char::from(b"0123456789abcdef"[usize::from(v)]) }

/// Appends the body of `JSON.stringify(text)`: runs copied whole, `"` `\` and controls escaped.
fn push_escaped(out: &mut String, text: &str) {
    let mut run = 0;
    for (k, &c) in text.as_bytes().iter().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' { continue; }
        out.push_str(&text[run..k]);
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0c => out.push_str("\\f"),
            0x0d => out.push_str("\\r"),
            _ => { out.push_str("\\u00"); out.push(hex_digit(c >> 4)); out.push(hex_digit(c & 15)); }
        }
        run = k + 1;
    }
    out.push_str(&text[run..]);
}

// Output bound: a push that would pass 2^39 bytes is dropped (out of the judged range; root.pruv proves its pushes this way).
const CAP: usize = 1 << 39;

// A JSON string value: quotes and the JSON.stringify body.
fn text_val(out: &mut String, v: &str) {
    if out.len() + 6 * v.len() + 8 <= CAP {
        out.push('"');
        push_escaped(out, v);
        out.push('"');
    }
}

// put: the key only when the value is there (undefined / null are None).
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
}

// Number.isFinite on the host's `String(n)` text.
fn finite(t: &str) -> bool {
    t != "NaN" && t != "Infinity" && t != "-Infinity"
}

// isWireText after the host's typeof reads: a non-empty key of at most 200 UTF-16 units, every arg a string or a finite number.
fn is_wire_text(w: &WireText) -> bool {
    if w.key.is_empty() || units(&w.key) > 200 { return false; }
    if !w.has_args { return true; }
    w.args.iter().all(|a| match &a.value {
        ArgVal::Str(_) => true,
        ArgVal::Num(t) => finite(t),
        ArgVal::Other => false,
    })
}

// put of an optional bool: `false` is written too.
fn put_flag(out: &mut String, key: &str, v: Option<bool>) {
    if let Some(b) = v { lit(out, key); lit(out, if b { "true" } else { "false" }); }
}

// put of a host JSON text (a value `put` copies as-is): the text is written in place.
fn put_raw(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); lit(out, t); }
}

// One arg (this item never scrubs).
fn push_arg(out: &mut String, a: &WireArg) {
    text_val(out, &a.name);
    lit(out, ":");
    match &a.value {
        ArgVal::Str(t) => text_val(out, t),
        ArgVal::Num(t) => lit(out, t),
        ArgVal::Other => {}
    }
}

// putI18n(target, outKey, source, field): `key` is `,"<outKey>I18n":`.
fn put_i18n(out: &mut String, key: &str, v: &Option<WireText>) {
    let Some(w) = v else { return };
    if !is_wire_text(w) { return; }
    lit(out, key);
    lit(out, "{\"key\":");
    text_val(out, &w.key);
    if w.has_args {
        lit(out, ",\"args\":{");
        for (i, a) in w.args.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_arg(out, a);
        }
        lit(out, "}");
    }
    lit(out, "}");
}

// ---- the writer state: the text and Lair's captured `truncated` ----
// `clipped`: whether the last `put_fit` clipped its text (a `put_fit` of an absent text leaves it false).
struct Wr { out: String, truncated: bool, clipped: bool }

const DETAILS_MAX: usize = 2000;

const PREVIEW_LINE_MAX: usize = 200;

const STEPS_MAX: usize = 30;

const STEP_LINE_MAX: usize = 300;

const PREVIEW_STEP_MAX: usize = 600;

const TEXT_CAP: usize = 1_000_000;

// `text.length > max` (the clip test of `fit`).
fn over(text: &str, max: usize) -> bool {
    units(text) > max
}

// The (maybe clipped) text of `fit` as a JSON string; `clip` is `over(text, max)`. A text past the domain of `cut` (1e6 bytes) writes ""
// (out of the judged range).
fn fit_val(out: &mut String, text: &str, max: usize, clip: bool) {
    if !clip { text_val(out, text); }
    else if text.len() <= TEXT_CAP { text_val(out, &cut(text, max)); }
    else { lit(out, "\"\""); }
}

// `fit` of a member: the key, the text; the captured flag is set when it clipped, and `clipped` says whether this member clipped.
fn put_fit(w: &mut Wr, key: &str, v: &Option<String>, max: usize) {
    w.clipped = false;
    let Some(t) = v else { return };
    let clip = over(t, max);
    if clip { w.truncated = true; w.clipped = true; }
    lit(&mut w.out, key);
    fit_val(&mut w.out, t, max, clip);
}

fn push_status(out: &mut String, v: &SStatus) {
    lit(out, match v {
        SStatus::Pending => "\"pending\"", SStatus::Running => "\"running\"", SStatus::Done => "\"done\"",
        SStatus::Failed => "\"failed\"", SStatus::Skipped => "\"skipped\"", SStatus::NotRun => "\"not-run\"",
    });
}

fn push_pstate(out: &mut String, v: &PState) {
    lit(out, match v {
        PState::Waiting => "\"waiting\"", PState::Running => "\"running\"", PState::Stopped => "\"stopped\"",
        PState::Finished => "\"finished\"", PState::Rejected => "\"rejected\"",
    });
}

// PLAN_KEEP_STEP /^request\.(worktree-merge|add-project)$/: two exact compares.
fn keeps_step(action: &str) -> bool {
    action == "request.worktree-merge" || action == "request.add-project"
}

// The preview lines: an app-made step's lines always; the other steps' lines front to back while one step's room (600 units) lasts.
fn push_preview(w: &mut Wr, s: &Step) {
    let keep = keeps_step(&s.action);
    let mut room = PREVIEW_STEP_MAX;
    let mut any = false;
    for raw in &s.preview {
        let u = units(raw);
        let clip = u > PREVIEW_LINE_MAX;
        if clip { w.truncated = true; }
        let line_units = if clip { PREVIEW_LINE_MAX } else { u };
        if keep || line_units + 1 <= room {
            lit(&mut w.out, if any { "," } else { ",\"preview\":[" });
            any = true;
            fit_val(&mut w.out, raw, PREVIEW_LINE_MAX, clip);
            if !keep { room -= line_units + 1; }
        } else {
            w.truncated = true;
        }
    }
    if any { lit(&mut w.out, "]"); }
}

fn push_step(w: &mut Wr, s: &Step) {
    lit(&mut w.out, "{\"action\":");
    text_val(&mut w.out, &s.action);
    lit(&mut w.out, ",\"title\":");
    text_val(&mut w.out, &s.title);
    lit(&mut w.out, ",\"status\":");
    push_status(&mut w.out, &s.status);
    put(&mut w.out, ",\"target\":", &s.target);
    put_flag(&mut w.out, ",\"irreversible\":", s.irreversible);
    put_fit(w, ",\"problem\":", &s.problem, STEP_LINE_MAX);
    let problem_clip = w.clipped;
    put_fit(w, ",\"result\":", &s.result, STEP_LINE_MAX);
    let result_clip = w.clipped;
    // The transport keys go only with an unclipped text (also when the text is absent).
    if !problem_clip { put_i18n(&mut w.out, ",\"problemI18n\":", &s.problem_i18n); }
    if !result_clip { put_i18n(&mut w.out, ",\"resultI18n\":", &s.result_i18n); }
    if !s.preview.is_empty() { push_preview(w, s); }
    lit(&mut w.out, "}");
}

fn push_plan(w: &mut Wr, p: &Plan) {
    lit(&mut w.out, ",\"plan\":{\"id\":");
    text_val(&mut w.out, &p.id);
    lit(&mut w.out, ",\"title\":");
    text_val(&mut w.out, &p.title);
    lit(&mut w.out, ",\"steps\":[");
    let shown = p.steps.len().min(STEPS_MAX);
    if p.steps.len() > shown { w.truncated = true; }
    for i in 0..shown {
        if i > 0 { lit(&mut w.out, ","); }
        push_step(w, &p.steps[i]);
    }
    lit(&mut w.out, "],\"state\":");
    push_pstate(&mut w.out, &p.state);
    put_flag(&mut w.out, ",\"stopRequested\":", p.stop_requested);
    put_fit(w, ",\"summary\":", &p.summary, STEP_LINE_MAX);
    lit(&mut w.out, "}");
}

fn push_chain(w: &mut Wr, c: &Chain) {
    lit(&mut w.out, ",\"chain\":{\"count\":");
    uint_val(&mut w.out, c.count);
    lit(&mut w.out, ",\"limit\":");
    uint_val(&mut w.out, c.limit);
    lit(&mut w.out, ",\"extend\":");
    uint_val(&mut w.out, c.extend);
    lit(&mut w.out, ",\"path\":[");
    for (i, p) in c.path.iter().enumerate() {
        if i > 0 { lit(&mut w.out, ","); }
        text_val(&mut w.out, p);
    }
    lit(&mut w.out, "]");
    put_fit(w, ",\"next\":", &c.next, STEP_LINE_MAX);
    lit(&mut w.out, "}");
}

fn app_action_of(a: &AppAction) -> String {
    let mut w = Wr { out: String::with_capacity(512), truncated: false, clipped: false };
    lit(&mut w.out, "{\"action\":");
    text_val(&mut w.out, &a.action);
    lit(&mut w.out, ",\"title\":");
    text_val(&mut w.out, &a.title);
    if let Some(t) = &a.targets {
        lit(&mut w.out, ",\"targets\":[");
        for (i, s) in t.iter().enumerate() {
            if i > 0 { lit(&mut w.out, ","); }
            text_val(&mut w.out, s);
        }
        lit(&mut w.out, "]");
    }
    if let Some(c) = &a.change {
        lit(&mut w.out, ",\"change\":{\"from\":");
        text_val(&mut w.out, &c.from);
        lit(&mut w.out, ",\"to\":");
        text_val(&mut w.out, &c.to);
        put_raw(&mut w.out, ",\"fromI18n\":", &c.from_i18n_json);
        put_raw(&mut w.out, ",\"toI18n\":", &c.to_i18n_json);
        lit(&mut w.out, "}");
    }
    put(&mut w.out, ",\"undo\":", &a.undo);
    put_raw(&mut w.out, ",\"undoI18n\":", &a.undo_i18n_json);
    put_flag(&mut w.out, ",\"irreversible\":", a.irreversible);
    put_flag(&mut w.out, ",\"external\":", a.external);
    // details: the transport pieces go only with an unclipped text.
    if a.details.is_some() {
        put_fit(&mut w, ",\"details\":", &a.details, DETAILS_MAX);
        if !w.clipped { put_raw(&mut w.out, ",\"detailsI18n\":", &a.details_i18n_json); }
    }
    if let Some(p) = &a.plan { push_plan(&mut w, p); }
    if let Some(c) = &a.chain { push_chain(&mut w, c); }
    if w.truncated { lit(&mut w.out, ",\"truncated\":true"); }
    lit(&mut w.out, "}");
    w.out
}

// Writes `{"by":"device","deviceId":..,"name":..}`; an absent name is "".
fn push_device(out: &mut String, id: &str, by: &Option<String>) {
    lit(out, "{\"by\":\"device\",\"deviceId\":");
    text_val(out, id);
    lit(out, ",\"name\":");
    text_val(out, by.as_deref().unwrap_or(""));
    lit(out, "}");
}

enum Who { Nobody, Pc, Device }

// A text is "truthy" when it is present and not empty.
fn present(v: &Option<String>) -> bool {
    v.as_deref().is_some_and(|t| !t.is_empty())
}

// `answeredSource` + the choice of `putAnsweredBy`: a local answer is the PC; a device answer needs a device id; an old record (no source
// code) with a device id is a device, one with the saved text '호스트 창' and no device id is the PC, any other old record writes nothing.
fn who_of(from: &Option<AFrom>, by: &Option<String>, device: &Option<String>) -> Who {
    let has_device = present(device);
    match from {
        Some(AFrom::Local) => Who::Pc,
        Some(AFrom::Device) => if has_device { Who::Device } else { Who::Nobody },
        None => {
            if !present(by) && !has_device { return Who::Nobody; }
            if has_device { return Who::Device; }
            if by.as_deref() == Some("호스트 창") { Who::Pc } else { Who::Nobody }
        }
    }
}

// putAnsweredBy: the `answeredBy` member value text, None when nothing is written.
fn answered_by_of(a: &Answered) -> Option<String> {
    let who = who_of(&a.from, &a.by, &a.device);
    let mut out = String::new();
    match who {
        Who::Nobody => return None,
        Who::Pc => lit(&mut out, "{\"by\":\"pc\"}"),
        Who::Device => if let Some(d) = &a.device { push_device(&mut out, d, &a.by); },
    }
    Some(out)
}

// ==== copied from bench/l3/browserappr ====

#[derive(Clone, Copy)]
pub enum AKind { BrowserOrigin, BrowserHandoff, BrowserAction, OtherKind }

#[derive(Clone, Copy)]
pub enum Scope { Once, Project, ProjectAll }

#[derive(Clone, Copy)]
pub enum Risk { Payment, Delete, Send, Account, Submit, UnknownRisk, Credential, Upload }

#[derive(Clone, Copy)]
pub enum Op { Click, Press, Type, Dialog, FillLogin, FillCode, FillProfile, UploadOp }

#[derive(Clone, Copy)]
pub enum Part { Login, Code, Profile }

#[derive(Clone, Copy)]
pub enum ProfKind { Name, GivenName, FamilyName, Organization, Email, Tel, Country, PostalCode, AddressLevel1, AddressLevel2, AddressLine1, AddressLine2 }

#[derive(Clone, Copy)]
pub enum Section { Shipping, Billing, Named, NoSection }

pub struct Target { pub role: String, pub name: String }

pub struct Fill { pub part: Part, pub kinds: Vec<ProfKind>, pub count: usize, pub section: Option<Section>, pub index: Option<usize> }

pub struct FileInfo { pub name: String, pub size: usize }

// `files` is `Option<Files { items }>` (not `Option<Vec<_>>`: GAPFIX11-D1 / PLAN-120 b4); a present empty list still prints `"files":[]`.
pub struct Files { pub items: Vec<FileInfo> }

pub struct Image { pub id: String, pub width: usize, pub height: usize }

// `rect_json` is the host's `JSON.stringify(rect)`, written in place as the last member.
pub struct BAction {
    pub risks: Vec<Risk>, pub op: Op, pub origin: String, pub url: String, pub target: Option<Target>, pub destination: Option<String>, pub text: Option<String>,
    pub dialog: Option<String>, pub fill: Option<Fill>, pub insecure: bool, pub remember: bool, pub files: Option<Files>, pub image: Option<Image>,
    pub rect_json: Option<String>,
}

// `handoff_agent` is `handoffNext === 'agent'` (the only value).
pub struct BApproval {
    pub kind: AKind, pub status: AStatus, pub origin: Option<String>, pub url: Option<String>, pub tab_id: Option<String>, pub handoff_agent: bool,
    pub scope: Option<Scope>, pub reason: Option<String>, pub action: Option<BAction>,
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
fn scrub(text: &str) -> String {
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

const SCRUB_CAP: usize = 1_000_000;

fn scrubbed_val(out: &mut String, t: &str) {
    if t.len() <= SCRUB_CAP { text_val(out, &scrub(t)); } else { lit(out, "\"\""); }
}

// putScrubbed: a text value goes through `scrub` (the field type is Option<String>).
fn put_scrubbed(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); scrubbed_val(out, t); }
}

// ---- catalog: the 11 browser.approval.* strings (ko / en) ----
fn status_text(lang: Lang, s: AStatus) -> &'static str {
    match (lang, s) {
        (Lang::Ko, AStatus::Pending) => "승인 대기", (Lang::Ko, AStatus::Accepted) => "허용함", (Lang::Ko, AStatus::Declined) => "거절함", (Lang::Ko, AStatus::Expired) => "만료됨",
        (Lang::En, AStatus::Pending) => "Awaiting approval", (Lang::En, AStatus::Accepted) => "Allowed", (Lang::En, AStatus::Declined) => "Declined",
        (Lang::En, AStatus::Expired) => "Expired",
    }
}

fn origin_title(lang: Lang) -> &'static str {
    match lang { Lang::Ko => "에이전트가 바깥 주소를 열려고 합니다", Lang::En => "The agent wants to open an external address" }
}

// handoff.status.agent when the handoff was accepted with "AI continues", else handoff.status.<status>.
fn handoff_status(lang: Lang, s: AStatus, agent: bool) -> &'static str {
    let is_agent = matches!(s, AStatus::Accepted) && agent;
    match lang {
        Lang::Ko => if is_agent { "AI 에 맡김" } else {
            match s { AStatus::Pending => "넘겨받기 대기", AStatus::Accepted => "다 했음", AStatus::Declined => "그만둠", AStatus::Expired => "만료됨" } },
        Lang::En => if is_agent { "Handed to AI" } else {
            match s { AStatus::Pending => "Waiting for you", AStatus::Accepted => "Done", AStatus::Declined => "Stopped", AStatus::Expired => "Expired" } },
    }
}

fn no_reason(lang: Lang) -> &'static str { match lang { Lang::Ko => "(이유 없음)", Lang::En => "(no reason given)" } }

// ---- summary ----
// firstLine(text, 150) on a text inside the judged range (at most 1e6 bytes; a longer one writes nothing, out of range).
fn line_of(t: &str) -> String {
    if t.len() > 1_000_000 { return String::new(); }
    first_line(t, 150)
}

// firstLine(item.origin || item.url, 150): an empty origin falls through to the url, both missing is firstLine(undefined) = ''.
fn address_line(origin: &Option<String>, url: &Option<String>) -> String {
    if let Some(t) = origin { if !t.is_empty() { return line_of(t); } }
    if let Some(u) = url { return line_of(u); }
    String::new()
}

// firstLine(scrub(item.reason ?? ''), 150).
fn reason_line(reason: &Option<String>) -> String {
    if let Some(t) = reason {
        if t.len() <= 1_000_000 {
            let s = scrub(t);
            return line_of(&s);
        }
    }
    String::new()
}

// cut(text) with the default 200 units (the text is far inside 1e6 bytes in the judged range).
fn cut_text(s: String) -> String {
    if s.len() > 1_000_000 { return s; }
    cut(&s, 200)
}

fn origin_summary(a: &BApproval, lang: Lang) -> String {
    let line = address_line(&a.origin, &a.url);
    let mut o = String::with_capacity(256 + line.len());
    lit(&mut o, origin_title(lang));
    lit(&mut o, ": ");
    lit(&mut o, &line);
    lit(&mut o, " · ");
    lit(&mut o, status_text(lang, a.status));
    cut_text(o)
}

fn handoff_summary(a: &BApproval, lang: Lang) -> String {
    let line = reason_line(&a.reason);
    let mut o = String::with_capacity(256 + line.len());
    lit(&mut o, handoff_status(lang, a.status, a.handoff_agent));
    lit(&mut o, ": ");
    if !line.is_empty() { lit(&mut o, &line); } else { lit(&mut o, no_reason(lang)); }
    cut_text(o)
}

// browserSummaryOf: the browser-origin / browser-handoff summary (the host overwrites `summary` with it), None for any other kind.
fn browser_summary_of(a: &BApproval, lang: Lang) -> Option<String> {
    match a.kind {
        AKind::BrowserOrigin => Some(origin_summary(a, lang)),
        AKind::BrowserHandoff => Some(handoff_summary(a, lang)),
        AKind::BrowserAction => None,
        AKind::OtherKind => None,
    }
}

// ---- parts ----
fn name_val(out: &mut String, name: &str) {
    lit(out, "\"");
    lit(out, name);
    lit(out, "\"");
}

fn push_scope(out: &mut String, v: Scope) { name_val(out, match v { Scope::Once => "once", Scope::Project => "project", Scope::ProjectAll => "project-all" }); }

fn push_risk(out: &mut String, v: Risk) {
    name_val(out, match v {
        Risk::Payment => "payment", Risk::Delete => "delete", Risk::Send => "send", Risk::Account => "account", Risk::Submit => "submit",
        Risk::UnknownRisk => "unknown", Risk::Credential => "credential", Risk::Upload => "upload",
    });
}

fn push_op(out: &mut String, v: Op) {
    name_val(out, match v {
        Op::Click => "click", Op::Press => "press", Op::Type => "type", Op::Dialog => "dialog", Op::FillLogin => "fill-login", Op::FillCode => "fill-code",
        Op::FillProfile => "fill-profile", Op::UploadOp => "upload",
    });
}

fn push_part(out: &mut String, v: Part) { name_val(out, match v { Part::Login => "login", Part::Code => "code", Part::Profile => "profile" }); }

fn push_prof_kind(out: &mut String, v: ProfKind) {
    name_val(out, match v {
        ProfKind::Name => "name", ProfKind::GivenName => "given-name", ProfKind::FamilyName => "family-name", ProfKind::Organization => "organization",
        ProfKind::Email => "email", ProfKind::Tel => "tel", ProfKind::Country => "country", ProfKind::PostalCode => "postal-code",
        ProfKind::AddressLevel1 => "address-level1", ProfKind::AddressLevel2 => "address-level2", ProfKind::AddressLine1 => "address-line1",
        ProfKind::AddressLine2 => "address-line2",
    });
}

fn push_section(out: &mut String, v: Section) {
    name_val(out, match v { Section::Shipping => "shipping", Section::Billing => "billing", Section::Named => "named", Section::NoSection => "none" });
}

fn push_fill(out: &mut String, f: &Fill) {
    lit(out, ",\"fill\":{\"part\":");
    push_part(out, f.part);
    lit(out, ",\"kinds\":[");
    for (i, k) in f.kinds.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_prof_kind(out, *k);
    }
    lit(out, "],\"count\":");
    uint_val(out, f.count);
    if let Some(s) = f.section {
        lit(out, ",\"section\":");
        push_section(out, s);
    }
    if let Some(n) = f.index {
        lit(out, ",\"index\":");
        uint_val(out, n);
    }
    lit(out, "}");
}

fn push_file(out: &mut String, f: &FileInfo) {
    lit(out, "{\"name\":");
    text_val(out, &f.name);
    lit(out, ",\"size\":");
    uint_val(out, f.size);
    lit(out, "}");
}

fn push_files(out: &mut String, fs: &Files) {
    lit(out, ",\"files\":[");
    for (i, f) in fs.items.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_file(out, f);
    }
    lit(out, "]");
}

// browserActionOf: the structure of a dangerous-action approval.
fn push_action(out: &mut String, x: &BAction) {
    lit(out, "{\"risks\":[");
    for (i, r) in x.risks.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_risk(out, *r);
    }
    lit(out, "],\"op\":");
    push_op(out, x.op);
    lit(out, ",\"origin\":");
    text_val(out, &x.origin);
    lit(out, ",\"url\":");
    text_val(out, &x.url);
    if let Some(t) = &x.target {
        lit(out, ",\"target\":{\"role\":");
        text_val(out, &t.role);
        lit(out, ",\"name\":");
        text_val(out, &t.name);
        lit(out, "}");
    }
    put(out, ",\"destination\":", &x.destination);
    put(out, ",\"text\":", &x.text);
    put(out, ",\"dialog\":", &x.dialog);
    if let Some(f) = &x.fill { push_fill(out, f); }
    if x.insecure { lit(out, ",\"insecure\":true"); }
    if x.remember { lit(out, ",\"remember\":true"); }
    if let Some(fs) = &x.files { push_files(out, fs); }
    if let Some(im) = &x.image {
        lit(out, ",\"image\":{\"id\":");
        text_val(out, &im.id);
        lit(out, ",\"width\":");
        uint_val(out, im.width);
        lit(out, ",\"height\":");
        uint_val(out, im.height);
        lit(out, "}");
    }
    put_raw(out, ",\"rect\":", &x.rect_json);
    lit(out, "}");
}

// A top-level member: a comma when `{` already has one (the object has no fixed first member).
fn comma(out: &mut String) {
    if out.len() > 1 { lit(out, ","); }
}

fn put_top(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v {
        comma(out);
        lit(out, key);
        text_val(out, t);
    }
}

fn is_pending(s: AStatus) -> bool { matches!(s, AStatus::Pending) }

// browserApprovalOf after `summary`: url, tabId, handoffNext, scope, browserAction, scopes as one object text; "" for any other kind.
fn browser_approval_parts(a: &BApproval) -> String {
    let mut o = String::with_capacity(512);
    match a.kind {
        AKind::OtherKind => return o,
        AKind::BrowserOrigin | AKind::BrowserHandoff | AKind::BrowserAction => {}
    }
    lit(&mut o, "{");
    put_top(&mut o, "\"url\":", &a.url);
    put_top(&mut o, "\"tabId\":", &a.tab_id);
    if a.handoff_agent {
        comma(&mut o);
        lit(&mut o, "\"handoffNext\":\"agent\"");
    }
    if let Some(s) = a.scope {
        comma(&mut o);
        lit(&mut o, "\"scope\":");
        push_scope(&mut o, s);
    }
    let mut remember = false;
    match a.kind {
        AKind::BrowserAction => {
            if let Some(x) = &a.action {
                remember = x.remember;
                comma(&mut o);
                lit(&mut o, "\"browserAction\":");
                push_action(&mut o, x);
            }
        }
        AKind::BrowserOrigin | AKind::BrowserHandoff | AKind::OtherKind => {}
    }
    if is_pending(a.status) {
        match a.kind {
            AKind::BrowserOrigin => {
                comma(&mut o);
                lit(&mut o, "\"scopes\":[\"once\",\"project\"]");
            }
            AKind::BrowserAction => {
                comma(&mut o);
                if remember { lit(&mut o, "\"scopes\":[\"once\",\"project\"]"); } else { lit(&mut o, "\"scopes\":[\"once\"]"); }
            }
            AKind::BrowserHandoff | AKind::OtherKind => {}
        }
    }
    lit(&mut o, "}");
    o
}

// ---- approvalOf / approvalBaseOf ----
fn is_ko(lang: Lang) -> bool { matches!(lang, Lang::Ko) }

/// APPROVAL_STATUS / APPROVAL_STATUS_EN.
fn push_word(out: &mut String, status: AStatus, ko: bool) {
    lit(out, match status {
        AStatus::Pending => pick(ko, "기다리는 중", "waiting"),
        AStatus::Accepted => pick(ko, "허용함", "allowed"),
        AStatus::Declined => pick(ko, "거절함", "declined"),
        AStatus::Expired => pick(ko, "만료됨", "expired"),
    });
}

fn push_status_name(out: &mut String, status: AStatus) {
    lit(out, match status {
        AStatus::Pending => "\"pending\"",
        AStatus::Accepted => "\"accepted\"",
        AStatus::Declined => "\"declined\"",
        AStatus::Expired => "\"expired\"",
    });
}

fn push_kind_name(out: &mut String, kind: Kind) {
    lit(out, match kind {
        Kind::Command => "\"command\"",
        Kind::FileChange => "\"file-change\"",
        Kind::Question => "\"question\"",
        Kind::Elicitation => "\"elicitation\"",
        Kind::BrowserOrigin => "\"browser-origin\"",
        Kind::BrowserHandoff => "\"browser-handoff\"",
        Kind::BrowserAction => "\"browser-action\"",
        Kind::McpTool => "\"mcp-tool\"",
        Kind::AppCall => "\"app-action\"",
    });
}

/// `{id, attemptId, kind, cwd, status, createdAt, summary: ` (the summary value follows).
fn push_head(out: &mut String, item: &Item, kind: Kind) {
    lit(out, "{\"id\":");
    text_val(out, &item.id);
    lit(out, ",\"attemptId\":");
    text_val(out, &item.attempt_id);
    lit(out, ",\"kind\":");
    push_kind_name(out, kind);
    lit(out, ",\"cwd\":");
    text_val(out, &item.cwd);
    lit(out, ",\"status\":");
    push_status_name(out, item.status);
    lit(out, ",\"createdAt\":");
    text_val(out, &item.created_at);
    lit(out, ",\"summary\":");
}

fn push_ids(out: &mut String, item: &Item) {
    put(out, ",\"itemId\":", &item.item_id);
    put(out, ",\"resolvedAt\":", &item.resolved_at);
}

fn push_answered(out: &mut String, item: &Item) {
    if let Some(t) = answered_by_of(&item.answered) {
        lit(out, ",\"answeredBy\":");
        lit(out, &t);
    }
}

fn structured_base(out: &mut String, item: &Item, a: &AppAction, lang: Lang) {
    push_head(out, item, Kind::AppCall);
    let mut what = String::new();
    push_word(&mut what, item.status, is_ko(lang));
    lit(&mut what, ": ");
    let line = first_line(lim(&a.title), 150);
    lit(&mut what, &line);
    let summary = cut(&what, 200);
    text_val(out, &summary);
    lit(out, ",\"appAction\":");
    let body = app_action_of(a);
    lit(out, &body);
    push_ids(out, item);
    push_answered(out, item);
}

/// `MCP ${label} · ${tool}`; no `mcp` gives two empty names.
fn mcp_command(mcp: &Option<Mcp>) -> String {
    let mut c = String::new();
    lit(&mut c, "MCP ");
    match mcp {
        Some(m) => {
            lit(&mut c, lim(&m.label));
            lit(&mut c, " · ");
            lit(&mut c, lim(&m.tool));
        }
        None => lit(&mut c, " · "),
    }
    c
}

fn mcp_base(out: &mut String, item: &Item) {
    let command = mcp_command(&item.mcp);
    push_head(out, item, Kind::Command);
    let mut what = String::new();
    lit(&mut what, "명령 승인 ");
    push_word(&mut what, item.status, true);
    lit(&mut what, ": ");
    let line = first_line(&command, 150);
    lit(&mut what, &line);
    let summary = cut(&what, 200);
    text_val(out, &summary);
    lit(out, ",\"command\":");
    let shown = first_line(&command, 300);
    text_val(out, &shown);
    push_ids(out, item);
    push_answered(out, item);
}

fn folded_base(out: &mut String, item: &Item, a: &AppAction, lang: Lang) {
    let f = fold_of(a, item.status, lang);
    push_head(out, item, Kind::Command);
    text_val(out, &f.summary);
    lit(out, ",\"command\":");
    text_val(out, &f.command);
    lit(out, ",\"reason\":");
    text_val(out, &f.reason);
    put(out, ",\"details\":", &f.details);
    push_ids(out, item);
    push_answered(out, item);
}

/// `info === undefined` folds like an empty card.
fn no_action() -> AppAction {
    AppAction {
        action: String::new(), title: String::new(), targets: None, change: None, undo: None, undo_i18n_json: None, irreversible: None,
        external: None, details: None, details_i18n_json: None, plan: None, chain: None,
    }
}

/// `firstLine(value, 150)`; undefined is "".
fn line_part(v: &Option<String>) -> String {
    match v {
        Some(t) => first_line(lim(t), 150),
        None => String::new(),
    }
}

/// `firstLine(scrub(reason ?? ''), 150)`.
fn scrubbed_line(v: &Option<String>) -> String {
    match v {
        Some(t) => {
            let s = scrub(lim(t));
            if s.len() <= 500000 { return first_line(&s, 150); }
            String::new()
        }
        None => String::new(),
    }
}

fn push_head_word(what: &mut String, head: &str, status: AStatus) {
    lit(what, head);
    push_word(what, status, true);
}

fn generic_what(item: &Item) -> String {
    let mut w = String::new();
    match item.kind {
        Kind::Elicitation => {
            push_head_word(&mut w, "도구 요청 ", item.status);
            lit(&mut w, ": ");
            let line = line_part(&item.elicitation_message);
            lit(&mut w, &line);
        }
        Kind::BrowserOrigin => {
            push_head_word(&mut w, "브라우저 바깥 주소 승인 ", item.status);
            lit(&mut w, ": ");
            let line = line_part(&item.origin);
            lit(&mut w, &line);
            lit(&mut w, " · 앱에서 답해 줘");
        }
        Kind::BrowserHandoff => {
            push_head_word(&mut w, "브라우저 넘겨받기 ", item.status);
            lit(&mut w, ": ");
            let line = scrubbed_line(&item.reason);
            lit(&mut w, &line);
            lit(&mut w, " · 이 컴퓨터의 Lair 앱에서 해 줘");
        }
        Kind::Question => {
            push_head_word(&mut w, "질문 ", item.status);
            lit(&mut w, ": ");
            if item.has_questions && !item.questions.is_empty() {
                let line = first_line(lim(&item.questions[0].question), 150);
                lit(&mut w, &line);
            }
        }
        Kind::FileChange => push_head_word(&mut w, "파일 변경 승인 ", item.status),
        Kind::Command | Kind::BrowserAction | Kind::McpTool | Kind::AppCall => command_what(&mut w, item),
    }
    w
}

fn command_what(w: &mut String, item: &Item) {
    push_head_word(w, "명령 승인 ", item.status);
    lit(w, ": ");
    let line = line_part(&item.command);
    lit(w, &line);
}

fn push_summary_value(out: &mut String, item: &Item, lang: Lang, browser: bool) {
    if browser {
        if let Some(t) = browser_summary_of(&item.browser, lang) {
            text_val(out, &t);
            return;
        }
    }
    let what = generic_what(item);
    let summary = cut(&what, 200);
    text_val(out, &summary);
}

fn push_plain_fields(out: &mut String, item: &Item) {
    let handoff = is_handoff(item.kind);
    put(out, ",\"itemId\":", &item.item_id);
    put(out, ",\"command\":", &item.command);
    if handoff { put_scrubbed(out, ",\"reason\":", &item.reason); }
    else { put(out, ",\"reason\":", &item.reason); }
    put(out, ",\"details\":", &item.details);
    put(out, ",\"origin\":", &item.origin);
    put(out, ",\"resolvedAt\":", &item.resolved_at);
    if !handoff { put_i18n(out, ",\"reasonI18n\":", &item.reason_i18n); }
}

fn is_handoff(kind: Kind) -> bool { matches!(kind, Kind::BrowserHandoff) }

fn push_option(out: &mut String, v: &Opt) {
    lit(out, "{\"label\":");
    text_val(out, &v.label);
    lit(out, ",\"description\":");
    text_val(out, &v.description);
    lit(out, "}");
}

fn push_question(out: &mut String, q: &Question) {
    lit(out, "{\"question\":");
    text_val(out, &q.question);
    lit(out, ",\"header\":");
    text_val(out, &q.header);
    if q.multi_select { lit(out, ",\"multiSelect\":true,\"options\":["); }
    else { lit(out, ",\"multiSelect\":false,\"options\":["); }
    for (i, v) in q.options.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_option(out, v);
    }
    lit(out, "]}");
}

fn push_questions(out: &mut String, item: &Item) {
    if !item.has_questions { return; }
    lit(out, ",\"questions\":[");
    for (i, q) in item.questions.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        push_question(out, q);
    }
    lit(out, "]");
}

fn push_answers(out: &mut String, item: &Item) {
    if !item.has_answers { return; }
    lit(out, ",\"answers\":{");
    for (i, p) in item.answers.iter().enumerate() {
        if i > 0 { lit(out, ","); }
        text_val(out, &p.key);
        lit(out, ":");
        text_val(out, &p.value);
    }
    lit(out, "}");
}

fn push_act(out: &mut String, action: Option<Act>) {
    if let Some(a) = action {
        lit(out, match a {
            Act::Accept => ",\"action\":\"accept\"",
            Act::Decline => ",\"action\":\"decline\"",
            Act::Cancel => ",\"action\":\"cancel\"",
        });
    }
}

fn is_command(kind: Kind) -> bool { matches!(kind, Kind::Command) }

fn push_repeat(out: &mut String, item: &Item, structured: bool) {
    if !structured || !is_command(item.kind) || !present(&item.command) { return; }
    if let Some(t) = item.repeat {
        lit(out, match t {
            Tool::Bash => ",\"repeat\":{\"tool\":\"bash\"}",
            Tool::Powershell => ",\"repeat\":{\"tool\":\"powershell\"}",
            Tool::Exec => ",\"repeat\":{\"tool\":\"exec\"}",
        });
    }
}

fn generic_base(out: &mut String, item: &Item, lang: Lang, structured: bool, browser: bool) {
    push_head(out, item, item.kind);
    push_summary_value(out, item, lang, browser);
    push_plain_fields(out, item);
    push_questions(out, item);
    push_answers(out, item);
    put_raw(out, ",\"elicitation\":", &item.elicitation_json);
    push_act(out, item.action);
    put_raw(out, ",\"content\":", &item.content_json);
    push_repeat(out, item, structured);
    push_answered(out, item);
}

fn app_base(out: &mut String, item: &Item, lang: Lang, structured: bool) {
    match &item.app_action {
        Some(a) => {
            if structured { structured_base(out, item, a, lang); return; }
            folded_base(out, item, a, lang);
        }
        None => {
            let a = no_action();
            folded_base(out, item, &a, lang);
        }
    }
}

/// The members of the browser parts object are appended to ours.
fn push_browser_parts(out: &mut String, item: &Item) {
    let parts = browser_approval_parts(&item.browser);
    let n = parts.len();
    if n > 2 {
        lit(out, ",");
        lit(out, &parts[1..n - 1]);
    }
}

fn approval_of(item: &Item, lang: Lang, structured: bool, more: &More) -> String {
    let mut out = String::with_capacity(512);
    match item.kind {
        Kind::AppCall => app_base(&mut out, item, lang, structured),
        Kind::McpTool => mcp_base(&mut out, item),
        Kind::Command | Kind::FileChange | Kind::Question | Kind::Elicitation | Kind::BrowserOrigin | Kind::BrowserHandoff | Kind::BrowserAction => {
            generic_base(&mut out, item, lang, structured, more.browser)
        }
    }
    if structured {
        if item.allowed_for { lit(&mut out, ",\"allowedFor\":\"session\""); }
        if item.allowed_by { lit(&mut out, ",\"allowedBy\":\"session\""); }
    }
    put_flag(&mut out, ",\"canRaise\":", more.can_raise);
    if more.browser { push_browser_parts(&mut out, item); }
    lit(&mut out, "}");
    out
}

// ==== copied from bench/l3/browserappr ====

#[derive(Clone, Copy)]
pub enum WKind { Handoff, Takeover }
#[derive(Clone, Copy)]
pub enum WState { Waiting, Returned, Closed }
#[derive(Clone, Copy)]
pub enum Auto { Idle, Untouched }
pub struct Wait {
    pub id: String, pub kind: WKind, pub at: String, pub state: WState, pub reason: Option<String>, pub url: Option<String>, pub ended_at: Option<String>,
    pub auto: Option<Auto>,
}

fn push_wkind(out: &mut String, v: WKind) { name_val(out, match v { WKind::Handoff => "handoff", WKind::Takeover => "takeover" }); }
fn push_wstate(out: &mut String, v: WState) { name_val(out, match v { WState::Waiting => "waiting", WState::Returned => "returned", WState::Closed => "closed" }); }
fn push_auto(out: &mut String, v: Auto) { name_val(out, match v { Auto::Idle => "idle", Auto::Untouched => "untouched" }); }

fn wait_json(out: &mut String, w: &Wait) {
    lit(out, "{\"id\":");
    text_val(out, &w.id);
    lit(out, ",\"kind\":");
    push_wkind(out, w.kind);
    lit(out, ",\"at\":");
    text_val(out, &w.at);
    lit(out, ",\"state\":");
    push_wstate(out, w.state);
    put_scrubbed(out, ",\"reason\":", &w.reason);
    put(out, ",\"url\":", &w.url);
    put(out, ",\"endedAt\":", &w.ended_at);
    if let Some(x) = w.auto {
        lit(out, ",\"auto\":");
        push_auto(out, x);
    }
    lit(out, "}");
}

fn browser_waits_of(ws: &[Wait]) -> String {
    let mut o = String::with_capacity(64 + 256 * ws.len());
    lit(&mut o, "[");
    for (i, w) in ws.iter().enumerate() {
        if i > 0 { lit(&mut o, ","); }
        wait_json(&mut o, w);
    }
    lit(&mut o, "]");
    o
}

// ==== copied from bench/l3/raiseverdict ====

fn raise_to_full_allowed(kind: &str, settings_assistant: bool, run_as: bool, execution_approval: &str) -> bool {
    (kind == "command" || kind == "file-change") && execution_approval != "full" && !settings_assistant && !run_as
}

// ==== copied from bench/l3/phonemore ====

pub struct Base { pub id: String, pub kind: String, pub cwd: String, pub created_at: String, pub summary: String, pub command: Option<String> }

// autoApprovalOf (116-121)
fn auto_approval_of(base: &Base, rowless: bool) -> String {
    let mut o = String::with_capacity(512);
    lit(&mut o, "{\"id\":");
    text_val(&mut o, &base.id);
    lit(&mut o, ",\"kind\":");
    text_val(&mut o, &base.kind);
    lit(&mut o, ",\"cwd\":");
    text_val(&mut o, &base.cwd);
    lit(&mut o, ",\"at\":");
    text_val(&mut o, &base.created_at);
    lit(&mut o, ",\"summary\":");
    text_val(&mut o, &base.summary);
    put(&mut o, ",\"command\":", &base.command);
    if rowless { lit(&mut o, ",\"rowless\":true"); }
    lit(&mut o, "}");
    o
}

// ==== LMAP-XF: Lair dc75b4738 src/remote/phone-shapes.ts `turnOf` 1050-1068 ====

#[derive(Clone, Copy)]
pub enum Mode { Ask, Workspace, Full }
pub struct AItem { pub item: Item, pub auto: bool, pub rowless: bool }
#[derive(Clone, Copy)]
pub struct Sess { pub settings_assistant: bool, pub run_as: bool }
#[derive(Clone, Copy)]
pub struct Ctx { pub lang: Option<Lang>, pub session: Option<Sess> }

fn mode_name(m: Option<Mode>) -> &'static str {
    match m {
        Some(Mode::Ask) | None => "ask",
        Some(Mode::Workspace) => "workspace",
        Some(Mode::Full) => "full",
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Command => "command",
        Kind::FileChange => "file-change",
        Kind::Question => "question",
        Kind::Elicitation => "elicitation",
        Kind::BrowserOrigin => "browser-origin",
        Kind::BrowserHandoff => "browser-handoff",
        Kind::BrowserAction => "browser-action",
        Kind::McpTool => "mcp-tool",
        Kind::AppCall => "app-action",
    }
}

fn lang_of(l: Option<Lang>) -> Lang { l.unwrap_or(Lang::Ko) }

fn is_manual(a: &AItem, structured: bool) -> bool {
    !a.auto || (structured && a.item.allowed_by && matches!(a.item.status, AStatus::Accepted))
}

fn can_raise_of(item: &Item, ctx: &Ctx, exec_approval: Option<Mode>) -> Option<bool> {
    match item.status {
        AStatus::Pending => ctx.session.map(|s| raise_to_full_allowed(kind_name(item.kind), s.settings_assistant, s.run_as, mode_name(exec_approval))),
        AStatus::Accepted | AStatus::Declined | AStatus::Expired => None,
    }
}

fn auto_base_of(item: &Item, lang: Lang) -> Base {
    let mut kind = item.kind;
    let summary;
    let command;
    match item.kind {
        Kind::AppCall => {
            kind = Kind::Command;
            let f = match &item.app_action {
                Some(a) => fold_of(a, item.status, lang),
                None => fold_of(&no_action(), item.status, lang),
            };
            summary = f.summary;
            command = Some(f.command);
        }
        Kind::McpTool => {
            kind = Kind::Command;
            let full = mcp_command(&item.mcp);
            let mut what = String::new();
            lit(&mut what, "명령 승인 ");
            push_word(&mut what, item.status, true);
            lit(&mut what, ": ");
            let line = first_line(&full, 150);
            lit(&mut what, &line);
            summary = cut(&what, 200);
            command = Some(first_line(&full, 300));
        }
        Kind::Command | Kind::FileChange | Kind::Question | Kind::Elicitation | Kind::BrowserOrigin | Kind::BrowserHandoff | Kind::BrowserAction => {
            summary = generic_summary(item);
            command = item.command.clone();
        }
    }
    Base {
        id: item.id.clone(), kind: kind_name(kind).to_string(), cwd: item.cwd.clone(), created_at: item.created_at.clone(),
        summary, command,
    }
}

fn generic_summary(item: &Item) -> String {
    let what = generic_what(item);
    cut(&what, 200)
}

fn push_approvals(o: &mut String, items: &[AItem], ctx: &Ctx, exec_approval: Option<Mode>, structured: bool, browser: bool) {
    let lang = lang_of(ctx.lang);
    let mut any = false;
    for a in items {
        if is_manual(a, structured) {
            if any {
                lit(o, ",");
            } else {
                if o.len() > 1 { lit(o, ","); }
                lit(o, "\"approvals\":[");
                any = true;
            }
            let more = More { can_raise: can_raise_of(&a.item, ctx, exec_approval), browser };
            let one = approval_of(&a.item, lang, structured, &more);
            lit(o, &one);
        }
    }
    if any { lit(o, "]"); }
}

fn push_waits(o: &mut String, waits: &[Wait], browser: bool) {
    if browser && !waits.is_empty() {
        if o.len() > 1 { lit(o, ","); }
        lit(o, "\"browserWaits\":");
        let list = browser_waits_of(waits);
        lit(o, &list);
    }
}

fn push_autos(o: &mut String, items: &[AItem], lang: Lang) {
    let mut any = false;
    for a in items {
        if a.auto {
            if any {
                lit(o, ",");
            } else {
                if o.len() > 1 { lit(o, ","); }
                lit(o, "\"autoApprovals\":[");
                any = true;
            }
            let base = auto_base_of(&a.item, lang);
            let one = auto_approval_of(&base, a.rowless);
            lit(o, &one);
        }
    }
    if any { lit(o, "]"); }
}

pub fn turn_approvals_of(items: &[AItem], exec_approval: Option<Mode>, ctx: Ctx, structured: bool, browser: bool, waits: &[Wait]) -> String {
    let mut o = String::with_capacity(64 + 512 * items.len());
    lit(&mut o, "{");
    push_approvals(&mut o, items, &ctx, exec_approval, structured, browser);
    push_waits(&mut o, waits, browser);
    push_autos(&mut o, items, lang_of(ctx.lang));
    lit(&mut o, "}");
    o
}
