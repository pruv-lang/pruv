fn is_space(byte: u8) -> bool {
    byte == b' ' || (9 <= byte && byte <= 13)
}

fn last_close(stat: &str) -> usize {
    let mut i: usize = stat.len();
    while i > 0 {
        if stat.as_bytes()[i - 1] == b')' {
            return i;
        }
        i -= 1;
    }
    0
}

fn stat_value(stat: &str, mode: i64) -> i64 {
    let after: usize = last_close(stat);
    let mut missing: i64 = -1;
    if mode == 0 {
        missing = 0;
    }
    if after == 0 {
        return missing;
    }
    let mut i: usize = after;
    let mut field: usize = 0;
    let mut zombie: bool = false;
    while field < 20 {
        while i < stat.len() && is_space(stat.as_bytes()[i]) {
            i += 1;
        }
        if i == stat.len() {
            return missing;
        }
        let begin: usize = i;
        i += 1;
        while i < stat.len() && !is_space(stat.as_bytes()[i]) {
            i += 1;
        }
        if field == 0 {
            zombie = i - begin == 1 && stat.as_bytes()[begin] == b'Z';
        }
        if field == 19 {
            if zombie {
                if mode == 0 {
                    return 2;
                }
                return -1;
            }
            if mode == 1 {
                return begin as i64;
            }
            if mode == 2 {
                return (i - begin) as i64;
            }
            return 1;
        }
        field += 1;
    }
    missing
}

pub fn proc_kind(stat: &str) -> i64 {
    stat_value(stat, 0)
}

pub fn proc_start_begin(stat: &str) -> i64 {
    stat_value(stat, 1)
}

pub fn proc_start_len(stat: &str) -> i64 {
    stat_value(stat, 2)
}

fn flags_at(text: &str, start: usize) -> i64 {
    // -2 means no match at this line. -1 means the matched number is oversized.
    if text.len() - start < 7 {
        return -2;
    }
    if !(text.as_bytes()[start] == b'f'
        && text.as_bytes()[start + 1] == b'l'
        && text.as_bytes()[start + 2] == b'a'
        && text.as_bytes()[start + 3] == b'g'
        && text.as_bytes()[start + 4] == b's'
        && text.as_bytes()[start + 5] == b':')
    {
        return -2;
    }
    let mut i: usize = start + 6;
    while i < text.len() && is_space(text.as_bytes()[i]) {
        i += 1;
    }
    let digits: usize = i;
    let mut value: u64 = 0;
    while i < text.len() && 48 <= text.as_bytes()[i] && text.as_bytes()[i] <= b'7' {
        if value > 1_125_899_906_842_623 {
            value = 9_007_199_254_740_992;
        } else {
            value = value * 8 + u64::from(text.as_bytes()[i] - b'0');
        }
        i += 1;
    }
    if i == digits {
        return -2;
    }
    let mut parsed: i64 = -1;
    if value < 9_007_199_254_740_992 {
        parsed = value as i64;
    }
    while i < text.len() && is_space(text.as_bytes()[i]) {
        if text.as_bytes()[i] == 10 || text.as_bytes()[i] == 13 {
            return parsed;
        }
        i += 1;
    }
    if i == text.len() {
        return parsed;
    }
    -2
}

pub fn fd_flags(text: &str) -> i64 {
    let mut i: usize = 0;
    while i < text.len() {
        if i == 0 || text.as_bytes()[i - 1] == 10 || text.as_bytes()[i - 1] == 13 {
            let value: i64 = flags_at(text, i);
            if value != -2 {
                return value;
            }
        }
        i += 1;
    }
    -1
}

fn target_digits(target: &str, start: usize) -> bool {
    let n: usize = target.len();
    let end: usize = n - 1;
    if start >= end || target.as_bytes()[end] != b']' {
        return false;
    }
    let mut i: usize = start;
    while i < end {
        if target.as_bytes()[i] < b'0' || target.as_bytes()[i] > 57 {
            return false;
        }
        i += 1;
    }
    true
}

fn target_prefix(target: &str) -> usize {
    if target.len() >= 10
        && target.as_bytes()[0] == b's'
        && target.as_bytes()[1] == b'o'
        && target.as_bytes()[2] == b'c'
        && target.as_bytes()[3] == b'k'
        && target.as_bytes()[4] == b'e'
        && target.as_bytes()[5] == b't'
        && target.as_bytes()[6] == b':'
        && target.as_bytes()[7] == b'['
    {
        return 8;
    }
    if target.len() >= 8
        && target.as_bytes()[0] == b'p'
        && target.as_bytes()[1] == b'i'
        && target.as_bytes()[2] == b'p'
        && target.as_bytes()[3] == b'e'
        && target.as_bytes()[4] == b':'
        && target.as_bytes()[5] == b'['
    {
        return 6;
    }
    0
}

pub fn fd_target_ok(target: &str) -> bool {
    let start: usize = target_prefix(target);
    start != 0 && target_digits(target, start)
}

fn cloexec(flags: i64) -> bool {
    (flags & 0o2000000) != 0
}

pub fn fd_closable(fd: i64, target: &str, link: &str, flags: i64, seen_before: bool) -> i64 {
    if fd < 4 {
        return 1;
    }
    if seen_before {
        return 2;
    }
    if !fd_target_ok(target) {
        return 3;
    }
    if link != target {
        return 4;
    }
    if flags == -1 {
        return 5;
    }
    if cloexec(flags) {
        return 6;
    }
    0
}

pub fn inherit_class(fd: i64, seen_before: bool, target: &str, flags: i64) -> i64 {
    if fd < 4 || seen_before {
        return 0;
    }
    if flags == -1 {
        return 1;
    }
    if cloexec(flags) {
        return 2;
    }
    if fd_target_ok(target) {
        return 3;
    }
    4
}

pub fn helper_failure_kind(code: &str) -> i64 {
    if code == "parent" {
        return 1;
    }
    if code == "exec" {
        return 2;
    }
    if code == "cwd" {
        return 3;
    }
    if code == "log" {
        return 4;
    }
    5
}
