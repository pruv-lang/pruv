// Hand Rust for the pure parts of Lair src/backend/candidate-rule.ts (54e1878a): appendRule / write.
// Byte walks use u8 / usize (never widened to i64).

fn byte_len(s: &str) -> usize {
    s.len()
}

fn byte(s: &str, i: usize) -> u8 {
    s.as_bytes()[i]
}

// `- ${text}`
pub fn rule_line(text: &str) -> String {
    let mut out = String::with_capacity(byte_len(text) + 2);
    out.push('-');
    out.push(' ');
    out.push_str(text);
    out
}

// before.includes('\r\n'): a byte loop (no substring find).
fn has_crlf(s: &str) -> bool {
    let n = byte_len(s);
    let mut i: usize = 0;
    while i + 1 < n {
        if byte(s, i) == 13 && byte(s, i + 1) == 10 {
            return true;
        }
        i += 1;
    }
    false
}

// The bytes appended to the rule file: gap + line + eol (the host concatenates them after the old bytes).
pub fn rule_append_text(before: &str, line: &str) -> String {
    let n = byte_len(before);
    let crlf = has_crlf(before);
    let mut out = String::with_capacity(byte_len(line) + 4);
    if n > 0 && byte(before, n - 1) != 10 {
        if crlf {
            out.push('\r');
        }
        out.push('\n');
    }
    out.push_str(line);
    if crlf {
        out.push('\r');
    }
    out.push('\n');
    out
}

// for (const name of NAMES): first existing file; a read problem refuses. -1 none, i the file, -2 - i a problem.
pub fn rule_scan_pick(present: &[i64], problem: &[i64]) -> i64 {
    let n = present.len();
    let mut i: usize = 0;
    while i < n {
        if present[i] != 0 {
            if problem[i] != 0 {
                return -2 - i as i64;
            }
            return i as i64;
        }
        i += 1;
    }
    -1
}

// write(): 0 ok, 1 outside the folder (invalid), 2 not writable (invalid), 3 conflict (stale).
pub fn rule_write_verdict(inside: bool, writable: bool, conflict: bool) -> i64 {
    if !inside {
        return 1;
    }
    if !writable {
        return 2;
    }
    if conflict {
        return 3;
    }
    0
}
