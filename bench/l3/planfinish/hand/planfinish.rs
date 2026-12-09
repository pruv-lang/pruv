//! LMAP-WU hand Rust: Lair dc75b4738 src/backend/app-actions.ts `runPlan` finish block (2617-2661), `smallSummary` (2670), `completedSteps` (2680) and the
//! callees `tx` (282), `clip` (298), `planDefaultTitle` (1041), CREATE_SESSION, wire.ts `wire` (31-34) and `wireLocal` / `render` for `planAcceptedNote`.
//! Same types, fns and loops as root.pruv. `plan_finish` writes one JSON object (the finish values) in one pass into one `String`.
//! Copied read-only: the writer (`lit`, `text_val`, `uint_val`) from bench/l3/updview (the same code as delegview); `width`, `units`, `cut` from
//! bench/l3/phonetext. Bytes are u8, positions and counts usize.

pub enum Lang { Ko, En }
pub enum SStatus { Pending, Running, Done, Failed, Skipped, NotRun }
pub enum Outcome { Done, Accepted, Blocked, Conflict, Partial, Failed, Unknown }
pub enum Effect { Read, View, Change }
pub enum Stop { User, Failure, Aborted }
pub struct EndStep { pub status: SStatus, pub outcome: Option<Outcome>, pub title_ko: String, pub title_en: String, pub title: String, pub effect: Effect }
pub struct PlanEnd { pub stop: Option<Stop>, pub failed_at: Option<usize>, pub given_title: bool, pub plan_title: String, pub language: Lang, pub text_language: Lang }
pub struct Counts { pub total: usize, pub done: usize, pub skipped: usize, pub accepted: usize, pub stop: Option<Stop>, pub failed_step: Option<usize> }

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

fn lit(out: &mut String, s: &str) {
    if out.len() + s.len() <= CAP { out.push_str(s); }
}

// A JSON string value: quotes and the JSON.stringify body.
fn text_val(out: &mut String, v: &str) {
    if out.len() + 6 * v.len() + 8 <= CAP {
        out.push('"');
        push_escaped(out, v);
        out.push('"');
    }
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
/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
}

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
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

// ---------------------------------------------------------------- finish values
// `planAcceptedNote` ({count} filled with String(count)) in the language `said`.
fn accepted_note(out: &mut String, count: usize, said: &Lang) {
    match said {
        Lang::Ko => { lit(out, "완료로 센 단계 중 "); uint_val(out, count); lit(out, "개는 호출 접수(accepted)까지만 확인했습니다."); }
        Lang::En => { uint_val(out, count); lit(out, " of the steps counted as done were only confirmed as accepted (the call was received)."); }
    }
}

// `${failedStep}`: the number, or JS `undefined` when a failure carries no failed step.
fn step_no(out: &mut String, failed_step: Option<usize>) {
    match failed_step {
        Some(n) => uint_val(out, n),
        None => lit(out, "undefined"),
    }
}

fn failed_text(out: &mut String, failed_step: Option<usize>, done: usize, said: &Lang) {
    match said {
        Lang::Ko => { step_no(out, failed_step); lit(out, "번째 단계에서 멈췄습니다. "); uint_val(out, done); lit(out, "단계 완료, 나머지는 실행하지 않았습니다."); }
        Lang::En => {
            lit(out, "Stopped at step "); step_no(out, failed_step); lit(out, ". "); uint_val(out, done);
            lit(out, " step(s) done; the rest were not run.");
        }
    }
}

// `summaryIn(said)`: the plain summary text.
fn summary_text(total: usize, done: usize, skipped: usize, accepted: usize, stop: &Option<Stop>, failed_step: Option<usize>, said: &Lang) -> String {
    let mut o = String::with_capacity(160);
    let all_ok = no_stop(stop) && no_step(failed_step);
    if all_ok {
        match said {
            Lang::Ko => {
                uint_val(&mut o, total);
                lit(&mut o, "단계를 모두 마쳤습니다");
                if skipped > 0 { lit(&mut o, " (건너뜀 "); uint_val(&mut o, skipped); lit(&mut o, ")"); }
                lit(&mut o, ".");
            }
            Lang::En => {
                lit(&mut o, "All ");
                uint_val(&mut o, total);
                lit(&mut o, " steps finished");
                if skipped > 0 { lit(&mut o, " ("); uint_val(&mut o, skipped); lit(&mut o, " skipped)"); }
                lit(&mut o, ".");
            }
        }
    } else {
        match stop {
            Some(s) => match s {
                Stop::User => match said {
                    Lang::Ko => { lit(&mut o, "멈추기를 눌러 "); uint_val(&mut o, done); lit(&mut o, "단계를 마치고 멈췄습니다. 남은 단계는 실행하지 않았습니다."); }
                    Lang::En => { lit(&mut o, "Stopped on request after "); uint_val(&mut o, done); lit(&mut o, " step(s). The remaining steps were not run."); }
                },
                Stop::Aborted => match said {
                    Lang::Ko => { lit(&mut o, "요청이 멈춰 "); uint_val(&mut o, done); lit(&mut o, "단계까지 실행했습니다."); }
                    Lang::En => { lit(&mut o, "The request stopped after "); uint_val(&mut o, done); lit(&mut o, " step(s)."); }
                },
                Stop::Failure => failed_text(&mut o, failed_step, done, said),
            },
            None => failed_text(&mut o, failed_step, done, said),
        }
    }
    if accepted > 0 {
        lit(&mut o, " ");
        accepted_note(&mut o, accepted, said);
    }
    o
}

fn no_stop(stop: &Option<Stop>) -> bool {
    match stop {
        Some(_) => false,
        None => true,
    }
}

fn no_step(v: Option<usize>) -> bool {
    match v {
        Some(_) => false,
        None => true,
    }
}

pub fn summary_in(c: &Counts, said: &Lang) -> String {
    summary_text(c.total, c.done, c.skipped, c.accepted, &c.stop, c.failed_step, said)
}

// `smallSummary` (2670): the host passes `entry.name`, `follow !== undefined`, the plan length and `outcome?.result !== undefined`.
pub fn small_summary(action: &str, has_follow: bool, total: usize, has_result: bool) -> bool {
    if !has_result { return false; }
    if action == "request.send" || action == "request.stop" { return true; }
    action == "request.create-session" && has_follow && total <= 6
}

// The status after the not-run rewrite: pending and running become not-run.
fn push_final_status(out: &mut String, v: &SStatus) {
    lit(out, match v {
        SStatus::Pending => "\"not-run\"", SStatus::Running => "\"not-run\"", SStatus::Done => "\"done\"",
        SStatus::Failed => "\"failed\"", SStatus::Skipped => "\"skipped\"", SStatus::NotRun => "\"not-run\"",
    });
}

fn push_outcome(out: &mut String, v: &Outcome) {
    lit(out, match v {
        Outcome::Done => "\"done\"", Outcome::Accepted => "\"accepted\"", Outcome::Blocked => "\"blocked\"", Outcome::Conflict => "\"conflict\"",
        Outcome::Partial => "\"partial\"", Outcome::Failed => "\"failed\"", Outcome::Unknown => "\"unknown\"",
    });
}

fn is_read(v: &Effect) -> bool {
    match v {
        Effect::Read => true,
        Effect::View => false,
        Effect::Change => false,
    }
}

fn is_accepted(v: &Option<Outcome>) -> bool {
    match v {
        Some(x) => match x {
            Outcome::Accepted => true,
            _ => false,
        },
        None => false,
    }
}

// `outcomes[at]?.outcome`; an index past the plan reads as absent.
fn outcome_at(steps: &[EndStep], at: usize) -> &Option<Outcome> {
    if at < steps.len() { return &steps[at].outcome; }
    &None
}

// `overall` (2643-2645).
fn push_overall(out: &mut String, steps: &[EndStep], all_ok: bool, failed_at: Option<usize>, done: usize) {
    if all_ok { lit(out, "\"done\""); return; }
    match failed_at {
        Some(at) => {
            let found = outcome_at(steps, at);
            if done == 0 {
                match found {
                    Some(x) => push_outcome(out, x),
                    None => lit(out, "\"failed\""),
                }
            } else {
                match found {
                    Some(x) => match x {
                        Outcome::Unknown => lit(out, "\"unknown\""),
                        _ => lit(out, "\"partial\""),
                    },
                    None => lit(out, "\"partial\""),
                }
            }
        }
        None => lit(out, "\"partial\""),
    }
}

// `titleArgs`: the given title in both slots, or the app default pair.
fn push_title_args(out: &mut String, given: bool, plan_title: &str) {
    lit(out, "\"title\":");
    if given { text_val(out, plan_title); } else { lit(out, "\"앱 동작 계획\""); }
    lit(out, ",\"titleEn\":");
    if given { text_val(out, plan_title); } else { lit(out, "\"App action plan\""); }
}

// `planLine`: `{key, args}` as `wire` builds it.
fn push_plan_line(out: &mut String, e: &PlanEnd, all_ok: bool, total: usize, done: usize, skipped: usize, failed_step: Option<usize>, names: &str, names_en: &str) {
    if all_ok {
        if skipped > 0 { lit(out, "{\"key\":\"wireWork.appAction.planLineAllSkipped\",\"args\":{"); }
        else { lit(out, "{\"key\":\"wireWork.appAction.planLineAll\",\"args\":{"); }
        push_title_args(out, e.given_title, &e.plan_title);
        lit(out, ",\"total\":");
        uint_val(out, total);
        if skipped > 0 { lit(out, ",\"skipped\":"); uint_val(out, skipped); }
        lit(out, ",\"names\":");
        text_val(out, names);
        lit(out, ",\"namesEn\":");
        text_val(out, names_en);
        lit(out, "}}");
        return;
    }
    match &e.stop {
        Some(s) => match s {
            Stop::User => {
                lit(out, "{\"key\":\"wireWork.appAction.planLineUser\",\"args\":{");
                push_title_args(out, e.given_title, &e.plan_title);
                lit(out, ",\"done\":");
                uint_val(out, done);
                lit(out, "}}");
            }
            Stop::Aborted => {
                lit(out, "{\"key\":\"wireWork.appAction.planLineAborted\",\"args\":{");
                push_title_args(out, e.given_title, &e.plan_title);
                lit(out, ",\"done\":");
                uint_val(out, done);
                lit(out, "}}");
            }
            Stop::Failure => push_stopped(out, e, done, failed_step),
        },
        None => push_stopped(out, e, done, failed_step),
    }
}

// `planLineStopped`: `step: failedStep ?? 0`.
fn push_stopped(out: &mut String, e: &PlanEnd, done: usize, failed_step: Option<usize>) {
    lit(out, "{\"key\":\"wireWork.appAction.planLineStopped\",\"args\":{");
    push_title_args(out, e.given_title, &e.plan_title);
    lit(out, ",\"step\":");
    match failed_step {
        Some(n) => uint_val(out, n),
        None => lit(out, "0"),
    }
    lit(out, ",\"done\":");
    uint_val(out, done);
    lit(out, "}}");
}

// The failed step number (`failedAt + 1`); an index past 2^40 stays as it is (out of the judged range).
fn step_of(failed_at: Option<usize>) -> Option<usize> {
    match failed_at {
        Some(n) => {
            if n < 1099511627776 { return Some(n + 1); }
            Some(n)
        }
        None => None,
    }
}

pub fn plan_finish(steps: &[EndStep], e: &PlanEnd) -> String {
    let total = steps.len();
    let all_ok = no_stop(&e.stop) && no_step(e.failed_at);
    let (mut done, mut skipped, mut accepted) = (0usize, 0usize, 0usize);
    let mut all_read = true;
    let (mut names, mut names_en, mut titles) = (String::new(), String::new(), String::new());
    for i in 0..total {
        match steps[i].status {
            SStatus::Done => { done += 1; }
            SStatus::Skipped => { skipped += 1; }
            _ => {}
        }
        if is_accepted(&steps[i].outcome) { accepted += 1; }
        if !is_read(&steps[i].effect) { all_read = false; }
        if all_ok {
            if i > 0 {
                lit(&mut names, ", ");
                lit(&mut names_en, ", ");
                lit(&mut titles, ", ");
            }
            uint_val(&mut names, i + 1);
            lit(&mut names, ". ");
            lit(&mut names, &steps[i].title_ko);
            uint_val(&mut names_en, i + 1);
            lit(&mut names_en, ". ");
            lit(&mut names_en, &steps[i].title_en);
            uint_val(&mut titles, i + 1);
            lit(&mut titles, ". ");
            lit(&mut titles, &steps[i].title);
        }
    }
    let failed_step = step_of(e.failed_at);
    let summary = summary_text(total, done, skipped, accepted, &e.stop, failed_step, &e.language);
    let shown = summary_text(total, done, skipped, accepted, &e.stop, failed_step, &e.text_language);
    let mut text = String::with_capacity(64);
    lit(&mut text, &e.plan_title);
    lit(&mut text, " · ");
    lit(&mut text, &shown);
    if all_ok {
        lit(&mut text, " ");
        lit(&mut text, &titles);
    }

    let mut o = String::with_capacity(512);
    lit(&mut o, "{\"statuses\":[");
    for i in 0..total {
        if i > 0 { lit(&mut o, ","); }
        push_final_status(&mut o, &steps[i].status);
    }
    lit(&mut o, "],\"doneCount\":");
    uint_val(&mut o, done);
    lit(&mut o, ",\"skippedCount\":");
    uint_val(&mut o, skipped);
    lit(&mut o, ",\"acceptedCount\":");
    uint_val(&mut o, accepted);
    if all_ok { lit(&mut o, ",\"allOk\":true,\"state\":\"finished\""); }
    else { lit(&mut o, ",\"allOk\":false,\"state\":\"stopped\""); }
    match failed_step {
        Some(n) => { lit(&mut o, ",\"failedStep\":"); uint_val(&mut o, n); }
        None => {}
    }
    lit(&mut o, ",\"summary\":");
    text_val(&mut o, &summary);
    lit(&mut o, ",\"shownSummary\":");
    text_val(&mut o, &shown);
    lit(&mut o, ",\"liveSummary\":");
    fit_val(&mut o, &shown, 500, over(&shown, 500));
    lit(&mut o, ",\"overall\":");
    push_overall(&mut o, steps, all_ok, e.failed_at, done);
    if all_read { lit(&mut o, ",\"effect\":\"read\""); } else { lit(&mut o, ",\"effect\":\"change\""); }
    lit(&mut o, ",\"planLine\":");
    push_plan_line(&mut o, e, all_ok, total, done, skipped, failed_step, &names, &names_en);
    lit(&mut o, ",\"planLineText\":");
    text_val(&mut o, &text);
    lit(&mut o, ",\"detail\":");
    fit_val(&mut o, &text, 300, over(&text, 300));
    lit(&mut o, ",\"completedSteps\":[");
    let mut first = true;
    for i in 0..total {
        match steps[i].status {
            SStatus::Done => {
                if !first { lit(&mut o, ","); }
                first = false;
                uint_val(&mut o, i + 1);
            }
            _ => {}
        }
    }
    lit(&mut o, "]}");
    o
}
