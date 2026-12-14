use std::fmt::Write;
// Static tables and single-buffer builders adapted from ../budgettext.
pub fn default_budget() -> Limits {
    Limits {
        time_minutes: 120,
        delegations: 24,
        commands: 3,
        reviews: 2,
        checks: 1,
    }
}

// ---------------------------------------------------------------- tables
// COUNTER_NAME[counter][lang]
fn counter_name(c: Counter, lang: Lang) -> &'static str {
    match lang {
        Lang::En => match c {
            Counter::Time => "time",
            Counter::Delegations => "delegations",
            Counter::Commands => "commands",
            Counter::Reviews => "reviews",
            Counter::Checks => "checks",
        },
        Lang::Ko => match c {
            Counter::Time => "시간",
            Counter::Delegations => "위임",
            Counter::Commands => "빌드·명령",
            Counter::Reviews => "감사",
            Counter::Checks => "실제 확인",
        },
    }
}

// the Counter id (wire key suffix)
fn counter_key(c: Counter) -> &'static str {
    match c {
        Counter::Time => "time",
        Counter::Delegations => "delegations",
        Counter::Commands => "commands",
        Counter::Reviews => "reviews",
        Counter::Checks => "checks",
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
fn used_of(c: Counter, u: &Usage) -> i64 {
    match c {
        Counter::Time => u.active_ms / 60000,
        Counter::Delegations => u.delegations,
        Counter::Commands => u.commands,
        Counter::Reviews => u.reviews,
        Counter::Checks => u.checks,
    }
}

fn limit_of(c: Counter, l: &Limits) -> i64 {
    match c {
        Counter::Time => l.time_minutes,
        Counter::Delegations => l.delegations,
        Counter::Commands => l.commands,
        Counter::Reviews => l.reviews,
        Counter::Checks => l.checks,
    }
}

// limitText into the caller's builder
fn push_limit(mut s: String, unlimited: bool, limit: i64, lang: Lang) -> String {
    if unlimited {
        s.push_str(no_limit(lang));
    } else {
        write!(s, "{}", limit).unwrap();
    }
    s
}

pub fn limit_text(unlimited: bool, limit: i64, lang: Lang) -> String {
    let mut s = String::with_capacity(20);
    s = push_limit(s, unlimited, limit, lang);
    s
}

// amountText into the caller's builder: `${used}/${limitText(limit)}`
fn push_amount(mut s: String, c: Counter, budget: &Meter, lang: Lang) -> String {
    write!(s, "{}", used_of(c, &budget.used)).unwrap();
    s.push('/');
    s = push_limit(s, budget.unlimited, limit_of(c, &budget.limits), lang);
    s
}

// pre + counter + ' ' + amount + post
fn budget_text(pre: &str, post: &str, c: Counter, budget: &Meter, lang: Lang) -> String {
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
pub fn budget_refusal(c: Counter, budget: &Meter, lang: Lang) -> String {
    budget_text(refusal_pre(lang), refusal_post(lang), c, budget, lang)
}

pub fn budget_continue_text(c: Counter, budget: &Meter, lang: Lang) -> String {
    budget_text(continue_pre(lang), continue_post(lang), c, budget, lang)
}

pub fn budget_card_missing(lang: Lang) -> String {
    match lang {
        Lang::En => String::from("Before delegating, write the deliverable and the done conditions with the work_card tool. Example: work_card {deliverable: \"one results table\", done: [\"each row cites file:line\"]}. Then call the same delegation again."),
        Lang::Ko => String::from("위임 전에 work_card 도구로 산출물과 완료 조건을 먼저 적는다. 예: work_card {deliverable: \"조사 결과 표 한 장\", done: [\"항목마다 근거 파일:줄\"]}. 적은 뒤 같은 위임을 다시 부른다."),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unit {
    pub limits: Limits,
    pub default_unlimited: bool,
}

// budgetUnitOf(setting | undefined): no setting -> DEFAULT_BUDGET with defaultUnlimited
pub fn budget_unit_of(setting: Option<Limits>) -> Unit {
    match setting {
        Some(l) => Unit {
            limits: l,
            default_unlimited: false,
        },
        None => Unit {
            limits: default_budget(),
            default_unlimited: true,
        },
    }
}

// ---------------------------------------------------------------- WIRE
pub struct WireText {
    pub key: String,
    pub used: i64,
    pub limit: i64,
}

// refusalWire: key budget.refusal.<counter>, args {used, limit} (time in minutes)
pub fn refusal_wire(c: Counter, budget: &Meter) -> WireText {
    let mut key = String::with_capacity(26);
    key.push_str("budget.refusal.");
    key.push_str(counter_key(c));
    WireText {
        key,
        used: used_of(c, &budget.used),
        limit: limit_of(c, &budget.limits),
    }
}
#[derive(Debug, Clone, Copy)]
pub enum Preset {
    Light,
    Standard,
    Long,
}
pub fn preset(id: Preset) -> Limits {
    match id {
        Preset::Light => Limits {
            time_minutes: 60,
            delegations: 12,
            commands: 2,
            reviews: 2,
            checks: 1,
        },
        Preset::Standard => default_budget(),
        Preset::Long => Limits {
            time_minutes: 480,
            delegations: 96,
            commands: 12,
            reviews: 10,
            checks: 6,
        },
    }
}
pub fn minimum() -> Limits {
    Limits {
        time_minutes: 10,
        delegations: 1,
        commands: 1,
        reviews: 1,
        checks: 1,
    }
}
pub fn maximum() -> Limits {
    Limits {
        time_minutes: 1440,
        delegations: 999,
        commands: 99,
        reviews: 99,
        checks: 99,
    }
}
pub fn auto_continue_max() -> i64 {
    2
}
