//! LMAP-WN hand Rust: Lair dc75b4738 src/remote/phone-shapes.ts attentionOf (1508-1531), attentionDiffers (1500-1502),
//! ATTENTION_KIND (167-171), cut (37), firstLine (39-42), put (44-46), putI18n (49-52), scrubWireArgs (1187-1189), scrub
//! (1191-1213) and src/shared/i18n/wire.ts isWireText (39-46). Same types, fns and loops as root.pruv. `attention_of` writes
//! the `JSON.stringify` text of the Lair `Json` object in one pass into one reserved `String` (keys in insertion order).
//! Copied read-only from bench/l3/delegview (LMAP-WJ): the byte scan helpers, `scrub`, `cut`, `first_line`, the writer,
//! `put_i18n`, `spush`, `push_first`. Bytes are u8, positions and counts usize.

// A WireText arg value: the host tags `typeof` and writes a number as JS `String(n)` (GAPFIX16-S4: no f64 payload enum).
pub enum ArgVal { Str(String), Num(String), Other }

pub struct WireArg { pub name: String, pub value: ArgVal }

// `args` is `Option<Vec<WireArg>>` in Rust; an Option<Vec<_>> field in an entry record is refused (GAPFIX11-D1).
pub struct WireText { pub key: String, pub has_args: bool, pub args: Vec<WireArg> }

#[derive(Clone, Copy)]
pub enum AKind { Approval, Question, Failed, Unknown, Held, Result, Delegation, Plan, Checks, Schedule, Sync, Budget, BrowserWait }
#[derive(Clone, Copy)]
pub enum ApKind { Command, FileChange, Question, Elicitation, BrowserOrigin, BrowserHandoff, BrowserAction, McpTool, AppAction }
#[derive(Clone, Copy)]
pub enum COutcome { Pass, Fail }
// `number` is a GitHub PR number (positive): usize, never u32 (LMAPWB-G1).
pub struct Checks { pub number: usize, pub outcome: COutcome }
pub struct Ap { pub id: String, pub attempt_id: String, pub kind: ApKind, pub command: Option<String>, pub cwd: String, pub reason: Option<String>, pub origin: Option<String> }
pub struct Item {
    pub key: String, pub kind: AKind, pub session_id: String, pub session_title: String, pub turn_id: Option<String>, pub queue_item_id: Option<String>,
    pub request: Option<String>, pub request_i18n: Option<WireText>, pub detail: String, pub detail_i18n: Option<WireText>, pub at: String, pub count: Option<usize>,
    pub approval: Option<Ap>, pub approval_id: Option<String>, pub delegation_id: Option<String>, pub checks: Option<Checks>,
}

fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

/// UTF-8 width of the char whose lead byte is c, clipped to the bytes that remain.
fn width(c: u8, room: usize) -> usize {
    let w = if c >= 240 { 4 } else if c >= 224 { 3 } else if c >= 192 { 2 } else { 1 };
    w.min(room)
}

/// JS `.length`: UTF-16 units of a UTF-8 text.
fn units(t: &str) -> usize {
    t.chars().map(char::len_utf16).sum()
}

/// JS `trim()`.
fn trimmed(t: &str) -> &str {
    let b = t.as_bytes();
    let mut lo = 0;
    while lo < b.len() {
        let w = space_at(b, lo);
        if w == 0 { break; }
        lo += w;
    }
    let mut hi = b.len();
    while hi > lo {
        let w = space_before(b, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    &t[lo..hi]
}

/// text.length > max ? `${text.slice(0, max - 1)}…` : text. A cut inside a surrogate pair gives U+FFFD (KD-TN1).
fn cut(text: &str, max: usize) -> String {
    if units(text) <= max { return text.to_string(); }
    let b = text.as_bytes();
    let end = max - 1;
    let (mut used, mut off, mut split) = (0, 0, false);
    while off < b.len() {
        if used == end { break; }
        let w = width(b[off], b.len() - off);
        if w == 4 {
            if used + 1 == end { split = true; break; }
            used += 2;
        } else { used += 1; }
        off += w;
    }
    let mut out = text[..off].to_string();
    if split { out.push('\u{FFFD}'); }
    out.push('…');
    out
}

fn has_bold(t: &str) -> bool {
    t.as_bytes().windows(2).any(|w| w == b"**")
}

/// Copy of t without every non-overlapping `**` (left to right).
fn unbold(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::new();
    let (mut run, mut i) = (0, 0);
    while i < b.len() {
        if i + 1 < b.len() && b[i] == b'*' && b[i + 1] == b'*' {
            out.push_str(&t[run..i]);
            i += 2;
            run = i;
        } else { i += 1; }
    }
    out.push_str(&t[run..]);
    out
}

/// Byte count of the markdown prefix `#{1,6}\s+`, `[-*>]\s+` or `\d+\.\s+` of a trimmed line, 0 if none.
fn md_prefix(t: &[u8]) -> usize {
    let n = t.len();
    if n == 0 { return 0; }
    let c = t[0];
    let mut k = 0;
    if c == b'#' {
        while k < n && k < 7 && t[k] == b'#' { k += 1; }
        if k > 6 { return 0; }
    } else if c == b'-' || c == b'*' || c == b'>' {
        k = 1;
    } else if c.is_ascii_digit() {
        while k < n && t[k].is_ascii_digit() { k += 1; }
        if k >= n || t[k] != b'.' { return 0; }
        k += 1;
    } else { return 0; }
    if k >= n { return 0; }
    if space_at(t, k) == 0 { return 0; }
    while k < n {
        let w = space_at(t, k);
        if w == 0 { break; }
        k += w;
    }
    k
}

fn stripped(line: &str) -> &str {
    &line[md_prefix(line.as_bytes())..]
}

/// firstLine: the first non-blank line without its markdown mark and `**`, cut to max units.
fn first_line(text: &str, max: usize) -> String {
    for raw in text.split('\n') {
        let line = trimmed(raw);
        if !line.is_empty() {
            let body = stripped(line);
            if has_bold(body) { return cut(trimmed(&unbold(body)), max); }
            return cut(trimmed(body), max);
        }
    }
    String::new()
}

/// PATH_START lookbehind: start of text or one of white space, " ' ( : = [ , right before p.
fn behind_ok(t: &[u8], p: usize) -> bool {
    p == 0 || matches!(t[p - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') || space_before(t, 0, p) > 0
}

/// [A-Za-z][A-Za-z0-9+.-]*:// starting at p.
fn scheme_at(t: &[u8], p: usize) -> bool {
    if !t[p].is_ascii_alphabetic() { return false; }
    let mut j = p + 1;
    while j < t.len() && (t[j].is_ascii_alphanumeric() || matches!(t[j], b'+' | b'.' | b'-')) { j += 1; }
    j + 2 < t.len() && &t[j..j + 3] == b"://"
}

/// One of: scheme://, X:/ or X:\, two backslashes, ~/, or / followed by a non-space.
fn path_at(t: &[u8], p: usize) -> bool {
    let c = t[p];
    if c.is_ascii_alphabetic() {
        return scheme_at(t, p) || (p + 2 < t.len() && t[p + 1] == b':' && matches!(t[p + 2], b'/' | b'\\'));
    }
    match c {
        b'\\' => p + 1 < t.len() && t[p + 1] == b'\\',
        b'~' => p + 1 < t.len() && t[p + 1] == b'/',
        b'/' => p + 1 < t.len() && space_at(t, p + 1) == 0,
        _ => false,
    }
}

fn find_start(t: &str) -> Option<usize> {
    let b = t.as_bytes();
    (0..b.len()).find(|&p| behind_ok(b, p) && path_at(b, p))
}

/// Index of the closing char for a path that starts at p inside ( ) with nesting, or inside matching quotes.
fn close_end(t: &str, p: usize, q: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &c) in t.as_bytes().iter().enumerate().skip(p) {
        if q == b')' {
            if c == b'(' { depth += 1; }
            else if c == b')' {
                if depth == 0 { return Some(i); }
                depth -= 1;
            }
        } else if c == q { return Some(i); }
    }
    None
}

/// head = text before p with trailing white space and " ' ( : = [ , removed.
fn head_end(t: &[u8], p: usize) -> usize {
    let mut e = p;
    while e > 0 {
        let sb = space_before(t, 0, e);
        if sb > 0 { e -= sb; }
        else if matches!(t[e - 1], b'"' | b'\'' | b'(' | b':' | b'=' | b'[' | b',') { e -= 1; }
        else { return e; }
    }
    e
}

/// scrub: cut paths and addresses out of free text (at most 20 passes).
fn scrub(text: &str) -> String {
    let mut out = text.to_string();
    for _ in 0..20 {
        let Some(p) = find_start(&out) else { return out };
        let q = match p.checked_sub(1).map(|i| out.as_bytes()[i]) {
            Some(b'(') => Some(b')'),
            Some(b @ (b'"' | b'\'')) => Some(b),
            _ => None,
        };
        if let Some(end) = q.and_then(|q| close_end(&out, p, q)) {
            out = format!("{}경로는 그 컴퓨터에서 확인{}", &out[..p], &out[end..]);
            continue;
        }
        let h = head_end(out.as_bytes(), p);
        let sep = if h > 0 { " " } else { "" };
        return format!("{}{sep}(경로·주소는 그 컴퓨터에서 확인해 줘)", &out[..h]);
    }
    out
}

fn hex_digit(v: u8) -> char { char::from(b"0123456789abcdef"[usize::from(v)]) }

/// Appends the body of `JSON.stringify(text)`: runs copied whole, `"` `\` and controls escaped.
fn push_escaped(out: &mut String, text: &str) {
    let mut run = 0;
    for (k, &c) in text.as_bytes().iter().enumerate() {
        if c >= 0x20 && c != b'"' && c != b'\\' { continue; }
        out.push_str(&text[run..k]);
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0a => out.push_str("\\n"),
            0x0c => out.push_str("\\f"),
            0x0d => out.push_str("\\r"),
            _ => { out.push_str("\\u00"); out.push(hex_digit(c >> 4)); out.push(hex_digit(c & 15)); }
        }
        run = k + 1;
    }
    out.push_str(&text[run..]);
}

// Output bound: a push that would pass 2^39 bytes is dropped (out of the judged range; root.pruv proves its pushes this way).
const CAP: usize = 1 << 39;

fn lit(out: &mut String, s: &str) {
    if out.len() + s.len() <= CAP { out.push_str(s); }
}

// A JSON string value: quotes and the JSON.stringify body.
fn text_val(out: &mut String, v: &str) {
    if out.len() + 6 * v.len() + 8 <= CAP {
        out.push('"');
        push_escaped(out, v);
        out.push('"');
    }
}

// Decimal digits of a count through a 20-byte stack buffer.
fn uint_val(out: &mut String, n: usize) {
    if out.len() + 20 > CAP { return; }
    let mut buf = [0u8; 20];
    let mut k = buf.len();
    let mut v = n;
    loop {
        k -= 1;
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    out.push_str(std::str::from_utf8(&buf[k..]).unwrap());
}

// put: the key only when the value is there (undefined / null are None).
fn put(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); text_val(out, t); }
}

fn put_uint(out: &mut String, key: &str, v: Option<usize>) {
    if let Some(n) = v { lit(out, key); uint_val(out, n); }
}

// A scrubbed JSON string value; a text past the domain of `scrub` (1e6 bytes) writes "" (out of the judged range).
const SCRUB_CAP: usize = 1_000_000;

fn scrubbed_val(out: &mut String, t: &str) {
    if t.len() <= SCRUB_CAP { text_val(out, &scrub(t)); } else { lit(out, "\"\""); }
}

// Number.isFinite on the host's `String(n)` text.
fn finite(t: &str) -> bool {
    t != "NaN" && t != "Infinity" && t != "-Infinity"
}

// isWireText after the host's typeof reads: a non-empty key of at most 200 UTF-16 units, every arg a string or a finite number.
fn is_wire_text(w: &WireText) -> bool {
    if w.key.is_empty() || units(&w.key) > 200 { return false; }
    if !w.has_args { return true; }
    w.args.iter().all(|a| match &a.value {
        ArgVal::Str(_) => true,
        ArgVal::Num(t) => finite(t),
        ArgVal::Other => false,
    })
}

// One arg; with `scrub_args` a string value goes through `scrub` (scrubWireArgs), a number stays.
fn push_arg(out: &mut String, a: &WireArg, scrub_args: bool) {
    text_val(out, &a.name);
    lit(out, ":");
    match &a.value {
        ArgVal::Str(t) => if scrub_args { scrubbed_val(out, t) } else { text_val(out, t) },
        ArgVal::Num(t) => lit(out, t),
        ArgVal::Other => {}
    }
}

// putI18n(target, outKey, source, field, scrubArgs): `key` is `,"<outKey>I18n":`.
fn put_i18n(out: &mut String, key: &str, v: &Option<WireText>, scrub_args: bool) {
    let Some(w) = v else { return };
    if !is_wire_text(w) { return; }
    lit(out, key);
    lit(out, "{\"key\":");
    text_val(out, &w.key);
    if w.has_args {
        lit(out, ",\"args\":{");
        for (i, a) in w.args.iter().enumerate() {
            if i > 0 { lit(out, ","); }
            push_arg(out, a, scrub_args);
        }
        lit(out, "}");
    }
    lit(out, "}");
}

// Summary builder: a push that would pass 1e6 bytes (the domain of `cut`) is dropped (out of the judged range).
const SUMMARY_CAP: usize = 1_000_000;

fn spush(s: &mut String, t: &str) {
    if s.len() + t.len() <= SUMMARY_CAP { s.push_str(t); }
}

// firstLine(t, max) pushed to a summary; a `t` past the domain of `first_line` (1e6 bytes) pushes nothing.
fn push_first(s: &mut String, t: &str, max: usize) {
    if t.len() <= SUMMARY_CAP { spush(s, &first_line(t, max)); }
}

// putScrubbed: a text value goes through `scrub` (the field type is Option<String>).
fn put_scrubbed(out: &mut String, key: &str, v: &Option<String>) {
    if let Some(t) = v { lit(out, key); scrubbed_val(out, t); }
}

// ATTENTION_KIND[kind] ?? kind, pushed to the summary (schedule / sync / browser-wait have no label: the raw kind text).
fn push_kind_label(s: &mut String, k: AKind) {
    spush(s, match k {
        AKind::Approval => "승인", AKind::Question => "질문", AKind::Failed => "실패", AKind::Unknown => "결과 불명", AKind::Held => "멈춘 대기",
        AKind::Result => "새 결과", AKind::Delegation => "위임 승인", AKind::Plan => "계획 승인", AKind::Checks => "검사 결과", AKind::Budget => "예산 한도",
        AKind::Schedule => "schedule", AKind::Sync => "sync", AKind::BrowserWait => "browser-wait",
    });
}

fn push_kind(out: &mut String, k: AKind) {
    lit(out, match k {
        AKind::Approval => "\"approval\"", AKind::Question => "\"question\"", AKind::Failed => "\"failed\"", AKind::Unknown => "\"unknown\"",
        AKind::Held => "\"held\"", AKind::Result => "\"result\"", AKind::Delegation => "\"delegation\"", AKind::Plan => "\"plan\"",
        AKind::Checks => "\"checks\"", AKind::Schedule => "\"schedule\"", AKind::Sync => "\"sync\"", AKind::Budget => "\"budget\"",
        AKind::BrowserWait => "\"browser-wait\"",
    });
}

// The approval kind as the phone sees it: mcp-tool, and app-action on a connection that is not structured, fold to command.
fn push_ap_kind(out: &mut String, k: ApKind, structured: bool) {
    lit(out, match k {
        ApKind::Command => "\"command\"", ApKind::FileChange => "\"file-change\"", ApKind::Question => "\"question\"",
        ApKind::Elicitation => "\"elicitation\"", ApKind::BrowserOrigin => "\"browser-origin\"", ApKind::BrowserHandoff => "\"browser-handoff\"",
        ApKind::BrowserAction => "\"browser-action\"", ApKind::McpTool => "\"command\"",
        ApKind::AppAction => if structured { "\"app-action\"" } else { "\"command\"" },
    });
}

fn is_handoff(k: ApKind) -> bool { matches!(k, ApKind::BrowserHandoff) }

fn is_browser_wait(k: AKind) -> bool { matches!(k, AKind::BrowserWait) }

fn is_app_action(k: ApKind) -> bool { matches!(k, ApKind::AppAction) }

// `item.approval?.kind === 'browser-handoff'`.
fn handoff_of(a: &Option<Ap>) -> bool {
    match a { Some(x) => is_handoff(x.kind), None => false }
}

// The detail the phone gets for a browser handoff on a phone that does not announce browser-approvals:
// `브라우저 넘겨받기 · ${firstLine(scrub(reason ?? detail ?? ''), 150)} · 이 컴퓨터의 Lair 앱에서 해 줘`.
fn handoff_detail(a: &Option<Ap>, detail: &str) -> String {
    let mut s = String::new();
    spush(&mut s, "브라우저 넘겨받기 · ");
    match a {
        Some(x) => match &x.reason {
            Some(r) => push_scrubbed_first(&mut s, r, 150),
            None => push_scrubbed_first(&mut s, detail, 150),
        },
        None => push_scrubbed_first(&mut s, detail, 150),
    }
    spush(&mut s, " · 이 컴퓨터의 Lair 앱에서 해 줘");
    s
}

// firstLine(scrub(t), max) pushed to the text; a `t` past the domain of `scrub` (1e6 bytes) pushes nothing.
fn push_scrubbed_first(s: &mut String, t: &str, max: usize) {
    if t.len() <= SUMMARY_CAP { push_first(s, &scrub(t), max); }
}

// The summary: cut(`${label}: ${sessionTitle}${detail ? ` · ${firstLine(detail, 120)}` : ''}`).
fn attention_summary(item: &Item, detail: &str) -> String {
    let mut s = String::new();
    push_kind_label(&mut s, item.kind);
    spush(&mut s, ": ");
    spush(&mut s, &item.session_title);
    if !detail.is_empty() {
        spush(&mut s, " · ");
        push_first(&mut s, detail, 120);
    }
    cut(&s, 200)
}

// The members up to and including `summary`; `detail` is the text the phone gets (raw, scrubbed or the handoff text).
fn push_head(out: &mut String, item: &Item, detail: &str) {
    lit(out, "{\"key\":");
    text_val(out, &item.key);
    lit(out, ",\"kind\":");
    push_kind(out, item.kind);
    lit(out, ",\"sessionId\":");
    text_val(out, &item.session_id);
    lit(out, ",\"sessionTitle\":");
    text_val(out, &item.session_title);
    lit(out, ",\"detail\":");
    text_val(out, detail);
    lit(out, ",\"at\":");
    text_val(out, &item.at);
    lit(out, ",\"summary\":");
    let summary = attention_summary(item, detail);
    text_val(out, &summary);
}

// The approval member: id, attemptId, kind, cwd, then command / reason / origin when present.
fn push_approval(out: &mut String, a: &Ap, structured: bool) {
    lit(out, ",\"approval\":{\"id\":");
    text_val(out, &a.id);
    lit(out, ",\"attemptId\":");
    text_val(out, &a.attempt_id);
    lit(out, ",\"kind\":");
    push_ap_kind(out, a.kind, structured);
    lit(out, ",\"cwd\":");
    text_val(out, &a.cwd);
    put(out, ",\"command\":", &a.command);
    if is_handoff(a.kind) { put_scrubbed(out, ",\"reason\":", &a.reason); } else { put(out, ",\"reason\":", &a.reason); }
    put(out, ",\"origin\":", &a.origin);
    lit(out, "}");
}

fn push_checks(out: &mut String, c: &Checks) {
    lit(out, ",\"checks\":{\"number\":");
    uint_val(out, c.number);
    match c.outcome {
        COutcome::Pass => lit(out, ",\"outcome\":\"pass\"}"),
        COutcome::Fail => lit(out, ",\"outcome\":\"fail\"}"),
    }
}

// The members after `summary`.
fn push_tail(out: &mut String, item: &Item, structured: bool, browser: bool, scrubbed: bool) {
    put(out, ",\"turnId\":", &item.turn_id);
    put(out, ",\"queueItemId\":", &item.queue_item_id);
    put(out, ",\"request\":", &item.request);
    put_uint(out, ",\"count\":", item.count);
    put(out, ",\"approvalId\":", &item.approval_id);
    put(out, ",\"delegationId\":", &item.delegation_id);
    if !scrubbed { put_i18n(out, ",\"detailI18n\":", &item.detail_i18n, false); }
    else if browser { put_i18n(out, ",\"detailI18n\":", &item.detail_i18n, true); }
    put_i18n(out, ",\"requestI18n\":", &item.request_i18n, false);
    if let Some(a) = &item.approval { push_approval(out, a, structured); }
    if let Some(c) = &item.checks { push_checks(out, c); }
    lit(out, "}");
}

// attentionOf(item, structured, browser): the JSON text of the object the phone gets for one thing to check.
pub fn attention_of(item: &Item, structured: bool, browser: bool) -> String {
    let mut o = String::with_capacity(512 + item.key.len() + item.session_id.len() + 2 * item.session_title.len() + 2 * item.detail.len() + item.at.len());
    let handoff_any = handoff_of(&item.approval);
    let scrubbed = handoff_any || is_browser_wait(item.kind);
    if handoff_any && !browser {
        let d = handoff_detail(&item.approval, &item.detail);
        push_head(&mut o, item, &d);
    } else if scrubbed {
        let d = scrub(&item.detail);
        push_head(&mut o, item, &d);
    } else {
        push_head(&mut o, item, &item.detail);
    }
    push_tail(&mut o, item, structured, browser, scrubbed);
    o
}

// attentionDiffers(items): any waiting app-action approval.
fn app_action_item(item: &Item) -> bool {
    match &item.approval { Some(a) => is_app_action(a.kind), None => false }
}

pub fn attention_differs(items: &[Item]) -> bool {
    let mut i = 0;
    while i < items.len() {
        if app_action_item(&items[i]) { return true; }
        i += 1;
    }
    false
}
