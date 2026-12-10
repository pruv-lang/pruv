// LMAP-AAO hand Rust (written first): Lair dc75b4738 src/backend/engine-blocked.ts (terminalLoginCommand, the verdict
// half of engineBlockedError), src/backend/engine-active-count.ts (engineRunCount) and src/logic/engines.ts
// (isAcpEngine). The error texts, engineInstallOnlyJob and AGENTS[id].loginCommand stay on the host, which passes flags
// in and builds the error / command from the returned variant. `Engine` is in ENGINE_IDS order.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EngineState { Checking, Ready, Missing, UnsupportedVersion, LoginRequired, UsageLimit, Unknown }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AttemptStatus { Running, Completed, Failed, Timeout, Stopped, Interrupted, Unknown, Preparing }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LoginSource { Reported, Agent, CodexLogin, Claude, Id }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Block { Installing, Detail, Missing, LoginGrok, LoginInApp, LoginTerminal }
// no delegation record / a record without `write` / a record with `write`
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Found { Missing, Plain, Write }

// one active run: has_turn is Boolean(run.turnId); turns[turn_start..turn_end] are its session's turns;
// default_engine is engineOf(session), None without a session
pub struct Run { pub turn_id: String, pub has_turn: bool, pub turn_start: usize, pub turn_end: usize, pub default_engine: Option<Engine> }
pub struct Turn { pub id: String, pub engine: Option<Engine> }
// attempts[attempt_start..attempt_end] are the write attempts
pub struct Delegation { pub found: Found, pub engine: Option<Engine>, pub attempt_start: usize, pub attempt_end: usize }
pub struct Attempt { pub status: AttemptStatus, pub engine: Option<Engine> }

// ---------------------------------------------------------------- engines.ts isAcpEngine
pub fn is_acp_engine(engine: Engine) -> bool {
    match engine {
        Engine::Opencode => { return true; }
        Engine::Kiro => { return true; }
        Engine::Qwen => { return true; }
        Engine::Gemini => { return true; }
        Engine::Copilot => { return true; }
        Engine::Cursor => { return true; }
        Engine::Codex => { return false; }
        Engine::Claude => { return false; }
        Engine::Agy => { return false; }
        Engine::Grok => { return false; }
    }
}

// ---------------------------------------------------------------- engine-blocked.ts terminalLoginCommand
// has_reported: info.loginCommand is set. Result: where the command comes from; the host picks the string.
pub fn login_command_source(engine: Engine, has_reported: bool) -> LoginSource {
    if is_acp_engine(engine) {
        if has_reported {
            return LoginSource::Reported;
        }
        return LoginSource::Agent;
    }
    if engine == Engine::Codex {
        return LoginSource::CodexLogin;
    }
    if engine == Engine::Claude {
        return LoginSource::Claude;
    }
    return LoginSource::Id;
}

// ---------------------------------------------------------------- engine-blocked.ts engineBlockedError (verdict)
pub fn engine_block(engine: Engine, install_only: bool, explicit_unusable: bool, state: EngineState, app_login: bool) -> Block {
    if install_only {
        return Block::Installing;
    }
    if explicit_unusable {
        return Block::Detail;
    }
    if state == EngineState::Missing {
        return Block::Missing;
    }
    if state == EngineState::LoginRequired {
        if app_login {
            if engine == Engine::Grok {
                return Block::LoginGrok;
            }
            return Block::LoginInApp;
        }
        return Block::LoginTerminal;
    }
    return Block::Detail;
}

// ---------------------------------------------------------------- engine-active-count.ts engineRunCount
// The `< len` tests keep a bad region in bounds (the Rust backend cannot yet state the regions in a runtime requires).
pub fn engine_run_count(engine: Engine, runs: &Vec<Run>, turns: &Vec<Turn>, delegations: &Vec<Delegation>, attempts: &Vec<Attempt>) -> usize {
    let mut count: usize = 0;
    let mut i: usize = 0;
    while i < runs.len() {
        let run: &Run = &runs[i];
        let mut e: Option<Engine> = run.default_engine;
        if run.has_turn {
            let id: &str = &run.turn_id;
            let mut j: usize = run.turn_start;
            let end: usize = run.turn_end;
            while j < end && j < turns.len() {
                let turn: &Turn = &turns[j];
                let other: &str = &turn.id;
                if other == id {
                    match turn.engine {
                        Some(own) => { e = Some(own); }
                        None => {}
                    }
                    break;
                }
                j = j + 1;
            }
        }
        match e {
            Some(used) => { if used == engine { count = count + 1; } }
            None => {}
        }
        i = i + 1;
    }
    let mut k: usize = 0;
    while k < delegations.len() {
        let item: &Delegation = &delegations[k];
        if item.found == Found::Write {
            let mut a: usize = item.attempt_start;
            let end: usize = item.attempt_end;
            let mut hit: bool = false;
            while a < end && a < attempts.len() && !hit {
                let attempt: &Attempt = &attempts[a];
                if attempt.status == AttemptStatus::Preparing || attempt.status == AttemptStatus::Running {
                    match attempt.engine {
                        Some(used) => { if used == engine { hit = true; } }
                        None => {}
                    }
                }
                a = a + 1;
            }
            if hit {
                count = count + 1;
            }
        } else if item.found == Found::Plain {
            match item.engine {
                Some(used) => { if used == engine { count = count + 1; } }
                None => {}
            }
        }
        k = k + 1;
    }
    return count;
}
