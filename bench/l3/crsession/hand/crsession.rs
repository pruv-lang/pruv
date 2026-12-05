// LMAP-FI hand Rust: the decision half of src/backend/app-action-create-session.ts at Lair efbc399e (the Pruv twin is
// root.pruv). The host reads `args` fields (presence / string kind + text), calls the host deps (enginesWithModel,
// parent, newChatEngine / newChatAccount, accountUse's find / info / authBlocked / login, limitBlocksPicked,
// createSessionIssue, cleanWebPolicy, assertFolderChoice, readTags, the step runner, redact), writes `args`, and picks
// the language texts and wire keys by the codes returned here. Strings are UTF-8 &str read as bytes.
#![allow(dead_code)]

// Engine codes the host passes (args.engine, the parent's engine, newChatEngine): absent, not a string, the empty
// string, 1..10 ENGINE_IDS, 11 any other string. `owners` (enginesWithModel) only holds 1..10.
pub const E_ABSENT: i64 = -1;
pub const E_NOT_STRING: i64 = -2;
pub const E_EMPTY: i64 = 0;
// pick_engine results besides an owners index (>= 0).
pub const KEEP: i64 = -1;
pub const MISMATCH: i64 = -2;
pub const UNKNOWN_MODEL: i64 = -3;
pub const USE_PARENT: i64 = -4;
pub const USE_FALLBACK: i64 = -5;
// AccountUse.
pub const USE_OK: i64 = 0;
pub const USE_LIMITED: i64 = 1;
pub const USE_LOGGED_OUT: i64 = 2;
pub const USE_UNUSABLE: i64 = 3;
// account_plan head and candidates.
pub const GO: i64 = 0;
pub const STOP: i64 = 1;
pub const CAND_PARENT: i64 = 1;
pub const CAND_FALLBACK: i64 = 2;
// Field kinds the host passes for title / tag / text.
pub const K_ABSENT: i64 = 0;
pub const K_NOT_STRING: i64 = 1;
pub const K_STRING: i64 = 2;
// precheck results.
pub const PRE_OK: i64 = 0;
pub const PRE_NEED_TAGS: i64 = 1;
pub const PRE_TITLE_BAD: i64 = 2;
pub const PRE_TEXT_BAD: i64 = 3;
pub const PRE_TAG_BAD: i64 = 4;
// pick_tag results besides a tag index (>= 0).
pub const TAG_UNREADABLE: i64 = -1;
pub const TAG_AMBIGUOUS: i64 = -2;
pub const TAG_MISSING: i64 = -3;
// Host check kinds (cleanWebPolicy / assertFolderChoice): passed, threw a wire error, threw anything else.
pub const CHECK_PASS: i64 = 0;
pub const CHECK_WIRE: i64 = 1;
// value_problem results.
pub const VALUE_NONE: i64 = 0;
pub const VALUE_WEB: i64 = 1;
pub const VALUE_FOLDER: i64 = 2;
pub const VALUE_RETHROW: i64 = 3;
// place_work results.
pub const PLACE_NONE: i64 = 0;
pub const PLACE_PENDING: i64 = 1;
pub const PLACE_FOLDER: i64 = 2;
// Follow-up steps in run order (EXTRA_KEYS), and the failure i18n codes.
pub const STEP_TITLE: i64 = 1;
pub const STEP_TAG: i64 = 2;
pub const STEP_TEXT: i64 = 3;
pub const FOLLOW_FAILED: i64 = 1;
pub const FOLLOW_UNKNOWN: i64 = 2;
// The longest text join_path / clip build (1 GiB); keys past it are left out.
const MAX_TEXT: usize = 1073741824;

// ---------------------------------------------------------------- copied from bench/l3/textguards/hand/textguards.rs
// (unchanged, lines 18-54, 386-445 and 447-450): JS white space on UTF-8 bytes, sessionTitleProblem, ASCII lower.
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

// ---------------------------------------------------------------- CREATE_SESSION (13), resolveThisParent (34)
// `name === CREATE_SESSION`.
pub fn is_create_session(name: &str) -> bool {
    name == "request.create-session"
}

// `args.parentSessionId === 'this'`: the host then writes the calling conversation's id.
pub fn this_parent(is_str: bool, value: &str) -> bool {
    is_str && value == "this"
}

// ---------------------------------------------------------------- fillCreateEngine (46)
// `engine`: args.engine code; `model`: args.model is a non-empty string; `owners`: enginesWithModel(model) (read only
// when needed); `parent`: the parent conversation's engine code (E_ABSENT when parentSessionId is not a string, the
// parent is unknown or has no engine); `fallback`: newChatEngine(). Result: an owners index to write, USE_PARENT /
// USE_FALLBACK (write that engine), KEEP (leave args.engine), or a refusal MISMATCH / UNKNOWN_MODEL.
pub fn pick_engine(engine: i64, model: bool, owners: &Vec<i64>, parent: i64, fallback: i64) -> i64 {
    if engine != E_ABSENT {
        if !model || engine == E_NOT_STRING || owners.is_empty() {
            return KEEP;
        }
        for &o in owners {
            if o == engine {
                return KEEP;
            }
        }
        return MISMATCH;
    }
    if !model {
        // `parentEngine ?? fallback`, then a truthy string
        let chosen = if parent != E_ABSENT { parent } else { fallback };
        if chosen == E_ABSENT || chosen == E_EMPTY || chosen == E_NOT_STRING {
            return KEEP;
        }
        return if parent != E_ABSENT { USE_PARENT } else { USE_FALLBACK };
    }
    for (k, &o) in owners.iter().enumerate() {
        if o == parent {
            return k as i64;
        }
    }
    for (k, &o) in owners.iter().enumerate() {
        if o == fallback {
            return k as i64;
        }
    }
    if !owners.is_empty() {
        return 0;
    }
    UNKNOWN_MODEL
}

// ---------------------------------------------------------------- fillCreateAccount (82)
// The candidates before the host's use() answers: `[STOP]` (account given, or the parent is the same engine with no
// account: leave args.account) or `[GO, candidates..]` (CAND_PARENT: the parent's account, CAND_FALLBACK: newChatAccount).
// `engine` is args.engine when a string, else 'codex' (host); an absent / non-string account or fallback is ''.
pub fn account_plan(account_given: bool, engine: &str, parent_has_engine: bool, parent_engine: &str, parent_account: &str,
                    fallback: &str) -> Vec<i64> {
    let mut out = Vec::with_capacity(3);
    let parent_same = parent_has_engine && parent_engine == engine;
    if account_given || (parent_same && parent_account.is_empty()) {
        out.push(STOP);
        return out;
    }
    out.push(GO);
    if parent_same {
        out.push(CAND_PARENT);
    }
    if !fallback.is_empty() {
        out.push(CAND_FALLBACK);
    }
    out
}

// `uses`: use(engine, candidate) per candidate in plan order; `login_use`: use(engine, undefined). The candidate index
// to write into args.account, or -1.
pub fn pick_account(uses: &Vec<i64>, login_use: i64) -> i64 {
    for (k, &u) in uses.iter().enumerate() {
        if u == USE_OK {
            return k as i64;
        }
    }
    if login_use == USE_UNUSABLE || login_use == USE_LOGGED_OUT {
        for (k, &u) in uses.iter().enumerate() {
            if u == USE_LIMITED {
                return k as i64;
            }
        }
        for (k, &u) in uses.iter().enumerate() {
            if u == USE_LOGGED_OUT {
                return k as i64;
            }
        }
    }
    -1
}

// ---------------------------------------------------------------- accountUse (117)
// Host answers: `has_account` (a non-empty account), `removed` (the engine login is removed), `found` / `found_engine`
// (the account record), `blocked` (authBlocked), `login_required` (info.state), `limited` (limitBlocksPicked).
pub fn account_use(has_account: bool, removed: bool, found: bool, found_engine: &str, engine: &str, blocked: bool,
                   login_required: bool, limited: bool) -> i64 {
    if !has_account {
        if removed {
            return USE_UNUSABLE;
        }
    } else if !found || found_engine != engine || blocked {
        return USE_UNUSABLE;
    }
    if login_required {
        return USE_LOGGED_OUT;
    }
    if limited {
        return USE_LIMITED;
    }
    USE_OK
}

// ---------------------------------------------------------------- createSessionLimitWarning (133)
// Whether use() gets args.account (a string other than 'default') or undefined.
pub fn warn_account(is_str: bool, account: &str) -> bool {
    is_str && account != "default"
}

pub fn limit_warning(use_code: i64) -> bool {
    use_code == USE_LIMITED
}

// ---------------------------------------------------------------- EXTRA_KEYS (15), hasCreateExtras (143), stripCreateExtras (148)
// A key stripCreateExtras drops (the host keeps the others in place).
pub fn is_extra_key(key: &str) -> bool {
    key == "title" || key == "tag" || key == "text"
}

pub fn has_extras(title: bool, tag: bool, text: bool) -> bool {
    title || tag || text
}

// ---------------------------------------------------------------- limits (createSessionParams 25, 18-19, 199-201)
// TEXT_MAX (backend/inputs/common.ts:39).
pub fn text_max() -> i64 {
    50000
}

pub fn tag_max() -> i64 {
    200
}

pub fn title_max() -> i64 {
    SESSION_TITLE_MAX as i64
}

pub fn card_title_max() -> i64 {
    120
}

pub fn card_text_max() -> i64 {
    300
}

// ---------------------------------------------------------------- createSessionPrecheck (165), same (156)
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

// The checks before readTags: title, text, tag in that order. PRE_NEED_TAGS: read the tag list, then pick_tag.
pub fn precheck(title_kind: i64, title: &str, text_kind: i64, text: &str, tag_kind: i64, tag: &str) -> i64 {
    if title_kind != K_ABSENT && (title_kind == K_NOT_STRING || session_title_problem(title)) {
        return PRE_TITLE_BAD;
    }
    if text_kind != K_ABSENT {
        let t = text.as_bytes();
        if text_kind == K_NOT_STRING || trim_lo(t) == t.len() || units(t) > text_max() as usize {
            return PRE_TEXT_BAD;
        }
    }
    if tag_kind == K_ABSENT {
        return PRE_OK;
    }
    let g = tag.as_bytes();
    if tag_kind == K_NOT_STRING || trim_lo(g) == g.len() || units(g) > tag_max() as usize {
        return PRE_TAG_BAD;
    }
    PRE_NEED_TAGS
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

// After readTags (only on PRE_NEED_TAGS, so `tag` is not blank): the tag by id, else the one tag whose name or
// displayName is the same ('' for an absent one). The index, or TAG_UNREADABLE / TAG_AMBIGUOUS / TAG_MISSING.
pub fn pick_tag(tag: &str, read_ok: bool, ids: &Vec<String>, names: &Vec<String>, shown: &Vec<String>) -> i64 {
    if !read_ok {
        return TAG_UNREADABLE;
    }
    for (k, id) in ids.iter().enumerate() {
        if id == tag {
            return k as i64;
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
        return first as i64;
    }
    if count > 1 {
        return TAG_AMBIGUOUS;
    }
    TAG_MISSING
}

// ---------------------------------------------------------------- clip (22), createSessionCardLines (197)
// `value.length > max ? value.slice(0, max(0, max - 1)) + '…' : value` in UTF-16 units; a cut inside a surrogate pair
// drops the pair (KD-2). The walk stops once the text is known to be longer than `max`.
pub fn clip(value: &str, max: i64) -> String {
    let s = value.as_bytes();
    let max = max.max(0) as usize;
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
pub fn card_line(value: &str, max: i64) -> String {
    let s = value.as_bytes();
    let lo = trim_lo(s);
    let hi = trim_hi(s, lo);
    if lo == hi || !value.is_char_boundary(lo) || !value.is_char_boundary(hi) {
        return String::new();
    }
    clip(&value[lo..hi], max)
}

// ---------------------------------------------------------------- createSessionShapeProblem (223), createSessionValueProblem (238)
// One key of join_path: '.' (not before the first) and the key, unless the text would pass MAX_TEXT.
fn add_key(out: String, first: bool, k: &str) -> String {
    if out.len() + k.len() + 1 > MAX_TEXT {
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
pub fn join_path(keys: &Vec<String>) -> String {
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

// The two checks the schema does not see, web first: VALUE_NONE, VALUE_WEB / VALUE_FOLDER (a wire error: the host
// builds the problem from it) or VALUE_RETHROW (another error is thrown on).
pub fn value_problem(web_given: bool, web_kind: i64, folder_kind: i64) -> i64 {
    if web_given && web_kind != CHECK_PASS {
        return if web_kind == CHECK_WIRE { VALUE_WEB } else { VALUE_RETHROW };
    }
    if folder_kind != CHECK_PASS {
        return if folder_kind == CHECK_WIRE { VALUE_FOLDER } else { VALUE_RETHROW };
    }
    VALUE_NONE
}

// ---------------------------------------------------------------- createSessionPlace (258)
// The work folder field from the created Session's truthy fields: PLACE_PENDING, PLACE_FOLDER (projectPath) or none.
pub fn place_work(created: bool, chat_folder: bool, made: bool, fallback: bool, isolation: bool, no_folder: bool,
                  project_path: bool) -> i64 {
    if !created {
        return PLACE_NONE;
    }
    if (chat_folder && !made && !fallback) || (isolation && !no_folder) {
        return PLACE_PENDING;
    }
    if project_path && !no_folder {
        return PLACE_FOLDER;
    }
    PLACE_NONE
}

// ---------------------------------------------------------------- createSessionFollow (277)
// The follow-up steps in run order: a string title, a tag id (the precheck's), a string text.
pub fn follow_steps(has_title: bool, has_tag: bool, has_text: bool) -> Vec<i64> {
    let mut out = Vec::with_capacity(3);
    if has_title {
        out.push(STEP_TITLE);
    }
    if has_tag {
        out.push(STEP_TAG);
    }
    if has_text {
        out.push(STEP_TEXT);
    }
    out
}

// The action a step runs (and the one the failure message says to redo).
pub fn step_action(step: i64) -> String {
    if step == STEP_TITLE {
        return String::from("request.rename-session");
    }
    if step == STEP_TAG {
        return String::from("request.set-session-tag");
    }
    String::from("request.send")
}

// The failure's wire key when the step runner gives none.
pub fn follow_failure(unknown: bool) -> i64 {
    if unknown { FOLLOW_UNKNOWN } else { FOLLOW_FAILED }
}
