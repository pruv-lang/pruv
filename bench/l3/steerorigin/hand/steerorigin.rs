// LMAP-DA hand Rust (written first): steer origin rules of Lair a5814a70 src/backend/steer-steps.ts (adoptableOrigin,
// steerableOrigin, claimOrigin, releaseClaim) and src/backend/app-actions.ts (sameSentFrom, narrowerApproval).
// root.pruv has the same structure. A sender is one flat group of fields (README.md "Sender group"):
// via (-1 none, 0 local, 1 remote, 2 ai), rvia (ai root via), sched, dev, rai, title, sess, turn, chain, count;
// for an ai sender sched / dev / rai / title are its root's fields.
#![allow(dead_code, clippy::too_many_arguments)]

// ---------------------------------------------------------------- approval
// APPROVAL_RANK (core-types.ts:4): ask 0 < workspace 1 < full 2
fn approval_rank(code: i64) -> i64 {
    if code == 0 {
        return 0;
    }
    if code == 1 {
        return 1;
    }
    2
}

// narrowerApproval (app-actions.ts:320)
pub fn narrower_approval(a: i64, b: i64) -> i64 {
    if approval_rank(a) <= approval_rank(b) {
        return a;
    }
    b
}

// ---------------------------------------------------------------- sameSentFrom (app-actions.ts:298)
// optional text equality; both absent = equal
fn same_opt(a: &Option<String>, b: &Option<String>) -> bool {
    match a {
        Some(x) => match b {
            Some(y) => x == y,
            None => false,
        },
        None => match b {
            Some(_) => false,
            None => true,
        },
    }
}

pub fn same_sent_from(
    a_via: i64, a_rvia: i64, a_sched: bool, a_dev: &str, a_rai: bool, a_title: &Option<String>, a_sess: &str, a_turn: &str,
    a_chain: &str, a_count: i64,
    b_via: i64, b_rvia: i64, b_sched: bool, b_dev: &str, b_rai: bool, b_title: &Option<String>, b_sess: &str, b_turn: &str,
    b_chain: &str, b_count: i64,
) -> bool {
    if a_via < 0 || b_via < 0 {
        return a_via < 0 && b_via < 0;
    }
    if a_via != b_via {
        return false;
    }
    if a_via == 1 {
        return a_dev == b_dev && a_rai == b_rai && (!a_rai || same_opt(a_title, b_title));
    }
    if a_via == 2 {
        return a_sess == b_sess && a_turn == b_turn && a_chain == b_chain && a_count == b_count;
    }
    if a_via == 0 {
        return a_sched == b_sched;
    }
    true
}

// ---------------------------------------------------------------- adoptableOrigin (steer-steps.ts:22)
pub fn adoptable_origin(
    turn: bool, t_via: i64, claim: bool,
    c_via: i64, c_rvia: i64, c_sched: bool, c_dev: &str, c_rai: bool, c_title: &Option<String>, c_sess: &str, c_turn: &str,
    c_chain: &str, c_count: i64,
    f_via: i64, f_rvia: i64, f_sched: bool, f_dev: &str, f_rai: bool, f_title: &Option<String>, f_sess: &str, f_turn: &str,
    f_chain: &str, f_count: i64,
) -> bool {
    if !turn || t_via >= 0 || f_via < 0 {
        return false;
    }
    if f_via != 0 && f_via != 1 {
        return false;
    }
    if f_via == 1 && f_rai {
        return false;
    }
    !claim
        || same_sent_from(c_via, c_rvia, c_sched, c_dev, c_rai, c_title, c_sess, c_turn, c_chain, c_count,
                          f_via, f_rvia, f_sched, f_dev, f_rai, f_title, f_sess, f_turn, f_chain, f_count)
}

// ---------------------------------------------------------------- steerableOrigin (steer-steps.ts:34)
pub fn steerable_origin(
    turn: bool,
    t_via: i64, t_rvia: i64, t_sched: bool, t_dev: &str, t_rai: bool, t_title: &Option<String>, t_sess: &str, t_turn: &str,
    t_chain: &str, t_count: i64,
    t_approval: i64, t_bsess: &Option<String>, t_bid: &Option<String>,
    claim: bool,
    c_via: i64, c_rvia: i64, c_sched: bool, c_dev: &str, c_rai: bool, c_title: &Option<String>, c_sess: &str, c_turn: &str,
    c_chain: &str, c_count: i64,
    f_via: i64, f_rvia: i64, f_sched: bool, f_dev: &str, f_rai: bool, f_title: &Option<String>, f_sess: &str, f_turn: &str,
    f_chain: &str, f_count: i64,
    approval: i64, budget_session: &Option<String>, budget_id: &Option<String>,
) -> bool {
    // turn?.sentFrom
    let mut o_via: i64 = -1;
    if turn {
        o_via = t_via;
    }
    if same_sent_from(o_via, t_rvia, t_sched, t_dev, t_rai, t_title, t_sess, t_turn, t_chain, t_count,
                      f_via, f_rvia, f_sched, f_dev, f_rai, f_title, f_sess, f_turn, f_chain, f_count)
        || adoptable_origin(turn, t_via, claim, c_via, c_rvia, c_sched, c_dev, c_rai, c_title, c_sess, c_turn, c_chain, c_count,
                            f_via, f_rvia, f_sched, f_dev, f_rai, f_title, f_sess, f_turn, f_chain, f_count)
    {
        return true;
    }
    if o_via != 2 || f_via < 0 {
        return false;
    }
    if f_via == 2 {
        // from.root vs origin.root
        if f_sess != t_sess || f_count != 1
            || !same_sent_from(f_rvia, -1, f_sched, f_dev, f_rai, f_title, "", "", "", 0,
                               t_rvia, -1, t_sched, t_dev, t_rai, t_title, "", "", "", 0)
        {
            return false;
        }
        if !same_opt(budget_session, t_bsess) || !same_opt(budget_id, t_bid) {
            return false;
        }
    } else if !same_sent_from(f_via, f_rvia, f_sched, f_dev, f_rai, f_title, f_sess, f_turn, f_chain, f_count,
                              t_rvia, -1, t_sched, t_dev, t_rai, t_title, "", "", "", 0)
    {
        return false;
    }
    let mut ta: i64 = t_approval;
    if t_approval < 0 {
        ta = 0;
    }
    narrower_approval(approval, ta) == ta
}

// ---------------------------------------------------------------- claimOrigin (steer-steps.ts:48)
// live: the chain's claim count (0 = no claim). Returns the new count; the host stores `from` when it becomes 1 from 0.
pub fn claim_origin(
    live: i64,
    c_via: i64, c_rvia: i64, c_sched: bool, c_dev: &str, c_rai: bool, c_title: &Option<String>, c_sess: &str, c_turn: &str,
    c_chain: &str, c_count: i64,
    t_via: i64,
    f_via: i64, f_rvia: i64, f_sched: bool, f_dev: &str, f_rai: bool, f_title: &Option<String>, f_sess: &str, f_turn: &str,
    f_chain: &str, f_count: i64,
) -> i64 {
    if f_via < 0
        || !adoptable_origin(true, t_via, live > 0, c_via, c_rvia, c_sched, c_dev, c_rai, c_title, c_sess, c_turn, c_chain,
                             c_count, f_via, f_rvia, f_sched, f_dev, f_rai, f_title, f_sess, f_turn, f_chain, f_count)
    {
        return live;
    }
    if live > 0 {
        return live + 1;
    }
    1
}

// ---------------------------------------------------------------- releaseClaim (steer-steps.ts:55)
// Returns the new count; 0 = the claim is released (live >= 1 here, so live - 1 == 0 is `delete chain.claim`).
pub fn release_claim(
    live: i64,
    c_via: i64, c_rvia: i64, c_sched: bool, c_dev: &str, c_rai: bool, c_title: &Option<String>, c_sess: &str, c_turn: &str,
    c_chain: &str, c_count: i64,
    s_via: i64, s_rvia: i64, s_sched: bool, s_dev: &str, s_rai: bool, s_title: &Option<String>, s_sess: &str, s_turn: &str,
    s_chain: &str, s_count: i64,
) -> i64 {
    if live <= 0 || s_via < 0
        || !same_sent_from(c_via, c_rvia, c_sched, c_dev, c_rai, c_title, c_sess, c_turn, c_chain, c_count,
                           s_via, s_rvia, s_sched, s_dev, s_rai, s_title, s_sess, s_turn, s_chain, s_count)
    {
        return live;
    }
    live - 1
}
