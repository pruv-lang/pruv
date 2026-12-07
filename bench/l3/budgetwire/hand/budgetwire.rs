#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size { One, Two, Four, Eight, Unlimited }
pub struct SizeSlot { pub set: bool, pub size: Size }

fn size_rank(size: Size) -> usize {
    return match size { Size::One => 0, Size::Two => 1, Size::Four => 2, Size::Eight => 3, Size::Unlimited => 4 };
}

fn max_size(best: Option<Size>, size: Size) -> Size {
    match best {
        Some(value) => { if size_rank(value) >= size_rank(size) { return value; } }
        None => {}
    }
    return size;
}

fn scan_sizes(sizes: &[SizeSlot], initial: Option<Size>) -> Option<Size> {
    let mut best = initial;
    for slot in sizes {
        if slot.set { best = Some(max_size(best, slot.size)); }
    }
    return best;
}

pub fn largest_size(sizes: &[SizeSlot]) -> Option<Size> {
    return scan_sizes(sizes, None);
}

pub fn start_size(ai_sent: bool, given: Option<Size>, queued: &[SizeSlot]) -> Option<Size> {
    if ai_sent { return None; }
    return scan_sizes(queued, given);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QState { Pending, Waiting, Held, Done }
pub struct QItem { pub session: String, pub state: QState, pub budget_id: Option<String> }
pub struct Prep { pub session: String, pub budget_id: Option<String> }

fn matches_id(candidate: &Option<String>, id: &str) -> bool {
    return match candidate { Some(value) => value == id, None => false };
}

pub fn is_quiet(me: &str, busy: bool, recovery: bool, own: &[QItem], budget_id: &Option<String>, others: &[QItem], preps: &[Prep]) -> bool {
    if busy || recovery { return false; }
    for item in own {
        if item.state == QState::Pending || item.state == QState::Waiting { return false; }
    }
    let id = match budget_id { Some(id) => id, None => return true };
    return quiet_for_id(me, id, others, preps);
}

fn quiet_for_id(me: &str, id: &str, others: &[QItem], preps: &[Prep]) -> bool {
    if id.is_empty() { return true; }
    for prep in preps {
        if prep.session != me && matches_id(&prep.budget_id, id) { return false; }
    }
    for item in others {
        if item.session != me && (item.state == QState::Pending || item.state == QState::Waiting)
            && matches_id(&item.budget_id, id) { return false; }
    }
    return true;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BState { Open, Halted, Closed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended { NotEnded, Quiet, UserEnd, UserMessage }

pub fn session_halted(has_budget: bool, halted: bool) -> bool {
    return has_budget && halted;
}

pub fn turn_halted(has_ref: bool, halted: bool) -> bool {
    return has_ref && halted;
}

#[derive(Debug)]
pub enum Hold { Deliver, HaltHeld, EndedHeld }

pub fn delivery_hold(has_ref: bool, state: Option<BState>, ended: Ended, same_session: bool, followed: bool) -> Hold {
    if !has_ref { return Hold::Deliver; }
    match state {
        Some(value) => {
            if value == BState::Halted { return Hold::HaltHeld; }
            if ended == Ended::UserEnd { return Hold::EndedHeld; }
        }
        None => {
            if !same_session && followed { return Hold::Deliver; }
            return Hold::EndedHeld;
        }
    }
    return Hold::Deliver;
}

#[derive(Debug)]
pub enum RefPick { Explicit, Followed, AttachRelease, AttachUser, ReplaceForUser }
#[derive(Clone, Copy)]
pub struct StartSpec {
    pub explicit: bool, pub live: Option<BState>, pub same_session: bool, pub followed: bool,
    pub recovery: bool, pub continuation: bool, pub has_queue: bool, pub all_delivery: bool,
}

pub fn pick_ref(spec: StartSpec) -> RefPick {
    if spec.explicit {
        match spec.live {
            Some(value) => { if value != BState::Closed { return RefPick::Explicit; } }
            None => { if !spec.same_session && spec.followed { return RefPick::Followed; } }
        }
        return RefPick::AttachRelease;
    }
    if spec.recovery || spec.continuation { return RefPick::AttachUser; }
    if spec.has_queue && spec.all_delivery { return RefPick::AttachRelease; }
    return RefPick::ReplaceForUser;
}

pub fn sender_ref(ai: bool, has_turn_ref: bool) -> bool {
    return ai && has_turn_ref;
}

pub fn segment_ended(over: bool) -> bool {
    return over;
}

#[derive(Debug)]
pub enum SchedStart { Go, Replaced, EndedBlock, HaltedBlock }

pub fn schedule_start(found: bool, ended: Ended, state: BState, reopened: bool, charged: bool) -> SchedStart {
    if !found { return SchedStart::Replaced; }
    if ended == Ended::UserEnd { return SchedStart::EndedBlock; }
    if state == BState::Halted { return SchedStart::HaltedBlock; }
    if state == BState::Closed && !reopened { return SchedStart::Replaced; }
    if !charged { return SchedStart::HaltedBlock; }
    return SchedStart::Go;
}

pub fn schedule_fresh_busy(state_after_close: Option<BState>) -> bool {
    return match state_after_close { Some(value) => value == BState::Open, None => false };
}

#[derive(Debug)]
pub enum Fresh { Replace, HaltedBlock }

pub fn schedule_fresh(state_after_close: Option<BState>) -> Fresh {
    if schedule_fresh_busy(state_after_close) { return Fresh::HaltedBlock; }
    return Fresh::Replace;
}

pub fn maybe_close(me: &str, last_owner: &Option<String>) -> bool {
    return match last_owner { Some(owner) => owner != me, None => false };
}

#[derive(Debug)]
pub enum Gate { Allow, NeedCard }

pub fn card_gate(human: bool, has_ref: bool, found: bool, halted: bool, has_card: bool) -> Gate {
    if human || !has_ref || !found || halted || has_card { return Gate::Allow; }
    return Gate::NeedCard;
}

#[derive(Debug)]
pub enum ChargeStep { SegmentRefuse, Budget, NoBudget }

pub fn charge_step(human: bool, delegations: i64, segment_over: bool, has_ref: bool) -> ChargeStep {
    if !human && delegations != 0 && segment_over { return ChargeStep::SegmentRefuse; }
    if has_ref { return ChargeStep::Budget; }
    return ChargeStep::NoBudget;
}

pub fn count_segment(human: bool, delegations: i64, refused: bool) -> bool {
    return !human && delegations != 0 && !refused;
}

#[derive(Debug)]
pub enum ChargeBudget { AttachDirect, TurnRef, NoBudget }

pub fn charge_budget(human: bool, has_turn_ref: bool) -> ChargeBudget {
    if human { return ChargeBudget::AttachDirect; }
    if has_turn_ref { return ChargeBudget::TurnRef; }
    return ChargeBudget::NoBudget;
}

#[derive(Debug)]
pub enum ChargeRef { Charged, Refusal, MissingBudget }

pub fn charge_ref(charged: bool, found_after_charge: bool) -> ChargeRef {
    if charged { return ChargeRef::Charged; }
    if found_after_charge { return ChargeRef::Refusal; }
    return ChargeRef::MissingBudget;
}

pub fn ref_of_delegation(found_session: bool, found_item: bool, has_resolved: bool) -> bool {
    return found_session && found_item && has_resolved;
}

#[derive(Debug)]
pub enum Carry { Keep, Move, MoveAndRelease }

pub fn carry_item(owner: &str, old_id: &str, item: &QItem) -> Carry {
    if item.session != owner && matches_id(&item.budget_id, old_id) {
        if item.state == QState::Held { return Carry::MoveAndRelease; }
        if item.state == QState::Pending { return Carry::Move; }
    }
    return Carry::Keep;
}
