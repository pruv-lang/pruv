use crate::Limits;
use crate::{claudehead, data::*, json, messages, plan, turns};
use std::collections::{HashMap, HashSet};

pub struct Edge {
    pub cwd: String,
    pub has_cwd: bool,
    pub entry: String,
    pub has_entry: bool,
    pub title: String,
    pub at: String,
}
fn newline(b: &[u8], start: usize, end: usize) -> usize {
    let mut i = start;
    while i < end && b[i] != 10 {
        i += 1
    }
    i
}
pub fn edge(b: &[u8], qwen: bool, tail: bool, head: usize) -> Edge {
    let mut out = Edge {
        cwd: String::new(),
        has_cwd: false,
        entry: String::new(),
        has_entry: false,
        title: String::new(),
        at: String::new(),
    };
    let end = if tail { b.len() } else { b.len().min(head) };
    let mut i = if tail && end > head {
        newline(b, end - head, end) + 1
    } else {
        0
    };
    let mut rank = 0;
    while i < end {
        let j = newline(b, i, end);
        if j == end && end < b.len() {
            break;
        }
        let raw = String::from_utf8_lossy(&b[i..j]).into_owned();
        i = j + 1;
        let Some(d) = json::parse_json(raw.as_bytes()) else {
            continue;
        };
        if tail {
            let at = iso(&d, field(&d, 0, "timestamp"));
            if !at.is_empty() {
                out.at = at
            }
            let title = messages::title(&d, qwen);
            if title.rank > 0 && title.rank >= rank {
                rank = title.rank;
                out.title = title.text
            }
        } else {
            if !out.has_cwd && kind(&d, field(&d, 0, "cwd")) == 4 {
                out.cwd = get(&d, 0, "cwd");
                out.has_cwd = true
            }
            if !qwen && !out.has_entry && kind(&d, field(&d, 0, "entrypoint")) == 4 {
                out.entry = get(&d, 0, "entrypoint");
                out.has_entry = true
            }
            if out.title.is_empty() {
                out.title = line(&messages::human(&d, qwen))
            }
            if !out.title.is_empty() && out.has_cwd && (qwen || out.has_entry) {
                break;
            }
        }
    }
    out
}
fn skip_ws(s: &str) -> &str {
    s.trim_start_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}
fn pair(s: &str, key: &str, value: &str) -> bool {
    let Some(rest) = s.strip_prefix(key) else {
        return false;
    };
    let Some(rest) = skip_ws(rest).strip_prefix(':') else {
        return false;
    };
    skip_ws(rest).starts_with(value)
}
fn dropped(head: &str, engine: &str) -> bool {
    if engine == "claude" {
        return claudehead::dropped_user(head);
    }
    let has = |key: &str, value: &str| {
        head.match_indices('"')
            .any(|(i, _)| pair(&head[i..], key, value))
    };
    if engine == "qwen" {
        return has("\"type\"", "\"user\"") && has("\"provenance\"", "\"real_user\"");
    }
    let Some(body) = skip_ws(head).strip_prefix('{') else {
        return false;
    };
    pair(skip_ws(body), "\"type\"", "\"user\"") && !has("\"synthetic_reason\"", "\"")
}
// Retain only offsets and ancestry during the first Qwen pass.
struct Slot {
    lo: usize,
    hi: usize,
    uuid: String,
    parent: String,
    dropped: bool,
}
fn chain(
    slots: &[Slot],
    leaf: Option<usize>,
    data: &[u8],
    c: &mut turns::Collector,
    model: &mut String,
    plan: &mut Plan,
) -> bool {
    let mut by_uuid = HashMap::new();
    let mut start = None;
    for (i, s) in slots.iter().enumerate() {
        if !s.uuid.is_empty() {
            by_uuid.insert(s.uuid.clone(), i);
            start = Some(i)
        }
    }
    let mut cursor = leaf.or(start);
    let mut seen = HashSet::new();
    let mut cut = false;
    while let Some(i) = cursor {
        let s = &slots[i];
        if !seen.insert(s.uuid.clone()) || s.parent.is_empty() {
            break;
        }
        cursor = by_uuid.get(&s.parent).copied();
        cut = cursor.is_none();
    }
    let mut started = false;
    let mut pending = false;
    for s in slots {
        if s.dropped {
            if started {
                turns::skip_user(c)
            }
            pending = true;
            continue;
        }
        if start.is_some() && !seen.contains(&s.uuid) {
            pending = false;
            continue;
        }
        if !started && pending {
            turns::skip_user(c)
        }
        started = true;
        let raw = String::from_utf8_lossy(&data[s.lo..s.hi]).into_owned();
        if let Some(d) = json::parse_json(raw.as_bytes()) {
            messages::consume(&d, "qwen", c, model, plan)
        }
    }
    cut
}
pub fn read(b: &[u8], engine: &str, mut title: String, mut model: String, lim: Limits) -> Record {
    let w = lim.window as usize;
    let mut c = turns::new_collector(lim);
    let mut plan = empty_plan();
    let mut tracker = plan::tracker();
    let mut slots = Vec::new();
    let mut leaf = None;
    let mut rank = 0;
    let mut omitted = b.len() > w;
    let mut i = if omitted {
        newline(b, b.len() - w, b.len()) + 1
    } else {
        0
    };
    while i < b.len() {
        let lo = i;
        let hi = newline(b, i, b.len());
        i = hi + 1;
        if hi - lo > lim.line as usize {
            if dropped(&String::from_utf8_lossy(&b[lo..lo + 8192]), engine) {
                if engine == "qwen" {
                    slots.push(Slot {
                        lo,
                        hi,
                        uuid: String::new(),
                        parent: String::new(),
                        dropped: true,
                    })
                } else {
                    turns::skip_user(&mut c)
                }
            }
            continue;
        }
        if hi == b.len() {
            break;
        }
        let raw = String::from_utf8_lossy(&b[lo..hi]).into_owned();
        let Some(d) = json::parse_json(raw.as_bytes()) else {
            continue;
        };
        if kind(&d, 0) != 6 {
            continue;
        }
        if engine != "grok" {
            let found = messages::title(&d, engine == "qwen");
            if found.rank > 0 && found.rank >= rank {
                rank = found.rank;
                title = found.text
            }
        }
        if engine == "qwen" {
            let uuid = get(&d, 0, "uuid");
            if !uuid.is_empty()
                && (is(&d, 0, "type", "user")
                    || is(&d, 0, "type", "assistant")
                    || is(&d, 0, "type", "tool_result"))
            {
                leaf = Some(slots.len())
            }
            slots.push(Slot {
                lo,
                hi,
                uuid,
                parent: get(&d, 0, "parentUuid"),
                dropped: false,
            });
        } else {
            if engine == "claude" {
                plan::track(&mut tracker, &d)
            }
            messages::consume(&d, engine, &mut c, &mut model, &mut plan);
        }
    }
    if engine == "qwen" {
        omitted |= chain(&slots, leaf, b, &mut c, &mut model, &mut plan)
    }
    if engine == "claude" {
        plan = plan::last(tracker, lim)
    }
    finish(c, omitted, title, model, plan)
}
