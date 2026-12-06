// Hand Rust for LMAP-PQ: the pure half of Lair 330f069f src/backend/migrate/work-checkup-extras.ts (tomlScan 51-84,
// closeHookGroup 90-93, feedInlineHooks 96-107, codexExtFacts 110-167, packNames 283-287, packHooks 304-307, verdictOf 311-317).
// The host reads the files and builds the facts objects. Text walks bytes as `u8` with `usize` positions (LMAPHE-S1, never
// widened). The scan keeps one reusable `bare` String (strings and comments dropped, `""` placeholders) and carries the
// multi-line string state as a code (0 none, 1 `'''`, 2 `"""`). Table codes: 0 top level, 1 skills.config, 2 hooks handler,
// 3 hooks group, 4 features, 5 skills, 6 agents(.x), 7 other. Facts code = flags + 8 * hooks count; flags: 1 skillsConfig,
// 2 agentsOff, 4 hooksOff.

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

// the table code of the head text [a, e) (already trimmed)
fn same(s: &str, a: usize, e: usize, lit: &str) -> bool {
    word(s, a, lit) == e
}

fn head_code(s: &str, a: usize, e: usize) -> i64 {
    let b = s.as_bytes();
    if e == a { return 0; }
    let n = e - a;
    if same(s, a, e, "features") { return 4; }
    if same(s, a, e, "skills") { return 5; }
    if n >= 6 && word(s, a, "agents") <= b.len() {
        if n == 6 { return 6; }
        if n >= 8 && b[a + 6] == b'.' && dot_text(s, a + 7, e) { return 6; }
    }
    7
}

// the head `[ name ]` filling the line: its table code, 7 when the line is not a plain head
fn head_table(s: &str, at: usize) -> i64 {
    let b = s.as_bytes();
    let q = at + 1;
    let mut k = q;
    while k < b.len() && b[k] != b'[' && b[k] != b']' {
        k += 1;
    }
    if k >= b.len() || b[k] == b'[' { return 7; }
    if ws_skip(s, k + 1) != b.len() { return 7; }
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
fn scan_line(text: &str, ls: usize, le: usize, open: i64, bare: &mut String) -> i64 {
    let t = text.as_bytes();
    bare.truncate(0);
    let mut mode = open;
    let mut run = ls;
    let mut i = ls;
    while i < le {
        let c = t[i];
        if mode == 1 {
            if i + 3 <= le && c == b'\'' && t[i + 1] == b'\'' && t[i + 2] == b'\'' { mode = 0; i += 3; run = i; } else { i += 1; }
        } else if mode == 2 {
            if c == b'\\' { i += 2; }
            else if i + 3 <= le && c == b'"' && t[i + 1] == b'"' && t[i + 2] == b'"' { mode = 0; i += 3; run = i; }
            else { i += 1; }
        } else if c == b'#' {
            bare.push_str(&text[run..i]);
            return mode;
        } else if i + 3 <= le && c == b'\'' && t[i + 1] == b'\'' && t[i + 2] == b'\'' {
            bare.push_str(&text[run..i]);
            bare.push_str("\"\"");
            mode = 1;
            i += 3;
        } else if i + 3 <= le && c == b'"' && t[i + 1] == b'"' && t[i + 2] == b'"' {
            bare.push_str(&text[run..i]);
            bare.push_str("\"\"");
            mode = 2;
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
    if mode == 0 && run < le {
        bare.push_str(&text[run..le]);
    }
    mode
}

// closeHookGroup: what closing the open group adds to the total (the handler tables plus inline elements, 0 groups add 1)
fn close_group(group: bool, nested: i64, inline_count: i64) -> i64 {
    if !group { return 0; }
    if nested + inline_count != 0 { nested + inline_count } else { 1 }
}

// feedInlineHooks: the bracket and brace depth after the text [from, len) of `bare`, and the element count
fn feed_inline(s: &str, from: usize, depth: i64, brace: i64, count: i64) -> (i64, i64, i64) {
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
    (depth, brace, count)
}

// the event name [from, to) of `s` joins the byte-sorted set `names` / `order` (order holds indexes into names), once
fn add_event(s: &str, from: usize, to: usize, names: &mut Vec<String>, order: &mut Vec<i64>) {
    let ev = &s[from..to];
    let mut lo = 0;
    let mut hi = order.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        let c = ev.cmp(names[order[mid] as usize].as_str());
        if c == std::cmp::Ordering::Equal { return; }
        if c == std::cmp::Ordering::Less { hi = mid; } else { lo = mid + 1; }
    }
    names.push(ev.to_string());
    order.push(names.len() as i64 - 1);
    let mut at = order.len() - 1;
    while at > lo {
        order.swap(at, at - 1);
        at -= 1;
    }
}

// codexExtFacts: the facts code; with `collect` the event names land sorted by bytes in `names` / `order`
fn facts(text: &str, collect: bool, names: &mut Vec<String>, order: &mut Vec<i64>) -> i64 {
    let t = text.as_bytes();
    let n = t.len();
    let mut flags: i64 = 0;
    let mut total: i64 = 0;
    let mut group = false;
    let mut nested: i64 = 0;
    let mut inline_count: i64 = 0;
    let mut inline_on = false;
    let mut depth: i64 = 0;
    let mut brace: i64 = 0;
    let mut table: i64 = 0;
    let mut multi: i64 = 0;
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
            depth = f.0;
            brace = f.1;
            inline_count = f.2;
            if depth <= 0 { inline_on = false; }
            continue;
        }
        if opened != 0 { continue; }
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
                    flags |= 1;
                    table = 1;
                    continue;
                }
                let r = word(&bare, ws_skip(&bare, p + 2), "hooks.");
                if r <= m {
                    let e = letters(&bare, r);
                    if e > r {
                        let w = word(&bare, e, ".hooks");
                        let nest = w <= m && close_pair(&bare, w) <= m;
                        if nest || close_pair(&bare, e) <= m {
                            if collect { add_event(&bare, r, e, names, order); }
                            if nest {
                                if !group { group = true; nested = 0; inline_count = 0; }
                                nested += 1;
                                table = 2;
                            } else {
                                total += close_group(group, nested, inline_count);
                                group = true;
                                nested = 0;
                                inline_count = 0;
                                table = 3;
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
        if table == 3 {
            let r = key_eq(&bare, p, "hooks");
            if r <= m && dot_text(&bare, r, m) {
                inline_on = true;
                let f = feed_inline(&bare, r, 0, 0, inline_count);
                depth = f.0;
                brace = f.1;
                inline_count = f.2;
                if depth <= 0 { inline_on = false; }
            }
        }
        if table == 4 && key_false(&bare, p, "hooks") { flags |= 4; }
        if table == 0 {
            if key_false(&bare, p, "features.hooks") { flags |= 4; }
            if key_eq(&bare, p, "skills.config") <= m { flags |= 1; }
            if key_false(&bare, p, "agents.enabled") { flags |= 2; }
        }
        if table == 5 && key_eq(&bare, p, "config") <= m { flags |= 1; }
        if table == 6 && key_false(&bare, p, "enabled") { flags |= 2; }
    }
    total += close_group(group, nested, inline_count);
    flags + total * 8
}

// an owned copy of a borrowed text
fn own(s: &str) -> String {
    s.to_string()
}

pub fn toml_facts(text: &str) -> i64 {
    let mut names: Vec<String> = Vec::new();
    let mut order: Vec<i64> = Vec::new();
    facts(text, false, &mut names, &mut order)
}

pub fn toml_hooks_count(text: &str) -> i64 {
    toml_facts(text) / 8
}

pub fn toml_hooks_events(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut order: Vec<i64> = Vec::new();
    facts(text, true, &mut names, &mut order);
    let mut out: Vec<String> = Vec::with_capacity(order.len());
    let mut k = 0;
    while k < order.len() {
        out.push(own(&names[order[k] as usize]));
        k += 1;
    }
    out
}

// packNames / packHooks: counts and flags; names are the first eight of the sorted list (UTF-8 byte order, KD-3)
pub fn pack_names_count(found: &[String]) -> i64 {
    if found.is_empty() { 0 } else if found.len() > 200 { 200 } else { found.len() as i64 }
}

pub fn pack_names_more(found: &[String]) -> bool {
    found.len() > 200
}

// the first eight of `found` in byte order; `dedup` drops repeats (packHooks)
fn first_eight(found: &[String], dedup: bool) -> Vec<String> {
    let mut win: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < found.len() {
        let mut at = win.len();
        let mut dup = false;
        while at > 0 && !dup {
            let c = found[win[at - 1] as usize].as_str().cmp(found[i].as_str());
            if c == std::cmp::Ordering::Greater { at -= 1; }
            else {
                if dedup && c == std::cmp::Ordering::Equal { dup = true; }
                break;
            }
        }
        if !dup && at < 8 {
            if win.len() < 8 { win.push(i as i64); } else { win[7] = i as i64; }
            let mut k = win.len() - 1;
            while k > at {
                win.swap(k, k - 1);
                k -= 1;
            }
        }
        i += 1;
    }
    let mut out: Vec<String> = Vec::with_capacity(win.len());
    let mut k = 0;
    while k < win.len() {
        out.push(own(&found[win[k] as usize]));
        k += 1;
    }
    out
}

pub fn pack_names_list(found: &[String]) -> Vec<String> {
    first_eight(found, false)
}

pub fn pack_hooks_count(count: i64) -> i64 {
    if count <= 0 { 0 } else if count > 200 { 200 } else { count }
}

pub fn pack_hooks_more(count: i64) -> bool {
    count > 200
}

pub fn pack_hooks_names(events: &[String]) -> Vec<String> {
    first_eight(events, true)
}

// verdictOf over the counts of engine states: 0 used, 1 only, 2 off, 3 unknown, 4 unread
pub fn pack_verdict(reads: i64, off: i64, unknown: i64, unread: i64) -> i64 {
    if reads > 0 {
        return if reads == reads + off + unknown + unread { 0 } else { 1 };
    }
    if off > 0 { return 2; }
    if unknown > 0 { return 3; }
    4
}
