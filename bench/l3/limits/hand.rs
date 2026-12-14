#[path = "../isotime/hand/isotime.rs"]
mod isotime;

#[derive(Clone)]
pub struct Window {
    pub id: String,
    pub scope: Option<String>,
    pub minutes: Option<i64>,
    pub label: Option<String>,
    pub label_key: Option<String>,
    pub label_args: Option<String>,
    pub used: f64,
    pub resets: Option<String>,
    pub reset_text: Option<String>,
    pub checked: String,
}
#[derive(Clone)]
pub struct Credits {
    pub has: bool,
    pub unlimited: bool,
    pub balance: Option<String>,
}
#[derive(Clone)]
pub struct ResetCredits {
    pub available: i64,
    pub earliest: Option<String>,
}
#[derive(Clone)]
pub struct Limits {
    pub windows: Vec<Window>,
    pub credits: Option<Credits>,
    pub reset_credits: Option<ResetCredits>,
    pub checked: Option<String>,
    pub attempted: Option<String>,
    pub checking: Option<bool>,
    pub error: Option<String>,
    pub error_key: Option<String>,
    pub error_args: Option<String>,
}
#[derive(Clone)]
pub struct Info {
    pub state: String,
    pub reset: Option<String>,
    pub limits: Option<Limits>,
}
#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub used: Option<f64>,
    pub minutes: Option<f64>,
    pub resets: Option<f64>,
}
#[derive(Clone)]
pub struct Item {
    pub status: Option<String>,
    pub kind: Option<String>,
    pub expires: Option<f64>,
}
#[derive(Clone)]
pub struct Snapshot {
    pub primary: Entry,
    pub secondary: Entry,
    pub has: Option<bool>,
    pub unlimited: Option<bool>,
    pub balance: Option<String>,
    pub count: Option<f64>,
    pub items: Vec<Item>,
}
#[derive(Clone)]
pub struct Billing {
    pub used: Option<f64>,
    pub period: Option<String>,
    pub end: Option<String>,
}

use isotime::iso_text;

fn epoch(raw: Option<f64>) -> Option<String> {
    let x = raw?;
    let ms = if x > 1e11 { x } else { x * 1000. };
    (x > 0. && ms < 1e14).then(|| iso_text(ms as i64))
}
fn safe_count(x: f64) -> bool {
    x >= 0. && x <= 9007199254740991. && x.floor() == x
}

fn decimal(s: &str, negative: bool) -> bool {
    let mut dot = false;
    let mut digit = false;
    for (i, c) in s.bytes().enumerate() {
        if i == 0 && negative && c == b'-' {
            continue;
        }
        if c == b'.' && digit && !dot {
            dot = true;
            digit = false;
            continue;
        }
        if !c.is_ascii_digit() {
            return false;
        }
        digit = true;
    }
    digit
}
pub fn codex_credits(s: &Snapshot) -> Option<Credits> {
    let has = s.has?;
    let unlimited = s.unlimited?;
    let balance = s
        .balance
        .as_ref()
        .map(|v| trim(v))
        .filter(|v| v.len() <= 40 && decimal(v, true))
        .map(str::to_owned);
    Some(Credits {
        has,
        unlimited,
        balance,
    })
}
pub fn codex_reset_credits(s: &Snapshot) -> Option<ResetCredits> {
    let count = s.count?;
    if !safe_count(count) {
        return None;
    }
    let mut best = None;
    for item in &s.items {
        if item.status.as_deref() != Some("available")
            || item.kind.as_deref() != Some("codexRateLimits")
        {
            continue;
        }
        let Some(t) = item.expires else { continue };
        if safe_count(t) && t > 0. && best.is_none_or(|b| t < b) {
            best = Some(t)
        }
    }
    Some(ResetCredits {
        available: count as i64,
        earliest: epoch(best),
    })
}

fn window(id: &str, minutes: Option<i64>, used: f64, checked: &str) -> Window {
    Window {
        id: id.into(),
        scope: None,
        minutes,
        label: None,
        label_key: None,
        label_args: None,
        used,
        resets: None,
        reset_text: None,
        checked: checked.into(),
    }
}
fn codex_window(id: &str, e: &Entry, checked: &str) -> Option<Window> {
    let Some(x) = e.used else { return None };
    if !(0.0..=1000.).contains(&x) {
        return None;
    }
    let minutes = e
        .minutes
        .filter(|&m| safe_count(m) && m > 0.)
        .map(|m| m as i64);
    let mut w = window(id, minutes, (x * 10.).round() / 10., checked);
    w.resets = epoch(e.resets);
    Some(w)
}
pub fn codex_windows(s: &Snapshot, now: i64) -> Vec<Window> {
    let checked = iso_text(now);
    let mut out = Vec::new();
    if let Some(w) = codex_window("primary", &s.primary, &checked) {
        out.push(w)
    }
    if let Some(w) = codex_window("secondary", &s.secondary, &checked) {
        out.push(w)
    }
    out
}

fn prefix(s: &str, p: &str) -> bool {
    s.as_bytes()
        .get(..p.len())
        .is_some_and(|t| t.eq_ignore_ascii_case(p.as_bytes()))
}
fn event_window(e: &Entry, checked: &str) -> Option<Window> {
    let used = e.used?;
    if !(0.0..=10.).contains(&used) {
        return None;
    }
    let name = &e.name;
    let session = prefix(name, "five_hour");
    if !session && !prefix(name, "seven_day") {
        return None;
    }
    let mut scope = None;
    if name.len() != 9 {
        if !(11..=50).contains(&name.len()) || name.as_bytes()[9] != b'_' {
            return None;
        }
        let mut t = String::new();
        for (i, c) in name.bytes().enumerate().skip(10) {
            if !c.is_ascii_alphanumeric() {
                return None;
            }
            t.push(if i == 10 {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            } as char);
        }
        scope = Some(t);
    }
    let mut w = window(
        if session { "five_hour" } else { "seven_day" },
        Some(if session { 300 } else { 10080 }),
        (used * 1000.).round() / 10.,
        checked,
    );
    w.scope = scope;
    w.resets = epoch(e.resets);
    Some(w)
}
pub fn claude_event_windows(entries: &[Entry], now: i64) -> Vec<Window> {
    let checked = iso_text(now);
    let mut out = Vec::new();
    for e in entries {
        if let Some(w) = event_window(e, &checked) {
            out.push(w);
            if out.len() == 12 {
                break;
            }
        }
    }
    out
}

pub const LIMIT_STALE_MS: i64 = 1800000;
pub const LIMIT_REFRESH_MS: i64 = 300000;
pub fn is_request_only(w: &Window) -> bool {
    w.id == "grok-free"
}
fn expiry(w: &Window) -> Option<f64> {
    Some(iso_parse(&w.checked)? as f64 + w.minutes? as f64 * 60000.)
}
pub fn evidence_alive(w: &Window, now: i64) -> bool {
    expiry(w).is_some_and(|x| x > now as f64)
}
fn has_request(l: &Option<Limits>) -> bool {
    l.as_ref()
        .is_some_and(|l| l.windows.iter().any(is_request_only))
}
pub fn has_live_limit_evidence(l: &Option<Limits>, now: i64) -> bool {
    l.as_ref().is_some_and(|l| {
        l.windows
            .iter()
            .any(|w| is_request_only(w) && w.used >= 100. && evidence_alive(w, now))
    })
}
fn instant(s: &Option<String>) -> Option<i64> {
    s.as_deref().and_then(iso_parse)
}
pub fn next_limit_change_at(i: &Info, now: i64) -> Option<f64> {
    let mut next = None;
    if i.state == "usage-limit" {
        if let Some(t) = instant(&i.reset) {
            if t > now {
                next = Some(t as f64)
            }
        }
    }
    if let Some(l) = &i.limits {
        for w in &l.windows {
            if !is_request_only(w) {
                continue;
            }
            if let Some(t) = expiry(w) {
                if t > now as f64 && next.is_none_or(|n| t < n) {
                    next = Some(t)
                }
            }
        }
    }
    next
}
pub fn is_limited_now(i: &Info, now: i64) -> bool {
    if has_live_limit_evidence(&i.limits, now) {
        return true;
    }
    if i.state != "usage-limit" {
        return false;
    }
    if let Some(t) = instant(&i.reset) {
        return t > now;
    }
    let mut any = false;
    if let Some(l) = &i.limits {
        for w in &l.windows {
            if is_request_only(w) {
                any = true;
                if evidence_alive(w, now) {
                    return true;
                }
            }
        }
    }
    !any
}
pub fn credits_available(l: &Option<Limits>) -> bool {
    l.as_ref()
        .and_then(|l| l.credits.as_ref())
        .is_some_and(|c| c.unlimited || c.has)
}
pub fn limit_blocks_no_credits(engine: &str, i: &Info, now: i64) -> bool {
    is_limited_now(i, now) || (engine == "codex" && i.state == "checking")
}
pub fn limit_blocks_picked(engine: &str, i: &Info, use_credits: bool, now: i64) -> bool {
    if use_credits {
        is_limited_now(i, now) && !credits_available(&i.limits)
    } else {
        limit_blocks_no_credits(engine, i, now)
    }
}
pub fn limit_spends_credits(engine: &str, i: &Info, now: i64) -> bool {
    if engine != "codex" || !is_limited_now(i, now) {
        return false;
    }
    i.limits
        .as_ref()
        .and_then(|l| l.credits.as_ref())
        .is_none_or(|c| c.unlimited || c.has)
}
pub enum Spend {
    Spends,
    Undecided,
    Clear,
}
pub fn limit_spend_state(engine: &str, i: &Info, now: i64) -> Spend {
    if limit_spends_credits(engine, i, now) {
        Spend::Spends
    } else if limit_blocks_no_credits(engine, i, now) && !is_limited_now(i, now) {
        Spend::Undecided
    } else {
        Spend::Clear
    }
}
pub fn reset_is_near(s: &Option<String>, now: i64) -> bool {
    instant(s).is_some_and(|t| t > now && t - now <= 172800000)
}
pub fn with_limit_evidence(i: &Info, previous: &Option<Limits>, now: i64) -> String {
    if i.state == "ready"
        && (has_live_limit_evidence(&i.limits, now) || has_live_limit_evidence(previous, now))
    {
        "usage-limit".into()
    } else {
        i.state.clone()
    }
}

fn key(w: &Window) -> String {
    let mut k = w.id.clone();
    k.push(':');
    if let Some(s) = &w.scope {
        k.push_str(&s.to_lowercase())
    }
    k
}
fn replace_windows(previous: &Option<Limits>, windows: Vec<Window>) -> Limits {
    if let Some(p) = previous {
        Limits {
            windows,
            credits: p.credits.clone(),
            reset_credits: p.reset_credits.clone(),
            checked: p.checked.clone(),
            attempted: p.attempted.clone(),
            checking: p.checking,
            error: p.error.clone(),
            error_key: p.error_key.clone(),
            error_args: p.error_args.clone(),
        }
    } else {
        Limits {
            windows,
            credits: None,
            reset_credits: None,
            checked: None,
            attempted: None,
            checking: None,
            error: None,
            error_key: None,
            error_args: None,
        }
    }
}
pub fn without_request_only_windows(previous: &Option<Limits>) -> Option<Limits> {
    let p = previous.as_ref()?;
    let mut out = Vec::new();
    for w in &p.windows {
        if !is_request_only(w) {
            out.push(w.clone())
        }
    }
    Some(replace_windows(previous, out))
}
pub fn merge_limits(previous: &Option<Limits>, windows: &[Window], full: bool, now: i64) -> Limits {
    let mut incoming = std::collections::HashSet::new();
    let mut out = Vec::new();
    for w in windows.iter().take(12) {
        incoming.insert(key(w));
        out.push(w.clone());
    }
    if let Some(p) = previous {
        for w in &p.windows {
            if out.len() == 12 {
                break;
            }
            if (!full || is_request_only(w) && evidence_alive(w, now))
                && !incoming.contains(&key(w))
            {
                out.push(w.clone())
            }
        }
        return Limits {
            windows: out,
            checked: Some(iso_text(now)),
            credits: p.credits.clone(),
            reset_credits: p.reset_credits.clone(),
            attempted: p.attempted.clone(),
            checking: p.checking,
            error: None,
            error_key: None,
            error_args: None,
        };
    }
    Limits {
        windows: out,
        checked: Some(iso_text(now)),
        credits: None,
        reset_credits: None,
        attempted: None,
        checking: None,
        error: None,
        error_key: None,
        error_args: None,
    }
}
pub struct Query {
    pub limits: Limits,
    pub state: String,
}
pub fn queried_limits_info(
    i: &Info,
    windows: &[Window],
    credits: &Option<Credits>,
    reset_credits: &Option<ResetCredits>,
    now: i64,
) -> Query {
    let mut limits = merge_limits(&i.limits, windows, true, now);
    limits.credits = credits.clone();
    limits.reset_credits = reset_credits.clone();
    let released = i.state == "usage-limit"
        && i.reset.as_deref().is_none_or(str::is_empty)
        && has_request(&i.limits)
        && !limits.windows.iter().any(is_request_only);
    Query {
        limits,
        state: if released {
            "ready".into()
        } else {
            i.state.clone()
        },
    }
}

fn white(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}
fn trim(s: &str) -> &str {
    s.trim_matches(white)
}
fn skip(s: &str) -> &str {
    s.trim_start_matches(white)
}
fn left(s: &str, n: usize) -> &str {
    s.get(..n).unwrap_or("")
}
fn tail(s: &str, n: usize) -> &str {
    s.get(n..).unwrap_or("")
}
fn clipped(s: &str, max: usize) -> String {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > max {
            return s[..i].to_owned();
        }
    }
    s.to_owned()
}
fn digits(s: &str) -> usize {
    s.bytes().take_while(u8::is_ascii_digit).count()
}
fn number_len(s: &str) -> usize {
    let n = digits(s);
    if n > 0 && tail(s, n).starts_with('.') {
        let f = digits(tail(s, n + 1));
        if f > 0 {
            return n + 1 + f;
        }
    }
    n
}
fn parsed_date(s: &str) -> Option<String> {
    let t = iso_parse(s)?;
    (-62167219200000..=253402300799999)
        .contains(&t)
        .then(|| iso_text(t))
}

pub enum Failure {
    GrokUsageMissing,
    AgyQuotaMissing,
}
pub fn grok_billing_windows(b: &Billing, now: i64) -> Result<Vec<Window>, Failure> {
    let Some(x) = b.used.filter(|x| (0.0..=1000.).contains(x)) else {
        return Err(Failure::GrokUsageMissing);
    };
    let raw = b.period.as_deref().unwrap_or("");
    let kind = raw.strip_prefix("USAGE_PERIOD_TYPE_").unwrap_or(raw);
    let mut w = window("grok-period", None, (x * 10.).round() / 10., &iso_text(now));
    w.resets = b.end.as_deref().and_then(parsed_date);
    match kind {
        "WEEKLY" => w.minutes = Some(10080),
        "DAILY" => w.minutes = Some(1440),
        "MONTHLY" => {
            w.label = Some("월간".into());
            w.label_key = Some("wireEngine.limit.window.monthly".into())
        }
        "" => {
            w.label = Some("기간 모름".into());
            w.label_key = Some("wireEngine.limit.window.periodUnknown".into())
        }
        _ => w.label = Some(clipped(kind, 40)),
    }
    Ok(vec![w])
}
fn column(s: &str, n: usize) -> &str {
    s.split('\t').nth(n).map(trim).unwrap_or("")
}
fn named(s: &str, p: &str) -> bool {
    prefix(s, p)
        && !s
            .as_bytes()
            .get(p.len())
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
}
fn quota_line(line: &str, checked: &str) -> Option<Window> {
    let group = column(line, 0);
    let name = column(line, 1);
    let rem = column(line, 2);
    let five = named(name, "five hour limit");
    if group.is_empty() || (!five && !named(name, "weekly limit")) {
        return None;
    }
    let n = number_len(rem);
    if n == 0 || digits(rem) > 3 || tail(rem, n) != "%" {
        return None;
    }
    let x = left(rem, n).parse::<f64>().ok()?;
    if x > 100. {
        return None;
    }
    let mut w = window(
        if five { "five_hour" } else { "seven_day" },
        Some(if five { 300 } else { 10080 }),
        ((100. - x) * 10.).round() / 10.,
        checked,
    );
    w.scope = Some(clipped(group, 60));
    w.resets = parsed_date(column(line, 3));
    Some(w)
}
pub fn agy_quota_windows(text: &str, now: i64) -> Result<Vec<Window>, Failure> {
    let checked = iso_text(now);
    let mut out = Vec::new();
    for line in text.split('\n') {
        if let Some(w) = quota_line(line, &checked) {
            out.push(w);
            if out.len() == 12 {
                break;
            }
        }
    }
    if out.is_empty() {
        Err(Failure::AgyQuotaMissing)
    } else {
        Ok(out)
    }
}

fn rolling(s: &str) -> Option<i64> {
    if !prefix(s, "rolling") {
        return None;
    }
    let a = skip(tail(s, 7));
    let n = digits(a);
    if a.len() == s.len() - 7 || !(1..=3).contains(&n) || !prefix(tail(a, n), "-hour") {
        return None;
    }
    let b = tail(a, n + 5);
    if skip(b).len() == b.len() || !prefix(skip(b), "window") {
        return None;
    }
    left(a, n).parse().ok()
}
struct Ratio {
    actual: f64,
    limit: f64,
}
fn ratio(s: &str) -> Option<Ratio> {
    if !prefix(s, "(actual/limit):") {
        return None;
    }
    let a = skip(tail(s, 15));
    let n = number_len(a);
    let rest = skip(tail(a, n));
    if n == 0 || !rest.starts_with('/') {
        return None;
    }
    let b = skip(tail(rest, 1));
    Some(Ratio {
        actual: left(a, n).parse().ok()?,
        limit: left(b, number_len(b)).parse().ok()?,
    })
}
pub fn grok_limit_text_windows(text: &str, now: i64) -> Vec<Window> {
    let mut span = None;
    let mut usage = None;
    for (i, c) in text.char_indices() {
        if span.is_none() && (c == 'r' || c == 'R') {
            span = rolling(&text[i..])
        }
        if usage.is_none() && c == '(' {
            usage = ratio(&text[i..])
        }
        if span.is_some() && usage.is_some() {
            break;
        }
    }
    let (Some(h), Some(r)) = (span, usage) else {
        return vec![];
    };
    if h <= 0 || r.limit <= 0. || !r.actual.is_finite() {
        return vec![];
    }
    vec![window(
        "grok-free",
        Some(h * 60),
        (r.actual / r.limit * 1000.).round() / 10.,
        &iso_text(now),
    )]
}

// Time-zone data is supplied by the caller. Rows are sorted by effective time.
pub struct Transition {
    pub zone: String,
    pub since: i64,
    pub minutes: i64,
}
fn offset(zones: &[Transition], zone: &str, at: i64) -> Option<i64> {
    if zone.is_empty() {
        return Some(0);
    }
    let mut offset = None;
    for z in zones {
        if z.since <= at
            && zone.eq_ignore_ascii_case(&z.zone)
            && (-1440..=1440).contains(&z.minutes)
        {
            offset = Some(z.minutes * 60000)
        }
    }
    offset
}
fn zoned_time(zones: &[Transition], zone: &str, target: i64) -> Option<i64> {
    let mut guess = target;
    for _ in 0..3 {
        let shown = guess + offset(zones, zone, guess)?;
        if shown == target {
            break;
        }
        guess += target - shown;
    }
    Some(guess)
}
fn month(s: &str) -> Option<i64> {
    let mut i = 1;
    for name in
        "january february march april may june july august september october november december"
            .split(' ')
    {
        if s.eq_ignore_ascii_case(name)
            || s.eq_ignore_ascii_case(&name[..3])
            || i == 9 && s.eq_ignore_ascii_case("sept")
        {
            return Some(i);
        }
        i += 1;
    }
    None
}
struct DatePart {
    m: i64,
    d: i64,
    y: Option<i64>,
    end: usize,
}
fn date_part(s: &str) -> Option<DatePart> {
    let n = s.bytes().take_while(u8::is_ascii_alphabetic).count();
    let m = month(left(s, n))?;
    let rest = tail(s, n);
    let rest = rest.strip_prefix('.').unwrap_or(rest);
    let day = skip(rest);
    if day.len() == rest.len() {
        return None;
    }
    let run = digits(day);
    let n = if run == 5 { 1 } else { run.min(2) };
    let d = left(day, n).parse().ok()?;
    if !(1..=31).contains(&d) {
        return None;
    }
    let a = tail(day, n);
    let a = if ["st", "nd", "rd", "th"].iter().any(|p| prefix(a, p)) {
        tail(a, 2)
    } else {
        a
    };
    let b = skip(a.strip_prefix(',').unwrap_or(a));
    let (y, rest) = if digits(b) == 4 {
        (Some(left(b, 4).parse().ok()?), tail(b, 4))
    } else {
        (None, a)
    };
    let rest = rest.strip_prefix(',').unwrap_or(rest);
    let time = skip(rest);
    if time.len() == rest.len() {
        return None;
    }
    let time = if prefix(time, "at") {
        let rem = tail(time, 2);
        if skip(rem).len() == rem.len() {
            return None;
        }
        skip(rem)
    } else {
        time
    };
    Some(DatePart {
        m,
        d,
        y,
        end: s.len() - time.len(),
    })
}
fn clock_hour(h: i64, half: &str) -> Option<i64> {
    if half.is_empty() {
        return (h <= 23).then_some(h);
    }
    if !(1..=12).contains(&h) {
        return None;
    }
    if half.eq_ignore_ascii_case("pm") {
        Some(h % 12 + 12)
    } else if half.eq_ignore_ascii_case("am") {
        Some(h % 12)
    } else {
        None
    }
}
fn clock(s: &str) -> Option<i64> {
    let n = digits(s);
    if !(1..=2).contains(&n) {
        return None;
    }
    let hour = left(s, n).parse().ok()?;
    let rest = tail(s, n);
    let (mi, rest) = if let Some(a) = rest.strip_prefix(':') {
        if digits(a) != 2 {
            return None;
        }
        (left(a, 2).parse::<i64>().ok()?, tail(a, 2))
    } else {
        (0, rest)
    };
    if mi > 59 {
        return None;
    }
    Some((clock_hour(hour, trim(rest))? * 60 + mi) * 60000)
}
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
fn year_at(day: i64) -> i64 {
    let (mut lo, mut hi) = (1, 9999);
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if days_from_civil(mid, 1, 1) <= day {
            lo = mid
        } else {
            hi = mid - 1
        }
    }
    lo
}
fn reset_body(s: &str) -> &str {
    let s = trim(s);
    if prefix(s, "reset") {
        let a = tail(s, if prefix(s, "resets") { 6 } else { 5 });
        if skip(a).len() < a.len() {
            return skip(a);
        }
    }
    s
}
pub fn parse_reset_text(text: &str, now: i64, zones: &[Transition]) -> Option<String> {
    let body = reset_body(text);
    let (s, zone) = if let Some((s, z)) = body.split_once('(') {
        let z = z.strip_suffix(')')?;
        if z.is_empty() || z.contains(')') {
            return None;
        }
        (trim(s), trim(z))
    } else {
        (body, "")
    };
    let today = (now + offset(zones, zone, now)?).div_euclid(86400000);
    let at = if let Some(date) = date_part(s) {
        let time = clock(tail(s, date.end))?;
        let y = date.y.unwrap_or_else(|| year_at(today));
        let y = if y < 100 { y + 1900 } else { y };
        let target = days_from_civil(y, date.m, date.d) * 86400000 + time;
        let t = zoned_time(zones, zone, target)?;
        if date.y.is_none() && t < now - 172800000 {
            zoned_time(
                zones,
                zone,
                days_from_civil(y + 1, date.m, date.d) * 86400000 + time,
            )?
        } else {
            t
        }
    } else {
        let target = today * 86400000 + clock(s)?;
        let t = zoned_time(zones, zone, target)?;
        if t < now {
            zoned_time(zones, zone, target + 86400000)?
        } else {
            t
        }
    };
    (-62167219200000..=253402300799999)
        .contains(&at)
        .then(|| iso_text(at))
}
fn all_models(s: &str) -> bool {
    let a = tail(s, 3);
    prefix(s, "all") && skip(a).len() < a.len() && skip(a).eq_ignore_ascii_case("models")
}
fn claude_line(s: &str, now: i64, checked: &str, zones: &[Transition]) -> Option<Window> {
    let session = prefix(s, "current session:");
    let (scope, rest) = if session {
        (None, tail(s, 16))
    } else {
        if !prefix(s, "current week") {
            return None;
        }
        let a = skip(tail(s, 12)).strip_prefix('(')?;
        let (scope, rest) = a.split_once(')')?;
        if scope.is_empty() {
            return None;
        }
        (Some(trim(scope)), rest.strip_prefix(':')?)
    };
    let a = skip(rest);
    let n = number_len(a);
    let x = left(a, n).parse::<f64>().ok()?;
    if x > 1000. {
        return None;
    }
    let used = skip(tail(a, n).strip_prefix('%')?);
    if !prefix(used, "used") {
        return None;
    }
    let end = skip(tail(used, 4));
    let time = if end.is_empty() {
        ""
    } else {
        let value = trim(end.strip_prefix(['·', '•', '|'])?);
        if value.is_empty() || value.contains(['\r', '\u{2028}', '\u{2029}']) {
            return None;
        }
        value
    };
    let mut w = window(
        if session { "five_hour" } else { "seven_day" },
        Some(if session { 300 } else { 10080 }),
        x,
        checked,
    );
    if let Some(t) = scope.filter(|t| !all_models(t)) {
        w.scope = Some(clipped(t, 40))
    }
    if !time.is_empty() {
        w.resets = parse_reset_text(time, now, zones);
        if w.resets.is_none() {
            w.reset_text = Some(clipped(time, 120))
        }
    }
    Some(w)
}
pub fn parse_claude_usage(text: &str, now: i64, zones: &[Transition]) -> Vec<Window> {
    let checked = iso_text(now);
    let mut out = Vec::new();
    for line in text.split('\n') {
        if let Some(w) = claude_line(trim(line), now, &checked, zones) {
            out.push(w);
            if out.len() == 12 {
                break;
            }
        }
    }
    out
}

// Additional V8 forms used by older records, under TZ=UTC.
fn unsigned(s: &str) -> Option<i64> {
    if s.is_empty() || digits(s) != s.len() {
        return None;
    }
    s.parse().ok()
}
fn pair(s: &str) -> Option<i64> {
    if s.len() < 2 {
        return None;
    }
    unsigned(left(s, 2))
}
fn zone_minutes(s: &str) -> Option<i64> {
    if s.is_empty() || s.eq_ignore_ascii_case("z") {
        return Some(0);
    }
    if !s.starts_with(['+', '-']) || !(s.len() == 5 || s.len() == 6 && s.as_bytes()[3] == b':') {
        return None;
    }
    let h = pair(tail(s, 1))?;
    let m = pair(tail(s, s.len() - 2))?;
    if h > 23 || m > 59 {
        return None;
    }
    Some((h * 60 + m) * if s.starts_with('-') { -1 } else { 1 })
}
fn iso_parse(raw: &str) -> Option<i64> {
    if let Some(ms) = isotime::iso_parse(raw) {
        return Some(ms);
    }
    let s = trim(raw);
    if raw.len() != s.len() && prefix(tail(s, 10), "t") {
        return None;
    }
    if s.len() <= 4 {
        let n = unsigned(s)?;
        let (y, m) = match n {
            _ if s.len() == 4 => (n, 1),
            1..=12 => (2001, n),
            13..=31 => return None,
            0..=49 => (n + 2000, 1),
            50..=99 => (n + 1900, 1),
            _ => (n, 1),
        };
        return Some(days_from_civil(y, m, 1) * 86400000);
    }
    let y = unsigned(left(s, 4))?;
    if !tail(s, 4).starts_with('-') {
        return None;
    }
    let m = pair(tail(s, 5))?;
    if !(1..=12).contains(&m) {
        return None;
    }
    if s.len() == 7 {
        return Some(days_from_civil(y, m, 1) * 86400000);
    }
    let day = isotime::iso_parse(left(s, 10))?;
    if s.len() == 10 || tail(s, 10).eq_ignore_ascii_case("z") {
        return Some(day);
    }
    if !tail(s, 10).starts_with(['t', 'T', ' ']) || !tail(s, 13).starts_with(':') {
        return None;
    }
    let h = pair(tail(s, 11))?;
    let mi = pair(tail(s, 14))?;
    let (mut sec, mut ms, mut pos) = (0, 0, 16);
    if tail(s, pos).starts_with(':') {
        sec = pair(tail(s, 17))?;
        pos = 19;
        if tail(s, pos).starts_with('.') {
            let f = tail(s, 20);
            let n = digits(f);
            if h == 24 && left(f, n).bytes().any(|b| b != b'0') {
                return None;
            }
            ms = unsigned(left(f, n.min(3)))?
                * match n {
                    1 => 100,
                    2 => 10,
                    _ => 1,
                };
            pos = 20 + n;
        }
    }
    if h > 24 || mi > 59 || sec > 59 || h == 24 && (mi + sec + ms != 0) {
        return None;
    }
    let off = zone_minutes(tail(s, pos))?;
    Some(day + ((h * 60 + mi - off) * 60 + sec) * 1000 + ms)
}

pub struct FailureText {
    pub key: String,
    pub message: String,
}
pub fn failure_text(reason: Failure) -> FailureText {
    match reason {
        Failure::GrokUsageMissing => FailureText {
            key: "wireEngine.limit.grokUsageMissing".into(),
            message: "사용량 모름 · 응답에 사용 비율 없음".into(),
        },
        Failure::AgyQuotaMissing => FailureText {
            key: "wireEngine.limit.agyQuotaMissing".into(),
            message: "사용량 모름 · agy 한도 출력을 읽지 못함".into(),
        },
    }
}
