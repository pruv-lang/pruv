#![allow(dead_code)]
// LMAP-VC installfail hand Rust: the structure-matched reference for root.pruv (same functions, loops and allocation spots).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Fine, Download, Execute, Timeout, Cancel }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key { Plain, Cancel, CancelPolicy, Execute, ExecutePolicy, Timeout, TimeoutPolicy, DownloadCurl, DownloadCurlPolicy, Download, DownloadPolicy }
#[derive(Clone, Debug)]
pub struct Detail { pub detail: String, pub key: Key, pub lines: String, pub command: Option<String> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manual { Unix, Windows, UseNpm }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Receiving, Installing }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End { Fine, Cancel, Timeout, Error }
#[derive(Clone, Debug)]
pub struct Ended { pub why: End, pub code: Option<i64>, pub tail: String }
#[derive(Clone, Debug)]
pub struct InstallOut { pub ok: bool, pub kind: Kind, pub detail: String, pub lines: String, pub raw: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why { Same, Busy, Permission }
#[derive(Clone, Debug)]
pub struct Pair { pub key: String, pub value: String }
#[derive(Clone, Debug)]
pub struct NotFound { pub detail: String, pub line: String }

pub fn manual_pick(npm: bool, sourced: bool, windows: bool) -> Manual {
    if !npm && !sourced { return Manual::UseNpm; }
    if windows { return Manual::Windows; }
    Manual::Unix
}

pub fn snap_tail(tail: &str, omission: bool) -> String {
    if !omission { return tail.to_owned(); }
    let mut merged = String::with_capacity(tail.len() + 32);
    merged.push_str(tail);
    merged.push_str("\n…(일부 출력 생략)");
    if utf16_units(&merged) <= display_utf16_max() { return merged; }
    trim_utf16_tail(&merged)
}

fn fold(c: u8) -> u8 { if c >= 65 && c <= 90 { c + 32 } else { c } }

fn has_ci(t: &str, lit: &str) -> bool {
    let b = t.as_bytes();
    let w = lit.as_bytes();
    let n = b.len();
    let m = w.len();
    if m > n { return false; }
    let mut i = 0;
    while i + m <= n {
        let mut k = 0;
        while k < m {
            if fold(b[i + k]) != w[k] { break; }
            k += 1;
        }
        if k == m { return true; }
        i += 1;
    }
    false
}

fn policy_text(t: &str) -> bool {
    has_ci(t, "executionpolicy") || has_ci(t, "running scripts is disabled") || has_ci(t, "pssecurityexception")
        || has_ci(t, "applocker") || has_ci(t, "application control") || has_ci(t, "wdac") || has_ci(t, "0x800704ec")
        || has_ci(t, "blocked by your organization") || has_ci(t, "schannel") || has_ci(t, "ssl certificate problem")
        || has_ci(t, "curl: (60)") || has_ci(t, "curl: (35)") || has_ci(t, "proxy authentication") || has_ci(t, "407 proxy")
        || has_ci(t, "access is denied")
}

fn exec_policy_text(t: &str) -> bool {
    has_ci(t, "executionpolicy") || has_ci(t, "running scripts is disabled") || has_ci(t, "pssecurityexception")
        || has_ci(t, "cannot be loaded because running scripts") || has_ci(t, "unauthorizedaccess")
}

fn busy_text(t: &str) -> bool {
    has_ci(t, "ebusy") || has_ci(t, "being used by another process") || has_ci(t, "sharing violation")
}

fn permission_text(t: &str) -> bool {
    has_ci(t, "eacces") || has_ci(t, "eperm") || has_ci(t, "permission denied")
}

pub fn policy_hit(raw_tails: &[String]) -> bool {
    let n = raw_tails.len();
    let mut i = 0;
    while i < n {
        if policy_text(&raw_tails[i]) { return true; }
        i += 1;
    }
    false
}

pub fn exec_policy_hit(raw_tails: &[String]) -> bool {
    let n = raw_tails.len();
    let mut i = 0;
    while i < n {
        if exec_policy_text(&raw_tails[i]) { return true; }
        i += 1;
    }
    false
}

fn joined(sep: u8, s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 1);
    out.push(sep as char);
    out.push_str(s);
    out
}

fn push_head(mut out: String, kind: Kind) -> String {
    match kind {
        Kind::Download => out.push_str("받기 실패."),
        Kind::Execute => out.push_str("실행 실패."),
        Kind::Timeout => out.push_str("설치가 10분을 넘겼어."),
        Kind::Cancel => out.push_str("설치를 취소했어."),
        Kind::Fine => {}
    }
    out
}

fn key_of(kind: Kind, hit: bool, curl: bool) -> Key {
    match kind {
        Kind::Fine => Key::Plain,
        Kind::Cancel => if hit { Key::CancelPolicy } else { Key::Cancel },
        Kind::Execute => if hit { Key::ExecutePolicy } else { Key::Execute },
        Kind::Timeout => if hit { Key::TimeoutPolicy } else { Key::Timeout },
        Kind::Download => {
            if curl { return if hit { Key::DownloadCurlPolicy } else { Key::DownloadCurl }; }
            if hit { Key::DownloadPolicy } else { Key::Download }
        }
    }
}

pub fn detail_of(kind: Kind, tail: &str, raw_tails: &[String], fallback: Option<&str>, manual: &str) -> Detail {
    let hit = policy_hit(raw_tails);
    let mut lines = String::new();
    let mut curl = false;
    if kind == Kind::Execute {
        let extra = last_lines(tail, 3);
        if !extra.is_empty() { lines = joined(b'\n', &extra); }
    } else if kind == Kind::Download || kind == Kind::Timeout {
        let extra = last_lines(tail, 1);
        if !extra.is_empty() {
            lines = joined(b' ', &extra);
        } else if let Some(f) = fallback {
            if !f.is_empty() && f.len() <= 100_000_000 {
                lines = joined(b' ', f);
                curl = kind == Kind::Download;
            }
        }
    }
    let mut detail = String::with_capacity(lines.len() + 40);
    detail = push_head(detail, kind);
    detail.push_str(&lines);
    let mut command = None;
    if hit {
        detail.push_str(" 회사 컴퓨터면 관리자가 허용한 설치 방법을 써 줘. 직접 설치: ");
        detail.push_str(manual);
        if kind != Kind::Fine && !manual.is_empty() { command = Some(manual.to_owned()); }
    }
    if curl { lines = String::new(); }
    // Lair picks the policy key on `command ?`, so an empty install command keeps the plain key (the suffix stays).
    Detail { detail, key: key_of(kind, hit && !manual.is_empty(), curl), lines, command }
}

pub fn quote_win_arg(arg: &str) -> String {
    if !arg.is_empty() && !needs_quote(arg) { return arg.to_owned(); }
    let b = arg.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n * 2 + 2);
    out.push('"');
    let mut start = 0;
    let mut slashes = 0;
    let mut i = 0;
    while i < n {
        let c = b[i];
        if c == b'"' {
            out.push_str(&arg[start..i]);
            out = push_slashes(out, slashes + 1);
            start = i;
            slashes = 0;
        } else if c == b'\\' {
            slashes += 1;
        } else {
            slashes = 0;
        }
        i += 1;
    }
    out.push_str(&arg[start..n]);
    out = push_slashes(out, slashes);
    out.push('"');
    out
}

fn push_slashes(mut out: String, count: usize) -> String {
    let mut k = 0;
    while k < count { out.push('\\'); k += 1; }
    out
}

fn needs_quote(arg: &str) -> bool {
    let b = arg.as_bytes();
    let n = b.len();
    let mut i = 0;
    while i < n {
        if b[i] == b'"' { return true; }
        if space_width(arg, i) > 0 { return true; }
        i += 1;
    }
    false
}

pub fn file_replaced(size: u64, pos: u64, dev: u64, ino: u64, track_dev: u64, track_ino: u64) -> bool {
    if size < pos { return true; }
    if dev != track_dev || ino != track_ino { return true; }
    false
}

pub fn phase_of_stage(stage: &str) -> Phase {
    if stage == "execute" { Phase::Installing } else { Phase::Receiving }
}

pub fn map_windows_kind(why: End, code: Option<i64>, stage: &str) -> Kind {
    if why == End::Cancel { return Kind::Cancel; }
    if why == End::Timeout { return Kind::Timeout; }
    if why == End::Fine && code == Some(0) { return Kind::Fine; }
    if stage == "download" || stage.is_empty() { return Kind::Download; }
    Kind::Execute
}

pub fn plan_result(ended: &Ended) -> InstallOut {
    if ended.why == End::Cancel {
        return InstallOut { ok: false, kind: Kind::Cancel, detail: "업데이트를 취소했어.".to_owned(), lines: String::new(), raw: false };
    }
    if ended.why == End::Timeout {
        return InstallOut { ok: false, kind: Kind::Timeout, detail: "업데이트가 10분을 넘겼어.".to_owned(), lines: String::new(), raw: false };
    }
    if ended.why == End::Fine && ended.code == Some(0) {
        return InstallOut { ok: true, kind: Kind::Fine, detail: String::new(), lines: String::new(), raw: false };
    }
    let extra = last_lines(&ended.tail, 3);
    let mut lines = String::new();
    if !extra.is_empty() { lines = joined(b'\n', &extra); }
    let mut detail = String::with_capacity(lines.len() + 16);
    detail.push_str("실행 실패.");
    detail.push_str(&lines);
    InstallOut { ok: false, kind: Kind::Execute, detail, lines, raw: true }
}

pub fn classify_update(ok: bool, kind: Kind, raw: Option<&str>, tail: &str, detail: &str) -> Why {
    if ok || kind == Kind::Cancel || kind == Kind::Timeout { return Why::Same; }
    let mut busy = false;
    let mut permission = false;
    if let Some(r) = raw { busy = busy_text(r); permission = permission_text(r); }
    if busy || busy_text(tail) || busy_text(detail) { return Why::Busy; }
    if permission || permission_text(tail) || permission_text(detail) { return Why::Permission; }
    Why::Same
}

fn ci_eq(a: &str, b: &str) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    let n = x.len();
    if n != y.len() { return false; }
    let mut i = 0;
    while i < n {
        if fold(x[i]) != fold(y[i]) { return false; }
        i += 1;
    }
    true
}

fn shadowed(extra: &[Pair], key: &str, from: usize) -> bool {
    let n = extra.len();
    let mut j = from;
    while j < n {
        let other: &str = &extra[j].key;
        if other != key && ci_eq(other, key) { return true; }
        j += 1;
    }
    false
}

fn find_key(list: &[Pair], key: &str) -> Option<usize> {
    let n = list.len();
    let mut i = 0;
    while i < n {
        if list[i].key == key { return Some(i); }
        i += 1;
    }
    None
}

fn pair_of(key: &str, value: &str) -> Pair { Pair { key: key.to_owned(), value: value.to_owned() } }

pub fn merge_env(base: &[Pair], extra: &[Pair], windows: bool) -> Vec<Pair> {
    let nb = base.len();
    let ne = extra.len();
    let mut out = Vec::with_capacity(nb + ne);
    let mut i = 0;
    while i < nb {
        let key: &str = &base[i].key;
        if !(windows && shadowed(extra, key, 0)) {
            match find_key(extra, key) {
                Some(j) => out.push(pair_of(key, &extra[j].value)),
                None => out.push(pair_of(key, &base[i].value)),
            }
        }
        i += 1;
    }
    let mut j = 0;
    while j < ne {
        let key: &str = &extra[j].key;
        if !(windows && shadowed(extra, key, j + 1)) {
            let mut placed = false;
            if find_key(base, key).is_some() { placed = !(windows && shadowed(extra, key, 0)); }
            if !placed { out.push(pair_of(key, &extra[j].value)); }
        }
        j += 1;
    }
    out
}

pub fn not_found(tail: &str, label: &str) -> NotFound {
    let one = last_lines(tail, 1);
    let mut line = String::new();
    if !one.is_empty() { line = joined(b' ', &one); }
    let mut detail = String::with_capacity(label.len() + line.len() + 80);
    detail.push_str(label);
    detail.push_str(" 설치기는 끝났지만 실행 파일을 찾지 못했어.");
    detail.push_str(&line);
    NotFound { detail, line }
}

// JS whitespace (the `\s` set), copied from bench/l3/ghwatch (schedtext) with wide = false.
fn space_width(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

// ---- Copied unchanged from bench/l3/ansitail/hand/ansitail.rs (next, display_utf16_max, tail_start, utf16_units, trim_utf16_tail, last_lines).
// End of the character starting at boundary i.
fn next(s: &str, i: usize) -> usize
{
  let mut j = i + 1;
  while j < s.len() && !s.is_char_boundary(j)
  {
    j = j + 1;
  }
  return j;
}

pub fn display_utf16_max() -> usize { 8000 }

fn tail_start(text: &str, budget: usize) -> usize {
    if text.len() <= budget { return 0; }
    let mut end = text.len();
    let mut left = budget;
    while end > 0 && left > 0 {
        let mut start = end - 1;
        while start > 0 && !text.is_char_boundary(start) { start -= 1; }
        let mut units = 1;
        if end - start == 4 { units = 2; }
        if units > left { break; }
        left -= units;
        end = start;
    }
    end
}

fn utf16_units(text: &str) -> usize {
    let mut i = 0;
    let mut units = 0;
    while i < text.len() {
        let j = next(text, i);
        units += 1;
        if j - i == 4 { units += 1; }
        i = j;
    }
    units
}

pub fn trim_utf16_tail(text: &str) -> String {
    let start = tail_start(text, display_utf16_max());
    text[start..].to_owned()
}

pub fn last_lines(text: &str, count: i64) -> String {
    if count == 0 { return String::new(); }
    let bytes = text.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'\n' && text.is_char_boundary(end - 1) { end -= 1; }
    let mut start = end;
    let mut left = count;
    while start > 0 {
        if bytes[start - 1] == b'\n' && text.is_char_boundary(start) {
            if left == 1 { return text[start..end].to_owned(); }
            left -= 1;
        }
        start -= 1;
    }
    text[..end].to_owned()
}
