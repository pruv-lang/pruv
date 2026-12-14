//! Hand codecs and the remaining Cow and regex gaps.
//! The const parameter selects the scanner at compile time.
use super::optimized::{self, Fence, Fences};
use regex::Regex;
use serde_json::Value;
use std::{borrow::Cow, sync::LazyLock};

pub fn space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}
fn trim(s: &str) -> &str {
    s.trim_matches(space)
}

const OPEN: &str = "<send_user_message_question_reply>";
const CLOSE: &str = "</send_user_message_question_reply>";
fn parsed(s: &str, en: bool) -> Option<String> {
    let text = if s.starts_with(OPEN) {
        s
    } else if s.as_bytes().first()? <= &32 {
        s.trim_start_matches(space)
    } else {
        return None;
    };
    let inner = text
        .strip_prefix(OPEN)?
        .trim_end_matches(space)
        .strip_suffix(CLOSE)?;
    let value: Value = serde_json::from_str(trim(inner)).ok()?;
    let entries = value
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(std::slice::from_ref(&value));
    if entries.is_empty() {
        return None;
    }
    let mut result = String::new();
    for entry in entries {
        if entry.get("questionItemId").is_some_and(|v| !v.is_string()) {
            return None;
        }
        if !result.is_empty() {
            result.push_str("\n\n")
        }
        result.push_str(if en { "Question: " } else { "질문: " });
        result.push_str(entry.get("question")?.as_str()?);
        result.push_str(if en { "\nAnswer: " } else { "\n답: " });
        result.push_str(entry.get("answer")?.as_str()?);
    }
    Some(result)
}
pub fn prompt(s: &str, en: bool) -> Cow<'_, str> {
    if !s.contains(OPEN) {
        return Cow::Borrowed(s);
    }
    if let Some(text) = parsed(s, en) {
        return Cow::Owned(text);
    }
    Cow::Owned(mixed(s, en, |p, en| {
        if p.starts_with(OPEN) {
            parsed(p, en)
        } else {
            None
        }
    }))
}

pub fn mixed(s: &str, en: bool, parsed: impl Fn(&str, bool) -> Option<String>) -> String {
    s.split("\n\n")
        .map(|p| parsed(p, en).map(Cow::Owned).unwrap_or(Cow::Borrowed(p)))
        .collect::<Vec<_>>()
        .join("\n\n")
}

macro_rules! pattern {
    ($re:literal) => {{
        static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
        &*RE
    }};
}
const MARKS: [&str; 3] = ["LAIR_NEXT", "LAIR_REPORT", "LAIR_MEMORY"];
fn marker(s: &str, prefix: bool) -> Option<usize> {
    if prefix
        && ("<<<".starts_with(s)
            || ["<<<LAIR_NEXT>>>", "<<<LAIR_REPORT>>>", "<<<LAIR_MEMORY>>>"]
                .iter()
                .any(|m| m.starts_with(s)))
    {
        return Some(0);
    }
    let start = s.find("<<<")?;
    let junk = &s[..start];
    if junk.encode_utf16().count() > 4
        || junk.contains("<<")
        || junk
            .chars()
            .any(|c| space(c) || c.is_ascii_alphanumeric() || c == '_' || c == '`')
    {
        return None;
    }
    let name = s[start..].trim_start_matches('<').trim_start_matches(space);
    if prefix {
        MARKS.iter().position(|m| m.starts_with(name))
    } else {
        MARKS
            .iter()
            .position(|m| *m == name.trim_end_matches('>').trim_end_matches(space))
    }
}
fn fence(line: &str, state: &mut Fences) -> bool {
    let Some(&c @ (b'`' | b'~')) = line.as_bytes().first() else {
        return false;
    };
    let n = line.bytes().take_while(|&b| b == c).count();
    if n < 3 {
        return false;
    }
    match state.open {
        None => state.open = Some(Fence { mark: c, width: n }),
        Some(Fence { mark: first, width }) if first == c && n >= width && n == line.len() => {
            state.open = None
        }
        _ => {}
    }
    true
}
fn block_end(lines: &[&str], kind: usize, drop: &mut [bool]) {
    let mut end = 0;
    let mut keep = Vec::new();
    let mut count = 0;
    let mut bulleted = false;
    let mut gap = false;
    for (i, &line) in lines.iter().enumerate() {
        let raw = trim(line);
        match kind {
            0 => {
                if raw.is_empty() {
                    if count > 0 {
                        if !bulleted || count >= 3 {
                            break;
                        }
                        gap = true
                    }
                    continue;
                }
                let bullet = pattern!(r"^(?:[-*•·▪◦]+\s*|\d+[.)]\s+)");
                if gap && !bullet.is_match(raw) {
                    break;
                }
                gap = false;
                let plain = pattern!(r"(?i)</?br\s*/?>").replace_all(raw, " ");
                let plain = trim(&plain);
                if plain.is_empty() {
                    if count > 0 {
                        end = i + 1
                    }
                    continue;
                }
                if count == 0 {
                    bulleted = bullet.is_match(plain)
                }
                let body = bullet.replace(plain, "");
                let body = pattern!(r#"^["'“‘「『]|["'”’」』]$"#).replace_all(&body, "");
                let body = trim(&body);
                if body.is_empty()
                    || body.encode_utf16().count() > 60
                    || body.contains('`')
                    || pattern!(r"^#{1,6}\s").is_match(body)
                {
                    break;
                }
                count += 1;
            }
            1 => {
                if raw.is_empty() {
                    continue;
                }
                let text = pattern!(r"^(?:[-*•·▪◦]\s+|\d+[.)]\s+)").replace(raw, "");
                let found=pattern!(r"(?i)^(?:\*\*|__)?\s*(?:확인함|확인\s*못\s*함|남은\s*일|Verified|Not\s*verified|Remaining)\s*(?:\*\*|__)?\s*[:：]").is_match(&text);
                if !found && end == 0 && keep.len() < 2 && raw.encode_utf16().count() <= 120 {
                    keep.push(i);
                    continue;
                }
                if !found && (end == 0 || text == raw) {
                    break;
                }
            }
            _ => {
                if raw.is_empty() {
                    if end > 0 {
                        break;
                    }
                    continue;
                }
                if !(pattern!(r"(?i)^\s*(?:[-*•·]\s+)?(?:\*\*|__)?\s*(전역|프로젝트|이 대화|대화|규칙|global|project|session|conversation|rules)\s*(?:\[\s*~\s*([^\]]*?)\s*\])?\s*(?:\*\*|__)?\s*[:：]").is_match(line)||end>0&&line.contains("LAIR_MEMORY")){break}
            }
        }
        end = i + 1;
    }
    drop[..end].fill(true);
    for i in keep {
        drop[i] = false
    }
}
fn plan_tag(t: &str, last: bool) -> bool {
    ["<plan>", "</plan>"]
        .iter()
        .any(|m| *m == t || last && t.len() > 1 && m.starts_with(t))
}
fn lines(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    for line in s.lines() {
        parts.push(line);
    }
    if s.is_empty() || s.ends_with('\n') {
        parts.push("");
    }
    parts
}

// Keep the Cow join and block_end loop in the original Rust function.
// The verified path uses its own borrowed lines, trim, marker and fence.
pub fn reply<const PRUV: bool>(s: &str, streaming: bool) -> Cow<'_, str> {
    let lines = if PRUV { optimized::lines } else { lines };
    let trim = if PRUV { optimized::trim } else { trim };
    let trim_end: fn(&str) -> &str = if PRUV {
        optimized::trim_end
    } else {
        |s: &str| s.trim_end_matches(space)
    };
    let plan_tag = if PRUV { optimized::plan_tag } else { plan_tag };
    let marker = if PRUV { optimized::marker } else { marker };
    let fence = |s: &str, state: &mut Fences| {
        if PRUV {
            optimized::fence(state, s)
        } else {
            fence(s, state)
        }
    };
    if !PRUV
        && !(if streaming {
            s.contains('<')
        } else {
            s.contains("<<<")
        })
    {
        return Cow::Borrowed(s);
    }
    let parts = lines(s);
    let mut state = Fences { open: None };
    let mut marks = Vec::new();
    for (i, line) in parts.iter().enumerate() {
        let text = trim(line);
        if fence(text, &mut state) || state.open.is_some() {
            continue;
        }
        if let Some(kind) = marker(text, false) {
            marks.push((i, kind));
            if streaming {
                break;
            }
        }
    }
    if streaming {
        let tail = trim(parts.last().unwrap());
        let cut = marks.first().map(|m| m.0).or_else(|| {
            (state.open.is_none() && !tail.is_empty() && marker(tail, true).is_some())
                .then_some(parts.len() - 1)
        });
        let body = match cut {
            Some(n) => Cow::Owned(trim_end(&parts[..n].join("\n")).to_owned()),
            None => Cow::Borrowed(s),
        };
        if !body.contains('<') {
            return body;
        }
        let parts = lines(&body);
        let mut state = Fences { open: None };
        let mut kept = Vec::new();
        for (i, line) in parts.iter().enumerate() {
            let t = trim(line);
            if !fence(t, &mut state) && state.open.is_none() && plan_tag(t, i + 1 == parts.len()) {
                continue;
            }
            kept.push(*line);
        }
        if kept.len() == parts.len() {
            return body;
        }
        return Cow::Owned(kept.join("\n"));
    }
    if marks.is_empty() {
        return Cow::Borrowed(s);
    }
    let mut drop = vec![false; parts.len()];
    for (j, &(i, kind)) in marks.iter().enumerate() {
        let to = marks.get(j + 1).map_or(parts.len(), |m| m.0);
        drop[i] = true;
        block_end(&parts[i + 1..to], kind, &mut drop[i + 1..to]);
    }
    let mut body = parts
        .into_iter()
        .zip(drop)
        .filter_map(|(line, skip)| (!skip).then_some(line))
        .collect::<Vec<_>>()
        .join("\n");
    body.truncate(trim_end(&body).len());
    Cow::Owned(body)
}
