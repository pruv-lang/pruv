// LMAP-TF: role policy target choice (Lair src/backend/role-policy-resolve.ts @ 6fc47362c). Hand Rust first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
#[derive(Clone)]
pub struct RootKey { pub ok: bool, pub key: String }
#[derive(Clone)]
pub struct FitPick { pub found: bool, pub at: usize }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InfoState { Ready, LoginRequired, Missing, UnsupportedVersion, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    NoWorker, AccountMissing, AccountBlocked, LoginBlocked, Installing, UsageLimit, UsageAccount,
    LoginRequired, LoginAccount, Missing, Unsupported, ModelMissingAccount, ModelMissingDefault,
    SpeedMissing, Good,
}
#[derive(Clone)]
pub struct ReadyIn {
    pub has_worker: bool, pub has_account_id: bool, pub account_found: bool, pub account_engine_same: bool,
    pub account_blocked: bool, pub login_blocked: bool, pub installing: bool, pub limited: bool,
    pub state: InfoState, pub models_known: bool, pub model_listed: bool, pub has_speed: bool,
    pub speed_listed: bool,
}
#[derive(Clone)]
pub struct Ready2 { pub verdict: Ready, pub keep_effort: bool }
#[derive(Clone)]
pub struct Slot {
    pub usable: bool, pub skip: bool, pub engine: Engine, pub model: String, pub effort: Option<String>,
    pub speed: Option<String>, pub account: String, pub running: i64,
}
#[derive(Clone)]
pub struct Pick { pub found: bool, pub best: usize, pub fallback: bool, pub lead: usize }
#[derive(Clone)]
pub struct Idx { pub at: usize }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode { Research, Generate, Write, Check }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role { Research, Implement, Verify, Chores }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TKey { Engine, Model, Effort, Account, Speed, Unknown }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TVal { Undefined, NotText, Text }
#[derive(Clone)]
pub struct TEntry { pub key: TKey, pub val: TVal, pub text: String }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TVerdict { Accepted, UnknownKey, ValueText, UnknownEngine, EngineOff, Empty }
#[derive(Clone)]
pub struct TargetParse {
    pub verdict: TVerdict, pub at: usize, pub has_engine: bool, pub engine: Engine,
    pub model: Option<String>, pub effort: Option<String>, pub account: Option<String>, pub speed: Option<String>,
}
#[derive(Clone, PartialEq, Eq)]
pub enum Folder { Absent, Unreadable, Mismatch, Good(String) }
#[derive(Clone)]
pub struct Matcher { pub engine: Engine, pub model: Option<String>, pub effort: Option<String>, pub account: Option<String> }

// Lair role-policy-resolve.ts:137
fn default_account() -> &'static str { "default" }

// pathcmp form.pruv within_key (path-compare.ts:98), allowSame = true.
fn within_key(root: &str, path: &str, win: bool) -> bool {
    if root == path { return true; }
    let sep: u8 = if win { b'\\' } else { b'/' };
    let r = root.as_bytes();
    let p = path.as_bytes();
    if r.last() == Some(&sep) { return p.starts_with(r); }
    p.len() > r.len() && p.starts_with(r) && p[r.len()] == sep
}

fn within(a: &RootKey, b_ok: bool, b_key: &str, win: bool) -> bool {
    a.ok && b_ok && within_key(&a.key, b_key, win)
}

pub fn containing_project(path_ok: bool, path_key: &str, roots: &[RootKey], win: bool) -> FitPick {
    let mut best = FitPick { found: false, at: 0 };
    if !path_ok { return best; }
    for (i, root) in roots.iter().enumerate() {
        if !within(root, true, path_key, win) { continue; }
        if !best.found {
            best = FitPick { found: true, at: i };
            continue;
        }
        let cur = &roots[best.at];
        if within(cur, root.ok, &root.key, win) && !within(root, cur.ok, &cur.key, win) {
            best = FitPick { found: true, at: i };
        }
    }
    best
}

pub fn target_account_id(account: &Option<String>, representative: &Option<String>, main_same: bool,
                         main_account: &Option<String>) -> Option<String> {
    if let Some(a) = account {
        if a == default_account() { return None; }
        return Some(a.clone());
    }
    if let Some(r) = representative {
        if r == default_account() { return None; }
        if !r.is_empty() { return Some(r.clone()); }
    }
    if main_same { main_account.clone() } else { None }
}

pub fn target_readiness(input: ReadyIn, effort_listed: bool, has_effort: bool) -> Ready2 {
    let refuse = |verdict| Ready2 { verdict, keep_effort: false };
    if !input.has_worker { return refuse(Ready::NoWorker); }
    if input.has_account_id {
        if !input.account_found || !input.account_engine_same { return refuse(Ready::AccountMissing); }
        if input.account_blocked { return refuse(Ready::AccountBlocked); }
    } else if input.login_blocked {
        return refuse(Ready::LoginBlocked);
    }
    if input.installing { return refuse(Ready::Installing); }
    if input.limited {
        return refuse(if input.has_account_id { Ready::UsageAccount } else { Ready::UsageLimit });
    }
    match input.state {
        InfoState::LoginRequired => {
            return refuse(if input.has_account_id { Ready::LoginAccount } else { Ready::LoginRequired });
        }
        InfoState::Missing => return refuse(Ready::Missing),
        InfoState::UnsupportedVersion => return refuse(Ready::Unsupported),
        _ => {}
    }
    if input.models_known && !input.model_listed {
        return refuse(if input.has_account_id { Ready::ModelMissingAccount } else { Ready::ModelMissingDefault });
    }
    if input.has_speed && !input.speed_listed { return refuse(Ready::SpeedMissing); }
    Ready2 { verdict: Ready::Good, keep_effort: has_effort && effort_listed }
}

fn pinned(model: &str) -> bool {
    model != "default" && model.bytes().any(|b| b.is_ascii_digit())
}

fn same_option(a: &Option<String>, b: &Option<String>) -> bool {
    a.as_deref().unwrap_or("") == b.as_deref().unwrap_or("")
}

fn same_target(a: &Slot, b: &Slot) -> bool {
    a.engine == b.engine && a.model == b.model && same_option(&a.effort, &b.effort)
        && same_option(&a.speed, &b.speed)
}

fn pick_from(slots: &[Slot], assigned: &[String]) -> Pick {
    let mut first: Option<usize> = None;
    for (i, slot) in slots.iter().enumerate() {
        if slot.usable && !slot.skip { first = Some(i); break; }
    }
    let mut best: Option<usize> = None;
    let mut best_running: i64 = 0;
    let mut best_taken: u8 = 1;
    if let Some(f) = first {
        for (i, slot) in slots.iter().enumerate() {
            if !slot.usable || slot.skip { continue; }
            if !(i == f || (pinned(&slot.model) && same_target(slot, &slots[f]))) { continue; }
            let taken: u8 = u8::from(assigned.iter().any(|a| *a == slot.account));
            if taken > best_taken { continue; }
            if taken < best_taken || best.is_none() || slot.running < best_running {
                best = Some(i);
                best_running = slot.running;
                best_taken = taken;
            }
        }
    }
    let lead = slots.iter().position(|s| !s.skip);
    match best {
        Some(b) => {
            let fallback = lead.is_some_and(|l| l != b && !slots[l].usable);
            Pick { found: true, best: b, fallback, lead: if fallback { lead.unwrap_or(0) } else { 0 } }
        }
        None => Pick { found: false, best: 0, fallback: false, lead: 0 },
    }
}

pub fn select_role_target(slots: &[Slot], assigned: &[String]) -> Pick {
    pick_from(slots, assigned)
}

pub fn spread_role_targets(slots: &[Slot], first: usize, count: usize) -> Vec<Idx> {
    let mut picked: Vec<Idx> = Vec::with_capacity(count.max(1));
    picked.push(Idx { at: first });
    let mut assigned: Vec<String> = vec![slots[first].account.clone()];
    for _ in 1..count {
        let next = pick_from(slots, &assigned);
        let at = if next.found && same_target(&slots[next.best], &slots[first]) { next.best } else { first };
        picked.push(Idx { at });
        assigned.push(slots[at].account.clone());
    }
    picked
}

pub fn mode_default_role(mode: Mode) -> Role {
    match mode {
        Mode::Write => Role::Implement,
        Mode::Check => Role::Verify,
        Mode::Generate => Role::Chores,
        Mode::Research => Role::Research,
    }
}

// appsettings space_width / space_before / trim_start / trim_end (JS String.prototype.trim set), copied unchanged.
fn space_width(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize) -> usize {
    if space_width(text, hi - 1) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end);
        if width == 0 { break; }
        end -= width;
    }
    end
}

fn trimmed(text: &str) -> &str {
    let n = text.len();
    let start = trim_start(text, 0, n);
    let end = trim_end(text, start, n);
    &text[start..end]
}

// UTF-16 length from UTF-8 bytes (4-byte sequences are two units), stopping once past `cap`.
fn units_over(text: &str, cap: usize) -> bool {
    let mut units: usize = 0;
    for b in text.bytes() {
        if b < 128 || b >= 192 {
            units += if b >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}

fn engine_known(text: &str) -> bool {
    matches!(text, "codex" | "claude" | "agy" | "grok" | "opencode" | "kiro" | "qwen" | "gemini" | "copilot" | "cursor")
}

fn engine_of(text: &str) -> Engine {
    match text {
        "claude" => Engine::Claude,
        "agy" => Engine::Agy,
        "grok" => Engine::Grok,
        "opencode" => Engine::Opencode,
        "kiro" => Engine::Kiro,
        "qwen" => Engine::Qwen,
        "gemini" => Engine::Gemini,
        "copilot" => Engine::Copilot,
        "cursor" => Engine::Cursor,
        _ => Engine::Codex,
    }
}

pub fn parse_delegate_target(entries: &[TEntry], enabled: &[bool]) -> TargetParse {
    let mut out = TargetParse {
        verdict: TVerdict::Accepted, at: 0, has_engine: false, engine: Engine::Codex,
        model: None, effort: None, account: None, speed: None,
    };
    for (i, entry) in entries.iter().enumerate() {
        let fail = |verdict| TargetParse {
            verdict, at: i, has_engine: false, engine: Engine::Codex,
            model: None, effort: None, account: None, speed: None,
        };
        if let TKey::Unknown = entry.key { return fail(TVerdict::UnknownKey); }
        match entry.val {
            TVal::Undefined => continue,
            TVal::NotText => return fail(TVerdict::ValueText),
            TVal::Text => {}
        }
        if units_over(&entry.text, 200) { return fail(TVerdict::ValueText); }
        let text = trimmed(&entry.text);
        if text.is_empty() { continue; }
        match entry.key {
            TKey::Engine => {
                if !engine_known(text) { return fail(TVerdict::UnknownEngine); }
                let engine = engine_of(text);
                if !enabled.is_empty() && !enabled[engine as usize] { return fail(TVerdict::EngineOff); }
                out.has_engine = true;
                out.engine = engine;
            }
            TKey::Model => out.model = Some(text.to_owned()),
            TKey::Effort => out.effort = Some(text.to_owned()),
            TKey::Account => out.account = Some(text.to_owned()),
            TKey::Speed => out.speed = Some(text.to_owned()),
            TKey::Unknown => {}
        }
    }
    if !out.has_engine && out.model.is_none() && out.effort.is_none() && out.account.is_none() && out.speed.is_none() {
        out.verdict = TVerdict::Empty;
    }
    out
}

pub fn parse_delegate_folder(folder: &Option<String>, folder_bad: bool, directory: &Option<String>,
                             directory_bad: bool) -> Folder {
    if folder_bad || directory_bad { return Folder::Unreadable; }
    let a = trimmed(folder.as_deref().unwrap_or(""));
    let b = trimmed(directory.as_deref().unwrap_or(""));
    if !a.is_empty() && !b.is_empty() && a != b { return Folder::Mismatch; }
    let value = if a.is_empty() { b } else { a };
    if value.is_empty() { Folder::Absent } else { Folder::Good(value.to_owned()) }
}

fn matches_target(m: &Matcher, engine: Engine, model: &str, effort: &Option<String>, account: &Option<String>) -> bool {
    if m.engine != engine { return false; }
    if let Some(v) = &m.model { if v != model { return false; } }
    if let Some(v) = &m.effort { if effort.as_ref() != Some(v) { return false; } }
    if let Some(v) = &m.account {
        if v != account.as_deref().unwrap_or(default_account()) { return false; }
    }
    true
}

pub fn target_matches(matcher: &Matcher, engine: Engine, model: &str, effort: &Option<String>,
                      account: &Option<String>) -> bool {
    matches_target(matcher, engine, model, effort, account)
}

pub fn target_allowed(all: bool, matchers: &[Matcher], engine: Engine, model: &str, effort: &Option<String>,
                      account: &Option<String>) -> bool {
    all || matchers.iter().any(|m| matches_target(m, engine, model, effort, account))
}
