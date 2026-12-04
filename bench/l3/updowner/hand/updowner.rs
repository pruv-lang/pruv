// LMAP-ES hand Rust: the decision half of Lair src/desktop/update/owner.ts at 5ee126a9 (README.md). The host reads the
// files, runs ps / PowerShell / zsh / process.kill and parses the claim JSON; it passes texts, flags and codes (README
// "Codes"). Texts are UTF-8 bytes; whitespace is ASCII 9..=13 and 32, line ends 10 and 13 (KD-1).
#![allow(dead_code)]

// ---------------------------------------------------------------- constants
/// `Number.MAX_SAFE_INTEGER`
pub fn safe_max() -> i64 {
    9007199254740991
}
/// Cap of a digit run (2^53): any capped value is already unsafe after the ms math.
pub fn cap() -> i64 {
    9007199254740992
}
/// mac_start_ms: no start (the lstart text does not parse).
pub fn no_ms() -> i64 {
    -4611686018427387904
}

// ---------------------------------------------------------------- bytes
fn ws(c: i64) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

fn term(c: i64) -> bool {
    c == 10 || c == 13
}

fn digit(c: i64) -> bool {
    c >= 48 && c <= 57
}

/// Value of the digit run s[from..to), capped at 2^53.
fn num_of(s: &str, from: i64, to: i64) -> i64 {
    let b = s.as_bytes();
    let mut n = 0;
    let mut k = from;
    while k < to {
        n = n * 10 + (b[k as usize] as i64 - 48);
        if n > cap() {
            n = cap();
        }
        k += 1;
    }
    n
}

// ---------------------------------------------------------------- linuxStartOf (l17)
/// `/^[0-9]+$/.test(start)` and `Number(start)`: -1 when it does not match, else the capped value.
pub fn ticks_of(s: &str) -> i64 {
    let b = s.as_bytes();
    if b.is_empty() {
        return -1;
    }
    let mut k = 0;
    while k < b.len() {
        if b[k] < 48 || b[k] > 57 {
            return -1;
        }
        k += 1;
    }
    num_of(s, 0, b.len() as i64)
}

/// `/^btime\s+([0-9]+)\s*$/m` tried at the line start k: the capped value, -1 when it does not match there.
fn btime_at(s: &str, k: i64) -> i64 {
    let b = s.as_bytes();
    let n = b.len() as i64;
    if k + 5 > n {
        return -1;
    }
    let i = k as usize;
    if b[i] != 98 || b[i + 1] != 116 || b[i + 2] != 105 || b[i + 3] != 109 || b[i + 4] != 101 {
        return -1;
    }
    let mut q = k + 5;
    while q < n && ws(b[q as usize] as i64) {
        q += 1;
    }
    if q == k + 5 {
        return -1;
    }
    let mut d = q;
    while d < n && digit(b[d as usize] as i64) {
        d += 1;
    }
    if d == q {
        return -1;
    }
    let mut e = d;
    while e < n && ws(b[e as usize] as i64) && !term(b[e as usize] as i64) {
        e += 1;
    }
    if e < n && !term(b[e as usize] as i64) {
        return -1;
    }
    num_of(s, q, d)
}

/// `/^btime\s+([0-9]+)\s*$/m.exec(stat)`: the first match's capped value, -1 for none.
pub fn btime_of(s: &str) -> i64 {
    let b = s.as_bytes();
    let n = b.len() as i64;
    let mut k = 0;
    while k < n {
        if k == 0 || term(b[(k - 1) as usize] as i64) {
            let v = btime_at(s, k);
            if v >= 0 {
                return v;
            }
        }
        k += 1;
    }
    -1
}

/// `stat_code` 0 alive, 1 gone, 3 other; `ticks` = ticks_of(start); `btime` = btime_of(/proc/stat), -1 when it cannot
/// be read. Result: >= 0 the start ms, -1 gone, -2 unknown.
pub fn linux_start_ms(stat_code: i64, ticks: i64, btime: i64) -> i64 {
    if stat_code == 1 {
        return -1;
    }
    if stat_code != 0 || ticks < 0 {
        return -2;
    }
    if btime < 0 {
        return -2;
    }
    let ms = btime * 1000 + ticks * 10;
    if ms > safe_max() {
        return -2;
    }
    ms
}

// ---------------------------------------------------------------- linuxClaimOf (l49), readErrorState (l60)
/// `has_pid`: the claim parsed and its pid is an integer number (`pid` clamped to i64); `has_start`: its start is a
/// number, `start_safe`: a safe integer (`start` its value); `live` = linux_start_ms of the pid. Result: a claim code.
pub fn linux_claim_code(has_pid: bool, pid: i64, has_start: bool, start_safe: bool, start: i64, live: i64) -> i64 {
    if !has_pid || pid <= 0 || !has_start {
        return 3;
    }
    if live >= 0 {
        if start_safe && start == live {
            return 0;
        }
        return 1;
    }
    if live == -1 {
        return 1;
    }
    3
}

pub fn read_error_code(err: i64) -> i64 {
    if err == 1 {
        return 2;
    }
    3
}

// ---------------------------------------------------------------- pidAlive (l65)
pub fn pid_valid(is_int: bool, pid: i64) -> bool {
    is_int && pid > 0
}

/// `kill_err`: the error code of `process.kill(pid, 0)`, 0 when it did not throw.
pub fn pid_alive_of(is_int: bool, pid: i64, kill_err: i64) -> bool {
    if !pid_valid(is_int, pid) {
        return false;
    }
    kill_err == 0 || kill_err == 3
}

// ---------------------------------------------------------------- sameStart (l94)
pub fn same_start(a: i64, b: i64, platform: i64) -> bool {
    if platform == 2 {
        return a == b;
    }
    a - b < 1000 && b - a < 1000
}

// ---------------------------------------------------------------- macStart (l103)
/// `MONTHS.indexOf` of the three bytes, -1 when absent.
pub fn month_of(a: i64, b: i64, c: i64) -> i64 {
    if a == 74 && b == 97 && c == 110 {
        return 0;
    }
    if a == 70 && b == 101 && c == 98 {
        return 1;
    }
    if a == 77 && b == 97 && c == 114 {
        return 2;
    }
    if a == 65 && b == 112 && c == 114 {
        return 3;
    }
    if a == 77 && b == 97 && c == 121 {
        return 4;
    }
    if a == 74 && b == 117 && c == 110 {
        return 5;
    }
    if a == 74 && b == 117 && c == 108 {
        return 6;
    }
    if a == 65 && b == 117 && c == 103 {
        return 7;
    }
    if a == 83 && b == 101 && c == 112 {
        return 8;
    }
    if a == 79 && b == 99 && c == 116 {
        return 9;
    }
    if a == 78 && b == 111 && c == 118 {
        return 10;
    }
    if a == 68 && b == 101 && c == 99 {
        return 11;
    }
    -1
}

// bench/l3/lib/isotime.pruv days_from_civil (copied unchanged in root.pruv; this is its hand shape).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let yy = y + 400 - (14 - m) / 12;
    let era = yy / 400;
    let yoe = yy - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 865565
}

/// `.trim()` start: the first non-whitespace index.
fn trim_start(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut a = 0;
    while a < b.len() && ws(b[a] as i64) {
        a += 1;
    }
    a as i64
}

/// `.trim()` end: one past the last non-whitespace index at or after `from`.
fn trim_end(s: &str, from: i64) -> i64 {
    let b = s.as_bytes();
    let mut e = b.len() as i64;
    while e > from && ws(b[(e - 1) as usize] as i64) {
        e -= 1;
    }
    e
}

/// `Date.UTC` of `/^[A-Z][a-z]{2}\s+([A-Z][a-z]{2})\s+(\d{1,2})\s+(\d{2}):(\d{2}):(\d{2})\s+(\d{4})$/` on the trimmed
/// text with a known month; no_ms() when it does not match.
pub fn mac_start_ms(s: &str) -> i64 {
    let b = s.as_bytes();
    let a = trim_start(s);
    let e = trim_end(s, a);
    if e - a < 23 {
        return no_ms();
    }
    let i = a as usize;
    if b[i] < 65 || b[i] > 90 || b[i + 1] < 97 || b[i + 1] > 122 || b[i + 2] < 97 || b[i + 2] > 122 {
        return no_ms();
    }
    let mut p = a + 3;
    while p < e && ws(b[p as usize] as i64) {
        p += 1;
    }
    if p == a + 3 || p + 3 > e {
        return no_ms();
    }
    let j = p as usize;
    if b[j] < 65 || b[j] > 90 || b[j + 1] < 97 || b[j + 1] > 122 || b[j + 2] < 97 || b[j + 2] > 122 {
        return no_ms();
    }
    let mon = month_of(b[j] as i64, b[j + 1] as i64, b[j + 2] as i64);
    if mon < 0 {
        return no_ms();
    }
    let mut q = p + 3;
    while q < e && ws(b[q as usize] as i64) {
        q += 1;
    }
    if q == p + 3 || q + 2 > e || !digit(b[q as usize] as i64) {
        return no_ms();
    }
    let mut r = q + 1;
    if digit(b[r as usize] as i64) {
        r += 1;
    }
    let day = num_of(s, q, r);
    let mut t = r;
    while t < e && ws(b[t as usize] as i64) {
        t += 1;
    }
    if t == r || t + 13 > e {
        return no_ms();
    }
    let u = t as usize;
    if !digit(b[u] as i64) || !digit(b[u + 1] as i64) || b[u + 2] != 58 || !digit(b[u + 3] as i64)
        || !digit(b[u + 4] as i64) || b[u + 5] != 58 || !digit(b[u + 6] as i64) || !digit(b[u + 7] as i64) {
        return no_ms();
    }
    if !ws(b[u + 8] as i64) {
        return no_ms();
    }
    let mut v = t + 9;
    while v < e && ws(b[v as usize] as i64) {
        v += 1;
    }
    if v + 4 != e {
        return no_ms();
    }
    let w = v as usize;
    if !digit(b[w] as i64) || !digit(b[w + 1] as i64) || !digit(b[w + 2] as i64) || !digit(b[w + 3] as i64) {
        return no_ms();
    }
    let y = num_of(s, v, e);
    let h = num_of(s, t, t + 2);
    let mi = num_of(s, t + 3, t + 5);
    let sec = num_of(s, t + 6, t + 8);
    (days_from_civil(y, mon + 1, 1) + day - 1) * 86400000 + h * 3600000 + mi * 60000 + sec * 1000
}

/// The kind of the ps answer: 0 start, 1 gone, 3 unknown. `exit_code` the error code (-1 when not a number).
pub fn mac_start_code(has_error: bool, exit_code: i64, killed: bool, signaled: bool, s: &str) -> i64 {
    let a = trim_start(s);
    let e = trim_end(s, a);
    if has_error {
        if exit_code == 1 && !killed && !signaled && e == a {
            return 1;
        }
        return 3;
    }
    if e == a {
        return 3;
    }
    if mac_start_ms(s) == no_ms() {
        return 3;
    }
    0
}

// ---------------------------------------------------------------- windowsStart (l125)
/// `/^start (\d+)$/` on the trimmed text: its value, -1 when it does not match or the value is over 2^53 - 1 (KD-3).
pub fn windows_start_ms(s: &str) -> i64 {
    let b = s.as_bytes();
    let a = trim_start(s);
    let e = trim_end(s, a);
    if e - a < 7 {
        return -1;
    }
    let i = a as usize;
    if b[i] != 115 || b[i + 1] != 116 || b[i + 2] != 97 || b[i + 3] != 114 || b[i + 4] != 116 || b[i + 5] != 32 {
        return -1;
    }
    let mut k = a + 6;
    while k < e {
        if !digit(b[k as usize] as i64) {
            return -1;
        }
        k += 1;
    }
    let v = num_of(s, a + 6, e);
    if v > safe_max() {
        return -1;
    }
    v
}

/// The kind of the PowerShell answer: 0 start, 1 gone, 2 foreign, 3 unknown.
pub fn windows_start_code(has_error: bool, s: &str) -> i64 {
    if has_error {
        return 3;
    }
    if windows_start_ms(s) >= 0 {
        return 0;
    }
    let b = s.as_bytes();
    let a = trim_start(s);
    let e = trim_end(s, a);
    let i = a as usize;
    if e - a == 4 && b[i] == 103 && b[i + 1] == 111 && b[i + 2] == 110 && b[i + 3] == 101 {
        return 1;
    }
    if e - a == 6 && b[i] == 100 && b[i + 1] == 101 && b[i + 2] == 110 && b[i + 3] == 105 && b[i + 4] == 101
        && b[i + 5] == 100 {
        return 2;
    }
    3
}

// ---------------------------------------------------------------- startOf (l142)
/// Which reader the host runs: 0 none (unknown), 1 mac ps, 2 windows PowerShell, 3 linux /proc.
pub fn start_route(platform: i64, pid_int: bool, pid: i64) -> i64 {
    if !pid_int || pid <= 0 {
        return 0;
    }
    if platform == 0 {
        return 1;
    }
    if platform == 1 {
        return 2;
    }
    if platform == 2 {
        return 3;
    }
    0
}

// ---------------------------------------------------------------- windowsClaim (l156), claimState (l167)
pub fn windows_claim_code(err: i64) -> i64 {
    if err == 0 {
        return 1;
    }
    if err == 2 {
        return 0;
    }
    if err == 1 {
        return 2;
    }
    3
}

/// Claim codes 0 held, 1 free, 2 absent, 3 unknown. `read_err` the error of reading the claim on linux (0 read),
/// `linux_claim` = linux_claim_code of the text, `present` the existsSync answer, `win_err` the error of openSync on
/// win32, `mac_status` the zsh exit status (-1 for null).
pub fn claim_code(platform: i64, read_err: i64, linux_claim: i64, present: bool, win_err: i64, mac_status: i64) -> i64 {
    if platform == 2 {
        if read_err != 0 {
            return read_error_code(read_err);
        }
        return linux_claim;
    }
    if !present {
        return 2;
    }
    if platform == 1 {
        return windows_claim_code(win_err);
    }
    if platform == 0 {
        if mac_status == 0 {
            return 1;
        }
        if mac_status == 2 {
            return 0;
        }
        return 3;
    }
    3
}

// ---------------------------------------------------------------- helperStateOf (l213)
/// Helper states 0 running, 1 starting, 2 unverified, 3 gone; `stage_started` = `job.stage === 'helper-started'`,
/// `alive` = pid_alive_of(job.helperPid).
pub fn helper_state_code(claim: i64, stage_started: bool, alive: bool) -> i64 {
    if claim == 0 {
        return 0;
    }
    if claim == 1 {
        if stage_started && alive {
            return 1;
        }
        return 3;
    }
    if alive {
        return 2;
    }
    3
}
