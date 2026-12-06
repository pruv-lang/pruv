pub fn root_verdict(dist_name: &str, app_name: &str) -> i64 {
    i64::from(dist_name == "dist" && app_name == "app")
}

pub fn build_verdict(flags: i64, release: i64, store: i64) -> i64 {
    if flags == 0 { return 0; }
    if flags == 2 && release >= 1 && store >= 0 { return 1; }
    2
}

fn forward(bytes: &[u8], mut at: usize, slash: bool) -> usize {
    while at < bytes.len() && (bytes[at] == b'/') == slash {
        at += 1;
    }
    at
}

fn backward(bytes: &[u8], mut end: usize, slash: bool) -> usize {
    while end > 0 && (bytes[end - 1] == b'/') == slash {
        end -= 1;
    }
    end
}

pub fn install_split(root: &str) -> i64 {
    let bytes = root.as_bytes();
    let running_end = backward(bytes, bytes.len(), true);
    let running_start = backward(bytes, running_end, false);
    let versions_end = backward(bytes, running_start, true);
    let versions_start = backward(bytes, versions_end, false);
    if &bytes[versions_start..versions_end] != b"versions" {
        return -1;
    }
    // Preserve POSIX dirname's absolute-root and double-slash cases.
    if versions_start <= 2 && bytes[0] == b'/' {
        return versions_start as i64;
    }
    versions_start.saturating_sub(1) as i64
}

pub fn current_target(target: &str) -> i64 {
    let bytes = target.as_bytes();
    let first = forward(bytes, 0, true);
    let first_end = forward(bytes, first, false);
    if &bytes[first..first_end] != b"versions" {
        return -1;
    }
    let second = forward(bytes, first_end, true);
    let second_end = forward(bytes, second, false);
    if second == second_end || forward(bytes, second_end, true) != bytes.len() {
        return -1;
    }
    second as i64
}
