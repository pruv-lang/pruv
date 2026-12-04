// LMAP-CJ hand Rust: Lair cabeafa5 src/remote/diagnosis.ts (the whole file, 43 lines), written first. The three
// constant tables are fns over i64 codes in table order (out of range -> ''); `fillDiagnosis` is the pick of the step
// for each of the seven stages: the index of the first known step with that stage, -1 when there is none (the host
// then writes the skip step). The host passes the known steps' stage codes (-1 for a name outside the seven).
// The fns are in the same order as root.pruv.
#![allow(dead_code)]

const STAGE_COUNT: i64 = 7;

// ---------------------------------------------------------------- DIAGNOSIS_STAGES (l6)
pub fn diagnosis_stage_count() -> i64 {
    return STAGE_COUNT;
}

pub fn diagnosis_stage_at(i: i64) -> String {
    if i == 0 {
        return String::from("address");
    } else if i == 1 {
        return String::from("tls");
    } else if i == 2 {
        return String::from("gate");
    } else if i == 3 {
        return String::from("register");
    } else if i == 4 {
        return String::from("contract");
    } else if i == 5 {
        return String::from("runner");
    } else if i == 6 {
        return String::from("engines");
    }
    return String::new();
}

// ---------------------------------------------------------------- DIAGNOSIS_LABEL (l22-30)
pub fn diagnosis_label(stage: i64) -> String {
    if stage == 0 {
        return String::from("주소 도달");
    } else if stage == 1 {
        return String::from("보안 연결(HTTPS)");
    } else if stage == 2 {
        return String::from("외부 로그인(Access 등)");
    } else if stage == 3 {
        return String::from("기기 등록");
    } else if stage == 4 {
        return String::from("통신 버전");
    } else if stage == 5 {
        return String::from("실행부");
    } else if stage == 6 {
        return String::from("엔진 준비");
    }
    return String::new();
}

// ---------------------------------------------------------------- DIAGNOSIS_RESULT_LABEL (l32-38)
// result codes in table order: ok 0, fail 1, guarded 2, unknown 3, skip 4
pub fn diagnosis_result_label(res: i64) -> String {
    if res == 0 {
        return String::from("됨");
    } else if res == 1 {
        return String::from("안 됨");
    } else if res == 2 {
        return String::from("외부 로그인에서 멈춤");
    } else if res == 3 {
        return String::from("확인 못 함");
    } else if res == 4 {
        return String::from("여기서는 확인 못 함");
    }
    return String::new();
}

// ---------------------------------------------------------------- fillDiagnosis (l41-43)
// `known.find(step => step.stage === stage)` as an index, -1 for none
fn first_step(stages: &[i64], s: i64) -> i64 {
    let mut k: usize = 0;
    while k < stages.len() {
        if stages[k] == s {
            return k as i64;
        }
        k = k + 1;
    }
    return -1;
}

// `DIAGNOSIS_STAGES.map(stage => known.find(...) ?? skip)`: per stage the known index or -1
pub fn fill_diagnosis_pick(stages: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    out.reserve(STAGE_COUNT as usize);
    let mut s: i64 = 0;
    while s < STAGE_COUNT {
        out.push(first_step(stages, s));
        s = s + 1;
    }
    return out;
}
