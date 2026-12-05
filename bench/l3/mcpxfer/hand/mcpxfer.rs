// LMAP-EZ hand Rust (written first; the Pruv port in ../root.pruv copies this shape). Lair 67a8cfa4
// src/backend/transfer/mcp.ts + i18n.ts copyTitle, the decision half of the MCP server transfer:
//   MAX_LABEL (25)                                   -> max_label
//   copyTitle (i18n.ts 3)                            -> copy_title
//   commandFound (53)                                -> command_mode, command_candidates, command_found, push_variants,
//                                                       ends_with_ext, join_path, normalize_string (Node v26.4.0 path)
//   definitionOf (70) engines / projectName          -> engine_index, scope_project, find_str
//   TOKEN_SHAPE / SECRET_NAME / hasSecretArg (84-101) -> token_shape, secret_name, has_secret_arg
//   collectMcp (107)                                 -> collect_pick, need_line
//   validateMcp (124)                                -> validate_ok
//   sameKey (137)                                    -> same_def, same_list, same_multiset
//   copyServerLabel (147)                            -> copy_server_label, copy_name, cp_end, trim_lo, trim_hi
//   previewMcp (159)                                 -> existing_index, preview_state, preview_copies, preview_warn
//   applyMcp (202)                                   -> apply_action, apply_counts
// The host keeps the file probes (statSync, accessSync), process.env / platform, readMcpServers, projectOfScope,
// randomUUID, mcpSave and its throw, the result objects, the transfer error text.
#![allow(dead_code)]
use std::collections::HashSet;

const MAX_TEXT: usize = 1073741824;

pub fn max_label() -> i64 { 40 }

// copyTitle: `<title> (from <computer>)` in English, `<title> (<computer>에서)` otherwise.
pub fn copy_title(title: &str, computer: &str, en: bool) -> String {
    let mut out = String::with_capacity(title.len() + computer.len() + 9);
    out.push_str(title);
    if en {
        out.push_str(" (from ");
        out.push_str(computer);
        out.push(')');
    } else {
        out.push_str(" (");
        out.push_str(computer);
        out.push_str("에서)");
    }
    out
}

// ` (from <c[lo..hi]>)` / ` (<c[lo..hi]>에서)`, or the machine `PC` when the range is empty.
fn push_from(mut out: String, c: &str, lo: usize, hi: usize, en: bool) -> String {
    if en {
        out.push_str(" (from ");
    } else {
        out.push_str(" (");
    }
    if lo < hi {
        out.push_str(&c[lo..hi]);
    } else {
        out.push_str("PC");
    }
    if en {
        out.push(')');
    } else {
        out.push_str("에서)");
    }
    out
}

// ---------------------------------------------------------------- copyServerLabel
// ASCII white space of trim() (KD-1: Unicode spaces are not trimmed).
fn is_space(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// A byte that starts a char.
fn is_lead(c: u8) -> bool {
    c < 128 || c >= 192
}

// The byte end of the first `max` chars of t.
fn cp_end(t: &[u8], max: i64) -> usize {
    let mut k = 0;
    let mut seen: i64 = 0;
    while k < t.len() {
        if is_lead(t[k]) {
            if seen >= max {
                return k;
            }
            seen += 1;
        }
        k += 1;
    }
    t.len()
}

fn trim_lo(t: &[u8], a: usize, b: usize) -> usize {
    let mut i = a;
    while i < b && is_space(t[i]) {
        i += 1;
    }
    i
}

fn trim_hi(t: &[u8], a: usize, b: usize) -> usize {
    let mut i = b;
    while i > a && is_space(t[i - 1]) {
        i -= 1;
    }
    i
}

fn cp_count(t: &[u8], a: usize, b: usize) -> i64 {
    let mut n: i64 = 0;
    let mut k = a;
    while k < b {
        if is_lead(t[k]) {
            n += 1;
        }
        k += 1;
    }
    n
}

// Chars copyTitle adds around the title and the machine: ` (from ` + `)` is 8, ` (` + `에서)` is 5.
fn title_extra(en: bool) -> i64 {
    if en { 8 } else { 5 }
}

// The label room: MAX_LABEL - [...copyTitle('', machine)].length. The machine is at most 12 chars, so it is >= 20.
fn label_room(machine_chars: i64, en: bool) -> i64 {
    max_label() - title_extra(en) - machine_chars
}

fn digits(n: i64) -> i64 {
    if n < 10 { 1 } else { 2 }
}

// copyTitle(clip(label, width) [+ ` n` when n >= 2], machine)
fn copy_name(label: &str, width: i64, n: i64, computer: &str, mlo: usize, mhi: usize, en: bool) -> String {
    let t = label.as_bytes();
    let end = cp_end(t, width);
    let lo = trim_lo(t, 0, end);
    let hi = trim_hi(t, lo, end);
    let mut out = String::with_capacity(hi - lo + mhi - mlo + 16);
    out.push_str(&label[lo..hi]);
    if n >= 2 {
        out.push(' ');
        if n >= 10 {
            out.push((48 + n / 10) as u8 as char);
        }
        out.push((48 + n % 10) as u8 as char);
    }
    push_from(out, computer, mlo, mhi, en)
}

fn taken_has(taken: &HashSet<String>, name: &str) -> bool {
    taken.contains(name)
}

// copyServerLabel over a taken set.
fn copy_label_in(label: &str, computer: &str, en: bool, taken: &HashSet<String>) -> String {
    let c = computer.as_bytes();
    let mend = cp_end(c, 12);
    let mlo = trim_lo(c, 0, mend);
    let mhi = trim_hi(c, mlo, mend);
    let mut machine_chars: i64 = 2;
    if mlo < mhi {
        machine_chars = cp_count(c, mlo, mhi);
    }
    let room = label_room(machine_chars, en);
    let mut name = copy_name(label, room, 0, computer, mlo, mhi, en);
    let mut n: i64 = 2;
    while n < 100 && taken_has(taken, &name) {
        name = copy_name(label, room - digits(n) - 1, n, computer, mlo, mhi, en);
        n += 1;
    }
    name
}

// copyServerLabel: the copy title clipped to MAX_LABEL chars, numbered 2..99 while the name is taken.
pub fn copy_server_label(label: &str, computer: &str, en: bool, taken: &Vec<String>) -> String {
    let mut set: HashSet<String> = HashSet::new();
    let mut i = 0;
    while i < taken.len() {
        set.insert(taken[i].clone());
        i += 1;
    }
    copy_label_in(label, computer, en, &set)
}

// ---------------------------------------------------------------- hasSecretArg
// A regex word char (`\b`, non-u: ASCII only).
fn is_word(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95
}

// The run class of one TOKEN_SHAPE alternative: 0 [A-Za-z0-9_-], 1 [A-Za-z0-9], 2 [A-Za-z0-9_], 3 [A-Za-z0-9-].
fn in_class(c: u8, kind: i64) -> bool {
    let alnum = (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122);
    if alnum {
        return true;
    }
    if c == 95 {
        return kind == 0 || kind == 2;
    }
    if c == 45 {
        return kind == 0 || kind == 3;
    }
    false
}

// At least 8 class bytes from `from`.
fn run8(a: &[u8], from: usize, kind: i64) -> bool {
    let mut k = from;
    while k < a.len() && k < from + 8 && in_class(a[k], kind) {
        k += 1;
    }
    k == from + 8
}

fn starts_at(a: &[u8], i: usize, lit: &str) -> bool {
    let lit = lit.as_bytes();
    if i + lit.len() > a.len() {
        return false;
    }
    let mut k = 0;
    while k < lit.len() {
        if a[i + k] != lit[k] {
            return false;
        }
        k += 1;
    }
    true
}

// UTF-16 units of the char a byte starts: 2 for a 4-byte lead, 1 for any other lead, 0 for a continuation byte.
fn unit_size(c: u8) -> i64 {
    if c >= 240 {
        2
    } else if c >= 128 && c < 192 {
        0
    } else {
        1
    }
}

// `\s+\S{4,}` from j (KD-2: `\s` is ASCII here).
fn bearer_tail(a: &[u8], j: usize) -> bool {
    let mut k = j;
    while k < a.len() && is_space(a[k]) {
        k += 1;
    }
    if k == j {
        return false;
    }
    let mut units: i64 = 0;
    while k < a.len() && units < 4 && !is_space(a[k]) {
        units += unit_size(a[k]);
        k += 1;
    }
    units >= 4
}

// gh[pousr]
fn is_gh_kind(c: u8) -> bool {
    c == 112 || c == 111 || c == 117 || c == 115 || c == 114
}

// xox[abprs]
fn is_xox_kind(c: u8) -> bool {
    c == 97 || c == 98 || c == 112 || c == 114 || c == 115
}

// TOKEN_SHAPE.test(a). Every alternative starts with a word char, so `\b` there is: no word char before.
fn token_shape(a: &[u8]) -> bool {
    let n = a.len();
    let mut i = 0;
    while i < n {
        if i == 0 || !is_word(a[i - 1]) {
            let c = a[i];
            if c == 115 && starts_at(a, i, "sk-") && run8(a, i + 3, 0) {
                return true;
            }
            if c == 103 && starts_at(a, i, "gh") && i + 3 < n && is_gh_kind(a[i + 2]) && a[i + 3] == 95 && run8(a, i + 4, 1) {
                return true;
            }
            if c == 103 && starts_at(a, i, "github_pat_") && run8(a, i + 11, 2) {
                return true;
            }
            if c == 120 && starts_at(a, i, "xox") && i + 4 < n && is_xox_kind(a[i + 3]) && a[i + 4] == 45 && run8(a, i + 5, 3) {
                return true;
            }
            if (c == 66 || c == 98) && starts_at(a, i + 1, "earer") && bearer_tail(a, i + 6) {
                return true;
            }
        }
        i += 1;
    }
    false
}

// x and y are equal after ASCII case folding.
fn fold_eq(x: u8, y: u8) -> bool {
    x == y || (x >= 65 && x <= 90 && x + 32 == y) || (y >= 65 && y <= 90 && y + 32 == x)
}

// a[i..] starts with w, ASCII case folded (`/i` without `u`).
fn fold_at(a: &[u8], i: usize, end: usize, w: &str) -> bool {
    let w = w.as_bytes();
    if i + w.len() > end {
        return false;
    }
    let mut k = 0;
    while k < w.len() {
        if !fold_eq(a[i + k], w[k]) {
            return false;
        }
        k += 1;
    }
    true
}

// SECRET_NAME.test(a[0..end])
fn secret_name(a: &[u8], end: usize) -> bool {
    let mut i = 0;
    while i < end {
        if fold_at(a, i, end, "token") || fold_at(a, i, end, "key") || fold_at(a, i, end, "secret")
            || fold_at(a, i, end, "password") || fold_at(a, i, end, "passwd") || fold_at(a, i, end, "auth")
            || fold_at(a, i, end, "credential") {
            return true;
        }
        i += 1;
    }
    false
}

// arg.indexOf('=') as a byte index, -1 when absent.
fn eq_at(a: &[u8]) -> i64 {
    let mut k = 0;
    while k < a.len() {
        if a[k] == 61 {
            return k as i64;
        }
        k += 1;
    }
    -1
}

// One arg of hasSecretArg with the next arg (has_next false: no next arg; next is then ignored).
fn secret_pair(a: &[u8], next: &[u8], has_next: bool) -> bool {
    if a.len() >= MAX_TEXT {
        return false;
    }
    if token_shape(a) {
        return true;
    }
    let eq = eq_at(a);
    let mut end = a.len();
    if eq > 0 {
        end = eq as usize;
    }
    if secret_name(a, end) {
        if eq > 0 {
            return a.len() > end + 1;
        }
        return a.len() > 0 && a[0] == 45 && has_next && next.len() > 0 && next[0] != 45;
    }
    false
}

// hasSecretArg
pub fn has_secret_arg(args: &Vec<String>) -> bool {
    let n = args.len();
    let mut i = 0;
    while i < n {
        let mut j = i;
        if i + 1 < n {
            j = i + 1;
        }
        if secret_pair(args[i].as_bytes(), args[j].as_bytes(), i + 1 < n) {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- commandFound
fn is_sep(b: u8, win: bool) -> bool {
    b == 47 || (win && b == 92)
}

fn is_letter(c: u8) -> bool {
    (c >= 65 && c <= 90) || (c >= 97 && c <= 122)
}

// 0 an absolute path (probe its variants), 1 a relative path with a separator (found, not probed), 2 a PATH search.
pub fn command_mode(command: &str, win: bool) -> i64 {
    let c = command.as_bytes();
    let n = c.len();
    let abs = if win {
        n > 0 && (is_sep(c[0], true) || (n > 2 && is_letter(c[0]) && c[1] == 58 && is_sep(c[2], true)))
    } else {
        n > 0 && c[0] == 47
    };
    if abs {
        return 0;
    }
    let mut k = 0;
    while k < n {
        if c[k] == 47 || c[k] == 92 {
            return 1;
        }
        k += 1;
    }
    2
}

// path.toLowerCase().endsWith(ext.toLowerCase()) (KD-3: ASCII fold).
fn ends_with_ext(p: &[u8], e: &[u8], a: usize, b: usize) -> bool {
    if b - a > p.len() {
        return false;
    }
    let base = p.len() - (b - a);
    let mut k = 0;
    while k < b - a {
        if !fold_eq(p[base + k], e[a + k]) {
            return false;
        }
        k += 1;
    }
    true
}

// The end of the `;` part of pathext from a.
fn part_end(e: &[u8], a: usize, delim: u8) -> usize {
    let mut k = a;
    while k < e.len() && e[k] != delim {
        k += 1;
    }
    k
}

// variants(path): posix [path]; win32 [path if it ends with an ext] + path + each ext lowered.
fn push_variants(mut out: Vec<String>, base: &str, win: bool, pathext: &str) -> Vec<String> {
    if !win {
        out.push(base.to_string());
        return out;
    }
    let e = pathext.as_bytes();
    let mut any = false;
    let mut a = 0;
    while a <= e.len() && !any {
        let b = part_end(e, a, 59);
        if b > a && ends_with_ext(base.as_bytes(), e, a, b) {
            any = true;
        }
        a = b + 1;
    }
    if any {
        out.push(base.to_string());
    }
    a = 0;
    while a <= e.len() {
        let b = part_end(e, a, 59);
        if b > a {
            let mut v = String::with_capacity(base.len() + b - a);
            v.push_str(base);
            let mut k = a;
            while k < b {
                if e[k] >= 65 && e[k] <= 90 {
                    v.push((e[k] + 32) as char);
                    k += 1;
                } else {
                    let s = k;
                    while k < b && !(e[k] >= 65 && e[k] <= 90) {
                        k += 1;
                    }
                    v.push_str(&pathext[s..k]);
                }
            }
            out.push(v);
        }
        a = b + 1;
    }
    out
}

// normalizeString(t[a..b], allow_above, win ? '\' : '/') of Node v26.4.0 (copied from bench/l3/enginever).
fn normalize_string(t: &str, a: usize, b: usize, allow_above: bool, win: bool) -> String {
    let p = t.as_bytes();
    let sep: u8 = if win { 92 } else { 47 };
    let mut res = String::with_capacity(b - a);
    let mut last_seg: usize = 0;
    let mut last_slash: usize = a;
    let mut dots: i64 = 0;
    let end_sep = b > a && is_sep(p[b - 1], win);
    let mut i = a;
    while i < b || (i == b && !end_sep) {
        let mut code: u8 = 47;
        if i < b {
            code = p[i];
        }
        if is_sep(code, win) {
            if last_slash == i || dots == 1 {
                // a run of separators or a `.` part
            } else if dots == 2 {
                let rl = res.len();
                let mut above = true;
                if rl < 2 || last_seg != 2 || res.as_bytes()[rl - 1] != 46 || res.as_bytes()[rl - 2] != 46 {
                    if rl > 2 {
                        let mut j = rl;
                        while j > 0 && res.as_bytes()[j - 1] != sep {
                            j -= 1;
                        }
                        if j == 0 {
                            res.truncate(0);
                            last_seg = 0;
                        } else {
                            res.truncate(j - 1);
                            let mut m = res.len();
                            while m > 0 && res.as_bytes()[m - 1] != sep {
                                m -= 1;
                            }
                            last_seg = res.len() - m;
                        }
                        above = false;
                    } else if rl != 0 {
                        res.truncate(0);
                        last_seg = 0;
                        above = false;
                    }
                }
                if above && allow_above {
                    if res.len() > 0 {
                        res.push(sep as char);
                    }
                    res.push_str("..");
                    last_seg = 2;
                }
            } else {
                if res.len() > 0 {
                    res.push(sep as char);
                }
                res.push_str(&t[last_slash..i]);
                last_seg = i - last_slash;
            }
            last_slash = i + 1;
            dots = 0;
        } else if code == 46 && dots != -1 {
            dots += 1;
        } else {
            dots = -1;
        }
        i += 1;
    }
    res
}

// api.join(folder, command) for a folder that is not empty and a command with no separator. win32: the plain rule
// (KD-4: a UNC first part, `:` past the drive, reserved names).
fn join_path(folder: &str, command: &str, win: bool) -> String {
    let mut joined = String::with_capacity(folder.len() + command.len() + 1);
    joined.push_str(folder);
    joined.push(if win { '\\' } else { '/' });
    joined.push_str(command);
    let j = joined.as_bytes();
    let n = j.len();
    if !win {
        let abs = j[0] == 47;
        let res = normalize_string(&joined, 0, n, !abs, false);
        if abs {
            let mut out = String::with_capacity(res.len() + 1);
            out.push('/');
            out.push_str(&res);
            return out;
        }
        if res.len() == 0 {
            return ".".to_string();
        }
        return res;
    }
    let f = folder.as_bytes();
    let mut replace = true;
    let mut slashes: usize = 0;
    if is_sep(f[0], true) {
        slashes = 1;
        if f.len() > 1 && is_sep(f[1], true) {
            slashes = 2;
            if f.len() > 2 {
                if is_sep(f[2], true) {
                    slashes = 3;
                } else {
                    replace = false;
                }
            }
        }
    }
    let mut start: usize = 0;
    if replace {
        while slashes < n && is_sep(j[slashes], true) {
            slashes += 1;
        }
        if slashes >= 2 {
            start = slashes - 1;
        }
    }
    let mut out = String::with_capacity(n - start + 2);
    let mut root = start;
    let mut abs = false;
    if start > 0 || is_sep(j[0], true) {
        abs = true;
        root = start + 1;
        out.push('\\');
    } else if n > 2 && j[1] == 58 && is_letter(j[0]) {
        out.push(j[0] as char);
        out.push(':');
        root = 2;
        if is_sep(j[2], true) {
            abs = true;
            root = 3;
            out.push('\\');
        }
    }
    let res = normalize_string(&joined, root, n, !abs, true);
    out.push_str(&res);
    if res.len() == 0 && !abs {
        out.push('.');
    }
    out
}

// The paths commandFound probes, in probe order (the host stops at the first executable one).
pub fn command_candidates(command: &str, win: bool, pathext: &str, path: &str) -> Vec<String> {
    let mode = command_mode(command, win);
    let out: Vec<String> = Vec::new();
    if mode == 1 {
        return out;
    }
    if mode == 0 {
        return push_variants(out, command, win, pathext);
    }
    let mut out = out;
    let p = path.as_bytes();
    let delim: u8 = if win { 59 } else { 58 };
    let mut a = 0;
    while a <= p.len() {
        let b = part_end(p, a, delim);
        let mut lo = a;
        let mut hi = b;
        if hi > lo && p[lo] == 34 {
            lo += 1;
        }
        if hi > lo && p[hi - 1] == 34 {
            hi -= 1;
        }
        if lo < hi {
            let j = join_path(&path[lo..hi], command, win);
            out = push_variants(out, &j, win, pathext);
        }
        a = b + 1;
    }
    out
}

// commandFound from the mode and the host's probe answers (1 executable) for the candidates.
pub fn command_found(mode: i64, answers: &[i64]) -> bool {
    if mode == 1 {
        return true;
    }
    let mut k = 0;
    while k < answers.len() {
        if answers[k] == 1 {
            return true;
        }
        k += 1;
    }
    false
}

// ---------------------------------------------------------------- definitionOf / collectMcp / validateMcp
// The index of a key in MCP_ENGINE_IDS (claude codex grok, then ACP_ENGINE_IDS), -1 for any other key.
pub fn engine_index(name: &str) -> i64 {
    if name == "claude" {
        0
    } else if name == "codex" {
        1
    } else if name == "grok" {
        2
    } else if name == "opencode" {
        3
    } else if name == "kiro" {
        4
    } else if name == "qwen" {
        5
    } else if name == "gemini" {
        6
    } else if name == "copilot" {
        7
    } else if name == "cursor" {
        8
    } else {
        -1
    }
}

// The first index of x in list, -1 when absent.
pub fn find_str(x: &str, list: &Vec<String>) -> i64 {
    let mut i = 0;
    while i < list.len() {
        if list[i] == x {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// A project scope by name: -1 for an empty name (absent or ''), else the first project of that name or -1.
pub fn scope_project(name: &str, names: &Vec<String>) -> i64 {
    if name.len() == 0 {
        return -1;
    }
    find_str(name, names)
}

// A failed collect: [code].
fn fail_code(code: i64) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    out.push(code);
    out
}

// collectMcp: [0, picks...] where per unique selected id (first occurrence order) a pick is the server index (kept)
// or -1 - index (a stdio server with a secret arg, excluded); [1] transfer-missing-server, [2] transfer-invalid-mcp.
pub fn collect_pick(sel: &Vec<String>, ids: &Vec<String>, secret: &[i64]) -> Vec<i64> {
    if sel.len() == 0 {
        return fail_code(1);
    }
    let mut out: Vec<i64> = Vec::new();
    out.push(0);
    let mut kept: i64 = 0;
    let mut i = 0;
    while i < sel.len() {
        let mut dup = false;
        let mut j = 0;
        while j < i && !dup {
            if sel[j] == sel[i] {
                dup = true;
            }
            j += 1;
        }
        if !dup {
            let k = find_str(&sel[i], ids);
            if k < 0 {
                return fail_code(1);
            }
            if secret[k as usize] == 1 {
                out.push(-1 - k);
            } else {
                out.push(k);
                kept += 1;
            }
        }
        i += 1;
    }
    if kept == 0 {
        return fail_code(2);
    }
    out
}

// needsValue line `<label>: <name>`
pub fn need_line(label: &str, name: &str) -> String {
    let mut out = String::with_capacity(label.len() + name.len() + 2);
    out.push_str(label);
    out.push_str(": ");
    out.push_str(name);
    out
}

// validateMcp: no label and no slug repeats (false = transfer-invalid-mcp).
pub fn validate_ok(labels: &Vec<String>, slugs: &Vec<String>) -> bool {
    let mut i = 0;
    while i < labels.len() {
        let mut j = 0;
        while j < i {
            if labels[j] == labels[i] || slugs[j] == slugs[i] {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- sameKey
fn same_list(a: &Vec<String>, b: &Vec<String>) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn count_of(x: &str, v: &Vec<String>) -> i64 {
    let mut n: i64 = 0;
    let mut k = 0;
    while k < v.len() {
        if v[k] == x {
            n += 1;
        }
        k += 1;
    }
    n
}

// [...a].sort() equals [...b].sort(): the same names the same number of times.
fn same_multiset(a: &Vec<String>, b: &Vec<String>) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if count_of(&a[k], a) != count_of(&a[k], b) {
            return false;
        }
        k += 1;
    }
    true
}

// sameKey(a, scope a) === sameKey(b, scope b). Per side: http flag, url or command, args (stdio), engine mask
// (bit k = MCP_ENGINE_IDS[k] is exactly true), defaultPolicy, confirmWrites === true, scope (project flag + name),
// env names, header names.
pub fn same_def(a_http: bool, a_target: &str, a_args: &Vec<String>, a_mask: i64, a_policy: &str, a_cw: bool,
    a_proj: bool, a_scope: &str, a_env: &Vec<String>, a_head: &Vec<String>,
    b_http: bool, b_target: &str, b_args: &Vec<String>, b_mask: i64, b_policy: &str, b_cw: bool,
    b_proj: bool, b_scope: &str, b_env: &Vec<String>, b_head: &Vec<String>) -> bool {
    if a_http != b_http || a_target != b_target {
        return false;
    }
    if !a_http && !same_list(a_args, b_args) {
        return false;
    }
    if a_mask != b_mask || a_policy != b_policy || a_cw != b_cw || a_proj != b_proj {
        return false;
    }
    if a_proj && a_scope != b_scope {
        return false;
    }
    same_multiset(a_env, b_env) && same_multiset(a_head, b_head)
}

// ---------------------------------------------------------------- previewMcp
// local.find(label === label || slug === slug)
pub fn existing_index(label: &str, slug: &str, l_labels: &Vec<String>, l_slugs: &Vec<String>) -> i64 {
    let mut i = 0;
    while i < l_labels.len() {
        if l_labels[i] == label || l_slugs[i] == slug {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// 0 new (create, skip), 1 identical (skip), 2 same-name (copy, skip).
pub fn preview_state(existing: i64, same: bool) -> i64 {
    if existing < 0 {
        0
    } else if same {
        1
    } else {
        2
    }
}

// The copyTitle column: the copy label of a same-name row (it joins the taken names), else the label.
pub fn preview_copies(m_labels: &Vec<String>, l_labels: &Vec<String>, states: &[i64], computer: &str, en: bool) -> Vec<String> {
    let mut taken: HashSet<String> = HashSet::new();
    let mut i = 0;
    while i < l_labels.len() {
        taken.insert(l_labels[i].clone());
        i += 1;
    }
    i = 0;
    while i < m_labels.len() {
        taken.insert(m_labels[i].clone());
        i += 1;
    }
    let mut out: Vec<String> = Vec::new();
    i = 0;
    while i < m_labels.len() {
        if states[i] == 2 && m_labels[i].len() < MAX_TEXT - 4 {
            let copy = copy_label_in(&m_labels[i], computer, en, &taken);
            taken.insert(copy.clone());
            out.push(copy);
        } else {
            out.push(m_labels[i].clone());
        }
        i += 1;
    }
    out
}

// warning 'command-missing'
pub fn preview_warn(stdio: bool, state: i64, found: bool) -> bool {
    stdio && state != 1 && !found
}

// ---------------------------------------------------------------- applyMcp
// Choice codes: 0 absent, 1 create, 2 copy, 3 skip, 4 overwrite, 5 append, 6 any other value.
// 0 skip, 1 save as create, 2 save as copy, 3 write-failed.
pub fn apply_action(sel: i64, def: i64) -> i64 {
    let mut choice = def;
    if sel != 0 {
        choice = sel;
    }
    if choice == 3 {
        0
    } else if choice == 1 {
        1
    } else if choice == 2 {
        2
    } else {
        3
    }
}

// counts [create, copy, skip, overwrite, append] from the actions and the host's save outcome (1 saved).
pub fn apply_counts(actions: &[i64], saved: &[i64]) -> Vec<i64> {
    let mut create: i64 = 0;
    let mut copy: i64 = 0;
    let mut skip: i64 = 0;
    let mut i = 0;
    while i < actions.len() {
        if actions[i] == 0 {
            skip += 1;
        } else if actions[i] == 1 && saved[i] == 1 {
            create += 1;
        } else if actions[i] == 2 && saved[i] == 1 {
            copy += 1;
        }
        i += 1;
    }
    let mut out: Vec<i64> = Vec::with_capacity(5);
    out.push(create);
    out.push(copy);
    out.push(skip);
    out.push(0);
    out.push(0);
    out
}
