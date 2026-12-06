// Hand Rust for Lair src/desktop/remote-routes/ssh-keys.ts (5f14b25b): tool candidates, app paths, key comment,
// known_hosts pattern and rewrite. Bytes are walked as u8 / usize (LMAPHE-S1).

fn is_sep(b: u8, win: bool) -> bool { b == b'/' || (win && b == b'\\') }

// Index of the last `sep` byte of `s`, or -1.
fn rsep(s: &str, sep: u8) -> i64 {
    let b = s.as_bytes();
    let mut i = b.len();
    while i > 0 {
        if b[i - 1] == sep { return (i - 1) as i64; }
        i -= 1;
    }
    -1
}

// Node's normalizeString (path.posix / path.win32) on p[from..]; `res` starts empty.
fn normalize_string(mut res: String, p: &str, from: usize, allow_above: bool, win: bool) -> String {
    let b = p.as_bytes();
    let n = b.len();
    let sep: u8 = if win { b'\\' } else { b'/' };
    let mut last_len: usize = 0;
    let mut seg = from;
    let mut dots: i64 = 0;
    let mut code: u8 = 0;
    let mut i = from;
    while i <= n {
        if i < n { code = b[i]; } else if is_sep(code, win) { break; } else { code = b'/'; }
        if is_sep(code, win) {
            if seg == i || dots == 1 {
            } else if dots == 2 {
                let rl = res.len();
                let rb = res.as_bytes();
                let ends_dd = rl >= 2 && last_len == 2 && rb[rl - 1] == b'.' && rb[rl - 2] == b'.';
                let mut handled = false;
                if !ends_dd {
                    if rl > 2 {
                        let idx = rsep(&res, sep);
                        if idx < 0 {
                            res.truncate(0);
                            last_len = 0;
                        } else if res.is_char_boundary(idx as usize) {
                            res.truncate(idx as usize);
                            let j = rsep(&res, sep);
                            last_len = (res.len() as i64 - 1 - j) as usize;
                        }
                        handled = true;
                    } else if rl != 0 {
                        res.truncate(0);
                        last_len = 0;
                        handled = true;
                    }
                }
                if !handled && allow_above {
                    if !res.is_empty() { res.push(sep as char); }
                    res.push_str("..");
                    last_len = 2;
                }
            } else {
                if !res.is_empty() { res.push(sep as char); }
                if p.is_char_boundary(seg) && p.is_char_boundary(i) { res.push_str(&p[seg..i]); }
                last_len = i - seg;
            }
            seg = i + 1;
            dots = 0;
        } else if code == b'.' && dots != -1 {
            dots += 1;
        } else {
            dots = -1;
        }
        i += 1;
    }
    res
}

fn posix_normalize(joined: &str) -> String {
    let b = joined.as_bytes();
    let n = b.len();
    let abs = b[0] == b'/';
    let trailing = b[n - 1] == b'/';
    let mut res = normalize_string(String::with_capacity(n + 2), joined, 0, !abs, false);
    if res.is_empty() {
        if abs { return "/".to_string(); }
        return if trailing { "./".to_string() } else { ".".to_string() };
    }
    if trailing { res.push('/'); }
    if abs { res.insert(0, '/'); }
    res
}

// Windows: the drive / root forms. A path with a UNC or device root is the host's (returns "").
fn win32_normalize(joined: &str) -> String {
    let b = joined.as_bytes();
    let n = b.len();
    if n == 1 { return if b[0] == b'/' { "\\".to_string() } else { joined.to_string() }; }
    let mut abs = false;
    let mut device = false;
    let mut root_end: usize = 0;
    if is_sep(b[0], true) {
        if is_sep(b[1], true) { return String::new(); }
        abs = true;
        root_end = 1;
    } else if ((b[0] >= b'A' && b[0] <= b'Z') || (b[0] >= b'a' && b[0] <= b'z')) && b[1] == b':' {
        device = true;
        root_end = 2;
        if n > 2 && is_sep(b[2], true) {
            abs = true;
            root_end = 3;
        }
    }
    let mut tail = if root_end < n {
        normalize_string(String::with_capacity(n + 2), joined, root_end, !abs, true)
    } else {
        String::new()
    };
    if tail.is_empty() && !abs { tail.push('.'); }
    if !tail.is_empty() && is_sep(b[n - 1], true) { tail.push('\\'); }
    if !abs && !device {
        // node's CVE-2024-36139 guard: a relative result that Windows could read as a drive or root gets `.\`.
        let mut cve = false;
        let mut colon = false;
        let mut k: usize = 0;
        while !cve && k < n {
            if b[k] == b':' {
                colon = true;
                if k == n - 1 || is_sep(b[k + 1], true) { cve = true; }
            }
            k += 1;
        }
        if !cve && colon {
            let t = tail.as_bytes();
            cve = t.len() >= 2 && ((t[0] >= b'A' && t[0] <= b'Z') || (t[0] >= b'a' && t[0] <= b'z')) && t[1] == b':';
        }
        if cve {
            tail.insert(0, '\\');
            tail.insert(0, '.');
        }
    }
    if device {
        if abs { tail.insert(0, '\\'); }
        tail.insert(0, ':');
        tail.insert(0, b[0] as char);
    } else if abs {
        tail.insert(0, '\\');
    }
    tail
}

// path.join(dir, tail) for a non-empty `tail`; `dir` may be empty (an empty part is skipped).
// "" for a win32 first part that is a UNC path (KD-QG-1: the host calls path.join there).
pub fn join_path(dir: &str, tail: &str, win: bool) -> String {
    let sep: char = if win { '\\' } else { '/' };
    let mut joined = String::with_capacity(dir.len() + tail.len() + 1);
    if !dir.is_empty() {
        joined.push_str(dir);
        joined.push(sep);
    }
    joined.push_str(tail);
    if !win { return posix_normalize(&joined); }
    let first = if dir.is_empty() { tail.as_bytes() } else { dir.as_bytes() };
    let fl = first.len();
    let jb = joined.as_bytes();
    let mut slashes: usize = 0;
    let mut replace = true;
    if is_sep(first[0], true) {
        slashes = 1;
        if fl > 1 && is_sep(first[1], true) {
            slashes = 2;
            if fl > 2 {
                if is_sep(first[2], true) { slashes = 3; } else { replace = false; }
            }
        }
    }
    if !replace { return String::new(); }
    while slashes < jb.len() && is_sep(jb[slashes], true) { slashes += 1; }
    if slashes >= 2 {
        let mut fixed = String::with_capacity(jb.len() - slashes + 1);
        fixed.push('\\');
        if joined.is_char_boundary(slashes) { fixed.push_str(&joined[slashes..]); }
        return win32_normalize(&fixed);
    }
    win32_normalize(&joined)
}

// 0 data directory, 1 key, 2 known_hosts: join(data, 'remote', 'ssh'[, file]).
pub fn app_path(data_dir: &str, which: i64, win: bool) -> String {
    let tail = if which == 0 { "remote/ssh" } else if which == 1 { "remote/ssh/id_ed25519" } else { "remote/ssh/known_hosts" };
    join_path(data_dir, tail, win)
}

// `${name}${ext.toLowerCase()}` as one tail (ASCII lower case, KD-QG-3).
fn name_ext(name: &str, ext: &str) -> String {
    let b = ext.as_bytes();
    let mut out = String::with_capacity(name.len() + b.len());
    out.push_str(name);
    let mut lo: usize = 0;
    let mut i: usize = 0;
    while i < b.len() {
        if b[i] >= b'A' && b[i] <= b'Z' {
            if ext.is_char_boundary(lo) && ext.is_char_boundary(i) { out.push_str(&ext[lo..i]); }
            out.push((b[i] + 32) as char);
            lo = i + 1;
        }
        i += 1;
    }
    if ext.is_char_boundary(lo) { out.push_str(&ext[lo..]); }
    out
}

// The findSshTool candidate list, in order. An empty element is a UNC slot (KD-QG-1).
pub fn tool_candidates(name: &str, win: bool, system_root: &str, pathext: &str, path_env: &str, delimiter: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let d = delimiter as u8;
    let pb = path_env.as_bytes();
    let eb = pathext.as_bytes();
    if win {
        let mut tail = String::with_capacity(name.len() + 21);
        tail.push_str("System32\\OpenSSH\\");
        tail.push_str(name);
        tail.push_str(".exe");
        out.push(join_path(system_root, &tail, true));
    } else {
        out.push(join_path("/usr/bin", name, false));
    }
    let mut lo: usize = 0;
    while lo <= pb.len() {
        let mut hi = lo;
        while hi < pb.len() && pb[hi] != d { hi += 1; }
        if hi > lo && path_env.is_char_boundary(lo) && path_env.is_char_boundary(hi) {
            let dir = &path_env[lo..hi];
            if win {
                let mut elo: usize = 0;
                while elo <= eb.len() {
                    let mut ehi = elo;
                    while ehi < eb.len() && eb[ehi] != b';' { ehi += 1; }
                    if ehi > elo && pathext.is_char_boundary(elo) && pathext.is_char_boundary(ehi) {
                        out.push(join_path(dir, &name_ext(name, &pathext[elo..ehi]), true));
                    }
                    elo = ehi + 1;
                }
            } else {
                out.push(join_path(dir, name, false));
            }
        }
        lo = hi + 1;
    }
    out
}

// `lair-${name.replace(/[^A-Za-z0-9._-]+/g, '_').slice(0, 48) || 'device'}`
pub fn key_comment(device_name: &str) -> String {
    let b = device_name.as_bytes();
    let mut out = String::with_capacity(53);
    out.push_str("lair-");
    let mut count: usize = 0;
    let mut in_run = false;
    let mut i: usize = 0;
    while i < b.len() && count < 48 {
        let c = b[i];
        if (c >= b'0' && c <= b'9') || (c >= b'A' && c <= b'Z') || (c >= b'a' && c <= b'z') || c == b'.' || c == b'_' || c == b'-' {
            out.push(c as char);
            count += 1;
            in_run = false;
        } else if !in_run {
            out.push('_');
            count += 1;
            in_run = true;
        }
        i += 1;
    }
    if count == 0 { out.push_str("device"); }
    out
}

// port === 22 ? host : `[${host}]:${port}`
pub fn known_pattern(host: &str, port: i64) -> String {
    let mut out = String::with_capacity(host.len() + 24);
    if port == 22 {
        out.push_str(host);
        return out;
    }
    out.push('[');
    out.push_str(host);
    out.push_str("]:");
    out.push_str(&port.to_string());
    out
}

// JS whitespace (trim / \s) at b[i..limit]: its byte width, or 0.
fn space_at(b: &[u8], i: usize, limit: usize) -> usize {
    let c = b[i];
    if (9 <= c && c <= 13) || c == 32 { return 1; }
    if c == 194 && limit - i >= 2 && b[i + 1] == 160 { return 2; }
    if limit - i >= 3 {
        let d = b[i + 1];
        let e = b[i + 2];
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128 <= e && e <= 138) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

// Does the first whitespace field of b[lo..hi] hold `pattern` as a comma element? true for a blank line.
fn drops_line(b: &[u8], lo: usize, hi: usize, pattern: &[u8]) -> bool {
    let mut s = lo;
    while s < hi {
        let w = space_at(b, s, hi);
        if w == 0 { break; }
        s += w;
    }
    if s >= hi { return true; }
    let mut e = s;
    while e < hi && space_at(b, e, hi) == 0 { e += 1; }
    let mut a = s;
    let mut k = s;
    while k <= e {
        if k == e || b[k] == b',' {
            if k - a == pattern.len() {
                let mut m: usize = 0;
                while m < pattern.len() && b[a + m] == pattern[m] { m += 1; }
                if m == pattern.len() { return true; }
            }
            a = k + 1;
        }
        k += 1;
    }
    false
}

// existing.split(/\r?\n/), drop blank lines and lines whose first field lists `pattern`, push `line`, join with
// '\n' and add a trailing '\n'.
pub fn known_hosts_after(existing: &str, pattern: &str, line: &str) -> String {
    let b = existing.as_bytes();
    let p = pattern.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n + line.len() + 1);
    let mut lo: usize = 0;
    let mut any = false;
    loop {
        let mut end = lo;
        while end < n && b[end] != b'\n' { end += 1; }
        let has_nl = end < n;
        let mut hi = end;
        if has_nl && hi > lo && b[hi - 1] == b'\r' { hi -= 1; }
        if !drops_line(b, lo, hi, p) && existing.is_char_boundary(lo) && existing.is_char_boundary(hi) {
            if any { out.push('\n'); }
            out.push_str(&existing[lo..hi]);
            any = true;
        }
        if !has_nl { break; }
        lo = end + 1;
    }
    if any { out.push('\n'); }
    out.push_str(line);
    out.push('\n');
    out
}
