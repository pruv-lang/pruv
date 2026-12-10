// Hand Rust for LMAP-XR: the pure half of Lair dc75b4738 src/backend/migrate/work-checkup-extras.ts (tomlScan 51-84,
// closeHookGroup 90-93, feedInlineHooks 96-107, codexExtFacts 110-167, packNames 283-287, packHooks 304-307,
// verdictOf 311-317). The host reads the files and builds the objects. Text walks bytes as `u8` with `usize` positions
// (LMAPHE-S1). The scan keeps one reusable `bare` String (strings and comments dropped, `""` placeholders).

// the multi-line string open at a line edge: none, `'''` or `"""`
#[derive(Clone, Copy, PartialEq)]
pub enum Multi { Closed, Single, Double }

// the table the current line belongs to
#[derive(Clone, Copy, PartialEq)]
pub enum Table { Root, SkillsConfig, HookNested, HookHandler, Features, Skills, Agents, Other }

#[derive(Clone, Copy, PartialEq)]
pub enum ExtState { Reads, Off, Unknown, Unread }

#[derive(Clone, Copy, PartialEq)]
pub enum Verdict { Used, Only, Off, Unknown, Unread }

pub struct Feed { pub depth: i64, pub brace: i64, pub count: usize }

pub struct Hooks { pub count: usize, pub events: Vec<String> }

pub struct ExtFacts { pub skills_config: bool, pub agents_off: bool, pub hooks_off: bool, pub hooks: Hooks }

pub struct Pack { pub count: usize, pub more: bool, pub names: Vec<String> }

const COUNT_LIMIT: usize = 200;
const NAMES_LIMIT: usize = 8;

fn is_ws(c: u8) -> bool { c == 32 || (9 <= c && c <= 13) }

fn ws_skip(s: &str, from: usize) -> usize {
    let b = s.as_bytes();
    let mut at = from;
    while at < b.len() && is_ws(b[at]) {
        at += 1;
    }
    at
}

// literal at `at`: the position after it, or len + 1
fn word(s: &str, at: usize, lit: &str) -> usize {
    let b = s.as_bytes();
    let w = lit.as_bytes();
    if at > b.len() || b.len() - at < w.len() { return b.len() + 1; }
    let mut k = 0;
    while k < w.len() {
        if b[at + k] != w[k] { return b.len() + 1; }
        k += 1;
    }
    at + w.len()
}

// `\s*]]` at `at`: the position after it, or len + 1
fn close_pair(s: &str, at: usize) -> usize {
    let b = s.as_bytes();
    let p = ws_skip(s, at);
    if p + 1 < b.len() && b[p] == b']' && b[p + 1] == b']' { p + 2 } else { b.len() + 1 }
}

// no `\n`, `\r`, U+2028 or U+2029 in [from, to): the text a JS `.*` can match
fn dot_text(s: &str, from: usize, to: usize) -> bool {
    let b = s.as_bytes();
    let mut at = from;
    while at < to {
        let c = b[at];
        if c == 10 || c == 13 { return false; }
        if c == 226 && at + 2 < to && b[at + 1] == 128 && (b[at + 2] == 168 || b[at + 2] == 169) { return false; }
        at += 1;
    }
    true
}

// `key\s*=` at `at`: the position after the `=`, or len + 1
fn key_eq(s: &str, at: usize, key: &str) -> usize {
    let b = s.as_bytes();
    let p = word(s, at, key);
    if p > b.len() { return b.len() + 1; }
    let q = ws_skip(s, p);
    if q < b.len() && b[q] == b'=' { q + 1 } else { b.len() + 1 }
}

// `key\s*=\s*false\s*$` at `at`
fn key_false(s: &str, at: usize, key: &str) -> bool {
    let b = s.as_bytes();
    let p = key_eq(s, at, key);
    if p > b.len() { return false; }
    let q = word(s, ws_skip(s, p), "false");
    q <= b.len() && ws_skip(s, q) == b.len()
}

// the head text [a, e) is exactly `lit`
fn same(s: &str, a: usize, e: usize, lit: &str) -> bool {
    word(s, a, lit) == e
}

// the table of the head text [a, e) (already trimmed)
fn head_code(s: &str, a: usize, e: usize) -> Table {
    let b = s.as_bytes();
    if e == a { return Table::Root; }
    let n = e - a;
    if same(s, a, e, "features") { return Table::Features; }
    if same(s, a, e, "skills") { return Table::Skills; }
    if n >= 6 && word(s, a, "agents") <= b.len() {
        if n == 6 { return Table::Agents; }
        if n >= 8 && b[a + 6] == b'.' && dot_text(s, a + 7, e) { return Table::Agents; }
    }
    Table::Other
}

// the head `[ name ]` filling the line: its table, `Other` when the line is not a plain head
fn head_table(s: &str, at: usize) -> Table {
    let b = s.as_bytes();
    let q = at + 1;
    let mut k = q;
    while k < b.len() && b[k] != b'[' && b[k] != b']' {
        k += 1;
    }
    if k >= b.len() || b[k] == b'[' { return Table::Other; }
    if ws_skip(s, k + 1) != b.len() { return Table::Other; }
    let a = ws_skip(s, q);
    let mut e = k;
    while e > a && is_ws(b[e - 1]) {
        e -= 1;
    }
    head_code(s, a, e)
}

// the letters of an event name starting at `at`: the end position (== at when none)
fn letters(s: &str, at: usize) -> usize {
    let b = s.as_bytes();
    let mut e = at;
    while e < b.len() && ((65 <= b[e] && b[e] <= 90) || (97 <= b[e] && b[e] <= 122)) {
        e += 1;
    }
    e
}

// tomlScan: one line [ls, le) of the text into `bare` (cleared first); the multi-line state out
fn scan_line(text: &str, ls: usize, le: usize, open: Multi, bare: &mut String) -> Multi {
    let t = text.as_bytes();
    bare.clear();
    let mut mode = open;
    let mut run = ls;
    let mut i = ls;
    while i < le {
        let c = t[i];
        if mode == Multi::Single {
            if i + 3 <= le && c == b'\'' && t[i + 1] == b'\'' && t[i + 2] == b'\'' { mode = Multi::Closed; i += 3; run = i; } else { i += 1; }
        } else if mode == Multi::Double {
            if c == b'\\' { i += 2; }
            else if i + 3 <= le && c == b'"' && t[i + 1] == b'"' && t[i + 2] == b'"' { mode = Multi::Closed; i += 3; run = i; }
            else { i += 1; }
        } else if c == b'#' {
            bare.push_str(&text[run..i]);
            return mode;
        } else if i + 3 <= le && c == b'\'' && t[i + 1] == b'\'' && t[i + 2] == b'\'' {
            bare.push_str(&text[run..i]);
            bare.push_str("\"\"");
            mode = Multi::Single;
            i += 3;
        } else if i + 3 <= le && c == b'"' && t[i + 1] == b'"' && t[i + 2] == b'"' {
            bare.push_str(&text[run..i]);
            bare.push_str("\"\"");
            mode = Multi::Double;
            i += 3;
        } else if c == b'"' {
            bare.push_str(&text[run..i]);
            bare.push_str("\"\"");
            let mut k = i + 1;
            while k < le && t[k] != b'"' {
                k += if t[k] == b'\\' { 2 } else { 1 };
            }
            i = k + 1;
            run = i;
        } else if c == b'\'' {
            bare.push_str(&text[run..i]);
            bare.push_str("\"\"");
            let mut end = i + 1;
            while end < le && t[end] != b'\'' {
                end += 1;
            }
            i = if end < le { end + 1 } else { le };
            run = i;
        } else {
            i += 1;
        }
    }
    if mode == Multi::Closed && run < le {
        bare.push_str(&text[run..le]);
    }
    mode
}

// closeHookGroup: what closing the open group adds to the total (handler tables plus inline elements, an empty group 1)
fn close_group(group: bool, nested: usize, inline_count: usize) -> usize {
    if !group { return 0; }
    if nested + inline_count != 0 { nested + inline_count } else { 1 }
}

// feedInlineHooks: the bracket and brace depth after the text [from, len) of `bare`, and the element count.
// The depths go negative on a stray `]` / `}`, as in Lair.
fn feed_inline(s: &str, from: usize, depth: i64, brace: i64, count: usize) -> Feed {
    let b = s.as_bytes();
    let mut depth = depth;
    let mut brace = brace;
    let mut count = count;
    let mut k = from;
    while k < b.len() {
        let c = b[k];
        if c == b'[' { depth += 1; }
        else if c == b']' { depth -= 1; }
        else if c == b'{' { if brace == 0 { count += 1; } brace += 1; }
        else if c == b'}' { brace -= 1; }
        k += 1;
    }
    Feed { depth, brace, count }
}

// the event name [from, to) of `s` joins the byte-sorted set `names`, once
fn add_event(s: &str, from: usize, to: usize, names: &mut Vec<String>) {
    let ev = &s[from..to];
    let mut lo = 0;
    let mut hi = names.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        let c = ev.cmp(names[mid].as_str());
        if c == std::cmp::Ordering::Equal { return; }
        if c == std::cmp::Ordering::Less { hi = mid; } else { lo = mid + 1; }
    }
    names.insert(lo, ev.to_string());
}

// codexExtFacts: the three facts and the hook count; with `collect` the event names land sorted by bytes in `names`
fn facts(text: &str, collect: bool, names: &mut Vec<String>) -> ExtFacts {
    let t = text.as_bytes();
    let n = t.len();
    let mut skills_config = false;
    let mut agents_off = false;
    let mut hooks_off = false;
    let mut total: usize = 0;
    let mut group = false;
    let mut nested: usize = 0;
    let mut inline_count: usize = 0;
    let mut inline_on = false;
    let mut depth: i64 = 0;
    let mut brace: i64 = 0;
    let mut table = Table::Root;
    let mut multi = Multi::Closed;
    let mut bare = String::new();
    let mut ls = 0;
    while ls < n {
        let mut stop = ls;
        while stop < n && t[stop] != b'\n' {
            stop += 1;
        }
        let mut le = stop;
        if stop < n && le > ls && t[le - 1] == b'\r' { le -= 1; }
        let opened = multi;
        multi = scan_line(text, ls, le, multi, &mut bare);
        ls = stop + 1;
        let m = bare.len();
        if inline_on {
            let f = feed_inline(&bare, 0, depth, brace, inline_count);
            depth = f.depth;
            brace = f.brace;
            inline_count = f.count;
            if depth <= 0 { inline_on = false; }
            continue;
        }
        if opened != Multi::Closed { continue; }
        let b = bare.as_bytes();
        let p = ws_skip(&bare, 0);
        if p < m && b[p] == b'[' {
            if p + 1 < m && b[p + 1] == b'[' {
                let r = word(&bare, ws_skip(&bare, p + 2), "skills.config");
                if r <= m && close_pair(&bare, r) <= m {
                    total += close_group(group, nested, inline_count);
                    group = false;
                    nested = 0;
                    inline_count = 0;
                    skills_config = true;
                    table = Table::SkillsConfig;
                    continue;
                }
                let r = word(&bare, ws_skip(&bare, p + 2), "hooks.");
                if r <= m {
                    let e = letters(&bare, r);
                    if e > r {
                        let w = word(&bare, e, ".hooks");
                        let nest = w <= m && close_pair(&bare, w) <= m;
                        if nest || close_pair(&bare, e) <= m {
                            if collect { add_event(&bare, r, e, names); }
                            if nest {
                                if !group { group = true; nested = 0; inline_count = 0; }
                                nested += 1;
                                table = Table::HookNested;
                            } else {
                                total += close_group(group, nested, inline_count);
                                group = true;
                                nested = 0;
                                inline_count = 0;
                                table = Table::HookHandler;
                            }
                            continue;
                        }
                    }
                }
            }
            total += close_group(group, nested, inline_count);
            group = false;
            nested = 0;
            inline_count = 0;
            table = head_table(&bare, p);
            continue;
        }
        if table == Table::HookHandler {
            let r = key_eq(&bare, p, "hooks");
            if r <= m && dot_text(&bare, r, m) {
                inline_on = true;
                let f = feed_inline(&bare, r, 0, 0, inline_count);
                depth = f.depth;
                brace = f.brace;
                inline_count = f.count;
                if depth <= 0 { inline_on = false; }
            }
        }
        if table == Table::Features && key_false(&bare, p, "hooks") { hooks_off = true; }
        if table == Table::Root {
            if key_false(&bare, p, "features.hooks") { hooks_off = true; }
            if key_eq(&bare, p, "skills.config") <= m { skills_config = true; }
            if key_false(&bare, p, "agents.enabled") { agents_off = true; }
        }
        if table == Table::Skills && key_eq(&bare, p, "config") <= m { skills_config = true; }
        if table == Table::Agents && key_false(&bare, p, "enabled") { agents_off = true; }
    }
    total += close_group(group, nested, inline_count);
    ExtFacts { skills_config, agents_off, hooks_off, hooks: Hooks { count: total, events: Vec::new() } }
}

// an owned copy of a borrowed text
fn own(s: &str) -> String {
    s.to_string()
}

pub fn codex_ext_facts(text: &str) -> ExtFacts {
    let mut names: Vec<String> = Vec::new();
    let f = facts(text, true, &mut names);
    ExtFacts { skills_config: f.skills_config, agents_off: f.agents_off, hooks_off: f.hooks_off,
               hooks: Hooks { count: f.hooks.count, events: names } }
}

// the hook count alone: no event name is collected
pub fn codex_ext_count(text: &str) -> usize {
    let mut names: Vec<String> = Vec::new();
    let f = facts(text, false, &mut names);
    f.hooks.count
}

// the first eight of `found` in byte order (KD-3); `dedup` drops repeats (packHooks)
fn first_eight(found: &[String], dedup: bool) -> Vec<String> {
    let mut win: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < found.len() {
        let mut at = win.len();
        let mut dup = false;
        while at > 0 && !dup {
            let c = found[win[at - 1]].as_str().cmp(found[i].as_str());
            if c == std::cmp::Ordering::Greater { at -= 1; }
            else {
                if dedup && c == std::cmp::Ordering::Equal { dup = true; }
                break;
            }
        }
        if !dup && at < NAMES_LIMIT {
            if win.len() == NAMES_LIMIT { win.truncate(NAMES_LIMIT - 1); }
            win.insert(at, i);
        }
        i += 1;
    }
    let mut out: Vec<String> = Vec::with_capacity(win.len());
    let mut k = 0;
    while k < win.len() {
        out.push(own(&found[win[k]]));
        k += 1;
    }
    out
}

// packNames: `None` for no names
pub fn pack_names(found: &[String]) -> Option<Pack> {
    if found.is_empty() { return None; }
    let n = found.len();
    let count = if n > COUNT_LIMIT { COUNT_LIMIT } else { n };
    Some(Pack { count, more: n > COUNT_LIMIT, names: first_eight(found, false) })
}

// packHooks: `None` for a count of zero or less (the count is a JS number in Lair)
pub fn pack_hooks(count: i64, events: &[String]) -> Option<Pack> {
    if count <= 0 { return None; }
    let shown = if count > COUNT_LIMIT as i64 { COUNT_LIMIT } else { count as usize };
    Some(Pack { count: shown, more: count > COUNT_LIMIT as i64, names: first_eight(events, true) })
}

// verdictOf over the states of the engines
pub fn verdict_of(states: &[ExtState]) -> Verdict {
    let mut reads: usize = 0;
    let mut off = false;
    let mut unknown = false;
    let mut i = 0;
    while i < states.len() {
        match states[i] {
            ExtState::Reads => { reads += 1; }
            ExtState::Off => { off = true; }
            ExtState::Unknown => { unknown = true; }
            ExtState::Unread => {}
        }
        i += 1;
    }
    if reads > 0 {
        return if reads == states.len() { Verdict::Used } else { Verdict::Only };
    }
    if off { return Verdict::Off; }
    if unknown { return Verdict::Unknown; }
    Verdict::Unread
}
