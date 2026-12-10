// LMAP-ACS hand Rust (written first): budget refusal / continue text of Lair dc75b4738 src/backend/request-budget.ts
// (COUNTER_NAME, BUDGET_TEXT refusal / continueText / cardMissing, NO_LIMIT_TEXT, limitText, amountText, refusalWire,
// refusal, continueText, cardMissing, budgetUnitOf) and DEFAULT_BUDGET of src/shared/request-budget.ts:26.
// BudgetCounter is BUDGET_COUNTERS (src/shared/schedule-lists.ts:37), Lang is InstructionLanguage, the records hold the
// fields the pieces read (`tools` / `failures` / `retries` of the usage are not read, so they are left out).
#![allow(dead_code)]
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq)]
pub enum BudgetCounter {
    Time,
    Delegations,
    Commands,
    Reviews,
    Checks,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Lang {
    Ko,
    En,
}

#[derive(Clone, Copy)]
pub struct BudgetLimits {
    pub time_minutes: usize,
    pub delegations: usize,
    pub commands: usize,
    pub reviews: usize,
    pub checks: usize,
}

#[derive(Clone, Copy)]
pub struct BudgetUsage {
    pub active_ms: usize,
    pub delegations: usize,
    pub commands: usize,
    pub reviews: usize,
    pub checks: usize,
}

#[derive(Clone, Copy)]
pub struct RequestBudget {
    pub used: BudgetUsage,
    pub limits: BudgetLimits,
    pub unlimited: bool,
}

// ---------------------------------------------------------------- DEFAULT_BUDGET (shared/request-budget.ts:26)
pub fn default_budget() -> BudgetLimits {
    BudgetLimits { time_minutes: 120, delegations: 24, commands: 3, reviews: 2, checks: 1 }
}

// ---------------------------------------------------------------- tables
// COUNTER_NAME[counter][lang]
fn counter_name(c: BudgetCounter, lang: Lang) -> &'static str {
    match lang {
        Lang::En => match c {
            BudgetCounter::Time => "time",
            BudgetCounter::Delegations => "delegations",
            BudgetCounter::Commands => "commands",
            BudgetCounter::Reviews => "reviews",
            BudgetCounter::Checks => "checks",
        },
        Lang::Ko => match c {
            BudgetCounter::Time => "시간",
            BudgetCounter::Delegations => "위임",
            BudgetCounter::Commands => "빌드·명령",
            BudgetCounter::Reviews => "감사",
            BudgetCounter::Checks => "실제 확인",
        },
    }
}

// the BudgetCounter id (wire key suffix)
fn counter_key(c: BudgetCounter) -> &'static str {
    match c {
        BudgetCounter::Time => "time",
        BudgetCounter::Delegations => "delegations",
        BudgetCounter::Commands => "commands",
        BudgetCounter::Reviews => "reviews",
        BudgetCounter::Checks => "checks",
    }
}

// NO_LIMIT_TEXT[lang]
fn no_limit(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "no limit",
        Lang::Ko => "제한 없음",
    }
}

// BUDGET_TEXT.refusal[lang] around `${counter} ${amount}`
fn refusal_pre(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "The request budget limit (",
        Lang::Ko => "예산 한도(",
    }
}

fn refusal_post(lang: Lang) -> &'static str {
    match lang {
        Lang::En => ") was reached, so work is paused until the user extends it or ends it. Do not try new delegations or commands; briefly report the results so far and what you could not verify.",
        Lang::Ko => ")에 닿아 사용자가 늘리거나 끝내기를 고를 때까지 멈춘다. 새 위임·명령을 시도하지 않고 지금까지 결과와 확인하지 못한 것만 짧게 보고한다.",
    }
}

// BUDGET_TEXT.continueText[lang] around `${counter} ${amount}`
fn continue_pre(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "The user raised the request budget limit (",
        Lang::Ko => "사용자가 예산 한도(",
    }
}

fn continue_post(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "). The tool call that was cut off earlier was stopped by the app at this budget limit, not by the user. Continue from where you stopped.",
        Lang::Ko => ")를 늘렸다. 앞서 끊긴 도구 호출은 사용자 중단이 아니라 이 예산 한도에 닿아 앱이 멈춘 것이다. 멈춘 지점에서 이어 간다.",
    }
}

// ---------------------------------------------------------------- limitText / amountText
// the used amount of one counter, time in whole minutes
fn used_of(c: BudgetCounter, u: &BudgetUsage) -> usize {
    match c {
        BudgetCounter::Time => u.active_ms / 60000,
        BudgetCounter::Delegations => u.delegations,
        BudgetCounter::Commands => u.commands,
        BudgetCounter::Reviews => u.reviews,
        BudgetCounter::Checks => u.checks,
    }
}

fn limit_of(c: BudgetCounter, l: &BudgetLimits) -> usize {
    match c {
        BudgetCounter::Time => l.time_minutes,
        BudgetCounter::Delegations => l.delegations,
        BudgetCounter::Commands => l.commands,
        BudgetCounter::Reviews => l.reviews,
        BudgetCounter::Checks => l.checks,
    }
}

// limitText into the caller's builder
fn push_limit(mut s: String, unlimited: bool, limit: usize, lang: Lang) -> String {
    if unlimited {
        s.push_str(no_limit(lang));
    } else {
        write!(s, "{}", limit).unwrap();
    }
    s
}

pub fn limit_text(unlimited: bool, limit: usize, lang: Lang) -> String {
    let mut s = String::with_capacity(20);
    s = push_limit(s, unlimited, limit, lang);
    s
}

// amountText into the caller's builder: `${used}/${limitText(limit)}`
fn push_amount(mut s: String, c: BudgetCounter, budget: &RequestBudget, lang: Lang) -> String {
    write!(s, "{}", used_of(c, &budget.used)).unwrap();
    s.push('/');
    s = push_limit(s, budget.unlimited, limit_of(c, &budget.limits), lang);
    s
}

// pre + counter + ' ' + amount + post
fn budget_text(pre: &str, post: &str, c: BudgetCounter, budget: &RequestBudget, lang: Lang) -> String {
    let name = counter_name(c, lang);
    let mut s = String::with_capacity(pre.len() + name.len() + post.len() + 42);
    s.push_str(pre);
    s.push_str(name);
    s.push(' ');
    s = push_amount(s, c, budget, lang);
    s.push_str(post);
    s
}

// ---------------------------------------------------------------- entries
pub fn budget_refusal(c: BudgetCounter, budget: &RequestBudget, lang: Lang) -> String {
    budget_text(refusal_pre(lang), refusal_post(lang), c, budget, lang)
}

pub fn budget_continue_text(c: BudgetCounter, budget: &RequestBudget, lang: Lang) -> String {
    budget_text(continue_pre(lang), continue_post(lang), c, budget, lang)
}

pub fn budget_card_missing(lang: Lang) -> String {
    match lang {
        Lang::En => String::from("Before delegating, write the deliverable and the done conditions with the work_card tool. Example: work_card {deliverable: \"one results table\", done: [\"each row cites file:line\"]}. Then call the same delegation again."),
        Lang::Ko => String::from("위임 전에 work_card 도구로 산출물과 완료 조건을 먼저 적는다. 예: work_card {deliverable: \"조사 결과 표 한 장\", done: [\"항목마다 근거 파일:줄\"]}. 적은 뒤 같은 위임을 다시 부른다."),
    }
}

#[derive(Clone, Copy)]
pub struct BudgetUnit {
    pub limits: BudgetLimits,
    pub default_unlimited: bool,
}

// budgetUnitOf(setting | undefined): no setting -> DEFAULT_BUDGET with defaultUnlimited
pub fn budget_unit_of(setting: Option<BudgetLimits>) -> BudgetUnit {
    match setting {
        Some(l) => BudgetUnit { limits: l, default_unlimited: false },
        None => BudgetUnit { limits: default_budget(), default_unlimited: true },
    }
}

// ---------------------------------------------------------------- WIRE
pub struct WireText {
    pub key: String,
    pub used: usize,
    pub limit: usize,
}

// refusalWire: key budget.refusal.<counter>, args {used, limit} (time in minutes)
pub fn refusal_wire(c: BudgetCounter, budget: &RequestBudget) -> WireText {
    let mut key = String::with_capacity(26);
    key.push_str("budget.refusal.");
    key.push_str(counter_key(c));
    WireText { key, used: used_of(c, &budget.used), limit: limit_of(c, &budget.limits) }
}
