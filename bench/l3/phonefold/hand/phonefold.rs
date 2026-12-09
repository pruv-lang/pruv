//! LMAP-WZ hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts `approvalBaseOf`, the folded `app-action` branch (lines 852-927 without the
//! JSON object: `summary`, `command`, `reason`, `details`), with the constants it reads (`APPROVAL_STATUS` 68, `tx` 71, `APPROVAL_STATUS_EN` 72,
//! `PLAN_STATE` 74-75, `PLAN_STEPS_MAX` 78, `PLAN_STEP_LINE_MAX` 79, `PLAN_DETAILS_MAX` 96, `previewLine` 102). Same types, fns and loops as root.pruv.
//! Copied read-only from bench/l3/phonetext (LMAP-TN, pinned 0e7fe6e4b; lines 37-160 of phone-shapes.ts are identical at dc75b4738): `space_at`,
//! `space_before`, `width`, `units`, `trimmed`, `cut`, `has_bold`, `unbold`, `md_prefix`, `stripped`, `first_line`, `word_at`, `keep_word`,
//! `keeps_line`, `preview_size`, `phone_command_text`; adapted (read the actview `Step` directly): `plan_step_line`, `plan_preview_keep_size`,
//! `plan_preview_lines`. The input types are the hand types of bench/l3/actview (LMAP-WT). Bytes are u8, positions and counts usize.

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
pub fn fold_of(a: &AppAction, status: AStatus, lang: Lang) -> Fold {
    let ko = matches!(lang, Lang::Ko);
    if let Some(p) = &a.plan { return plan_fold(a, p, status, ko); }
    if let Some(c) = &a.chain { return chain_fold(a, c, status, ko); }
    single_fold(a, status, ko)
}
