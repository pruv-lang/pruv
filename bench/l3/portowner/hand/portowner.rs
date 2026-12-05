fn field_end(text: &str, start: usize, end: usize, delimiter: u8) -> usize {
    let bytes: &[u8] = text.as_bytes();
    let mut at: usize = start;
    while at < end && bytes[at] != delimiter {
        at = at + 1;
    }
    return at;
}

fn pid_value(text: &str, start: usize, end: usize) -> i64 {
    if end - start > 15 { return -1; }
    let bytes: &[u8] = text.as_bytes();
    let mut pid: i64 = 0;
    let mut at: usize = start;
    while at < end {
        let byte: u8 = bytes[at];
        if byte < 48 || byte > 57 { return -1; }
        pid = pid * 10 + (byte as i64 - 48);
        at = at + 1;
    }
    return pid;
}

pub fn parse_lsof(text: &str) -> Vec<i64> {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = text.len();
    let mut out: Vec<i64> = Vec::new();
    let mut at: usize = 0;
    while at < n {
        let end: usize = field_end(text, at, n, 10);
        let tag: u8 = bytes[at];
        let value: usize = at + 1;
        at = end;
        if at < n { at = at + 1; }
        if tag != 112 { continue; }
        let pid: i64 = pid_value(text, value, end);
        if pid < 0 { continue; }

        // Consume this record up to the next p line, leaving that line unread.
        let mut ns: usize = 0;
        let mut ne: usize = 0;
        let mut us: usize = 0;
        let mut ue: usize = 0;
        while at < n && bytes[at] != 112 {
            let stop: usize = field_end(text, at, n, 10);
            let key: u8 = bytes[at];
            if key == 99 {
                ns = 0;
                ne = 0;
                if at + 1 < stop {
                    ns = at + 1;
                    ne = stop;
                }
            }
            if key == 117 {
                us = 0;
                ue = 0;
                if at + 1 < stop {
                    us = at + 1;
                    ue = stop;
                }
            }
            at = stop;
            if at < n { at = at + 1; }
        }
        out.push(pid);
        out.push(ns as i64);
        out.push(ne as i64);
        out.push(us as i64);
        out.push(ue as i64);
    }
    return out;
}

fn name_end(text: &str, start: usize, end: usize) -> usize {
    let bytes: &[u8] = text.as_bytes();
    if end - start >= 4 && bytes[end - 4] == 46
        && (bytes[end - 3] == 101 || bytes[end - 3] == 69)
        && (bytes[end - 2] == 120 || bytes[end - 2] == 88)
        && (bytes[end - 1] == 101 || bytes[end - 1] == 69)
    {
        return end - 4;
    }
    return end;
}

pub fn parse_windows(text: &str) -> Vec<i64> {
    let bytes: &[u8] = text.as_bytes();
    let n: usize = text.len();
    let mut out: Vec<i64> = Vec::new();
    let mut at: usize = 0;
    while at < n {
        let start: usize = at;
        let mut end: usize = field_end(text, start, n, 10);
        at = end;
        if end < n {
            at = end + 1;
            if end > start && bytes[end - 1] == 13 { end = end - 1; }
        }
        let pe: usize = field_end(text, start, end, 9);
        if pe == start { continue; }
        let pid: i64 = pid_value(text, start, pe);
        if pid < 0 { continue; }

        let mut ns: usize = 0;
        let mut ne: usize = 0;
        let mut ds: usize = 0;
        let mut de: usize = 0;
        let mut us: usize = 0;
        let mut ue: usize = 0;
        if pe < end {
            let name: usize = pe + 1;
            let name_stop: usize = field_end(text, name, end, 9);
            let trimmed: usize = name_end(text, name, name_stop);
            if name < trimmed {
                ns = name;
                ne = trimmed;
            }
            if name_stop < end {
                let domain: usize = name_stop + 1;
                let domain_stop: usize = field_end(text, domain, end, 9);
                if domain < domain_stop {
                    ds = domain;
                    de = domain_stop;
                }
                if domain_stop < end {
                    let user: usize = domain_stop + 1;
                    let user_stop: usize = field_end(text, user, end, 9);
                    if user < user_stop {
                        us = user;
                        ue = user_stop;
                    }
                }
            }
        }
        out.push(pid);
        out.push(ns as i64);
        out.push(ne as i64);
        out.push(ds as i64);
        out.push(de as i64);
        out.push(us as i64);
        out.push(ue as i64);
    }
    return out;
}

fn uppercase(b: u8) -> bool {
    return b >= 65 && b <= 90;
}

fn append_lower(initial: String, text: &str) -> String {
    let mut out: String = initial;
    let bytes: &[u8] = text.as_bytes();
    let n: usize = text.len();
    let mut at: usize = 0;
    while at < n {
        let mut stop: usize = at;
        while stop < n && !uppercase(bytes[stop]) {
            stop = stop + 1;
        }
        out.push_str(&text[at..stop]);
        if stop < n {
            out.push((bytes[stop] + 32) as char);
            stop = stop + 1;
        }
        at = stop;
    }
    return out;
}

pub fn windows_user(domain: &str, user: &str) -> String {
    if user.len() == 0 { return String::new(); }
    let mut out: String = String::with_capacity(domain.len() + 1 + user.len());
    out = append_lower(out, domain);
    out.push('\\');
    out = append_lower(out, user);
    return out;
}
