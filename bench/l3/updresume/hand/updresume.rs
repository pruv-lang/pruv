// Hand Rust for Lair dc75b4738 src/desktop/update/resume.ts 5-42 (`ResumeDecision`, `ResumeFacts`, `decideResume`) and
// src/desktop/update/workdir.ts 149 (`ACTIVE_STAGES`). Written first; root.pruv has the same types and fns in the same
// order. The host reads job.json / move-log.json and passes only the fields read.
#![allow(dead_code)]

// `Nothing` is Lair's 'none' (`None` would shadow `Option::None`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Nothing,
    Hold,
    Watch,
    Finish,
    Handoff,
}

// JobStage in the order of types.ts:68. A job.json stage that is not one of these is `None` at the entry.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Downloaded,
    Verified,
    HelperStarted,
    WaitingExit,
    Swapped,
    Launched,
    Healthy,
    RolledBack,
    Held,
    Failed,
}

// The three move-log step names the decision reads.
pub struct MoveSteps {
    pub back_begin: bool,
    pub new_moving: bool,
    pub new_moved: bool,
}

// ResumeFacts without the job and the app build, which are params.
pub struct Facts {
    pub result_for_job: bool,
    pub steps: MoveSteps,
    pub fail_mark: bool,
    pub swap_mark_matches: bool,
}

// ACTIVE_STAGES (workdir.ts:149)
fn is_active(stage: Stage) -> bool {
    match stage {
        Stage::HelperStarted => true,
        Stage::WaitingExit => true,
        Stage::Swapped => true,
        Stage::Launched => true,
        _ => false,
    }
}

// The pure core of decideResume: the two build compares arrive as bools; same branch order as the TS.
pub fn decide_core(stage: Option<Stage>, is_from: bool, is_to: bool, facts: Facts) -> Decision {
    if !is_from && !is_to {
        return Decision::Nothing;
    }
    match stage {
        None => Decision::Nothing,
        Some(s) => match s {
            Stage::Healthy => {
                if !facts.result_for_job && is_to {
                    return Decision::Finish;
                }
                Decision::Nothing
            }
            Stage::Failed => Decision::Nothing,
            Stage::Held => {
                if facts.result_for_job {
                    return Decision::Nothing;
                }
                Decision::Finish
            }
            Stage::RolledBack => {
                if !facts.result_for_job && is_from {
                    return Decision::Handoff;
                }
                Decision::Nothing
            }
            _ => {
                if !is_active(s) {
                    return Decision::Nothing;
                }
                if facts.steps.back_begin || facts.fail_mark {
                    return Decision::Handoff;
                }
                if is_to {
                    if s == Stage::Swapped || s == Stage::Launched || facts.steps.new_moving || facts.steps.new_moved
                        || facts.swap_mark_matches
                    {
                        return Decision::Watch;
                    }
                    return Decision::Nothing;
                }
                Decision::Hold
            }
        },
    }
}

// The entry: the two build compares once, then the core.
pub fn decide(stage: Option<Stage>, from_build: &str, to_build: &str, app_build: &str, facts: Facts) -> Decision {
    let is_from = app_build.as_bytes() == from_build.as_bytes();
    let is_to = app_build.as_bytes() == to_build.as_bytes();
    decide_core(stage, is_from, is_to, facts)
}
