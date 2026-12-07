// LMAP-TO hand Rust for Lair src/backend/delegation/contract.ts (0e7fe6e4b). Same types, entries and loops as root.pruv.
// Texts are UTF-8; JS lengths are UTF-16 units counted from the text. Walks bytes as u8/usize (never widened to i64).
#![allow(dead_code)]

#[derive(Clone, Copy)]
pub enum ContractErr { BadInput, BadDone, BadReturns }
pub struct DoneArg { pub given: bool, pub is_list: bool, pub all_strings: bool, pub items: Vec<String> }
pub struct RetArg { pub given: bool, pub is_string: bool, pub text: String }
pub struct ContractOut { pub error: Option<ContractErr>, pub done: Vec<String>, pub from_input: bool, pub returns: Option<String> }

#[derive(Clone, Copy)]
pub enum ShellKind { NoShell, HasShell }
#[derive(Clone, Copy)]
pub enum MethodLine { NoShell, ShellLine, FinishShell, Parallel }
pub struct MLine { pub line: MethodLine }
#[derive(Clone, Copy)]
pub enum FinishLine { All, NoShell, ShellLine, Shell, Parallel, Partial, Scope }
pub struct FLine { pub line: FinishLine }

#[derive(Clone, Copy)]
pub enum TaskMode { Research, Generate, Check, Write }
#[derive(Clone, Copy)]
pub enum Part { Carry, Baseline, Task, WriteConditions, DoneList, ReturnsText, Goal, Scope, DoneNone, ReturnsDefault, Finish, ReportHow }
pub struct PartRow { pub part: Part }

pub struct CarryText {
    pub carry_head: String, pub outcome_line: String, pub summary_label: String, pub missing_label: String, pub evidence_label: String,
    pub no_format: String, pub body_label: String, pub not_full: String, pub priority: String,
}
pub struct Miss { pub item: String, pub reason: String }
pub struct Report { pub structured: bool, pub summary: String, pub missing: Vec<Miss>, pub evidence: Vec<String> }

#[derive(Clone, Copy)]
pub enum Outcome { Done, Partial, Blocked, Empty, Unstructured }
pub struct MissIn { pub ok: bool, pub item: String, pub reason: Option<String> }
pub struct LastReport { pub ok: bool, pub issues: bool, pub missing: Vec<MissIn> }
pub struct ReportLine { pub unstructured: bool, pub issues: bool, pub missing: Vec<String> }

#[derive(Clone, Copy)]
pub enum Rule { AllDone, NotDone }
pub struct OutSlot { pub set: bool, pub outcome: Outcome }
pub struct RemItem { pub id: String, pub command: bool, pub count: Option<i64> }
pub struct RemLine { pub prefix: String, pub left: i64 }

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

/// text.slice(0, n): the first n UTF-16 units. A cut inside a surrogate pair gives U+FFFD (KD-TO1).
fn slice_units(s: &str, n: usize) -> String {
    let b = s.as_bytes();
    let (mut used, mut off) = (0, 0);
    while off < b.len() && used < n {
        let w = width(b[off], b.len() - off);
        if w == 4 {
            if used + 1 == n {
                let mut out = s[..off].to_string();
                out.push('\u{FFFD}');
                return out;
            }
            used += 2;
        } else { used += 1; }
        off += w;
    }
    s[..off].to_string()
}

fn refusal(error: ContractErr) -> ContractOut {
    ContractOut { error: Some(error), done: Vec::new(), from_input: false, returns: None }
}

// parseContractInput: command refuses done / returns; done is a string list (trimmed, empties dropped, at most 5 items of 200 units);
// returns is a string of at most 300 units after trim.
pub fn parse_contract_input(command: bool, done: &DoneArg, returns: &RetArg) -> ContractOut {
    if command && (done.given || returns.given) { return refusal(ContractErr::BadInput); }
    let mut list: Vec<String> = Vec::new();
    if done.given {
        if !done.is_list || !done.all_strings { return refusal(ContractErr::BadDone); }
        for item in &done.items {
            if item.len() > 1000000 { return refusal(ContractErr::BadDone); }
            let t = trimmed(item);
            if !t.is_empty() { list.push(t.to_string()); }
        }
        if list.len() > 5 || list.iter().any(|t| units(t) > 200) { return refusal(ContractErr::BadDone); }
    }
    let mut kept: Option<String> = None;
    if returns.given {
        if !returns.is_string { return refusal(ContractErr::BadReturns); }
        let t = trimmed(&returns.text);
        if units(t) > 300 { return refusal(ContractErr::BadReturns); }
        if !t.is_empty() { kept = Some(t.to_string()); }
    }
    ContractOut { error: None, from_input: !list.is_empty(), done: list, returns: kept }
}

// methodLines: no shell -> finishNoShell; else the shell line (when the host has one) and finishShell; files -> finishParallel.
pub fn method_lines(shell: ShellKind, shell_line: bool, files: bool) -> Vec<MLine> {
    let mut lines: Vec<MLine> = Vec::new();
    match shell {
        ShellKind::NoShell => lines.push(MLine { line: MethodLine::NoShell }),
        ShellKind::HasShell => {
            if shell_line { lines.push(MLine { line: MethodLine::ShellLine }); }
            lines.push(MLine { line: MethodLine::FinishShell });
        }
    }
    if files { lines.push(MLine { line: MethodLine::Parallel }); }
    lines
}

// The finish list of workerTask: finishAll, the method lines (not for generate or without capabilities), finishPartial, finishScope.
pub fn finish_lines(generate: bool, has_caps: bool, shell: ShellKind, shell_line: bool, files: bool) -> Vec<FLine> {
    let mut lines: Vec<FLine> = vec![FLine { line: FinishLine::All }];
    if !generate && has_caps {
        match shell {
            ShellKind::NoShell => lines.push(FLine { line: FinishLine::NoShell }),
            ShellKind::HasShell => {
                if shell_line { lines.push(FLine { line: FinishLine::ShellLine }); }
                lines.push(FLine { line: FinishLine::Shell });
            }
        }
        if files { lines.push(FLine { line: FinishLine::Parallel }); }
    }
    lines.push(FLine { line: FinishLine::Partial });
    lines.push(FLine { line: FinishLine::Scope });
    lines
}

// workerTask part order. Write: reference parts + task (+ write conditions, done, returns when either exists).
// Others: reference parts, goal, scope (not generate, folder given), done, returns, finish, report how.
pub fn task_parts(mode: TaskMode, done_any: bool, has_returns: bool, has_folder: bool, has_carry: bool, has_baseline: bool) -> Vec<PartRow> {
    let mut parts: Vec<PartRow> = Vec::new();
    if has_carry { parts.push(PartRow { part: Part::Carry }); }
    if has_baseline { parts.push(PartRow { part: Part::Baseline }); }
    if let TaskMode::Write = mode {
        parts.push(PartRow { part: Part::Task });
        if done_any || has_returns {
            parts.push(PartRow { part: Part::WriteConditions });
            if done_any { parts.push(PartRow { part: Part::DoneList }); }
            if has_returns { parts.push(PartRow { part: Part::ReturnsText }); }
        }
        return parts;
    }
    parts.push(PartRow { part: Part::Goal });
    let generate = matches!(mode, TaskMode::Generate);
    if !generate && has_folder { parts.push(PartRow { part: Part::Scope }); }
    parts.push(PartRow { part: if done_any { Part::DoneList } else { Part::DoneNone } });
    parts.push(PartRow { part: if has_returns { Part::ReturnsText } else { Part::ReturnsDefault } });
    parts.push(PartRow { part: Part::Finish });
    parts.push(PartRow { part: Part::ReportHow });
    parts
}

fn render(t: &CarryText, r: &Report, body: &str, body_units: usize, bl: usize, ev: usize, sl: usize) -> String {
    let mut out = t.carry_head.clone();
    if r.structured {
        out.push('\n');
        out.push_str(&t.outcome_line);
        if sl > 0 {
            out.push('\n');
            out.push_str(&t.summary_label);
            out.push_str(": ");
            out.push_str(&slice_units(&r.summary, sl));
        }
        if !r.missing.is_empty() {
            out.push('\n');
            out.push_str(&t.missing_label);
            out.push(':');
            for (i, m) in r.missing.iter().enumerate() {
                if m.item.len() > 100000 || m.reason.len() > 100000 { continue; }
                out.push('\n');
                out.push_str(&(i + 1).to_string());
                out.push_str(") ");
                out.push_str(&m.item);
                if !m.reason.is_empty() {
                    out.push_str(" \u{2014} ");
                    out.push_str(&m.reason);
                }
            }
        }
        if ev > 0 {
            out.push('\n');
            out.push_str(&t.evidence_label);
            out.push(':');
            for e in &r.evidence[..ev] {
                if e.len() > 100000 { continue; }
                out.push_str("\n- ");
                out.push_str(e);
            }
        }
    } else {
        out.push('\n');
        out.push_str(&t.no_format);
    }
    if bl > 0 {
        out.push('\n');
        out.push_str(&t.body_label);
        out.push_str(":\n");
        out.push_str(&slice_units(body, bl));
        if bl < body_units {
            out.push('\n');
            out.push_str(&t.not_full);
        }
    }
    out.push('\n');
    out.push_str(&t.priority);
    out
}

// carryReport: shrink body, then evidence, then summary until the text is at most 6000 UTF-16 units; the missing list stays whole.
pub fn carry_report(text: &CarryText, report: &Report, body: &str) -> String {
    let body_units = units(body);
    let mut bl = body_units.min(4000);
    let (mut ev, mut sl) = if report.structured { (report.evidence.len(), units(&report.summary)) } else { (0, 0) };
    let mut out = render(text, report, body, body_units, bl, ev, sl);
    let mut n = units(&out);
    while n > 6000 && bl > 0 {
        bl = bl.saturating_sub(n - 6000);
        out = render(text, report, body, body_units, bl, ev, sl);
        n = units(&out);
    }
    while n > 6000 && ev > 0 {
        ev -= 1;
        out = render(text, report, body, body_units, bl, ev, sl);
        n = units(&out);
    }
    while n > 6000 && sl > 0 {
        sl = sl.saturating_sub(n - 6000);
        out = render(text, report, body, body_units, bl, ev, sl);
        n = units(&out);
    }
    out
}

// reportLines: unstructured -> the unstructured line; only done / partial / blocked with a last run report give a line.
pub fn report_lines(outcome: Option<Outcome>, runs: usize, last: &LastReport) -> Option<ReportLine> {
    let o = outcome?;
    if let Outcome::Unstructured = o { return Some(ReportLine { unstructured: true, issues: false, missing: Vec::new() }); }
    if matches!(o, Outcome::Empty) { return None; }
    if runs == 0 || !last.ok { return None; }
    let mut missing: Vec<String> = Vec::new();
    for m in &last.missing {
        if !m.ok || m.item.len() > 100000 { continue; }
        let mut line = (missing.len() + 1).to_string();
        line.push_str(") ");
        line.push_str(&m.item);
        if let Some(reason) = &m.reason {
            if !reason.is_empty() && reason.len() <= 100000 {
                line.push_str(" \u{2014} ");
                line.push_str(reason);
            }
        }
        missing.push(line);
    }
    Some(ReportLine { unstructured: false, issues: last.issues, missing })
}

// receivingRule: none for an empty list; every slot a done outcome -> allDone, else notDone.
pub fn receiving_rule(outcomes: &Vec<OutSlot>) -> Option<Rule> {
    if outcomes.is_empty() { return None; }
    if outcomes.iter().all(|s| s.set && matches!(s.outcome, Outcome::Done)) { Some(Rule::AllDone) } else { Some(Rule::NotDone) }
}

// followupChainLine gate: a follow-up delegation shows its count (default 1).
pub fn followup_chain(has_of: bool, count: Option<i64>) -> Option<i64> {
    if !has_of { return None; }
    Some(count.unwrap_or(1))
}

// remainingFollowups (copied from bench/l3/followline in shape): command mode 0, else max(0, 2 - count).
pub fn remaining_followups(command: bool, count: Option<i64>) -> i64 {
    if command { return 0; }
    let used = count.unwrap_or(0);
    if used >= 2 { return 0; }
    if used <= -9223372036854775805 { return i64::MAX; }
    2 - used
}

// remainingLines: the first 8 UTF-16 units of the id and the remaining count.
pub fn remaining_lines(items: &Vec<RemItem>) -> Vec<RemLine> {
    items.iter().filter(|item| item.id.len() <= 1000000)
        .map(|item| RemLine { prefix: slice_units(&item.id, 8), left: remaining_followups(item.command, item.count) }).collect()
}

// stillRunningLines minutes: unreadable start -> 0, else floor((now - started) / 60000), at least 0.
pub fn still_running_minutes(created: Option<i64>, now: i64) -> i64 {
    match created {
        None => 0,
        Some(started) => {
            if now <= started { 0 } else { (now - started) / 60000 }
        }
    }
}
