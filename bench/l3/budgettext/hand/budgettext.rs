// LMAP-CR hand Rust (written first): budget refusal / continue text of Lair 17101ad5 src/backend/request-budget.ts
// (COUNTER_NAME, BUDGET_TEXT refusal / continueText / cardMissing, NO_LIMIT_TEXT, limitText, amountText, refusalWire,
// refusal, continueText, cardMissing, budgetUnitOf) and DEFAULT_BUDGET of src/shared/request-budget.ts:26.
// lang: 0 ko, 1 en. reason: BUDGET_COUNTERS order (src/shared/schedule-lists.ts:39): 0 time, 1 delegations,
// 2 commands, 3 reviews, 4 checks. `used` holds the 4 counts and `limits` timeMinutes then the 4 counts
// (BUDGET_COUNT_KEYS order, src/shared/request-budget.ts:23).
#![allow(dead_code)]
use std::fmt::Write;

// ---------------------------------------------------------------- DEFAULT_BUDGET (shared/request-budget.ts:26)
pub fn default_time_minutes() -> i64 {
    120
}
pub fn default_delegations() -> i64 {
    24
}
pub fn default_commands() -> i64 {
    3
}
pub fn default_reviews() -> i64 {
    2
}
pub fn default_checks() -> i64 {
    1
}

// ---------------------------------------------------------------- tables
// COUNTER_NAME[reason][lang]
fn counter_name(reason: i64, lang: i64) -> &'static str {
    if lang == 1 {
        if reason == 0 {
            return "time";
        } else if reason == 1 {
            return "delegations";
        } else if reason == 2 {
            return "commands";
        } else if reason == 3 {
            return "reviews";
        }
        return "checks";
    }
    if reason == 0 {
        return "시간";
    } else if reason == 1 {
        return "위임";
    } else if reason == 2 {
        return "빌드·명령";
    } else if reason == 3 {
        return "감사";
    }
    "실제 확인"
}

// the BudgetCounter id (wire key suffix)
fn counter_key(reason: i64) -> &'static str {
    if reason == 0 {
        return "time";
    } else if reason == 1 {
        return "delegations";
    } else if reason == 2 {
        return "commands";
    } else if reason == 3 {
        return "reviews";
    }
    "checks"
}

// NO_LIMIT_TEXT[lang]
fn no_limit(lang: i64) -> &'static str {
    if lang == 1 {
        return "no limit";
    }
    "제한 없음"
}

// BUDGET_TEXT.refusal[lang] around `${counter} ${amount}`
fn refusal_pre(lang: i64) -> &'static str {
    if lang == 1 {
        return "The request budget limit (";
    }
    "예산 한도("
}

fn refusal_post(lang: i64) -> &'static str {
    if lang == 1 {
        return ") was reached, so work is paused until the user extends it or ends it. Do not try new delegations or commands; briefly report the results so far and what you could not verify.";
    }
    ")에 닿아 사용자가 늘리거나 끝내기를 고를 때까지 멈춘다. 새 위임·명령을 시도하지 않고 지금까지 결과와 확인하지 못한 것만 짧게 보고한다."
}

// BUDGET_TEXT.continueText[lang] around `${counter} ${amount}`
fn continue_pre(lang: i64) -> &'static str {
    if lang == 1 {
        return "The user raised the request budget limit (";
    }
    "사용자가 예산 한도("
}

fn continue_post(lang: i64) -> &'static str {
    if lang == 1 {
        return "). The tool call that was cut off earlier was stopped by the app at this budget limit, not by the user. Continue from where you stopped.";
    }
    ")를 늘렸다. 앞서 끊긴 도구 호출은 사용자 중단이 아니라 이 예산 한도에 닿아 앱이 멈춘 것이다. 멈춘 지점에서 이어 간다."
}

// ---------------------------------------------------------------- limitText / amountText
// limitText into the caller's builder
fn push_limit(mut s: String, unlimited: bool, limit: i64, lang: i64) -> String {
    if unlimited {
        s.push_str(no_limit(lang));
    } else {
        write!(s, "{}", limit).unwrap();
    }
    s
}

pub fn limit_text(unlimited: bool, limit: i64, lang: i64) -> String {
    let mut s = String::with_capacity(20);
    s = push_limit(s, unlimited, limit, lang);
    s
}

// amountText into the caller's builder: `${used}/${limitText(limit)}`, time in whole minutes
fn push_amount(mut s: String, reason: i64, used_ms: i64, used: &[i64], limits: &[i64], unlimited: bool, lang: i64) -> String {
    if reason == 0 {
        write!(s, "{}", used_ms / 60000).unwrap();
    } else {
        write!(s, "{}", used[(reason - 1) as usize]).unwrap();
    }
    s.push('/');
    s = push_limit(s, unlimited, limits[reason as usize], lang);
    s
}

// pre + counter + ' ' + amount + post
fn budget_text(pre: &str, post: &str, reason: i64, used_ms: i64, used: &[i64], limits: &[i64], unlimited: bool, lang: i64) -> String {
    let name = counter_name(reason, lang);
    let mut s = String::with_capacity(pre.len() + name.len() + post.len() + 42);
    s.push_str(pre);
    s.push_str(name);
    s.push(' ');
    s = push_amount(s, reason, used_ms, used, limits, unlimited, lang);
    s.push_str(post);
    s
}

// ---------------------------------------------------------------- entries
pub fn budget_refusal(reason: i64, used_ms: i64, used: &[i64], limits: &[i64], unlimited: bool, lang: i64) -> String {
    budget_text(refusal_pre(lang), refusal_post(lang), reason, used_ms, used, limits, unlimited, lang)
}

pub fn budget_continue_text(reason: i64, used_ms: i64, used: &[i64], limits: &[i64], unlimited: bool, lang: i64) -> String {
    budget_text(continue_pre(lang), continue_post(lang), reason, used_ms, used, limits, unlimited, lang)
}

pub fn budget_card_missing(lang: i64) -> String {
    if lang == 1 {
        return String::from("Before delegating, write the deliverable and the done conditions with the work_card tool. Example: work_card {deliverable: \"one results table\", done: [\"each row cites file:line\"]}. Then call the same delegation again.");
    }
    String::from("위임 전에 work_card 도구로 산출물과 완료 조건을 먼저 적는다. 예: work_card {deliverable: \"조사 결과 표 한 장\", done: [\"항목마다 근거 파일:줄\"]}. 적은 뒤 같은 위임을 다시 부른다.")
}

#[derive(Clone, Copy)]
pub struct BudgetUnit {
    pub time_minutes: i64,
    pub delegations: i64,
    pub commands: i64,
    pub reviews: i64,
    pub checks: i64,
    pub default_unlimited: bool,
}

// budgetUnitOf(setting | undefined): no setting -> DEFAULT_BUDGET with defaultUnlimited
pub fn budget_unit_of(has: bool, limits: &[i64]) -> BudgetUnit {
    if !has {
        return BudgetUnit {
            time_minutes: default_time_minutes(),
            delegations: default_delegations(),
            commands: default_commands(),
            reviews: default_reviews(),
            checks: default_checks(),
            default_unlimited: true,
        };
    }
    BudgetUnit {
        time_minutes: limits[0],
        delegations: limits[1],
        commands: limits[2],
        reviews: limits[3],
        checks: limits[4],
        default_unlimited: false,
    }
}

// ---------------------------------------------------------------- WIRE
pub struct WireText {
    pub key: String,
    pub used: i64,
    pub limit: i64,
}

// refusalWire: key budget.refusal.<counter>, args {used, limit} (time in minutes)
pub fn refusal_wire(reason: i64, used_ms: i64, used: &[i64], limits: &[i64]) -> WireText {
    let mut key = String::with_capacity(26);
    key.push_str("budget.refusal.");
    key.push_str(counter_key(reason));
    let u = if reason == 0 { used_ms / 60000 } else { used[(reason - 1) as usize] };
    WireText { key, used: u, limit: limits[reason as usize] }
}
