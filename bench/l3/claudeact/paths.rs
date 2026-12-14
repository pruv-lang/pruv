// Lexical node:path resolution. The caller supplies an absolute current directory.
fn sep(b: u8, win: bool) -> bool {
    b == b'/' || (win && b == b'\\')
}
fn part_end(s: &str, start: usize, win: bool) -> usize {
    let mut j = start;
    while j < s.len() && !sep(s.as_bytes()[j], win) {
        j += 1;
    }
    j
}
fn walk(out: &mut String, base: usize, s: &str, win: bool) {
    let mut i = 0;
    while i < s.len() {
        let j = part_end(s, i, win);
        let part = &s[i..j];
        if part == ".." {
            let mut k = out.len();
            while k > base && !sep(out.as_bytes()[k - 1], win) {
                k -= 1;
            }
            if k > base {
                out.truncate(k - 1);
            }
        } else if !part.is_empty() && part != "." {
            out.push(if win { '\\' } else { '/' });
            out.push_str(part);
        }
        i = j + 1;
    }
}
fn drive(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}
fn resolve(s: &str, cwd: &str, win: bool) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut start = 0;
    let mut absolute = !s.is_empty() && sep(b[0], win);
    if win {
        if s.len() > 2 && sep(b[0], true) && sep(b[1], true) && !sep(b[2], true) {
            let server = part_end(s, 2, true);
            let mut share = server;
            while share < s.len() && sep(b[share], true) {
                share += 1;
            }
            if share < s.len() {
                let end = part_end(s, share, true);
                out.push_str("\\\\");
                out.push_str(&s[2..server]);
                out.push('\\');
                out.push_str(&s[share..end]);
                start = end;
            }
        }
        if drive(s) {
            out.push_str(&s[..2]);
            start = 2;
            absolute = s.len() > 2 && sep(b[2], true);
        } else if out.is_empty() && drive(cwd) {
            out.push_str(&cwd[..2]);
        }
    }
    let base = out.len();
    if !absolute {
        if win && drive(cwd) {
            if out.eq_ignore_ascii_case(&cwd[..2]) {
                walk(&mut out, base, &cwd[2..], win);
            }
        } else {
            walk(&mut out, base, cwd, win);
        }
    }
    walk(&mut out, base, &s[start..], win);
    if out.len() == base {
        out.push(if win { '\\' } else { '/' });
    }
    out
}
pub fn in_folder(folder: &str, path: &str, cwd: &str, win: bool) -> bool {
    if folder.len() > 1048576 || path.len() > 1048576 || cwd.len() > 1048576 {
        return false;
    }
    let root = resolve(folder, cwd, win);
    let target = resolve(path, cwd, win);
    let n = root.len();
    n > 0
        && target.len() > n
        && target.starts_with(&root)
        && (sep(root.as_bytes()[n - 1], win) || sep(target.as_bytes()[n], win))
}
