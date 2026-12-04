// LMAP-DU hand Rust (written first): Lair 74dc1179 src/backend/engine-blocked.ts (terminalLoginCommand, the verdict half
// of engineBlockedError) and src/backend/engine-active-count.ts (engineRunCount). `is_acp_engine` is copied unchanged
// from bench/l3/dqpreds (LMAP-CY), the engine code numbering from bench/l3/mcpusable (LMAP-CB). The error texts
// (WireError, withJosa, ENGINE_LABELS, detailNotSentError), engineInstallOnlyJob / installingError and the
// AGENTS[id].loginCommand strings stay on the host, which passes flags in and builds the error / command from the codes.
// Codes: engine = the ENGINE_IDS position (codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6, gemini 7,
// copilot 8, cursor 9), -1 no engine; EngineState checking 0, ready 1, missing 2, unsupported-version 3,
// login-required 4, usage-limit 5, unknown 6; attempt status = DelegationStatus running 0, completed 1, failed 2,
// timeout 3, stopped 4, interrupted 5, unknown 6, plus preparing 7; deleg_found 0 not found, 1 found, 2 found with write.
// Login command source: 0 reported (info.loginCommand), 1 the agent's, 2 `codex login`, 3 `claude`, 4 the id.
// Block verdict: 0 installing, 1 detail, 2 missing, 3 login grok, 4 login in-app, 5 login terminal. README.md has the rows.
#![allow(dead_code)]

const CODEX: i64 = 0;
const CLAUDE: i64 = 1;
const GROK: i64 = 3;
const ST_MISSING: i64 = 2;
const ST_LOGIN: i64 = 4;
const AT_RUNNING: i64 = 0;
const AT_PREPARING: i64 = 7;
const FOUND_WRITE: i64 = 2;

// ---------------------------------------------------------------- engines.ts isAcpEngine (copied from LMAP-CY)
pub fn is_acp_engine(engine: i64) -> bool {
    let codes: [i64; 6] = [4, 5, 6, 7, 8, 9];
    let mut k = 0;
    while k < 6 {
        if engine == codes[k] {
            return true;
        }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- engine-blocked.ts terminalLoginCommand
// has_reported: info.loginCommand is set (the `??` test). Result: the source code of the command; the host picks the string.
pub fn login_command_source(engine: i64, has_reported: i64) -> i64 {
    if is_acp_engine(engine) {
        if has_reported != 0 {
            return 0;
        }
        return 1;
    }
    if engine == CODEX {
        return 2;
    }
    if engine == CLAUDE {
        return 3;
    }
    4
}

// ---------------------------------------------------------------- engine-blocked.ts engineBlockedError (verdict)
// install_only: Boolean(engineInstallOnlyJob(id)); explicit_unusable: info.locate?.explicitUnusable; state: info.state;
// app_login: the appLogin argument.
pub fn engine_block(engine: i64, install_only: i64, explicit_unusable: i64, state: i64, app_login: i64) -> i64 {
    if install_only != 0 {
        return 0;
    }
    if explicit_unusable != 0 {
        return 1;
    }
    if state == ST_MISSING {
        return 2;
    }
    if state == ST_LOGIN {
        if app_login != 0 {
            if engine == GROK {
                return 3;
            }
            return 4;
        }
        return 5;
    }
    1
}

// ---------------------------------------------------------------- engine-active-count.ts engineRunCount
// run i: run_turn_id[i] / run_has_turn[i] (Boolean(run.turnId)), its session's turns as turn_ids / turn_engine
// [run_turn_start[i], run_turn_end[i]), run_default_engine[i] (engineOf(session), -1 none). delegation k: deleg_found[k],
// deleg_engine[k] (-1 none), its write attempts [attempt_start[k], attempt_end[k]) of attempt_status / attempt_engine.
pub fn engine_run_count(engine: i64, run_turn_id: &[String], run_has_turn: &[i64], run_turn_start: &[i64],
                        run_turn_end: &[i64], turn_ids: &[String], turn_engine: &[i64], run_default_engine: &[i64],
                        deleg_found: &[i64], deleg_engine: &[i64], attempt_start: &[i64], attempt_end: &[i64],
                        attempt_status: &[i64], attempt_engine: &[i64]) -> i64 {
    let mut count: i64 = 0;
    let mut i = 0;
    while i < run_has_turn.len() {
        let mut e = run_default_engine[i];
        if run_has_turn[i] != 0 {
            let mut j = run_turn_start[i] as usize;
            let end = run_turn_end[i] as usize;
            while j < end {
                if turn_ids[j] == run_turn_id[i] {
                    if turn_engine[j] >= 0 {
                        e = turn_engine[j];
                    }
                    break;
                }
                j += 1;
            }
        }
        if e == engine {
            count += 1;
        }
        i += 1;
    }
    let mut k = 0;
    while k < deleg_found.len() {
        if deleg_found[k] == FOUND_WRITE {
            let mut a = attempt_start[k] as usize;
            let end = attempt_end[k] as usize;
            while a < end {
                let s = attempt_status[a];
                if (s == AT_PREPARING || s == AT_RUNNING) && attempt_engine[a] == engine {
                    count += 1;
                    break;
                }
                a += 1;
            }
        } else if deleg_found[k] != 0 && deleg_engine[k] == engine {
            count += 1;
        }
        k += 1;
    }
    count
}
