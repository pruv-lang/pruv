#[path = "../isotime/hand/isotime.rs"]
mod isotime;
use isotime::iso_parse;
use std::collections::HashSet;

pub struct Model {
    pub id: String,
    pub resolved: Option<String>,
    pub efforts: Vec<String>,
}
pub struct Window {
    pub id: String,
    pub checked: String,
    pub minutes: Option<i64>,
    pub used: f64,
    pub scope: Option<String>,
    pub resets: String,
}
pub struct Info {
    pub state: String,
    pub reset: String,
    pub windows: Vec<Window>,
    pub models: Vec<Model>,
    pub credits: bool,
    pub unlimited: bool,
}
pub struct Read {
    pub account: bool,
    pub timeout_ms: i64,
}
pub struct Body {
    pub ids: Vec<String>,
    pub children: Vec<String>,
    pub text: Option<String>,
}
pub struct Item {
    pub id: String,
    pub delivery: Option<Body>,
}
pub struct Execution {
    pub engine: String,
    pub model: String,
    pub account: Option<String>,
    pub effort: Option<String>,
}
pub struct Turn {
    pub id: String,
    pub execution: Option<Execution>,
    pub status: String,
    pub failure: Option<String>,
    pub persistence: Option<String>,
    pub copied: bool,
    pub imported: bool,
}
pub struct Session {
    pub temporary: bool,
    pub run_as: bool,
    pub turns: Vec<Item>,
}
pub struct Deps {
    pub idle: bool,
    pub pickable: bool,
    pub ready: bool,
    pub credit: bool,
    pub info: Option<Info>,
    pub now: i64,
    pub origin: String,
    pub slot: Option<String>,
}
pub struct Delivery {
    pub ids: Vec<String>,
    pub children: Vec<String>,
    pub text: String,
    pub chars: usize,
}
pub enum Carry {
    Empty,
    Missing,
    TooLarge,
    Ready(Delivery),
}
pub struct Plan {
    pub turn: String,
    pub engine: String,
    pub model: String,
    pub account: Option<String>,
    pub slot: Option<String>,
    pub effort: Option<String>,
    pub redeliver: Option<Delivery>,
}
pub struct Refusal {
    pub key: String,
    pub arg: Option<String>,
    pub message: String,
    pub local: String,
}
include!("work/reused.rs");

pub fn read_limits_capped(account: &Option<String>) -> Read {
    Read {
        account: account.as_ref().is_some_and(|s| !s.is_empty()),
        timeout_ms: 30000,
    }
}
pub fn recovery_reset_at(info: &Option<Info>, now: i64) -> Option<i64> {
    let info = info.as_ref()?;
    let mut latest = now;
    for w in &info.windows {
        if w.scope.as_ref().is_some_and(|s| !s.is_empty()) || w.used < 100.0 {
            continue;
        }
        if let Some(t) = iso_parse(&w.resets) {
            if t > latest {
                latest = t;
            }
        }
    }
    if latest > now {
        return Some(latest);
    }
    iso_parse(&info.reset).filter(|t| *t > now)
}

fn utf16_units(s: &str) -> usize {
    s.chars().map(|c| c.len_utf16()).sum()
}

pub fn chain_delivery(turns: &Vec<Item>, turn: &str, origin: &str) -> Carry {
    let last = turns.iter().position(|x| x.id == turn);
    let from = turns
        .iter()
        .position(|x| x.id == origin)
        .or(last)
        .unwrap_or(0);
    let end = last.map_or(turns.len(), |i| i + 1);
    // Newer deliveries supersede an older item only if they cover all its ids.
    let mut seen = HashSet::new();
    let mut kept = Vec::new();
    let mut carried = false;
    for i in (from..end).rev() {
        let Some(d) = &turns[i].delivery else {
            continue;
        };
        carried = true;
        let mut fresh = false;
        for id in &d.ids {
            if seen.insert(id.as_str()) {
                fresh = true;
            }
        }
        if !fresh {
            continue;
        }
        if d.text.as_ref().is_none_or(String::is_empty) {
            return Carry::Missing;
        }
        kept.push(&turns[i]);
    }
    if !carried {
        return Carry::Empty;
    }
    let mut ids = Vec::new();
    let mut children = Vec::new();
    let mut id_set = HashSet::new();
    let mut child_set = HashSet::new();
    let mut text = String::new();
    let mut chars = 0;
    for item in kept.iter().rev() {
        let Some(d) = &item.delivery else { continue };
        for id in &d.ids {
            if id_set.insert(id.as_str()) {
                if ids.len() == 50 {
                    return Carry::TooLarge;
                }
                ids.push(id.clone());
            }
        }
        for id in &d.children {
            if child_set.insert(id.as_str()) {
                if children.len() == 50 {
                    return Carry::TooLarge;
                }
                children.push(id.clone());
            }
        }
        if let Some(s) = &d.text {
            if !text.is_empty() {
                text.push_str("\n\n");
                chars += 2;
            }
            if s.len() > 360000 {
                return Carry::TooLarge;
            }
            chars += utf16_units(s);
            if chars > 90000 {
                return Carry::TooLarge;
            }
            text.push_str(s);
        }
    }
    Carry::Ready(Delivery {
        ids,
        children,
        text,
        chars,
    })
}
fn supported(info: &Info, id: &str, effort: &str) -> bool {
    let i = listed_model(&info.models, id);
    if i < 0 || i as usize >= info.models.len() {
        return true;
    }
    let m = &info.models[i as usize];
    m.efforts.is_empty() || has(&m.efforts, effort)
}
pub fn plan_account_continue(
    s: &Session,
    turn: &Option<Turn>,
    account: &Option<String>,
    deps: &Deps,
    en: bool,
) -> Result<Plan, Refusal> {
    let Some(t) = turn else {
        return Err(refuse(Reason::Invalid, en, ""));
    };
    let Some(x) = &t.execution else {
        return Err(refuse(Reason::Invalid, en, ""));
    };
    if s.turns.last().is_none_or(|v| v.id != t.id)
        || t.status != "failed"
        || t.failure.as_deref() != Some("usage-limit")
        || s.temporary
        || s.run_as
        || t.persistence.as_ref().is_some_and(|v| !v.is_empty())
        || copied_turn(t.copied, t.imported)
    {
        return Err(refuse(Reason::Invalid, en, ""));
    }
    if !deps.idle {
        return Err(refuse(Reason::Busy, en, ""));
    }
    if x.account == *account {
        return Err(refuse(Reason::Same, en, ""));
    }
    let named = account.as_ref().is_some_and(|s| !s.is_empty());
    if named && !deps.pickable {
        return Err(refuse(Reason::Pick, en, ""));
    }
    if !deps.ready {
        return Err(refuse(Reason::Target, en, ""));
    }
    if let Some(info) = &deps.info {
        if blocks(&x.engine, info, deps.now, deps.credit) {
            return Err(refuse(Reason::Limited, en, ""));
        }
        if let Some(e) = &x.effort {
            if !e.is_empty() && !supported(info, &x.model, e) {
                return Err(refuse(Reason::Effort, en, e));
            }
        }
    }
    let (slot, redeliver) = match chain_delivery(&s.turns, &t.id, &deps.origin) {
        Carry::Empty => (deps.slot.clone(), None),
        Carry::Missing => return Err(refuse(Reason::Missing, en, "")),
        Carry::TooLarge => return Err(refuse(Reason::Large, en, "")),
        Carry::Ready(d) => (Some(thread_slot(&x.engine, account)), Some(d)),
    };
    Ok(Plan {
        turn: t.id.clone(),
        engine: x.engine.clone(),
        model: x.model.clone(),
        account: if named { account.clone() } else { None },
        slot,
        effort: x.effort.as_ref().filter(|e| !e.is_empty()).cloned(),
        redeliver,
    })
}

enum Reason {
    Invalid,
    Same,
    Limited,
    Missing,
    Large,
    Busy,
    Pick,
    Target,
    Effort,
}

fn refuse(reason: Reason, en: bool, effort: &str) -> Refusal {
    match reason {
        Reason::Invalid => {
            Refusal {
                key: "wireWork.recovery.notLimitRequest".into(),
                arg: None,
                message: "다른 계정으로 이어 갈 수 있는 사용 한도 요청이 아니야.".into(),
                local: String::from(if en {
                    "This isn't a usage-limit request that can continue with another account."
                } else {
                    "다른 계정으로 이어 갈 수 있는 사용 한도 요청이 아닙니다."
                }),
            }
        },
        Reason::Same => {
            Refusal {
                key: "wireWork.recovery.sameAccount".into(),
                arg: None,
                message: "지금 쓰던 계정이야. 다른 계정을 골라 줘.".into(),
                local: String::from(if en {
                    "That's the account already in use. Pick a different account."
                } else {
                    "지금 쓰던 계정입니다. 다른 계정을 고르세요."
                }),
            }
        },
        Reason::Limited => {
            Refusal {
                key: "wireWork.recovery.accountLimited".into(),
                arg: None,
                message: "고른 계정이 지금 사용 한도에 걸려 있어 이어 가지 않았어. 한도가 풀린 뒤 다시 눌러 줘.".into(),
                local: String::from(if en {
                    "The chosen account is at its usage limit right now, so nothing was continued. Try again after the limit resets."
                } else {
                    "고른 계정이 지금 사용 한도에 걸려 있어 이어 가지 않았습니다. 한도가 풀린 뒤 다시 누르세요."
                }),
            }
        },
        Reason::Missing => {
            Refusal {
                key: "wireWork.recovery.deliveryTextMissing".into(),
                arg: None,
                message: "이 요청이 실은 위임 결과 글을 읽지 못해 다른 계정으로 넘기지 않았어.".into(),
                local: String::from(if en {
                    "The delegation result text this request carried could not be read, so it was not handed off to another account."
                } else {
                    "이 요청이 실은 위임 결과 글을 읽지 못해 다른 계정으로 넘기지 않았습니다."
                }),
            }
        },
        Reason::Large => {
            Refusal {
                key: "wireWork.recovery.deliveryTooLarge".into(),
                arg: None,
                message: "다시 실을 위임 결과가 너무 커서 다른 계정으로 넘기지 않았어.".into(),
                local: String::from(if en {
                    "The delegation results to carry again are too large, so the request was not handed off to another account."
                } else {
                    "다시 실을 위임 결과가 너무 커서 다른 계정으로 넘기지 않았습니다."
                }),
            }
        },
        Reason::Busy => {
            Refusal {
                key: "busy".into(),
                arg: None,
                message: "".into(),
                local: String::new(),
            }
        },
        Reason::Pick => {
            Refusal {
                key: "pick".into(),
                arg: None,
                message: "".into(),
                local: String::new(),
            }
        },
        Reason::Target => {
            Refusal {
                key: "target".into(),
                arg: None,
                message: "".into(),
                local: String::new(),
            }
        },
        Reason::Effort => {
            let mut message = String::from("새 계정에서는 원래 요청의 생각 강도 ");
            message.push_str(effort);
            message.push_str("을(를) 지원하지 않아. 강도를 바꾼 뒤 다시 보내 줘.");
            let mut local = String::from(if en {
                "The new account does not support the original request's effort "
            } else {
                "새 계정에서는 원래 요청의 생각 강도 "
            });
            local.push_str(effort);
            local.push_str(if en {
                ". Change the effort and send again."
            } else {
                "을(를) 지원하지 않습니다. 강도를 바꾼 뒤 다시 보내 주십시오."
            });
            Refusal {
                key: "wireWork.recovery.effortUnsupported".into(),
                arg: Some(effort.into()),
                message,
                local,
            }
        }
    }
}
