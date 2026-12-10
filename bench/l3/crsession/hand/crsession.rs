// LMAP-FI / LMAP-ZF hand Rust: the decision half of src/backend/app-action-create-session.ts at Lair dc75b4738 (the
// Pruv twin is root.pruv). The host reads `args` fields (presence / string kind + text), calls the host deps
// (enginesWithModel, parent, newChatEngine / newChatAccount, accountUse's find / info / authBlocked / login,
// limitBlocksPicked, isLimitedNow, createSessionIssue, cleanWebPolicy, assertFolderChoice, readTags, the step runner,
// redact), writes `args`, and picks the language texts and wire keys by the values returned here. Strings are UTF-8
// &str read as bytes.
#![allow(dead_code)]

// ENGINE_IDS in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EngineId { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }

// An engine value the host reads (args.engine, the parent's engine, newChatEngine): `Other` is any other string.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EngineArg { Absent, NotString, Empty, Known(EngineId), Other }

// pick_engine: write owners[index], write the parent's / the fallback engine, leave args.engine, or refuse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EnginePick { Owner(usize), UseParent, UseFallback, Keep, Mismatch, UnknownModel }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountUse { Ok, Limited, LoggedOut, Unusable }

// Host answers for accountUse: `has_account` (a non-empty account), `removed` (the engine login is removed), `found` /
// `found_engine` (the account record), `blocked` (authBlocked), `login_required` (info.state), `limited`
// (limitBlocksPicked), `limited_now` (isLimitedNow).
#[derive(Clone, Debug)]
pub struct AccountFacts {
    pub has_account: bool,
    pub removed: bool,
    pub found: bool,
    pub found_engine: String,
    pub engine: String,
    pub blocked: bool,
    pub login_required: bool,
    pub limited: bool,
    pub limited_now: bool,
}

// The candidates the host asks use() about: the parent's account, then newChatAccount.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Candidates { pub parent: bool, pub fallback: bool }

// fillCreateAccount before use(): the account was given (accountAuto cleared), the same-engine parent has no account
// (accountAuto set, no account), or try the candidates (accountAuto set).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountPlan { Given, ParentLogin, Try(Candidates) }

// A title / text / tag field of `args`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArgKind { Absent, NotString, Str }

// NeedTags: read the tag list, then pick_tag.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Precheck { Ready, NeedTags, TitleBad, TextBad, TagBad }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TagPick { Found(usize), Unreadable, Ambiguous, Missing }

// A host check (cleanWebPolicy / assertFolderChoice): passed, threw a wire error, threw anything else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check { Pass, Wire, Other }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ValueProblem { Web, Folder, Rethrow }

// The created Session's truthy fields (createSessionPlace).
#[derive(Clone, Copy, Debug)]
pub struct PlaceFacts {
    pub created: bool,
    pub chat_folder: bool,
    pub made: bool,
    pub fallback: bool,
    pub isolation: bool,
    pub no_folder: bool,
    pub project_path: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Pending, Folder }

// Follow-up steps in run order (EXTRA_KEYS).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step { Title, Tag, Text }

// The failure's wire key when the step runner gives none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FollowFailure { Failed, Unknown }

// The longest text join_path / clip build (1 GiB); keys past it are left out.
const MAX_TEXT: usize = 1073741824;

// ---------------------------------------------------------------- copied from bench/l3/textguards/hand/textguards.rs
// (unchanged, XT 96cef898: lines 18-54, 405-422 and 424-459, plus lower): JS white space on UTF-8 bytes,
// sessionTitleProblem, ASCII lower.
// The same set on UTF-8 bytes: the byte length of the white space character that starts at `i`, or 0.
fn space_at(s: &[u8], i: usize) -> usize {
    let n = s.len();
    let c = s[i];
    if (9..=13).contains(&c) || c == 32 {
        return 1;
    }
    if c == 0xC2 && i + 1 < n && s[i + 1] == 0xA0 {
        return 2;
    }
    if i + 2 < n {
        let (d, e) = (s[i + 1], s[i + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && (e <= 0x8A || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

// The byte length of the white space character that ends at `e`, or 0.
fn space_before(s: &[u8], e: usize) -> usize {
    if e >= 1 && space_at(s, e - 1) == 1 {
        return 1;
    }
    if e >= 2 && space_at(s, e - 2) == 2 {
        return 2;
    }
    if e >= 3 && space_at(s, e - 3) == 3 {
        return 3;
    }
    0
}

// ---------------------------------------------------------------- sessionTitleProblem (backend/inputs/sessions.ts)
pub const SESSION_TITLE_MAX: usize = 80;

// CONTROL_CHARS (backend/inputs/common.ts): U+0000-001F, U+007F-009F, U+2028, U+2029.
fn has_control(s: &[u8]) -> bool {
    let n = s.len();
    let mut i = 0;
    while i < n {
        let c = s[i];
        if c < 32 || c == 127 {
            return true;
        }
        if c == 0xC2 && i + 1 < n && (0x80..=0x9F).contains(&s[i + 1]) {
            return true;
        }
        if c == 0xE2 && i + 2 < n && s[i + 1] == 0x80 && (s[i + 2] == 0xA8 || s[i + 2] == 0xA9) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn session_title_problem(title: &str) -> bool {
    let s = title.as_bytes();
    if has_control(s) {
        return true;
    }
    // trim()
    let mut lo = 0;
    while lo < s.len() {
        let w = space_at(s, lo);
        if w == 0 {
            break;
        }
        lo += w;
    }
    let mut hi = s.len();
    while hi > lo {
        let w = space_before(s, hi);
        if w == 0 || hi - w < lo {
            break;
        }
        hi -= w;
    }
    // .length in UTF-16 units: one per character, two for a 4-byte one
    let mut units = 0;
    let mut k = lo;
    while k < hi {
        if s[k] < 0x80 || s[k] >= 0xC0 {
            units += 1;
        }
        if s[k] >= 0xF0 {
            units += 1;
        }
        k += 1;
    }
    units < 1 || units > SESSION_TITLE_MAX
}

// ---------------------------------------------------------------- redactPasswordQuery (desktop/browser/net-redact.ts)
fn lower(c: u8) -> u8 {
    if (65..=90).contains(&c) { c + 32 } else { c }
}

// ---------------------------------------------------------------- CREATE_SESSION (13), resolveThisParent (35)
// `name === CREATE_SESSION`.
pub fn is_create_session(name: &str) -> bool {
    name == "request.create-session"
}

// `args.parentSessionId === 'this'`: the host then writes the calling conversation's id.
pub fn this_parent(is_str: bool, value: &str) -> bool {
    is_str && value == "this"
}

// ---------------------------------------------------------------- fillCreateEngine (46)
// The index of the first owner that is `engine` (only a known engine id can be one).
fn index_of(owners: &[EngineId], engine: EngineArg) -> Option<usize> {
    let EngineArg::Known(id) = engine else {
        return None;
    };
    for (k, &o) in owners.iter().enumerate() {
        if o == id {
            return Some(k);
        }
    }
    None
}

// `chosen` as a condition (`if (chosen)`): a non-empty string.
fn truthy_engine(engine: EngineArg) -> bool {
    matches!(engine, EngineArg::Known(_) | EngineArg::Other)
}

// `engine`: args.engine; `model`: args.model is a non-empty string; `owners`: enginesWithModel(model) (read only when
// needed); `parent`: the parent conversation's engine (Absent when parentSessionId is not a string, the parent is
// unknown or has no engine); `fallback`: newChatEngine().
pub fn pick_engine(engine: EngineArg, model: bool, owners: &[EngineId], parent: EngineArg, fallback: EngineArg) -> EnginePick {
    if engine != EngineArg::Absent {
        if !model || engine == EngineArg::NotString || owners.is_empty() {
            return EnginePick::Keep;
        }
        if index_of(owners, engine).is_some() {
            return EnginePick::Keep;
        }
        return EnginePick::Mismatch;
    }
    if !model {
        // `parentEngine ?? fallback`, then a truthy string
        if parent != EngineArg::Absent {
            return if truthy_engine(parent) { EnginePick::UseParent } else { EnginePick::Keep };
        }
        return if truthy_engine(fallback) { EnginePick::UseFallback } else { EnginePick::Keep };
    }
    if let Some(p) = index_of(owners, parent) {
        return EnginePick::Owner(p);
    }
    if let Some(f) = index_of(owners, fallback) {
        return EnginePick::Owner(f);
    }
    if !owners.is_empty() {
        return EnginePick::Owner(0);
    }
    EnginePick::UnknownModel
}

// ---------------------------------------------------------------- fillCreateAccount (83)
// `engine` is args.engine when a string, else 'codex' (host); an absent / non-string account or fallback is ''.
pub fn account_plan(account_given: bool, engine: &str, parent_has_engine: bool, parent_engine: &str, parent_account: &str,
                    fallback: &str) -> AccountPlan {
    if account_given {
        return AccountPlan::Given;
    }
    let parent_same = parent_has_engine && parent_engine == engine;
    if parent_same && parent_account.is_empty() {
        return AccountPlan::ParentLogin;
    }
    AccountPlan::Try(Candidates { parent: parent_same, fallback: !fallback.is_empty() })
}

fn usable(u: AccountUse) -> bool {
    matches!(u, AccountUse::Ok | AccountUse::Limited)
}

// `uses`: use(engine, candidate) per candidate in plan order; `login_use`: use(engine, undefined). The candidate index
// to write into args.account.
pub fn pick_account(uses: &[AccountUse], login_use: AccountUse) -> Option<usize> {
    for (k, &u) in uses.iter().enumerate() {
        if usable(u) {
            return Some(k);
        }
    }
    if login_use == AccountUse::Unusable || login_use == AccountUse::LoggedOut {
        for (k, &u) in uses.iter().enumerate() {
            if u == AccountUse::LoggedOut {
                return Some(k);
            }
        }
    }
    None
}

// ---------------------------------------------------------------- accountUse (121)
pub fn account_use(f: &AccountFacts) -> AccountUse {
    if !f.has_account {
        if f.removed {
            return AccountUse::Unusable;
        }
    } else if !f.found || f.found_engine != f.engine || f.blocked {
        return AccountUse::Unusable;
    }
    if f.login_required {
        return AccountUse::LoggedOut;
    }
    if f.limited && f.limited_now {
        return AccountUse::Limited;
    }
    AccountUse::Ok
}

// ---------------------------------------------------------------- createSessionLimitWarning (137)
// Whether use() gets args.account (a string other than 'default') or undefined.
pub fn warn_account(is_str: bool, account: &str) -> bool {
    is_str && account != "default"
}

pub fn limit_warning(account_use: AccountUse) -> bool {
    account_use == AccountUse::Limited
}

// ---------------------------------------------------------------- EXTRA_KEYS (15), hasCreateExtras (147), stripCreateExtras (152)
// A key stripCreateExtras drops (the host keeps the others in place).
pub fn is_extra_key(key: &str) -> bool {
    key == "title" || key == "tag" || key == "text"
}

pub fn has_extras(title: bool, tag: bool, text: bool) -> bool {
    title || tag || text
}

// ---------------------------------------------------------------- limits (createSessionParams 26, 18-19, 203-205)
// TEXT_MAX (backend/inputs/common.ts:39).
pub fn text_max() -> usize {
    50000
}

pub fn tag_max() -> usize {
    200
}

pub fn title_max() -> usize {
    SESSION_TITLE_MAX
}

pub fn card_title_max() -> usize {
    120
}

pub fn card_text_max() -> usize {
    300
}

// ---------------------------------------------------------------- createSessionPrecheck (169), same (160)
// `trim()` start / end: byte offsets of the first / past the last character that is not JS white space.
fn trim_lo(s: &[u8]) -> usize {
    let mut lo = 0;
    while lo < s.len() {
        let w = space_at(s, lo);
        if w == 0 {
            break;
        }
        lo += w;
    }
    lo
}

fn trim_hi(s: &[u8], lo: usize) -> usize {
    let mut hi = s.len();
    while hi > lo {
        let w = space_before(s, hi);
        if w == 0 || hi - w < lo {
            break;
        }
        hi -= w;
    }
    hi
}

// `.length` in UTF-16 units: one per character, two for a 4-byte one.
fn units(s: &[u8]) -> usize {
    let mut n = 0;
    for &c in s {
        if c < 0x80 || c >= 0xC0 {
            n += 1;
        }
        if c >= 0xF0 {
            n += 1;
        }
    }
    n
}

// The checks before readTags: title, text, tag in that order.
pub fn precheck(title_kind: ArgKind, title: &str, text_kind: ArgKind, text: &str, tag_kind: ArgKind, tag: &str) -> Precheck {
    if title_kind != ArgKind::Absent && (title_kind == ArgKind::NotString || session_title_problem(title)) {
        return Precheck::TitleBad;
    }
    if text_kind != ArgKind::Absent {
        let t = text.as_bytes();
        if text_kind == ArgKind::NotString || trim_lo(t) == t.len() || units(t) > text_max() {
            return Precheck::TextBad;
        }
    }
    if tag_kind == ArgKind::Absent {
        return Precheck::Ready;
    }
    let g = tag.as_bytes();
    if tag_kind == ArgKind::NotString || trim_lo(g) == g.len() || units(g) > tag_max() {
        return Precheck::TagBad;
    }
    Precheck::NeedTags
}

// `a.trim().toLowerCase() === b.trim().toLowerCase()` with ASCII case only (KD-1).
fn same(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let xl = trim_lo(x);
    let xh = trim_hi(x, xl);
    let yl = trim_lo(y);
    let yh = trim_hi(y, yl);
    if xh - xl != yh - yl {
        return false;
    }
    let mut k = 0;
    while k < xh - xl {
        if lower(x[xl + k]) != lower(y[yl + k]) {
            return false;
        }
        k += 1;
    }
    true
}

// After readTags (only on NeedTags, so `tag` is not blank): the tag by id, else the one tag whose name or
// displayName is the same ('' for an absent one).
pub fn pick_tag(tag: &str, read_ok: bool, ids: &[String], names: &[String], shown: &[String]) -> TagPick {
    if !read_ok {
        return TagPick::Unreadable;
    }
    for (k, id) in ids.iter().enumerate() {
        if id == tag {
            return TagPick::Found(k);
        }
    }
    let mut first = 0;
    let mut count = 0;
    for k in 0..ids.len() {
        if same(&names[k], tag) || same(&shown[k], tag) {
            if count == 0 {
                first = k;
            }
            count += 1;
            if count == 2 {
                break;
            }
        }
    }
    if count == 1 {
        return TagPick::Found(first);
    }
    if count > 1 {
        return TagPick::Ambiguous;
    }
    TagPick::Missing
}

// ---------------------------------------------------------------- clip (23), createSessionCardLines (201)
// `value.length > max ? value.slice(0, max(0, max - 1)) + '…' : value` in UTF-16 units; a cut inside a surrogate pair
// drops the pair (KD-2). The walk stops once the text is known to be longer than `max`.
pub fn clip(value: &str, max: usize) -> String {
    let s = value.as_bytes();
    let keep = if max >= 1 { max - 1 } else { 0 };
    let mut n = 0;
    let mut cut = 0;
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c < 0x80 || c >= 0xC0 {
            if n <= keep {
                cut = i;
            }
            n += if c >= 0xF0 { 2 } else { 1 };
            if n > max {
                break;
            }
        }
        i += 1;
    }
    if n <= max {
        return value.to_string();
    }
    let mut out = String::with_capacity(cut + 3);
    if value.is_char_boundary(cut) {
        out.push_str(&value[..cut]);
    }
    out.push('…');
    out
}

// `str(value, max)`: the trimmed text clipped to `max`, or '' (undefined) when it is blank.
pub fn card_line(value: &str, max: usize) -> String {
    let s = value.as_bytes();
    let lo = trim_lo(s);
    let hi = trim_hi(s, lo);
    if lo == hi || !value.is_char_boundary(lo) || !value.is_char_boundary(hi) {
        return String::new();
    }
    clip(&value[lo..hi], max)
}

// ---------------------------------------------------------------- createSessionShapeProblem (227), createSessionValueProblem (242)
// One key of join_path: '.' (not before the first) and the key, unless the text would pass MAX_TEXT.
fn add_key(out: String, first: bool, k: &str) -> String {
    if k.len() >= MAX_TEXT - out.len() {
        return out;
    }
    let mut s = out;
    if !first {
        s.push('.');
    }
    s.push_str(k);
    s
}

// `issue.path.map(item => String(item.key)).join('.')`; a key that would take the text past MAX_TEXT is left out.
pub fn join_path(keys: &[String]) -> String {
    let mut out = String::new();
    for (q, k) in keys.iter().enumerate() {
        out = add_key(out, q == 0, k);
    }
    out
}

// The ai_targets hint after the message (`path === 'model'`).
pub fn model_hint(path: &str) -> bool {
    path == "model"
}

// The two checks the schema does not see, web first (`web`: None when args.web is not given). A wire error: the host
// builds the problem from it; another error is thrown on.
pub fn value_problem(web: Option<Check>, folder: Check) -> Option<ValueProblem> {
    if let Some(w) = web {
        if w == Check::Wire {
            return Some(ValueProblem::Web);
        }
        if w == Check::Other {
            return Some(ValueProblem::Rethrow);
        }
    }
    if folder == Check::Wire {
        return Some(ValueProblem::Folder);
    }
    if folder == Check::Other {
        return Some(ValueProblem::Rethrow);
    }
    None
}

// ---------------------------------------------------------------- createSessionPlace (262)
// The work folder field: workFolderPending, workFolder (projectPath) or none.
pub fn place_work(f: &PlaceFacts) -> Option<Place> {
    if !f.created {
        return None;
    }
    if (f.chat_folder && !f.made && !f.fallback) || (f.isolation && !f.no_folder) {
        return Some(Place::Pending);
    }
    if f.project_path && !f.no_folder {
        return Some(Place::Folder);
    }
    None
}

// ---------------------------------------------------------------- createSessionFollow (281)
// The follow-up steps in run order: a string title, a tag id (the precheck's), a string text.
pub fn follow_steps(has_title: bool, has_tag: bool, has_text: bool) -> Vec<Step> {
    let mut out = Vec::with_capacity(3);
    if has_title {
        out.push(Step::Title);
    }
    if has_tag {
        out.push(Step::Tag);
    }
    if has_text {
        out.push(Step::Text);
    }
    out
}

// The action a step runs (and the one the failure message says to redo).
pub fn step_action(step: Step) -> String {
    match step {
        Step::Title => String::from("request.rename-session"),
        Step::Tag => String::from("request.set-session-tag"),
        Step::Text => String::from("request.send"),
    }
}

pub fn follow_failure(unknown: bool) -> FollowFailure {
    if unknown { FollowFailure::Unknown } else { FollowFailure::Failed }
}
