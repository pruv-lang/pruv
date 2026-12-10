// LMAP-ACR (re-port of LMAP-DA) hand Rust (written first): steer origin rules of Lair dc75b4738
// src/backend/steer-steps.ts (adoptableOrigin, steerableOrigin, claimOrigin, releaseClaim) and src/backend/app-actions.ts
// (sameSentFrom, narrowerApproval). root.pruv has the same fns and types in the same order. `SentFrom | undefined` is
// `Option<&SentFrom>` here and the `SentFrom::Absent` variant in Pruv (LMAPPLAN198-G1).
#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    Ask,
    Workspace,
    Full,
}

// `ai?: { sessionTitle?: string }` of a remote sender: no `ai`, `ai` without a title, `ai` with one
#[derive(Clone, Debug)]
pub enum RemoteAi {
    Human,
    Ai,
    AiTitled(String),
}

// SentFromRoot: Local(scheduled), Remote(device_id, ai)
#[derive(Clone, Debug)]
pub enum Root {
    Local(bool),
    Remote(String, RemoteAi),
}

// SentFrom: Local(scheduled), Remote(device_id, ai), Ai(session_id, turn_id, chain_id, chain_count, root)
#[derive(Clone, Debug)]
pub enum SentFrom {
    Local(bool),
    Remote(String, RemoteAi),
    Ai(String, String, String, usize, Root),
}

#[derive(Clone, Debug)]
pub struct BudgetRef {
    pub session_id: String,
    pub budget_id: String,
}

// the judged part of Turn: sentFrom, execution?.approval, budget
#[derive(Clone, Debug)]
pub struct Turn {
    pub sent_from: Option<SentFrom>,
    pub approval: Option<Approval>,
    pub budget: Option<BudgetRef>,
}

// SteerChain['claim']
#[derive(Clone, Debug)]
pub struct Claim {
    pub from: SentFrom,
    pub live: usize,
}

// ---------------------------------------------------------------- approval
// APPROVAL_RANK (core-types.ts:4)
fn approval_rank(a: Approval) -> i64 {
    match a {
        Approval::Ask => 0,
        Approval::Workspace => 1,
        Approval::Full => 2,
    }
}

// narrowerApproval (app-actions.ts:375)
pub fn narrower_approval(a: Approval, b: Approval) -> Approval {
    if approval_rank(a) <= approval_rank(b) {
        return a;
    }
    b
}

// ---------------------------------------------------------------- sameSentFrom (app-actions.ts:353)
fn same_ai(a: &RemoteAi, b: &RemoteAi) -> bool {
    match a {
        RemoteAi::Human => match b {
            RemoteAi::Human => true,
            _ => false,
        },
        RemoteAi::Ai => match b {
            RemoteAi::Ai => true,
            _ => false,
        },
        RemoteAi::AiTitled(x) => match b {
            RemoteAi::AiTitled(y) => x == y,
            _ => false,
        },
    }
}

fn same_root(a: &Root, b: &Root) -> bool {
    match a {
        Root::Local(s) => match b {
            Root::Local(t) => s == t,
            _ => false,
        },
        Root::Remote(d, x) => match b {
            Root::Remote(e, y) => d == e && same_ai(x, y),
            _ => false,
        },
    }
}

pub fn same_sent_from(a: Option<&SentFrom>, b: Option<&SentFrom>) -> bool {
    let x = match a {
        Some(x) => x,
        None => return b.is_none(),
    };
    let y = match b {
        Some(y) => y,
        None => return false,
    };
    match x {
        SentFrom::Local(s) => match y {
            SentFrom::Local(t) => s == t,
            _ => false,
        },
        SentFrom::Remote(d, p) => match y {
            SentFrom::Remote(e, q) => d == e && same_ai(p, q),
            _ => false,
        },
        SentFrom::Ai(s, t, c, n, _) => match y {
            SentFrom::Ai(s2, t2, c2, n2, _) => s == s2 && t == t2 && c == c2 && n == n2,
            _ => false,
        },
    }
}

// sameSentFrom(from, origin.root): a root is a local or remote sender
fn same_as_root(from: &SentFrom, root: &Root) -> bool {
    match from {
        SentFrom::Local(s) => match root {
            Root::Local(t) => s == t,
            _ => false,
        },
        SentFrom::Remote(d, x) => match root {
            Root::Remote(e, y) => d == e && same_ai(x, y),
            _ => false,
        },
        SentFrom::Ai(..) => false,
    }
}

// ---------------------------------------------------------------- adoptableOrigin (steer-steps.ts:22)
pub fn adoptable_origin(turn: Option<&Turn>, claim: Option<&Claim>, from: Option<&SentFrom>) -> bool {
    let t = match turn {
        Some(t) => t,
        None => return false,
    };
    if t.sent_from.is_some() {
        return false;
    }
    let f = match from {
        Some(f) => f,
        None => return false,
    };
    match f {
        SentFrom::Ai(..) => return false,
        SentFrom::Remote(_, ai) => match ai {
            RemoteAi::Human => {}
            _ => return false,
        },
        SentFrom::Local(_) => {}
    }
    match claim {
        Some(c) => same_sent_from(Some(&c.from), Some(f)),
        None => true,
    }
}

// ---------------------------------------------------------------- steerableOrigin (steer-steps.ts:34)
// budget?.sessionId / budget?.budgetId against turn.budget's
fn same_budget(a: &Option<BudgetRef>, b: &Option<BudgetRef>) -> bool {
    match a {
        Some(x) => match b {
            Some(y) => x.session_id == y.session_id && x.budget_id == y.budget_id,
            None => false,
        },
        None => match b {
            Some(_) => false,
            None => true,
        },
    }
}

// approvalOf() / budgetOf() arrive as values (approval, budget; README.md "Callbacks").
pub fn steerable_origin(
    turn: Option<&Turn>,
    claim: Option<&Claim>,
    from: Option<&SentFrom>,
    approval: Approval,
    budget: &Option<BudgetRef>,
) -> bool {
    // turn?.sentFrom
    let origin = match turn {
        Some(t) => t.sent_from.as_ref(),
        None => None,
    };
    if same_sent_from(origin, from) || adoptable_origin(turn, claim, from) {
        return true;
    }
    let t = match turn {
        Some(t) => t,
        None => return false,
    };
    let f = match from {
        Some(f) => f,
        None => return false,
    };
    match &t.sent_from {
        Some(SentFrom::Ai(session_id, _, _, _, root)) => match f {
            SentFrom::Ai(s, _, _, count, r) => {
                if s != session_id || *count != 1 || !same_root(r, root) {
                    return false;
                }
                if !same_budget(budget, &t.budget) {
                    return false;
                }
            }
            _ => {
                if !same_as_root(f, root) {
                    return false;
                }
            }
        },
        _ => return false,
    }
    let mut turn_approval = Approval::Ask;
    if let Some(a) = t.approval {
        turn_approval = a;
    }
    narrower_approval(approval, turn_approval) == turn_approval
}

// ---------------------------------------------------------------- claimOrigin (steer-steps.ts:48)
// Returns the chain's new claim count (0 = no claim); the host stores `from` when the claim is new.
pub fn claim_origin(claim: Option<&Claim>, turn: &Turn, from: Option<&SentFrom>) -> usize {
    let mut live = 0;
    if let Some(c) = claim {
        live = c.live;
    }
    if !adoptable_origin(Some(turn), claim, from) {
        return live;
    }
    live + 1
}

// ---------------------------------------------------------------- releaseClaim (steer-steps.ts:55)
// Returns the new count; 0 = no claim left (a held claim has live >= 1, so 1 -> 0 is `delete chain.claim`).
pub fn release_claim(claim: Option<&Claim>, step_from: Option<&SentFrom>) -> usize {
    let c = match claim {
        Some(c) => c,
        None => return 0,
    };
    let f = match step_from {
        Some(f) => f,
        None => return c.live,
    };
    if !same_sent_from(Some(&c.from), Some(f)) {
        return c.live;
    }
    c.live - 1
}
