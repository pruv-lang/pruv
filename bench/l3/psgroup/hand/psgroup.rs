struct Decimal { end: usize, value: i64 }

fn space(byte: u8) -> bool {
    return byte == 32 || (9 <= byte && byte <= 13);
}

fn skip_space(s: &[u8], start: usize) -> usize {
    let mut at: usize = start;
    while at < s.len() && s[at] != 10 && space(s[at]) {
        at = at + 1;
    }
    return at;
}

fn skip_line(s: &[u8], start: usize) -> usize {
    let mut at: usize = start;
    while at < s.len() && s[at] != 10 {
        at = at + 1;
    }
    if at < s.len() { return at + 1; }
    return at;
}

fn pid_header(s: &[u8], start: usize) -> bool {
    return s.len() - start >= 3 &&
        (s[start] == 80 || s[start] == 112) &&
        (s[start + 1] == 73 || s[start + 1] == 105) &&
        (s[start + 2] == 68 || s[start + 2] == 100);
}

fn decimal(s: &[u8], start: usize) -> Decimal {
    let mut at: usize = start;
    let negative: bool = s[at] == 45;
    if negative || s[at] == 43 { at = at + 1; }

    let mut digits: usize = 0;
    let mut magnitude: usize = 0;
    let mut valid: bool = true;
    while at < s.len() && !space(s[at]) {
        let byte: u8 = s[at];
        if byte < 48 || byte > 57 || digits == 15 || magnitude > 99999999999999 {
            valid = false;
        } else {
            magnitude = magnitude * 10 + usize::from(byte - 48);
            digits = digits + 1;
        }
        at = at + 1;
    }
    // This sentinel is strictly below the minimum accepted token.
    if !valid || digits == 0 { return Decimal { end: at, value: -1000000000000000 }; }
    if negative { return Decimal { end: at, value: 0 - magnitude as i64 }; }
    return Decimal { end: at, value: magnitude as i64 };
}

pub fn members_state(stdout: &str, owned_pgid: i64, self_pid: i64, observe_pid: i64) -> i64 {
    let stdout = stdout.as_bytes();
    if stdout.len() < 3 { return 0; }
    let mut at: usize = 0;
    while at < stdout.len() {
        let first: usize = skip_space(stdout, at);
        let mut rest: usize = first;
        if first < stdout.len() && stdout[first] != 10 && !pid_header(stdout, first) {
            let pid: Decimal = decimal(stdout, first);
            let second: usize = skip_space(stdout, pid.end);
            rest = second;
            if second < stdout.len() && stdout[second] != 10 {
                let pgid: Decimal = decimal(stdout, second);
                rest = pgid.end;
                if pid.value == -1000000000000000 || pgid.value == -1000000000000000 { return 2; }
                if pgid.value == owned_pgid && pid.value != self_pid && pid.value != observe_pid { return 1; }
            }
        }
        at = skip_line(stdout, rest);
    }
    return 0;
}

pub fn ps_exit_state(has_pid: bool, exit_code: i64) -> i64 {
    if !has_pid || exit_code != 0 { return 2; }
    return 0;
}
