#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Problem {
    Fine,
    Missing,
    Deliverable,
    Done,
    Targets,
    Verify,
    Conflicts,
    State,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field {
    Absent,
    Invalid,
    Present,
}
pub struct CardInput {
    targets: Field,
    confirmed: Option<i64>,
    candidate: Option<i64>,
    unknown: Option<i64>,
    note: Field,
    verify: Field,
    conflicts: Field,
    state: Field,
    by: Option<Author>,
}
#[derive(Debug, Clone, Copy)]
pub struct Author {
    session: i64,
    turn: i64,
}
pub struct Check {
    label: String,
    status: String,
}
pub struct Counts {
    confirmed: i64,
    candidate: i64,
    unknown: i64,
    note: Option<String>,
}
pub struct Card {
    deliverable: String,
    done: Vec<String>,
    targets: Option<Counts>,
    verify: Option<Vec<Check>>,
    conflicts: Option<Vec<String>>,
    state: Option<String>,
    by: Option<Author>,
    updated: i64,
}
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace()))
}
fn valid_text(s: &str) -> bool {
    let t = trim(s);
    !t.is_empty() && t.encode_utf16().count() <= 300
}
fn valid_lines(lines: &[String], minimum: usize) -> bool {
    (minimum..=5).contains(&lines.len()) && lines.iter().all(|l| valid_text(l))
}
fn clean_lines(lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines {
        out.push(trim(line).to_owned())
    }
    out
}
fn count_ok(v: Option<i64>) -> bool {
    v.is_some_and(|x| x >= 0)
}
fn valid_checks(items: &[Check]) -> bool {
    items.len() <= 5
        && items.iter().all(|v| {
            valid_text(&v.label) && matches!(v.status.as_str(), "planned" | "done" | "skipped")
        })
}
fn clean_checks(items: &[Check]) -> Vec<Check> {
    let mut out = Vec::new();
    for v in items {
        out.push(Check {
            label: trim(&v.label).to_owned(),
            status: v.status.clone(),
        })
    }
    out
}
fn valid_state(s: &str) -> bool {
    matches!(s, "working" | "done" | "waiting-user" | "blocked")
}
pub fn check_card(
    b: &Session,
    e: &Event,
    c: &CardInput,
    title: &str,
    done: &[String],
    note: &str,
    items: &[Check],
    conflicts: &[String],
    state: &str,
) -> Problem {
    if !current(b, e) || b.state == State::Closed {
        return Problem::Missing;
    }
    if !valid_text(title) {
        return Problem::Deliverable;
    }
    if !valid_lines(done, 1) {
        return Problem::Done;
    }
    if c.targets != Field::Absent
        && (c.targets == Field::Invalid
            || !count_ok(c.confirmed)
            || !count_ok(c.candidate)
            || !count_ok(c.unknown)
            || c.note == Field::Invalid
            || (c.note == Field::Present && note.encode_utf16().count() > 300))
    {
        return Problem::Targets;
    }
    if c.verify == Field::Invalid || (c.verify == Field::Present && !valid_checks(items)) {
        return Problem::Verify;
    }
    if c.conflicts == Field::Invalid
        || (c.conflicts == Field::Present && !valid_lines(conflicts, 0))
    {
        return Problem::Conflicts;
    }
    if c.state == Field::Invalid || (c.state == Field::Present && !valid_state(state)) {
        return Problem::State;
    }
    Problem::Fine
}
fn make_card(
    c: &CardInput,
    title: &str,
    done: &[String],
    note: &str,
    items: &[Check],
    conflicts: &[String],
    state: &str,
    now: i64,
) -> Card {
    Card {
        deliverable: trim(title).to_owned(),
        done: clean_lines(done),
        targets: (c.targets == Field::Present).then(|| Counts {
            confirmed: c.confirmed.unwrap_or_default(),
            candidate: c.candidate.unwrap_or_default(),
            unknown: c.unknown.unwrap_or_default(),
            note: (c.note == Field::Present && !note.is_empty()).then(|| note.to_owned()),
        }),
        verify: (c.verify == Field::Present).then(|| clean_checks(items)),
        conflicts: (c.conflicts == Field::Present).then(|| clean_lines(conflicts)),
        state: (c.state == Field::Present).then(|| state.to_owned()),
        by: c.by,
        updated: now,
    }
}
fn working_author(c: &CardInput, state: &str) -> Option<i64> {
    if c.state == Field::Present && state == "working" {
        c.by.map(|a| a.session)
    } else {
        None
    }
}
fn error_text(problem: Problem, lang: Lang) -> &'static str {
    match problem {
        Problem::Fine => "",
        Problem::Missing => {
            if lang == Lang::En {
                "The current budget was not found, so the work card was not saved."
            } else {
                "지금 예산을 찾을 수 없어 작업 카드를 저장하지 못했다."
            }
        }
        Problem::Deliverable => {
            if lang == Lang::En {
                "deliverable must be 1–300 characters."
            } else {
                "deliverable 은 1~300자여야 한다."
            }
        }
        Problem::Done => {
            if lang == Lang::En {
                "done must be 1–5 lines of at most 300 characters each."
            } else {
                "done 은 각 300자 이하 1~5줄이어야 한다."
            }
        }
        Problem::Targets => {
            if lang == Lang::En {
                "targets counts must be non-negative integers and note at most 300 characters."
            } else {
                "targets 의 수는 0 이상 정수여야 하고 note 는 300자 이하여야 한다."
            }
        }
        Problem::Verify => {
            if lang == Lang::En {
                "verify must be 0–5 items with a label of 1–300 characters and a status (planned, done or skipped)."
            } else {
                "verify 는 label 1~300자와 status(planned·done·skipped)를 가진 0~5개 항목이어야 한다."
            }
        }
        Problem::Conflicts => {
            if lang == Lang::En {
                "conflicts must be 0–5 lines of at most 300 characters each."
            } else {
                "conflicts 는 각 300자 이하 0~5줄이어야 한다."
            }
        }
        Problem::State => {
            if lang == Lang::En {
                "state must be one of working, done, waiting-user or blocked."
            } else {
                "state 는 working·done·waiting-user·blocked 중 하나여야 한다."
            }
        }
    }
}
pub fn target_number(x: f64) -> Option<i64> {
    if !x.is_finite() || x.fract() != 0.0 || x < 0.0 || x >= 9223372036854775808.0 {
        return None;
    }
    Some(x as i64)
}
