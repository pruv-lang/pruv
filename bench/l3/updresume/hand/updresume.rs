// LMAP-CT hand Rust: Lair 17101ad5 src/desktop/update/resume.ts (`ResumeDecision` l9, `ResumeFacts` l11,
// `decideResume` l25-42), written first. ACTIVE_STAGES is src/desktop/update/workdir.ts:149 (not ported, given as a code
// table). Stage codes follow JobStage (src/desktop/update/types.ts:68): 0 downloaded, 1 verified, 2 helper-started,
// 3 waiting-exit, 4 swapped, 5 launched, 6 healthy, 7 rolled-back, 8 held, 9 failed. Result codes: 0 none, 1 hold,
// 2 watch, 3 finish, 4 handoff. The host reads job.json / move-log.json and passes only the fields read; the three
// move-log names the fn reads arrive as bools. The fns are in the same order as root.pruv.
#![allow(dead_code)]

// ---------------------------------------------------------------- result codes (ResumeDecision, l9)
pub fn resume_none() -> i64 {
    0
}

pub fn resume_hold() -> i64 {
    1
}

pub fn resume_watch() -> i64 {
    2
}

pub fn resume_finish() -> i64 {
    3
}

pub fn resume_handoff() -> i64 {
    4
}

// ---------------------------------------------------------------- stage codes (JobStage, types.ts:68)
fn stage_swapped() -> i64 {
    4
}

fn stage_launched() -> i64 {
    5
}

fn stage_healthy() -> i64 {
    6
}

fn stage_rolled_back() -> i64 {
    7
}

fn stage_held() -> i64 {
    8
}

fn stage_failed() -> i64 {
    9
}

// ACTIVE_STAGES (workdir.ts:149): helper-started, waiting-exit, swapped, launched
fn active_stage_at(i: i64) -> i64 {
    if i == 0 {
        return 2;
    } else if i == 1 {
        return 3;
    } else if i == 2 {
        return 4;
    }
    5
}

fn is_active_stage(stage: i64) -> bool {
    stage == active_stage_at(0) || stage == active_stage_at(1) || stage == active_stage_at(2) || stage == active_stage_at(3)
}

// ---------------------------------------------------------------- decideResume (l25-42)
// The pure core: the two build compares arrive as bools; same branch order as the TS.
pub fn decide_resume_core(stage: i64, is_from: bool, is_to: bool, result_for_job: bool, back_begin: bool, new_moving: bool,
                          new_moved: bool, fail_mark: bool, swap_mark_matches: bool) -> i64 {
    if !is_from && !is_to {
        return resume_none();
    }
    if stage == stage_healthy() {
        if !result_for_job && is_to {
            return resume_finish();
        }
        return resume_none();
    }
    if stage == stage_failed() {
        return resume_none();
    }
    if stage == stage_held() {
        if result_for_job {
            return resume_none();
        }
        return resume_finish();
    }
    if stage == stage_rolled_back() {
        if !result_for_job && is_from {
            return resume_handoff();
        }
        return resume_none();
    }
    if !is_active_stage(stage) {
        return resume_none();
    }
    if back_begin || fail_mark {
        return resume_handoff();
    }
    if is_to {
        let swapped = stage == stage_swapped() || stage == stage_launched() || new_moving || new_moved || swap_mark_matches;
        if swapped {
            return resume_watch();
        }
        return resume_none();
    }
    resume_hold()
}

// The entry: the two build compares once, then the core.
pub fn decide_resume(stage: i64, from_build: &str, to_build: &str, app_build: &str, result_for_job: bool, back_begin: bool,
                     new_moving: bool, new_moved: bool, fail_mark: bool, swap_mark_matches: bool) -> i64 {
    let is_from = app_build.as_bytes() == from_build.as_bytes();
    let is_to = app_build.as_bytes() == to_build.as_bytes();
    decide_resume_core(stage, is_from, is_to, result_for_job, back_begin, new_moving, new_moved, fail_mark, swap_mark_matches)
}
