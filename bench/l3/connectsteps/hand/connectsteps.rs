//! Remote connection checklist at the native by-value boundary.

#[derive(Clone, Copy)]
pub enum Failure {
    NoFailure,
    Invite,
    Refused,
    Approval,
    Local,
    Reach,
}

pub struct Verdict {
    pub present: bool,
    pub invite: u8,
    pub accept: u8,
    pub device: u8,
    pub service: u8,
    pub reach: u8,
}

const WAIT: u8 = 0;
const DONE: u8 = 1;
const ACTIVE: u8 = 2;
const BLOCKED: u8 = 3;
const FAIL: u8 = 4;

fn row(present: bool, invite: u8, accept: u8, device: u8, service: u8, reach: u8) -> Verdict {
    Verdict { present, invite, accept, device, service, reach }
}

pub fn states_of(connecting: bool, connected: bool, failure: Failure) -> Verdict {
    // Failure table, keyed by the already decoded reason.
    match failure {
        Failure::Invite => return row(true, FAIL, WAIT, WAIT, WAIT, WAIT),
        Failure::Refused => return row(true, DONE, FAIL, WAIT, WAIT, WAIT),
        Failure::Approval => return row(true, DONE, WAIT, BLOCKED, WAIT, WAIT),
        Failure::Local => return row(true, DONE, WAIT, FAIL, WAIT, WAIT),
        Failure::Reach => return row(true, DONE, WAIT, FAIL, WAIT, WAIT),
        Failure::NoFailure => {}
    }
    if connecting {
        return row(true, DONE, ACTIVE, WAIT, WAIT, WAIT);
    }
    if connected {
        return row(true, DONE, DONE, DONE, DONE, DONE);
    }
    row(false, WAIT, WAIT, WAIT, WAIT, WAIT)
}
