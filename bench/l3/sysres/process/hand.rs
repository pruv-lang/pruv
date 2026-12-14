use std::collections::HashMap;

pub struct ProcessRow {
    pub pid: i64,
    pub ppid: i64,
    pub pgid: i64,
    pub cpu: Option<f64>,
    pub memory: f64,
    pub start: Option<f64>,
    pub start_text: String,
    pub start_id: Option<String>,
}

#[derive(Clone, Copy)]
pub struct ProcStat {
    pub start: f64,
    pub ticks: f64,
}

#[derive(Clone, Copy)]
pub struct Sample {
    pub start: f64,
    pub ticks: f64,
    pub at: f64,
    pub cpu: Option<f64>,
}

fn space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

pub fn normalize_start(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending = false;
    for c in text.chars() {
        if space(c) {
            pending = !out.is_empty();
        } else {
            if pending {
                out.push(' ');
                pending = false;
            }
            out.push(c);
        }
    }
    out
}

fn month(s: &str) -> i64 {
    if s == "Jan" {
        return 1;
    }
    if s == "Feb" {
        return 2;
    }
    if s == "Mar" {
        return 3;
    }
    if s == "Apr" {
        return 4;
    }
    if s == "May" {
        return 5;
    }
    if s == "Jun" {
        return 6;
    }
    if s == "Jul" {
        return 7;
    }
    if s == "Aug" {
        return 8;
    }
    if s == "Sep" {
        return 9;
    }
    if s == "Oct" {
        return 10;
    }
    if s == "Nov" {
        return 11;
    }
    if s == "Dec" {
        return 12;
    }
    0
}

fn digits(s: &str, decimal: bool) -> bool {
    if s.is_empty() {
        return false;
    }
    for b in s.bytes() {
        if !b.is_ascii_digit() && !(decimal && b == b'.') {
            return false;
        }
    }
    true
}

// March-based Gregorian year. JS Date maps years 0..99 to 1900..1999.
fn utc_millis(year: i64, month: i64, day: i64, h: i64, m: i64, s: i64) -> f64 {
    let year = if year < 100 { year + 1900 } else { year };
    let y = if month <= 2 { year - 1 } else { year };
    let mo = if month <= 2 { month + 9 } else { month - 3 };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * mo + 2) / 5 + day - 719469;
    ((((days * 24 + h) * 60 + m) * 60 + s) * 1000) as f64
}

fn date_part(text: &str, lo: usize, hi: usize) -> Option<i64> {
    let chunk = text.get(lo..hi)?;
    if !digits(chunk, false) {
        return None;
    }
    let value = chunk.parse().ok()?;
    if !(0..=9999).contains(&value) {
        return None;
    }
    Some(value)
}

fn normalized_date(t: &str) -> Option<f64> {
    if t.len() != 23 && t.len() != 24 {
        return None;
    }
    let b = t.as_bytes();
    let i = b.len() - 13;
    for &c in &b[..3] {
        if !c.is_ascii_alphabetic() {
            return None;
        }
    }
    if b[3] != 32
        || b[7] != 32
        || b[i - 1] != 32
        || b[i + 2] != 58
        || b[i + 5] != 58
        || b[i + 8] != 32
    {
        return None;
    }
    let mo = month(&t[4..7]);
    if mo == 0 {
        return None;
    }
    let day = date_part(t, 8, i - 1)?;
    let hour = date_part(t, i, i + 2)?;
    let minute = date_part(t, i + 3, i + 5)?;
    let second = date_part(t, i + 6, i + 8)?;
    let year = date_part(t, i + 9, i + 13)?;
    Some(utc_millis(year, mo, day, hour, minute, second))
}

pub fn parse_lstart(s: &str) -> Option<f64> {
    normalized_date(&normalize_start(s))
}

fn field<'a>(s: &'a str, at: &mut usize, csv: bool) -> &'a str {
    let mut start = *at;
    for (i, c) in s[*at..].char_indices() {
        let p = *at + i;
        if csv {
            if c == ',' {
                *at = p + 1;
                return &s[start..p];
            }
        } else if space(c) {
            if start < p {
                *at = p;
                return &s[start..p];
            }
            start = p + c.len_utf8();
        }
    }
    *at = s.len();
    &s[start..]
}

fn parse_line(line: &str, win: bool) -> Option<ProcessRow> {
    let s = line.trim();
    let mut i = 0;
    let pid_text = field(s, &mut i, win);
    let parent_text = field(s, &mut i, win);
    let third = field(s, &mut i, win);
    let fourth = field(s, &mut i, win);
    if !digits(pid_text, false)
        || !digits(parent_text, false)
        || !digits(third, false)
        || !digits(fourth, !win)
    {
        return None;
    }
    let pid = pid_text.parse().ok()?;
    let ppid = parent_text.parse().ok()?;
    if win {
        let extra = &s[i..];
        if !extra.is_empty() && !digits(extra, false) {
            return None;
        }
        let ticks: f64 = fourth.parse().ok()?;
        let start = if ticks > 621355968000000000.0 {
            Some(((ticks - 621355968000000000.0) / 10000.0).round())
        } else {
            None
        };
        return Some(ProcessRow {
            pid,
            ppid,
            pgid: 0,
            memory: third.parse().ok()?,
            cpu: extra.parse().ok(),
            start,
            start_text: String::new(),
            start_id: None,
        });
    }
    let rss = field(s, &mut i, false);
    if !digits(rss, false) || i == s.len() {
        return None;
    }
    let pgid = third.parse().ok()?;
    let kib = rss.parse::<f64>().ok()?;
    let start_text = normalize_start(&s[i..]);
    let start = normalized_date(&start_text);
    Some(ProcessRow {
        pid,
        ppid,
        pgid,
        cpu: fourth.parse().ok(),
        memory: kib * 1024.0,
        start,
        start_text,
        start_id: None,
    })
}

pub fn parse_table(output: &str, win: bool) -> Vec<ProcessRow> {
    let mut rows = Vec::new();
    for line in output.lines() {
        if let Some(row) = parse_line(line, win) {
            rows.push(row);
        }
    }
    rows
}

pub fn parse_proc_stat(s: &str) -> Option<ProcStat> {
    let close = s.rfind(')')?;
    let mut at = close + 2;
    if at > s.len() || !s.is_char_boundary(at) {
        return None;
    }
    for _ in 0i64..11 {
        field(s, &mut at, false);
    }
    let user_text = field(s, &mut at, false);
    let sys_text = field(s, &mut at, false);
    let user: f64 = user_text.parse().ok()?;
    let sys: f64 = sys_text.parse().ok()?;
    for _ in 13i64..19 {
        field(s, &mut at, false);
    }
    let start: f64 = field(s, &mut at, false).parse().ok()?;
    let ticks = user + sys;
    if !ticks.is_finite() || !start.is_finite() {
        return None;
    }
    Some(ProcStat { start, ticks })
}

pub fn same_start(platform: &str, row: &ProcessRow, recorded: &str) -> Option<bool> {
    if platform == "linux" {
        return Some(row.start_id.as_deref()? == recorded);
    }
    if platform == "win32" {
        let start = row.start?;
        if !digits(recorded, false) {
            return None;
        }
        let ticks: f64 = recorded.parse().ok()?;
        if !ticks.is_finite() {
            return None;
        }
        return Some(((ticks - 621355968000000000.0) / 10000.0 - start).abs() <= 1000.0);
    }
    let normalized = normalize_start(recorded);
    if normalized == row.start_text {
        return Some(true);
    }
    Some(normalized_date(&normalized)? == row.start?)
}

pub fn cpu_sample(before: Option<Sample>, current: ProcStat, now: f64) -> Sample {
    let mut cpu = None;
    if let Some(old) = before {
        if old.start == current.start {
            if now - old.at < 500.0 {
                return old;
            }
            if now > old.at {
                let v = (current.ticks - old.ticks) / 100.0 / ((now - old.at) / 1000.0) * 100.0;
                cpu = Some((v.max(0.0) * 10.0).round() / 10.0);
            }
        }
    }
    Sample {
        start: current.start,
        ticks: current.ticks,
        at: now,
        cpu,
    }
}

pub fn apply_linux_cpu(
    rows: &mut Vec<ProcessRow>,
    stats: &HashMap<i64, ProcStat>,
    before: &HashMap<i64, Sample>,
    now: f64,
) -> HashMap<i64, Sample> {
    let mut next = HashMap::new();
    for row in rows {
        row.cpu = None;
        if let Some(current) = stats.get(&row.pid) {
            let sample = cpu_sample(before.get(&row.pid).copied(), *current, now);
            row.cpu = sample.cpu;
            next.insert(row.pid, sample);
        }
    }
    next
}

pub struct CpuState {
    pub samples: HashMap<i64, Sample>,
}
pub struct StatRead {
    pub text: Option<String>,
    pub error: String,
}
pub struct Snapshot {
    pub rows: Vec<ProcessRow>,
    pub gone: Vec<i64>,
}

pub fn stat_path(pid: i64) -> String {
    use std::fmt::Write;
    let mut path = String::from("/proc/");
    write!(path, "{}", pid).unwrap();
    path.push_str("/stat");
    path
}

// Reads are supplied in the order of the selected process rows.
pub fn linux_snapshot(
    state: &mut CpuState,
    mut rows: Vec<ProcessRow>,
    reads: &Vec<StatRead>,
    now: f64,
) -> Snapshot {
    let mut stats = HashMap::new();
    let mut gone = Vec::new();
    for (row, read) in rows.iter_mut().zip(reads) {
        if let Some(text) = read.text.as_ref() {
            if let Some(stat) = parse_proc_stat(text) {
                row.start_id = Some(stat.start.to_string());
                stats.insert(row.pid, stat);
            }
        } else if read.error == "ENOENT" || read.error == "ESRCH" {
            gone.push(row.pid);
        }
    }
    state.samples = apply_linux_cpu(&mut rows, &stats, &state.samples, now);
    Snapshot { rows, gone }
}

// Tokens identify child handles independently of PID reuse. The owner is the
// current async context supplied at spawn, not a process-global variable.
pub struct EngineRoot {
    pub token: i64,
    pub pid: i64,
    pub start_id: Option<String>,
    pub owner: Option<String>,
    pub engine: String,
    pub started_at_ms: i64,
    pub group_leader: bool,
    pub ended_at_ms: Option<i64>,
}
pub struct Owners {
    pub live: Vec<EngineRoot>,
    pub replaced: Vec<EngineRoot>,
    pub ended: Vec<EngineRoot>,
}

pub fn owner_start_id(platform: &str, output: &Option<String>) -> Option<String> {
    let text = output.as_deref()?;
    if platform == "darwin" {
        let start = text.trim();
        if !start.is_empty() {
            return Some(start.to_string());
        }
    } else if platform == "linux" {
        let end = text.rfind(')')?;
        let tail = text.get(end + 2..)?;
        return tail.split(' ').nth(19).map(str::to_string);
    }
    None
}

pub fn record_engine_root(
    st: &mut Owners,
    token: i64,
    pid: Option<i64>,
    owner: &Option<String>,
    engine: String,
    detached: bool,
    platform: &str,
    now: i64,
) {
    let Some(pid) = pid else { return };
    let root = EngineRoot {
        token,
        pid,
        start_id: None,
        owner: owner.clone(),
        engine,
        started_at_ms: now,
        group_leader: detached && platform != "win32",
        ended_at_ms: None,
    };
    for i in 0..st.live.len() {
        if st.live[i].pid == pid {
            let prior = st.live.remove(i);
            st.replaced.push(prior);
            st.live.insert(i, root);
            return;
        }
    }
    st.live.push(root);
}

fn attach(roots: &mut Vec<EngineRoot>, token: i64, id: &str) -> bool {
    for row in roots {
        if row.token == token {
            row.start_id = Some(id.to_string());
            return true;
        }
    }
    false
}

pub fn start_arrived(st: &mut Owners, token: i64, platform: &str, output: &Option<String>) {
    let Some(id) = owner_start_id(platform, output) else {
        return;
    };
    if attach(&mut st.live, token, &id) {
        return;
    }
    if attach(&mut st.replaced, token, &id) {
        return;
    }
    attach(&mut st.ended, token, &id);
}

fn remove_root(roots: &mut Vec<EngineRoot>, token: i64) -> Option<EngineRoot> {
    for i in 0..roots.len() {
        if roots[i].token == token {
            return Some(roots.remove(i));
        }
    }
    None
}

fn find_exit(st: &mut Owners, token: i64) -> Option<EngineRoot> {
    if let Some(root) = remove_root(&mut st.live, token) {
        return Some(root);
    }
    remove_root(&mut st.replaced, token)
}

pub fn engine_exit(st: &mut Owners, token: i64, now: i64) {
    let Some(mut root) = find_exit(st, token) else {
        return;
    };
    if !root.group_leader || root.owner.as_deref().unwrap_or("").is_empty() {
        return;
    }
    root.ended_at_ms = Some(now);
    if st.ended.len() >= 200 {
        st.ended.remove(0);
    }
    st.ended.push(root);
}

pub fn owner_stat_path(platform: &str, pid: i64) -> Option<String> {
    if platform == "linux" {
        Some(stat_path(pid))
    } else {
        None
    }
}

pub fn read_table(platform: &str, output: &Option<String>) -> Option<Vec<ProcessRow>> {
    Some(parse_table(output.as_deref()?, platform == "win32"))
}
