// Lair dc75b4738 src/logic/schedule-details.ts (whole file): scheduleRunEvent (l9) and scheduleFailureUnseen (l20).
// The host reads the schedule record (JS truthiness of `github`, `pending[0]`, `latest`, `local`, `script`;
// `failSeq ?? 0`), maps `localState?.lastResult` to `RunResult` and rebuilds `{event, pending}` from `RunEvent`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEvent {
    Pending,
    Latest,
}

// SCHEDULE_AUTO_RESULTS, plus `Other` for any stored string outside it (`Ok` is spelled `Okay` as in root.pruv)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunResult {
    Okay,
    Empty,
    Fail,
    Timeout,
    Other,
}

// scheduleRunEvent (l9-14): `first` is the truthiness of `pending[0]`
pub fn schedule_run_event(repeat_is_github: bool, has_github: bool, first: bool, has_latest: bool) -> Option<RunEvent> {
    if !repeat_is_github || !has_github {
        return None;
    }
    if first {
        return Some(RunEvent::Pending);
    }
    if has_latest {
        return Some(RunEvent::Latest);
    }
    None
}

// scheduleFailureUnseen (l20-26): `last_result` is `localState?.lastResult` (None = undefined)
pub fn schedule_failure_unseen(local: bool, script: bool, last_result: Option<RunResult>, fail_seq: i64,
                               seen_fail_seq: i64) -> bool {
    if local || script {
        return match last_result {
            Some(RunResult::Fail) | Some(RunResult::Timeout) => true,
            _ => false,
        };
    }
    fail_seq > seen_fail_seq
}
