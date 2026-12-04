// LMAP-CK hand Rust: Lair cabeafa5 src/logic/schedule-details.ts (whole file): scheduleRunEvent (l9) as an event kind
// code and scheduleFailureUnseen (l20). The host reads the schedule record (JS truthiness of `github`, `pending[0]`,
// `latest`, `local`, `watch`; `failSeq ?? 0`) and rebuilds `{event, pending}` from the kind.

// scheduleRunEvent (l9-14): 0 null, 1 { event: pending[0], pending: true }, 2 { event: latest, pending: false }
pub fn schedule_run_event_kind(repeat_is_github: bool, has_github: bool, pending_count: i64, first_truthy: bool,
                               has_latest: bool) -> i64 {
    if !repeat_is_github || !has_github {
        return 0;
    }
    if pending_count > 0 && first_truthy {
        return 1;
    }
    if has_latest {
        return 2;
    }
    0
}

// result === 'fail' || result === 'timeout' || result === 'unobservable' (l22), the words compared directly
fn is_failure_word(r: &str) -> bool {
    r == "fail" || r == "timeout" || r == "unobservable"
}

// scheduleFailureUnseen (l20-25): `last_result` is `localState?.lastResult` (None = undefined); `fail_seq` /
// `seen_fail_seq` are `?? 0` read on the host
pub fn schedule_failure_unseen(local: bool, watch: bool, last_result: &Option<String>, fail_seq: i64,
                               seen_fail_seq: i64) -> bool {
    if local || watch {
        return match last_result {
            Some(r) => is_failure_word(r),
            None => false,
        };
    }
    fail_seq > seen_fail_seq
}

// the same verdict with `last_result` as a (has, text) pair: the rs/llvm entry (LGOPTSTR-L1)
pub fn schedule_failure_unseen_pair(local: bool, watch: bool, has_result: bool, result_text: &str, fail_seq: i64,
                                    seen_fail_seq: i64) -> bool {
    if local || watch {
        return has_result && is_failure_word(result_text);
    }
    fail_seq > seen_fail_seq
}
