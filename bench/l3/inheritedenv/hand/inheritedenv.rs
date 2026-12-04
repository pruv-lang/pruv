// LMAP-BS hand Rust: Lair e148099a src/host/inherited-env.ts, the pure pieces (SESSION_ONLY / LAIR_RUNNER key
// matchers, PROFILE_HOME_PART, XDG_KEYS, normalizeDir, isUnder, the session flags, the per-key drop verdict, the
// fake-home verdict, the account-dir / XDG drop verdict and the PATH entry keep filter), written first. Text is UTF-8
// scanned as bytes. The regexes are hand matchers (exact names and prefixes compared directly, STR-LIT-1 /
// LMAPBJ-A1). `process.platform === 'win32'` is a `win` param and `process.cwd()` a `cwd` param. The fns are in the
// same order as root.pruv.
#![allow(dead_code)]

const MAX_TEXT: i64 = 1073741824;

// `p` is a prefix of `k`
fn starts(k: &str, p: &str) -> bool {
    return p.len() <= k.len() && k.as_bytes()[..p.len()] == *p.as_bytes();
}

// SESSION_ONLY (l19): the 17 names, exact
pub fn session_only(key: &str) -> bool {
    return key == "CLAUDECODE" || key == "CLAUDE_CODE_ENTRYPOINT" || key == "CLAUDE_CODE_SESSION_ID"
        || key == "CLAUDE_CODE_SESSION_ATTENDED" || key == "CLAUDE_CODE_CHILD_SESSION"
        || key == "CLAUDE_CODE_MESSAGING_SOCKET" || key == "CLAUDE_CODE_MESSAGING_TOKEN"
        || key == "CLAUDE_CODE_EXECPATH" || key == "CLAUDE_CODE_SILENT_TURN_REMINDER_TEXT"
        || key == "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS" || key == "CLAUDE_CODE_SSE_PORT" || key == "CLAUDE_PID"
        || key == "CLAUDE_EFFORT" || key == "AI_AGENT" || key == "CODEX_THREAD_ID" || key == "CODEX_SANDBOX"
        || key == "CODEX_SANDBOX_NETWORK_DISABLED";
}

// LAIR_RUNNER (l21): 4 prefixes and 7 exact names
pub fn runner_key(key: &str) -> bool {
    return starts(key, "LAIR_DELEG_") || starts(key, "LAIR_DELEGATION_") || starts(key, "LAIR_DELEGATE_")
        || starts(key, "LAIR_RUNNER_") || key == "LAIR_SESSION_ID" || key == "LAIR_SESSION_GUEST"
        || key == "LAIR_SESSION_RUNNER" || key == "LAIR_PARENT_SESSION_ID" || key == "LAIR_PROGRESS_FILE"
        || key == "LAIR_SUBPROCESS" || key == "LAIR_PROFILE_HOST_HOME";
}

// `[\\/]`
fn any_sep(b: i64) -> bool {
    return b == 47 || b == 92;
}

// `w` at `at`, exact
fn same_at(t: &[u8], at: usize, w: &[u8]) -> bool {
    return at + w.len() <= t.len() && t[at..at + w.len()] == *w;
}

// `(engine-homes|participant-homes)([\\/]|$)` at `at`
fn part_at(t: &[u8], at: usize) -> bool {
    let mut end: usize = 0;
    if same_at(t, at, b"engine-homes") {
        end = at + 12;
    } else if same_at(t, at, b"participant-homes") {
        end = at + 17;
    } else {
        return false;
    }
    return end == t.len() || any_sep(t[end] as i64);
}

// PROFILE_HOME_PART (l24): `(^|[\\/])(engine-homes|participant-homes)([\\/]|$)`
pub fn profile_home_part(text: &str) -> bool {
    let t = text.as_bytes();
    let mut i: usize = 0;
    while i < t.len() {
        if (i == 0 || any_sep(t[i - 1] as i64)) && part_at(t, i) {
            return true;
        }
        i = i + 1;
    }
    return false;
}

// XDG_KEYS (l25)
fn xdg_key_at(i: i64) -> &'static str {
    if i == 0 {
        return "XDG_CONFIG_HOME";
    } else if i == 1 {
        return "XDG_DATA_HOME";
    } else if i == 2 {
        return "XDG_STATE_HOME";
    }
    return "XDG_CACHE_HOME";
}

pub fn xdg_keys() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(4);
    let mut i: i64 = 0;
    while i < 4 {
        out.push(xdg_key_at(i).to_string());
        i = i + 1;
    }
    return out;
}

// a separator of `path.resolve`: `/`, and `\` too on Windows
fn is_sep(b: i64, win: bool) -> bool {
    return b == 47 || (win && b == 92);
}

// `X:` + a separator (a Windows drive root)
fn drive_at(t: &[u8], win: bool) -> bool {
    return win && t.len() >= 3 && ((t[0] >= 65 && t[0] <= 90) || (t[0] >= 97 && t[0] <= 122)) && t[1] == 58
        && is_sep(t[2] as i64, true);
}

fn is_abs(t: &[u8], win: bool) -> bool {
    return (t.len() > 0 && is_sep(t[0] as i64, win)) || drive_at(t, win);
}

// out += t[a..b], ASCII A-Z lowered when `low` (KD-2)
fn push_low(mut out: String, t: &str, a: i64, b: i64, low: bool) -> String {
    if !(0 <= a && a <= b && b <= t.len() as i64 && t.is_char_boundary(a as usize) && t.is_char_boundary(b as usize)
        && out.len() as i64 + (b - a) <= MAX_TEXT)
    {
        return out;
    }
    if !low {
        return push_span(out, t, a, b);
    }
    let s = t.as_bytes();
    let mut last: i64 = a;
    let mut i: i64 = a;
    while i < b {
        let c = s[i as usize];
        if c >= 65 && c <= 90 {
            out = push_span(out, t, last, i);
            out.push((c + 32) as char);
            last = i + 1;
        }
        i = i + 1;
    }
    return push_span(out, t, last, b);
}

// one segment t[a..b] onto the stack `st` (pairs in joined coordinates: `t` starts at `base`); `.` is skipped, `..`
// drops the last span (never the root)
fn seg(mut st: Vec<i64>, t: &[u8], a: usize, b: usize, base: i64) -> Vec<i64> {
    if b - a == 1 && t[a] == 46 {
        return st;
    }
    if b - a == 2 && t[a] == 46 && t[a + 1] == 46 {
        if st.len() >= 2 {
            let n = st.len();
            st.truncate(n - 2);
        }
        return st;
    }
    if b > a {
        st.push(base + a as i64);
        st.push(base + b as i64);
    }
    return st;
}

// the segments of t[from..]
fn walk(mut st: Vec<i64>, t: &[u8], from: usize, base: i64, win: bool) -> Vec<i64> {
    let mut a: usize = from;
    let mut i: usize = from;
    while i < t.len() {
        if is_sep(t[i] as i64, win) {
            st = seg(st, t, a, i, base);
            a = i + 1;
        }
        i = i + 1;
    }
    return seg(st, t, a, t.len(), base);
}

// the byte at joined position `pos` (cwd then value), -1 outside
fn joined_at(cwd: &[u8], value: &[u8], pos: i64) -> i64 {
    let base = cwd.len() as i64;
    if pos >= base && pos - base < value.len() as i64 {
        return value[(pos - base) as usize] as i64;
    }
    if pos >= 0 && pos < base {
        return cwd[pos as usize] as i64;
    }
    return -1;
}

// `[\\/]+$`: trailing `/` `\` of the last spans (a posix segment may end in `\`); an emptied span goes with the
// separator before it
fn trim_tail(mut st: Vec<i64>, cwd: &[u8], value: &[u8]) -> Vec<i64> {
    while st.len() >= 2 {
        let a = st[st.len() - 2];
        let mut b = st[st.len() - 1];
        while b > a && any_sep(joined_at(cwd, value, b - 1)) {
            b = b - 1;
        }
        let n = st.len();
        st.truncate(n - 2);
        if b > a {
            st.push(a);
            st.push(b);
            return st;
        }
    }
    return st;
}

// normalizeDir (l31): `path.resolve(value)` (posix, or the port's Windows model, KD-3) then `[\\/]+$` stripped, then
// ASCII lower on Windows (KD-2). A relative value is joined onto `cwd` (the host's `process.cwd()`).
pub fn normalize_dir(value: &str, cwd: &str, win: bool) -> String {
    let v = value.as_bytes();
    let c = cwd.as_bytes();
    let base = c.len() as i64;
    let rel = !is_abs(v, win);
    // the root: a drive (`X:` + sep) or one separator; a rooted value on Windows takes the cwd's drive
    let mut drive: i64 = 0;
    let mut from: usize = 0;
    if rel {
        if drive_at(c, win) {
            drive = 1;
            from = 3;
        } else if c.len() > 0 && is_sep(c[0] as i64, win) {
            from = 1;
        }
    } else if drive_at(v, win) {
        drive = 2;
        from = 3;
    } else {
        from = 1;
        if drive_at(c, win) {
            drive = 1;
        }
    }
    let mut st: Vec<i64> = Vec::new();
    if rel {
        st = walk(st, c, from, 0, win);
        st = walk(st, v, 0, base, win);
    } else {
        st = walk(st, v, from, base, win);
    }
    st = trim_tail(st, c, v);
    let sep: char = if win { '\\' } else { '/' };
    let mut out = String::with_capacity(c.len() + v.len() + 3);
    if drive == 1 {
        out = push_low(out, cwd, 0, 2, true);
    } else if drive == 2 {
        out = push_low(out, value, 0, 2, true);
    }
    let mut k: usize = 0;
    while k + 1 < st.len() {
        if out.len() as i64 + 1 <= MAX_TEXT {
            out.push(sep);
        }
        let (a, b) = (st[k], st[k + 1]);
        if a >= base {
            out = push_low(out, value, a - base, b - base, win);
        } else {
            out = push_low(out, cwd, a, b, win);
        }
        k = k + 2;
    }
    return out;
}

// isUnder (l37)
pub fn is_under(child: &str, parent: &str, cwd: &str, win: bool) -> bool {
    if child.len() == 0 || parent.len() == 0 {
        return false;
    }
    let c = normalize_dir(child, cwd, win);
    let p = normalize_dir(parent, cwd, win);
    if p.len() == 0 {
        return false;
    }
    let (cb, pb) = (c.as_bytes(), p.as_bytes());
    let sep: u8 = if win { 92 } else { 47 };
    return cb.len() >= pb.len() && cb[..pb.len()] == *pb && (cb.len() == pb.len() || cb[pb.len()] == sep);
}

// claudeSession (l67): each `has_*` is "the variable is set and not empty"
pub fn claude_session(has_claudecode: bool, has_entrypoint: bool, has_session_id: bool) -> bool {
    return has_claudecode || has_entrypoint || has_session_id;
}

// codexSession (l68)
pub fn codex_session(has_thread_id: bool, has_sandbox: bool) -> bool {
    return has_thread_id || has_sandbox;
}

// lairRunner (l69)
pub fn lair_runner(has_session_runner: bool, has_lease_file: bool, has_runner_session_file: bool) -> bool {
    return has_session_runner || has_lease_file || has_runner_session_file;
}

// l79-80: the key is deleted
pub fn drop_key(key: &str, claude_session: bool, codex_session: bool, lair_runner: bool) -> bool {
    return (key == "CLAUDE_CONFIG_DIR" && (claude_session || lair_runner))
        || (key == "CODEX_HOME" && (codex_session || lair_runner)) || session_only(key) || runner_key(key);
}

// fakeProfile (l88): USERPROFILE, Windows only; `has` = the variable is set
pub fn fake_profile(win: bool, has: bool, text: &str) -> bool {
    return win && has && text.len() > 0 && profile_home_part(text);
}

// fakeHome (l89): HOME
pub fn fake_home(has: bool, text: &str) -> bool {
    return has && text.len() > 0 && profile_home_part(text);
}

// `value && dirs.some(dir => isUnder(value, dir))` (l123, l144)
pub fn under_any(value: &str, dirs: &[String], cwd: &str, win: bool) -> bool {
    if value.len() == 0 {
        return false;
    }
    let mut k: usize = 0;
    while k < dirs.len() {
        if dirs[k].len() as i64 <= MAX_TEXT && is_under(value, &dirs[k], cwd, win) {
            return true;
        }
        k = k + 1;
    }
    return false;
}

// `/(^|[\\/])arg0[\\/]codex-arg0[^\\/]*$/` on the entry with `[\\/]+$` stripped (l135)
fn codex_arg0(entry: &str) -> bool {
    let t = entry.as_bytes();
    let mut e: usize = t.len();
    while e > 0 && any_sep(t[e - 1] as i64) {
        e = e - 1;
    }
    let mut k: usize = e;
    while k > 0 && !any_sep(t[k - 1] as i64) {
        k = k - 1;
    }
    // t[k..e] is the last part, t[k - 1] its separator
    if k < 5 || !(e >= k + 10 && t[k..k + 10] == *b"codex-arg0") {
        return false;
    }
    let s = k - 1;
    return t[s - 4..s] == *b"arg0" && (s == 4 || any_sep(t[s - 5] as i64));
}

// the PATH filter (l132-136): empty kept, under a dropped dir dropped, a codex arg0 folder dropped
pub fn keep_path_entry(entry: &str, dirs: &[String], cwd: &str, win: bool) -> bool {
    if entry.len() == 0 {
        return true;
    }
    if under_any(entry, dirs, cwd, win) {
        return false;
    }
    return !codex_arg0(entry);
}

// `kept` (l132): the entries the filter keeps, in order
pub fn path_kept(entries: &[String], dirs: &[String], cwd: &str, win: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(entries.len());
    let mut k: usize = 0;
    while k < entries.len() {
        let e: &str = &entries[k];
        if e.len() as i64 <= MAX_TEXT && keep_path_entry(e, dirs, cwd, win) {
            out.push(e.to_string());
        }
        k = k + 1;
    }
    return out;
}

// push_span from bench/l3/grokhome/hand
fn push_span(mut out: String, t: &str, a: i64, b: i64) -> String {
    if 0 <= a && a <= b && b <= t.len() as i64 && t.is_char_boundary(a as usize) && t.is_char_boundary(b as usize)
        && out.len() as i64 + (b - a) <= MAX_TEXT
    {
        out.push_str(&t[a as usize..b as usize]);
    }
    return out;
}
