fn at(bytes: &[u8], start: usize, pattern: &str) -> bool {
    let needle = pattern.as_bytes();
    if needle.len() > bytes.len() - start { return false; }
    let mut i = 0;
    while i < needle.len() {
        if bytes[start + i] != needle[i] { return false; }
        i += 1;
    }
    true
}

pub fn home_of(data_dir: &str) -> String {
    let mut out = String::with_capacity(data_dir.len() + 25);
    out.push_str(data_dir);
    if !data_dir.is_empty() && data_dir.as_bytes()[data_dir.len() - 1] != b'/' {
        out.push('/');
    }
    out.push_str("engine-homes/agy/default");
    out
}

pub fn auto_update_off(win32: bool, current_len: i64) -> bool {
    win32 && current_len <= 0
}

fn dot_run(bytes: &[u8], from: usize) -> bool {
    let mut i = from;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 10 || b == 13 { return false; }
        if b == 226 && i + 2 < bytes.len() && bytes[i + 1] == 128 && (bytes[i + 2] == 168 || bytes[i + 2] == 169) { return false; }
        i += 1;
    }
    true
}

fn same(bytes: &[u8], pattern: &str) -> bool {
    pattern.len() == bytes.len() && at(bytes, 0, pattern)
}

pub fn keep_env(key: &str) -> bool {
    let bytes = key.as_bytes();
    if same(bytes, "CLAUDECODE") || same(bytes, "CLAUDE_CODE_ENTRYPOINT") { return false; }
    if same(bytes, "LAIR_SESSION_ID") || same(bytes, "LAIR_PARENT_SESSION_ID") { return false; }
    if at(bytes, 0, "LAIR_DELEG_") && dot_run(bytes, 11) { return false; }
    true
}

pub fn rule_path_ok(path: &str) -> i64 {
    let bytes = path.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 42 { return 1; }
        if b < 32 { return 2; }
        i += 1;
    }
    0
}

fn push_fixed(out: String, tag: i64, rule: &str) -> String {
    let mut s = out;
    s.push(tag as u8 as char);
    s.push(' ');
    s.push_str(rule);
    s.push('\n');
    s
}

fn push_write(out: String, tag: i64, root: &str, git: bool) -> String {
    let mut s = out;
    s.push(tag as u8 as char);
    s.push(' ');
    s.push_str("write_file(");
    s.push_str(root);
    if git {
        if !root.is_empty() && root.as_bytes()[root.len() - 1] != b'/' {
            s.push('/');
        }
        s.push_str(".git");
    }
    s.push(')');
    s.push('\n');
    s
}

fn push_roots(out: String, tag: i64, root: &str, extra: &str, git: bool) -> String {
    let mut s = push_write(out, tag, root, git);
    if extra.is_empty() { return s; }
    let bytes = extra.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 10 && extra.is_char_boundary(start) && extra.is_char_boundary(i) {
            s = push_write(s, tag, &extra[start..i], git);
            start = i + 1;
        }
        i += 1;
    }
    if extra.is_char_boundary(start) {
        s = push_write(s, tag, &extra[start..], git);
    }
    s
}

pub fn needs_root(kind: i64, root: &str) -> bool {
    root.is_empty() && (kind == 2 || kind == 5)
}

pub fn rules_for(kind: i64, root: &str, extra: &str, web: bool, shell_approval: bool, web_policy: bool) -> String {
    let mut s = String::new();
    if kind == 4 || kind == 6 { return s; }
    if kind == 1 {
        s = push_fixed(s, 68, "read_file(*)");
        s = push_fixed(s, 68, "write_file(*)");
        s = push_fixed(s, 68, "command(*)");
        s = push_fixed(s, 68, "read_url(*)");
        s = push_fixed(s, 68, "execute_url(*)");
        s = push_fixed(s, 68, "mcp(*)");
        return s;
    }
    if kind == 5 {
        s = push_roots(s, 65, root, extra, false);
        s = push_roots(s, 68, root, extra, true);
        return s;
    }
    if kind == 2 {
        s = push_write(s, 65, root, false);
        if shell_approval { s = push_fixed(s, 65, "command(*)"); }
        s = push_write(s, 68, root, true);
    } else {
        if shell_approval { s = push_fixed(s, 65, "command(*)"); }
        s = push_fixed(s, 68, "write_file(*)");
    }
    if !shell_approval { s = push_fixed(s, 68, "command(*)"); }
    if !(web_policy && web) { s = push_fixed(s, 68, "read_url(*)"); }
    s = push_fixed(s, 68, "execute_url(*)");
    s = push_fixed(s, 68, "mcp(*)");
    s
}
