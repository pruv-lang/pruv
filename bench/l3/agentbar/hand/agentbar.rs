#[derive(Debug)]
pub enum DoneOp { Checking, Click, Type, Fill, Press, Hover, Scroll, Drag, Upload, Navigate, Evaluate, Resize, Dialog, Other }

pub fn done_op(op: &str) -> DoneOp {
    match op.as_bytes() {
        b"read" | b"screenshot" | b"console" | b"network" => DoneOp::Checking,
        b"click" => DoneOp::Click,
        b"type" => DoneOp::Type,
        b"fill" => DoneOp::Fill,
        b"press" => DoneOp::Press,
        b"hover" => DoneOp::Hover,
        b"scroll" => DoneOp::Scroll,
        b"drag" => DoneOp::Drag,
        b"upload" => DoneOp::Upload,
        b"navigate" | b"open" => DoneOp::Navigate,
        b"evaluate" => DoneOp::Evaluate,
        b"resize" => DoneOp::Resize,
        b"dialog" => DoneOp::Dialog,
        _ => DoneOp::Other,
    }
}

pub fn op_label_for(op: &str, matches_session: bool) -> Option<DoneOp> {
    matches_session.then(|| done_op(op))
}

#[derive(Debug)]
pub enum NowOp { Read, Console, Click, Type, Fill, Press, Hover, Scroll, Drag, Upload, Navigate, Evaluate, Resize, Dialog, Other }

pub fn now_op(op: &str) -> NowOp {
    match op.as_bytes() {
        b"read" | b"screenshot" => NowOp::Read,
        b"console" | b"network" => NowOp::Console,
        b"click" => NowOp::Click,
        b"type" => NowOp::Type,
        b"fill" => NowOp::Fill,
        b"press" => NowOp::Press,
        b"hover" => NowOp::Hover,
        b"scroll" => NowOp::Scroll,
        b"drag" => NowOp::Drag,
        b"upload" => NowOp::Upload,
        b"navigate" | b"open" => NowOp::Navigate,
        b"evaluate" => NowOp::Evaluate,
        b"resize" => NowOp::Resize,
        b"dialog" => NowOp::Dialog,
        _ => NowOp::Other,
    }
}

pub struct OpFacts {
    pub matches_session: bool,
    pub at: i64,
    pub seq: i64,
    pub has_step: bool,
    pub step: u32,
}

pub struct NowFacts {
    pub matches_session: bool,
    pub has_step: bool,
    pub step: u32,
}

pub struct TabFacts {
    pub has_session: bool,
    pub handoff: bool,
    pub user_turn: bool,
    pub takeover: bool,
    pub agent_active: bool,
    pub has_turn: bool,
    pub listed_active: bool,
    pub turn_id: String,
    pub turn_start: Option<i64>,
    pub op: Option<OpFacts>,
    pub now: Option<NowFacts>,
}

pub struct AgentRun {
    pub turn_id: String,
    pub start: i64,
    pub seqs: Vec<i64>,
}

pub enum WorkStep {
    Off,
    On(i64, u32, AgentRun),
}

pub fn agent_work(tab: TabFacts, prev: Option<AgentRun>, now_ms: i64) -> WorkStep {
    if !tab.has_session || tab.handoff || tab.user_turn || tab.takeover {
        return WorkStep::Off;
    }
    let running = tab.has_turn || tab.listed_active;
    let fallback_id = if running { "listed" } else { "" };
    let turn_id = if tab.has_turn { tab.turn_id.as_str() } else { fallback_id };
    let previous = prev.filter(|run| running && run.turn_id == turn_id);
    let same = previous.is_some();
    let start = previous.as_ref().map_or_else(
        || if tab.has_turn { tab.turn_start.unwrap_or(now_ms) } else { now_ms },
        |run| run.start,
    );
    let op = tab.op.filter(|op| op.matches_session);
    let now = tab.now.filter(|now| now.matches_session);
    let since_start = op.as_ref().is_some_and(|op| op.at >= start);
    if !tab.agent_active && !(running && (since_start || now.is_some() || same)) {
        return WorkStep::Off;
    }

    let mut run = previous.unwrap_or_else(|| AgentRun {
        turn_id: if tab.has_turn { tab.turn_id } else { fallback_id.to_owned() },
        start,
        seqs: Vec::new(),
    });
    let mut op_step = None;
    if let Some(op) = op {
        if since_start && !run.seqs.contains(&op.seq) {
            run.seqs.push(op.seq);
        }
        if op.has_step && (since_start || same) {
            op_step = Some(op.step);
        }
    }
    let mut steps = (run.seqs.len().min(u32::MAX as usize) as u32)
        .saturating_add(u32::from(now.is_some()));
    if let Some(step) = op_step {
        steps = step;
    }
    if let Some(NowFacts { has_step: true, step, .. }) = now {
        steps = step;
    }
    WorkStep::On(start, steps, run)
}

pub enum Clock {
    Seconds(i64),
    Minutes(i64, i64),
}

pub fn clock(now_ms: i64, start: i64) -> Clock {
    let seconds = if now_ms > start { (now_ms - start) / 1000 } else { 0 };
    if seconds > 60 {
        Clock::Minutes(seconds / 60, seconds % 60)
    } else {
        Clock::Seconds(seconds)
    }
}
