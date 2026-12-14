#[path = "../isotime/hand/isotime.rs"]
mod isotime;
#[path = "work/picker.rs"]
mod picker;
use isotime::{iso_parse, iso_text};
use picker::{Cand, Model, Win};
pub use picker::{Eng, Reason, State};

#[derive(Clone, Copy, PartialEq)]
pub enum Auth {
    Chatgpt,
    Claude,
    Grok,
    NoneKind,
    ApiKey,
    Bedrock,
    Other,
    Absent,
}
#[derive(Clone, Copy, PartialEq)]
pub enum TestLimits {
    Off,
    Full,
    WithCredits,
}
pub struct Window {
    pub id: String,
    pub used: f64,
    pub minutes: Option<i64>,
    pub resets: String,
    pub checked: String,
    pub scope: Option<String>,
}
pub struct Effort {
    pub value: String,
    pub description: String,
}
pub struct Speed {
    pub id: String,
    pub label: String,
}
pub struct Listing {
    pub id: String,
    pub label: String,
    pub resolved: Option<String>,
    pub label_key: String,
    pub named: Option<String>,
    pub efforts: Option<Vec<Effort>>,
    pub speeds: Option<Vec<Speed>>,
}
pub struct Account {
    pub id: Option<String>,
    pub name: Option<String>,
    pub present: bool,
    pub blocked: String,
    pub removed: bool,
    pub state: State,
    pub auth: Auth,
    pub metered: bool,
    pub credit_use: bool,
    pub has_credits: bool,
    pub unlimited: bool,
    pub checked: String,
    pub attempted: String,
    pub checking: bool,
    pub resets: String,
    pub windows: Vec<Window>,
    pub models: Option<Vec<Listing>>,
}
pub struct Request {
    pub engine: Option<Eng>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub speed: Option<String>,
    pub preferred: Option<String>,
    pub now: i64,
    pub credits: bool,
    pub check_single: bool,
    pub test: TestLimits,
}
#[derive(Clone)]
pub struct Identity {
    pub id: Option<String>,
    pub name: Option<String>,
}
pub struct Choice {
    pub engine: Eng,
    pub to_engine: Option<Eng>,
    pub to_model: Option<String>,
    pub origin: Option<Identity>,
    pub target: Option<Identity>,
    pub reason: Reason,
    pub credit: bool,
    pub scope: Option<String>,
    pub blocked: bool,
    pub reset: Option<String>,
    pub chat: bool,
}
#[derive(Default)]
pub struct Start {
    pub account: Option<String>,
    pub choice: Option<Choice>,
    pub unavailable: bool,
    pub refresh: bool,
}
pub struct Refusal {
    pub text: String,
    pub key: String,
    pub engine: String,
    pub local: String,
}

fn request_engine(q: &Request) -> Eng {
    q.engine.unwrap_or(Eng::Codex)
}
fn unavailable_for_start(s: State) -> bool {
    matches!(s, State::Missing | State::LoginRequired | State::Unsupported)
}
fn metered_auth(e: Eng, k: Auth) -> bool {
    matches!(k, Auth::ApiKey | Auth::Bedrock) || k == Auth::Other && e == Eng::Claude
}
pub fn refresh_stale_preferred(a: &Account, now: i64) -> bool {
    !a.checking
        && !iso_parse(&a.checked).is_some_and(|t| t >= now - 1800000)
        && !iso_parse(&a.attempted).is_some_and(|t| t > now - 300000)
}
fn reset_text(t: Option<i64>) -> Option<String> {
    t.filter(|x| (-62167219200000..=253402300799999).contains(x))
        .map(iso_text)
}
fn candidate(a: &Account, q: &Request, preferred: bool, metered: bool, unusable: bool) -> Cand {
    let mut windows = Vec::new();
    let (state, credits, limit_resets_at) = if q.test != TestLimits::Off {
        let reset = Some((q.now + 7259999) / 60000 * 60000);
        windows.push(Win {
            id: "five_hour".into(),
            used: 100.0,
            minutes: Some(300),
            resets_at: reset,
            resets_given: true,
            checked_at: Some(q.now),
            scope: None,
        });
        (State::UsageLimit, q.test == TestLimits::WithCredits, reset)
    } else {
        let reset = iso_parse(&a.resets);
        for w in &a.windows {
            windows.push(Win {
                id: w.id.clone(),
                used: w.used,
                minutes: w.minutes,
                resets_at: iso_parse(&w.resets),
                resets_given: !w.resets.is_empty(),
                checked_at: iso_parse(&w.checked),
                scope: w.scope.as_ref().filter(|s| !s.is_empty()).cloned(),
            });
        }
        (
            if a.present { a.state } else { State::Checking },
            a.has_credits || a.unlimited,
            reset,
        )
    };
    let models = a.models.as_ref().map(|list| {
        let mut rows = Vec::new();
        for m in list {
            let efforts = m.efforts.as_ref().map(|es| {
                let mut values = Vec::new();
                for e in es {
                    values.push(e.value.clone())
                }
                values
            });
            let speeds = m.speeds.as_ref().map(|ss| {
                let mut ids = Vec::new();
                for s in ss {
                    ids.push(s.id.clone())
                }
                ids
            });
            rows.push(Model {
                id: m.id.clone(),
                label: m.label.clone(),
                resolved: m.resolved.clone(),
                label_key: m.label_key.clone(),
                named: m.named.clone(),
                efforts,
                speeds,
            });
        }
        rows
    });
    Cand {
        account: a.id.clone(),
        state,
        limit_resets_at,
        windows,
        models,
        credits,
        credit_use: a.credit_use,
        metered,
        preferred,
        unusable,
    }
}
pub fn choice_account(accounts: &[Account], id: &Option<String>) -> Identity {
    let name = accounts
        .iter()
        .find(|a| &a.id == id && a.present)
        .and_then(|a| a.name.as_ref())
        .filter(|n| !n.is_empty())
        .cloned();
    Identity { id: id.clone(), name }
}
pub struct Batch {
    pub cands: Vec<Cand>,
    pub refresh: bool,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Normal,
    Available,
    Own,
    Recovery,
}
pub fn start_candidates(q: &Request, accounts: &[Account], mode: Mode) -> Batch {
    let mut cands = Vec::new();
    let mut refresh = false;
    for (i, a) in accounts.iter().enumerate() {
        let mut preferred = a.id == q.preferred;
        if mode == Mode::Own && !preferred {
            continue;
        }
        if mode == Mode::Recovery && q.preferred.is_some() {
            if q.preferred.as_deref() == Some("default") {
                preferred = i == 0
            }
            if !preferred {
                continue;
            }
        }
        let unusable = !a.present || a.removed || !a.blocked.is_empty() || unavailable_for_start(a.state);
        let metered = a.metered || metered_auth(request_engine(q), a.auth);
        if matches!(mode, Mode::Normal | Mode::Available)
            && preferred
            && !unusable
            && !metered
            && q.test == TestLimits::Off
        {
            refresh = refresh_stale_preferred(a, q.now);
        }
        if mode == Mode::Available
            && (unusable || q.test == TestLimits::Off && matches!(a.state, State::Checking | State::Other))
        {
            continue;
        }
        if mode == Mode::Recovery && unusable {
            continue;
        }
        cands.push(candidate(a, q, preferred, metered, unusable));
        if mode == Mode::Own {
            break;
        }
    }
    Batch { cands, refresh }
}
fn empty_start(id: &Option<String>, unavailable: bool, refresh: bool) -> Start {
    Start {
        account: id.clone(),
        choice: None,
        unavailable,
        refresh,
    }
}
fn decision(q: &Request, accounts: &[Account], available: bool, send: bool, chat: bool) -> Start {
    let single = !available && (accounts.len() <= 1 || accounts.len() == 2 && accounts[0].removed);
    if single && !q.check_single {
        return empty_start(&q.preferred, false, false);
    }
    let Batch { cands, refresh } =
        start_candidates(q, accounts, if available { Mode::Available } else { Mode::Normal });
    let engine = request_engine(q);
    let claude = engine == Eng::Claude;
    let p = if available {
        let Some(p) = picker::pick_available_start_account(
            claude,
            q.model.as_deref(),
            None,
            q.effort.as_deref(),
            q.speed.as_deref(),
            &cands,
            q.credits && !send,
            q.now,
        ) else {
            return empty_start(&None, !send, false);
        };
        p
    } else {
        picker::pick_start_account(
            claude,
            q.model.as_deref(),
            None,
            q.effort.as_deref(),
            q.speed.as_deref(),
            &cands,
            single,
            q.credits,
            q.now,
        )
    };
    let account = p.account;
    let choice = if let Some(sw) = p.switched {
        if send && (sw.reason == Reason::NoModel || account == q.preferred) {
            return empty_start(&None, false, refresh);
        }
        Some(Choice {
            engine,
            to_engine: None,
            to_model: None,
            origin: Some(choice_account(accounts, &sw.from)),
            target: Some(choice_account(accounts, &account)),
            reason: sw.reason,
            credit: sw.credit,
            scope: sw.scope,
            blocked: false,
            reset: None,
            chat,
        })
    } else if send {
        return empty_start(&None, false, refresh);
    } else if p.blocked {
        let (reason, scope) = p.blocked_by.map_or((Reason::Limit, None), |b| (b.reason, b.scope));
        Some(Choice {
            engine,
            to_engine: None,
            to_model: None,
            origin: Some(choice_account(accounts, &q.preferred)),
            target: None,
            reason,
            credit: false,
            scope,
            blocked: true,
            reset: reset_text(p.reset_at),
            chat: false,
        })
    } else {
        None
    };
    Start {
        account,
        choice,
        unavailable: false,
        refresh,
    }
}
pub fn pick_for_start(q: &Request, accounts: &[Account], available: bool) -> Start {
    decision(q, accounts, available, false, false)
}
pub fn pick_send_account(q: &Request, accounts: &[Account], chat: bool) -> Start {
    if accounts.len() <= 1 {
        return Start::default();
    }
    let own = start_candidates(q, accounts, Mode::Own);
    if !picker::pick_start_account(
        request_engine(q) == Eng::Claude,
        q.model.as_deref(),
        None,
        q.effort.as_deref(),
        q.speed.as_deref(),
        &own.cands,
        true,
        false,
        q.now,
    )
    .blocked
    {
        return Start::default();
    }
    decision(q, accounts, true, true, chat)
}
pub fn pick_send_start(q: &Request, accounts: &[Account], execution: bool, recovery: bool, run_as: bool) -> Start {
    if execution || recovery || run_as {
        return Start::default();
    }
    pick_send_account(q, accounts, true)
}
#[derive(Default)]
pub struct Recovery {
    pub found: bool,
    pub account: Option<String>,
    pub switched: Option<picker::Switched>,
    pub credit: bool,
    pub blocked: bool,
    pub reset: Option<String>,
    pub by: Option<picker::By>,
}
pub fn pick_recovery_account(q: &Request, accounts: &[Account]) -> Recovery {
    let batch = start_candidates(q, accounts, Mode::Recovery);
    let Some(p) = picker::pick_available_start_account(
        request_engine(q) == Eng::Claude,
        q.model.as_deref(),
        None,
        None,
        None,
        &batch.cands,
        q.credits,
        q.now,
    ) else {
        return Recovery::default();
    };
    Recovery {
        found: true,
        account: p.account,
        switched: p.switched,
        credit: p.credit,
        blocked: p.blocked,
        reset: reset_text(p.reset_at),
        by: p.blocked_by,
    }
}
pub struct Receipt {
    pub stored: Option<String>,
    pub current: Option<String>,
    pub previous: Option<Choice>,
}
fn matches_id(who: &Option<Identity>, id: &Option<String>) -> bool {
    who.as_ref().and_then(|a| a.id.as_ref()) == id.as_ref()
}
pub fn receipt_account_kept(r: &Receipt) -> bool {
    r.stored == r.current
        || r.previous
            .as_ref()
            .is_some_and(|c| c.chat && matches_id(&c.origin, &r.stored) && matches_id(&c.target, &r.current))
}
pub fn receipt_hash_session(r: &Receipt) -> Option<String> {
    if receipt_account_kept(r) {
        r.stored.clone()
    } else {
        r.current.clone()
    }
}
fn chain_origin(r: &Receipt, next: &Choice) -> Option<Identity> {
    if let Some(p) = &r.previous {
        if p.chat
            && next.chat
            && p.target.as_ref().and_then(|a| a.id.as_ref()) == next.origin.as_ref().and_then(|a| a.id.as_ref())
        {
            return p.origin.clone();
        }
    }
    next.origin.clone()
}
pub fn chained_choice(r: &Receipt, next: &Choice) -> Choice {
    Choice {
        engine: next.engine,
        to_engine: next.to_engine,
        to_model: next.to_model.clone(),
        origin: chain_origin(r, next),
        target: next.target.clone(),
        reason: next.reason,
        credit: next.credit,
        scope: next.scope.clone(),
        blocked: next.blocked,
        reset: next.reset.clone(),
        chat: next.chat,
    }
}
fn engine_label(e: Eng) -> String {
    match e {
        Eng::Codex => "Codex",
        Eng::Claude => "Claude",
        Eng::Grok => "Grok",
        Eng::Agy => "Antigravity",
        Eng::Opencode => "OpenCode",
        Eng::Kiro => "Kiro",
        Eng::Qwen => "Qwen Code",
        Eng::Gemini => "Gemini CLI",
        Eng::Copilot => "GitHub Copilot",
        Eng::Cursor => "Cursor",
    }
    .into()
}
pub struct LoginCheck {
    pub error: Option<Refusal>,
}
pub fn engine_login_block(e: Eng, target: bool, removed: bool, english: bool) -> LoginCheck {
    if !removed {
        return LoginCheck { error: None };
    }
    let engine = engine_label(e);
    let mut text = String::from(if target {
        "이 대상은 Lair 에서 제거한 "
    } else {
        "이 대화는 Lair 에서 제거한 "
    });
    text.push_str(&engine);
    text.push_str(" 엔진 로그인을 씁니다. 계정을 바꾸거나 설정에서 엔진 로그인을 다시 등록하세요.");
    let key = if target {
        "wireEngine.account.loginRemoved"
    } else {
        "wireEngine.account.loginRemovedChat"
    }
    .into();
    let local = if english {
        let mut msg = String::from(if target {
            "This target uses the "
        } else {
            "This chat uses the "
        });
        msg.push_str(&engine);
        msg.push_str(" engine sign-in that was removed from Lair. Change the account or re-register the engine sign-in in Settings.");
        msg
    } else {
        text.clone()
    };
    LoginCheck {
        error: Some(Refusal {
            text,
            key,
            engine,
            local,
        }),
    }
}
pub fn assert_engine_login_available(check: &LoginCheck) -> bool {
    check.error.is_none()
}
