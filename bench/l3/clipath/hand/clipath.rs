// Hand Rust for the pure parts of Lair src/desktop/cli-install.ts (d0be5789).
// Byte walks use u8 / usize. The ASCII rule of the Windows Norm (Trim / ToLowerInvariant) is a known difference (KD-3).

fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

fn lower(c: u8) -> u8 {
    if c >= 65 && c <= 90 {
        return c + 32;
    }
    c
}

// linkKind: 0 ours, 1 missing (lstat ENOENT), 2 other.
pub fn link_kind(missing: bool, is_symlink: bool, points_ours: bool) -> i64 {
    if missing {
        return 1;
    }
    if !is_symlink {
        return 2;
    }
    if points_ours {
        return 0;
    }
    2
}

// One text of path.posix.resolve: segments are pushed as "/seg"; "." and empty are dropped, ".." pops one.
fn walk(out: String, s: &str) -> String {
    let mut out = out;
    let n = byte_len(s);
    let mut i: usize = 0;
    while i <= n {
        let mut j: usize = i;
        while j < n && byte(s, j) != 47 {
            j += 1;
        }
        let w = j - i;
        if w == 0 || (w == 1 && byte(s, i) == 46) {
        } else if w == 2 && byte(s, i) == 46 && byte(s, i + 1) == 46 {
            let mut k = out.len();
            while k > 0 && byte(&out, k - 1) != 47 {
                k -= 1;
            }
            if k > 0 && out.is_char_boundary(k - 1) {
                out.truncate(k - 1);
            }
        } else if s.is_char_boundary(i) && s.is_char_boundary(j) {
            out.push('/');
            out.push_str(&s[i..j]);
        }
        i = j + 1;
    }
    out
}

// path.posix.resolve(base, target) for an absolute base: a lexical rule, symlinks are not touched.
pub fn resolve_posix(base: &str, target: &str) -> String {
    let mut out = String::with_capacity(base.len() + target.len() + 2);
    if byte_len(target) == 0 || byte(target, 0) != 47 {
        out = walk(out, base);
    }
    out = walk(out, target);
    if out.is_empty() {
        out.push('/');
    }
    out
}

// pointsAtShell: resolve(dirname(link), readlink(link)) === shell, else the host's realpath pair (both must exist).
pub fn points_at(base: &str, link: &str, shell: &str, real_target: &str, real_shell: &str, real_ok: bool) -> bool {
    let target = resolve_posix(base, link);
    if target.as_bytes() == shell.as_bytes() {
        return true;
    }
    real_ok && real_target.as_bytes() == real_shell.as_bytes()
}

// localBinOnPath: some non-empty PATH entry resolves (against cwd) to wanted.
pub fn on_path(path_env: &str, wanted: &str, cwd: &str) -> bool {
    let n = byte_len(path_env);
    let mut i: usize = 0;
    while i <= n {
        let mut j: usize = i;
        while j < n && byte(path_env, j) != 58 {
            j += 1;
        }
        if j > i && path_env.is_char_boundary(i) && path_env.is_char_boundary(j) {
            let full = resolve_posix(cwd, &path_env[i..j]);
            if full.as_bytes() == wanted.as_bytes() {
                return true;
            }
        }
        i = j + 1;
    }
    false
}

// unixStatus: state * 2 + onPath, state 0 installed, 1 package, 2 other, 3 missing; kinds are link_kind codes.
pub fn unix_status(kind: i64, linux: bool, deb_kind: i64, on_path: bool) -> i64 {
    let on: i64 = if on_path { 1 } else { 0 };
    if kind == 0 {
        return on;
    }
    if linux && deb_kind == 0 {
        return 3;
    }
    if kind == 2 {
        return 4;
    }
    6 + on
}

// unixInstall: 0 return the status as is, 1 return the fresh status, 2 return the fresh status with reason failed.
pub fn install_decide(state: i64, failed: bool, eexist: bool) -> i64 {
    if state != 3 {
        return 0;
    }
    if failed && !eexist {
        return 2;
    }
    1
}

// unixUninstall: same codes; only an installed link is removed.
pub fn uninstall_decide(state: i64, failed: bool) -> i64 {
    if state != 0 {
        return 0;
    }
    if failed {
        return 2;
    }
    1
}

// kind 0 Trim() whitespace, 1 the quote, 2 the backslash.
fn hit(c: u8, kind: i64) -> bool {
    if kind == 0 {
        return c == 32 || (c >= 9 && c <= 13);
    }
    if kind == 1 {
        return c == 34;
    }
    c == 92
}

fn skip_fwd(s: &str, lo: usize, hi: usize, kind: i64) -> usize {
    let mut i = lo;
    while i < hi {
        let c = byte(s, i);
        if !hit(c, kind) {
            return i;
        }
        i += 1;
    }
    hi
}

fn skip_back(s: &str, lo: usize, hi: usize, kind: i64) -> usize {
    let mut i = hi;
    while i > lo {
        let c = byte(s, i - 1);
        if !hit(c, kind) {
            return i;
        }
        i -= 1;
    }
    lo
}

// Norm(a[alo..ahi]) == Norm(b[blo..bhi]): Trim(), Trim('"'), TrimEnd('\'), lower-case (ASCII).
fn norm_eq(a: &str, alo: usize, ahi: usize, b: &str, blo: usize, bhi: usize) -> bool {
    let a1 = skip_fwd(a, alo, ahi, 0);
    let a2 = skip_back(a, a1, ahi, 0);
    let a3 = skip_fwd(a, a1, a2, 1);
    let a4 = skip_back(a, a3, a2, 1);
    let a5 = skip_back(a, a3, a4, 2);
    let b1 = skip_fwd(b, blo, bhi, 0);
    let b2 = skip_back(b, b1, bhi, 0);
    let b3 = skip_fwd(b, b1, b2, 1);
    let b4 = skip_back(b, b3, b2, 1);
    let b5 = skip_back(b, b3, b4, 2);
    if a5 - a3 != b5 - b3 {
        return false;
    }
    let mut k: usize = 0;
    while k < a5 - a3 {
        if lower(byte(a, a3 + k)) != lower(byte(b, b3 + k)) {
            return false;
        }
        k += 1;
    }
    true
}

fn sep_at(s: &str, from: usize, sep: u8) -> usize {
    let mut j = from;
    while j < byte_len(s) && byte(s, j) != sep {
        j += 1;
    }
    j
}

// Does raw item [i, j) match bin; ex is the host expansion of the item (kind 1 only).
fn item_match(raw: &str, i: usize, j: usize, kind: i64, ex: &str, elo: usize, ehi: usize, bin: &str) -> bool {
    if j == i {
        return false;
    }
    if norm_eq(raw, i, j, bin, 0, byte_len(bin)) {
        return true;
    }
    kind == 1 && norm_eq(ex, elo, ehi, bin, 0, byte_len(bin))
}

// The edit of the user Path: bit 1 has (after), 2 changed, 4 delete the value, 8 refused (write on a non-string kind).
// kind 0 String, 1 ExpandString, 2 other. mode 0 read, 1 add, 2 remove. expanded: the item expansions joined by NUL.
pub fn path_edit_code(raw: &str, kind: i64, bin: &str, mode: i64, expanded: &str) -> i64 {
    let usable = kind == 0 || kind == 1;
    if !usable && mode != 0 {
        return 8;
    }
    let n = if usable { byte_len(raw) } else { 0 };
    let en = byte_len(expanded);
    let mut has = false;
    let mut kept: usize = 0;
    let mut kept_bytes: usize = 0;
    let mut ep: usize = 0;
    let mut i: usize = 0;
    while n > 0 && i <= n {
        let j = sep_at(raw, i, 59);
        let elo = if ep < en { ep } else { en };
        let ehi = sep_at(expanded, elo, 0);
        if item_match(raw, i, j, kind, expanded, elo, ehi, bin) {
            has = true;
        } else {
            kept += 1;
            kept_bytes += j - i;
        }
        ep = ehi + 1;
        i = j + 1;
    }
    if mode == 1 && !has {
        return 3;
    }
    if mode == 2 && has {
        if kept_bytes == 0 && kept <= 1 {
            return 6;
        }
        return 2;
    }
    if has {
        return 1;
    }
    0
}

// The new Path text for a changed, not deleted edit; empty otherwise.
pub fn path_edit_text(raw: &str, kind: i64, bin: &str, mode: i64, expanded: &str) -> String {
    let code = path_edit_code(raw, kind, bin, mode, expanded);
    let mut out = String::with_capacity(byte_len(raw) + byte_len(bin) + 1);
    if code != 3 && code != 2 {
        return out;
    }
    if mode == 1 {
        out.push_str(raw);
        if byte_len(raw) > 0 {
            out.push(';');
        }
        out.push_str(bin);
        return out;
    }
    let n = byte_len(raw);
    let en = byte_len(expanded);
    let mut first = true;
    let mut ep: usize = 0;
    let mut i: usize = 0;
    while i <= n {
        let j = sep_at(raw, i, 59);
        let elo = if ep < en { ep } else { en };
        let ehi = sep_at(expanded, elo, 0);
        if !item_match(raw, i, j, kind, expanded, elo, ehi, bin) && raw.is_char_boundary(i) && raw.is_char_boundary(j) {
            if !first {
                out.push(';');
            }
            out.push_str(&raw[i..j]);
            first = false;
        }
        ep = ehi + 1;
        i = j + 1;
    }
    out
}
