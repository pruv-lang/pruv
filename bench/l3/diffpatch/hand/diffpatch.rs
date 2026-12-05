use std::fmt::Write;

const CONTEXT_LINES: i64 = 3;
const FILE_SIZE_LIMIT: i64 = 9_007_199_254_740_992;

fn line_starts(text: &str) -> Vec<i64> {
    let bytes = text.as_bytes();
    let mut starts = vec![0];
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            starts.push((i + 1) as i64);
        }
        i += 1;
    }
    if i > 0 && bytes[i - 1] != b'\n' {
        starts.push((i + 1) as i64);
    }
    starts
}

fn clamp_range(from: i64, to: i64, previous: i64, limit: i64) -> (i64, i64) {
    let from = from.clamp(previous, limit);
    (from, to.clamp(from, limit))
}

fn append_lines(
    mut out: String, text: &str, starts: &[i64], from: i64, to: i64, marker: &str,
) -> String {
    let mut i = from;
    while i < to {
        let lo = starts[i as usize] as usize;
        let hi = (starts[(i + 1) as usize] - 1) as usize;
        out.push_str(marker);
        out.push_str(&text[lo..hi]);
        i += 1;
    }
    out
}

pub fn unified_diff(
    label: &str, old_label: &str, before: &str, after: &str,
    from_a: &[i64], to_a: &[i64], from_b: &[i64], to_b: &[i64], eol_note: &str,
) -> String {
    let count = from_a.len().min(to_a.len()).min(from_b.len()).min(to_b.len()) as i64;
    let mut out = String::new();
    if count == 0 && before == after {
        return out;
    }
    out.push_str("--- a/");
    out.push_str(old_label);
    out.push_str("\n+++ b/");
    out.push_str(label);
    if count == 0 {
        out.push_str("\n# ");
        out.push_str(eol_note);
        return out;
    }

    let a = line_starts(before);
    let b = line_starts(after);
    let len_a = a.len() as i64 - 1;
    let len_b = b.len() as i64 - 1;
    let mut i = 0;
    let mut previous_a = 0;
    let mut previous_b = 0;
    while i < count {
        let (first_a, mut last_a) =
            clamp_range(from_a[i as usize], to_a[i as usize], previous_a, len_a);
        let (first_b, mut last_b) =
            clamp_range(from_b[i as usize], to_b[i as usize], previous_b, len_b);
        let mut removed = last_a - first_a;
        let mut added = last_b - first_b;
        let mut next = i + 1;
        while next < count {
            let (next_from_a, next_to_a) =
                clamp_range(from_a[next as usize], to_a[next as usize], last_a, len_a);
            if next_from_a - last_a > 2 * CONTEXT_LINES {
                break;
            }
            let (next_from_b, next_to_b) =
                clamp_range(from_b[next as usize], to_b[next as usize], last_b, len_b);
            removed += next_to_a - next_from_a;
            added += next_to_b - next_from_b;
            last_a = next_to_a;
            last_b = next_to_b;
            next += 1;
        }

        let start_a = (first_a - CONTEXT_LINES).max(0);
        let start_b = start_a + (first_b - first_a);
        let end_a = (last_a + CONTEXT_LINES).min(len_a);
        let length_a = end_a - start_a;
        out.push_str("\n@@ -");
        write!(out, "{}", start_a + 1).unwrap();
        out.push(',');
        write!(out, "{}", length_a).unwrap();
        out.push_str(" +");
        write!(out, "{}", start_b + 1).unwrap();
        out.push(',');
        write!(out, "{}", length_a - removed + added).unwrap();
        out.push_str(" @@");

        let mut at = start_a;
        while i < next {
            let (remove_from, remove_to) =
                clamp_range(from_a[i as usize], to_a[i as usize], previous_a, last_a);
            let (add_from, add_to) =
                clamp_range(from_b[i as usize], to_b[i as usize], previous_b, last_b);
            out = append_lines(out, before, &a, at, remove_from, "\n ");
            out = append_lines(out, before, &a, remove_from, remove_to, "\n-");
            out = append_lines(out, after, &b, add_from, add_to, "\n+");
            at = remove_to;
            previous_a = remove_to;
            previous_b = add_to;
            i += 1;
        }
        out = append_lines(out, before, &a, at, end_a, "\n ");
        previous_a = last_a;
        previous_b = last_b;
    }
    out
}

pub fn work_file_size(stamp: &str, unstaged: bool) -> i64 {
    if !unstaged {
        return -1;
    }
    let bytes = stamp.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i == bytes.len() || bytes[i] != b':' || i + 1 == bytes.len() {
        return -1;
    }
    i += 1;
    let mut value = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if !byte.is_ascii_digit() {
            return -1;
        }
        let digit = i64::from(byte - b'0');
        value = (value * 10 + digit).min(FILE_SIZE_LIMIT);
        i += 1;
    }
    value
}

fn folder_root(folder: &str) -> &str {
    let bytes = folder.as_bytes();
    let mut end = bytes.len();
    while end > 0 && (bytes[end - 1] == b'/' || bytes[end - 1] == b'\\') {
        end -= 1;
    }
    &folder[..end]
}

fn relative_path<'a>(path: &'a str, root: &str) -> &'a str {
    let bytes = path.as_bytes();
    let end = root.len();
    if end < bytes.len() && (bytes[end] == b'/' || bytes[end] == b'\\') && path.starts_with(root) {
        return &path[end + 1..];
    }
    path
}

pub fn turn_files_md(
    folder: &str, paths: &[String], counted: &[bool], added: &[i64], removed: &[i64], title: &str,
) -> String {
    let count = paths.len().min(counted.len()).min(added.len()).min(removed.len());
    let root = folder_root(folder);
    let mut out = String::new();
    out.push_str("# ");
    out.push_str(title);
    out.push_str("\n\n");
    let mut i = 0;
    while i < count {
        let path = paths[i].as_str();
        out.push_str("- ");
        out.push_str(relative_path(path, root));
        if counted[i] {
            out.push_str(" (+");
            write!(out, "{}", added[i]).unwrap();
            out.push_str(" −");
            write!(out, "{}", removed[i]).unwrap();
            out.push(')');
        }
        out.push('\n');
        i += 1;
    }
    if count == 0 {
        out.push('\n');
    }
    out
}
