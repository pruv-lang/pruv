// LMAP-CQ hand Rust: Lair f5eacd9d src/backend/auto-continue.ts `AUTO_CONTINUE_TEXT` (l130-142) and
// `autoContinueText` (l145-151), with `AUTO_CONTINUE_MAX` of src/shared/request-budget.ts l93. The `EngineTextEntry`
// table is one fn per entry taking the language code (0 ko, 1 en); `WorkCard` arrives per field (deliverable, done,
// verify labels and planned flags). One builder pass in the TS order: head, deliverable, done lines, the planned block
// only when a planned item exists, tail, joined by a blank line.

use std::fmt::Write;

// AUTO_CONTINUE_MAX (request-budget.ts l93)
pub fn auto_continue_max() -> i64 {
    2
}

// AUTO_CONTINUE_TEXT.head, the text before `${round}/${AUTO_CONTINUE_MAX})`
fn head_text(lang: i64) -> &'static str {
    if lang == 1 {
        return "The app is continuing automatically because the work card still has work left (";
    }
    "작업 카드에 남은 일이 있어 앱이 자동으로 이어 간다 ("
}

// AUTO_CONTINUE_TEXT.deliverable
fn deliverable_label(lang: i64) -> &'static str {
    if lang == 1 {
        return "Deliverable";
    }
    "산출물"
}

// AUTO_CONTINUE_TEXT.done
fn done_label(lang: i64) -> &'static str {
    if lang == 1 {
        return "Done conditions";
    }
    "완료 조건"
}

// AUTO_CONTINUE_TEXT.planned
fn planned_label(lang: i64) -> &'static str {
    if lang == 1 {
        return "Verification still planned";
    }
    "아직 안 한 확인 계획"
}

// AUTO_CONTINUE_TEXT.tail
fn tail_text(lang: i64) -> &'static str {
    if lang == 1 {
        return "Continue the remaining work. Delegate what can be delegated with delegate. If everything is finished, set the work_card state to done and give the final answer. If you need a user answer set it to waiting-user, and if you are blocked set it to blocked, write the reason and finish.";
    }
    "남은 일을 이어서 해라. 맡길 수 있는 일은 delegate 로 맡겨라. 다 끝났으면 work_card 상태를 done 으로 바꾸고 최종 답을 내라. 사용자 답이 필요하면 waiting-user, 막혔으면 blocked 로 바꾸고 이유를 적고 끝내라."
}

// TEXT_MAX: the catalog string push cap (2^40 bytes). A text past it is not reachable from a work card; a push that
// would cross it is skipped (one guard, the same as the Pruv port).
fn text_max() -> i64 {
    1099511627776
}

// out + t, unless that would cross TEXT_MAX
fn push_text(mut out: String, t: &str) -> String {
    if t.len() as i64 > text_max() - out.len() as i64 {
        return out;
    }
    out.push_str(t);
    out
}

// one list line of a block: "\n- " then the line (done.map / planned.map `- ${x}`)
fn push_item(out: String, line: &str) -> String {
    let s = push_text(out, "\n- ");
    push_text(s, line)
}

// autoContinueText(card, round, language): card.verify flattened by the host into labels + planned flags
pub fn auto_continue_text(deliverable: &str, done: &[String], verify_labels: &[String], verify_planned: &[bool],
                          round: i64, lang: i64) -> String {
    let mut out = String::new();
    out.push_str(head_text(lang));
    write!(out, "{round}").unwrap();
    out.push_str("/");
    write!(out, "{}", auto_continue_max()).unwrap();
    out.push_str(").");
    out.push_str("\n\n");
    out.push_str(deliverable_label(lang));
    out.push_str(": ");
    out = push_text(out, deliverable);
    out = push_text(out, "\n\n");
    out = push_text(out, done_label(lang));
    out = push_text(out, ":");
    let mut i = 0;
    while i < done.len() {
        out = push_item(out, &done[i]);
        i += 1;
    }
    if done.is_empty() {
        out = push_text(out, "\n");
    }
    let mut any = false;
    let mut k = 0;
    while k < verify_labels.len() {
        if verify_planned[k] {
            if !any {
                out = push_text(out, "\n\n");
                out = push_text(out, planned_label(lang));
                out = push_text(out, ":");
                any = true;
            }
            out = push_item(out, &verify_labels[k]);
        }
        k += 1;
    }
    out = push_text(out, "\n\n");
    out = push_text(out, tail_text(lang));
    out
}
