use crate::data::*;
use crate::json::JsonDocument;
use crate::turns;

pub struct Title {
    pub rank: i64,
    pub text: String,
}

fn js_space(c: char) -> bool {
    let v = c as i64;
    (9 <= v && v <= 13)
        || v == 32
        || v == 160
        || v == 5760
        || (8192 <= v && v <= 8202)
        || v == 8232
        || v == 8233
        || v == 8239
        || v == 8287
        || v == 12288
        || v == 65279
}

fn trimmed(s: &str) -> &str {
    let mut lo = s.len();
    let mut hi = s.len();
    let mut p = 0usize;
    for c in s.chars() {
        let start = p;
        p += c.len_utf8();
        if !js_space(c) {
            if lo == s.len() {
                lo = start;
            }
            hi = p;
        }
    }
    &s[lo..hi]
}

fn literal_at(s: &str, pos: i64, lit: &str) -> bool {
    if pos < 0 || pos > s.len() as i64 || lit.len() as i64 > s.len() as i64 - pos {
        return false;
    }
    let mut i = 0usize;
    while i < lit.len() {
        if s.as_bytes()[pos as usize + i] != lit.as_bytes()[i] {
            return false;
        }
        i += 1;
    }
    true
}

// Empty string pieces still contribute separators in Claude and Qwen.
fn human_parts(d: &JsonDocument<'_>, parts: i64, qwen: bool) -> String {
    let mut out = String::new();
    let mut seen = false;
    let mut i = first(d, parts);
    while i >= 0 {
        if kind(d, i) == 6 {
            if !qwen && is(d, i, "type", "tool_result") {
                return String::new();
            }
            let eligible = if qwen {
                !flag(d, i, "thought")
            } else {
                is(d, i, "type", "text")
            };
            if eligible {
                let id = field(d, i, "text");
                if kind(d, id) == 4 {
                    let piece = text(d, id);
                    if seen {
                        out.push_str("\n\n");
                    }
                    out.push_str(&piece);
                    seen = true;
                }
            }
        }
        i = next(d, i);
    }
    out
}

pub fn human(d: &JsonDocument<'_>, qwen: bool) -> String {
    if !is(d, 0, "type", "user") {
        return String::new();
    }
    let message = field(d, 0, "message");
    if kind(d, message) != 6 {
        return String::new();
    }
    if qwen {
        let provenance = field(d, 0, "provenance");
        if provenance >= 0 && !is(d, 0, "provenance", "real_user") {
            return String::new();
        }
        let parts = field(d, message, "parts");
        if kind(d, parts) != 5 {
            return String::new();
        }
        let joined = human_parts(d, parts, true);
        if trimmed(&joined).is_empty() {
            return String::new();
        }
        return joined;
    }

    let meta = flag(d, 0, "isMeta");
    let side = flag(d, 0, "isSidechain");
    if meta || side {
        return String::new();
    }
    let origin = field(d, 0, "origin");
    let task = kind(d, origin) == 6 && is(d, origin, "kind", "task-notification");
    let content = field(d, message, "content");
    let k = kind(d, content);
    let joined = if k == 4 {
        text(d, content)
    } else if k == 5 {
        human_parts(d, content, false)
    } else {
        return String::new();
    };
    if !crate::claudehead::human_string(true, meta, side, task, &joined) {
        return String::new();
    }
    joined
}

fn no_title() -> Title {
    Title {
        rank: 0,
        text: String::new(),
    }
}

pub fn title(d: &JsonDocument<'_>, qwen: bool) -> Title {
    if qwen {
        if !is(d, 0, "type", "system") || !is(d, 0, "subtype", "custom_title") {
            return no_title();
        }
        let payload = field(d, 0, "systemPayload");
        if kind(d, payload) != 6 {
            return no_title();
        }
        let raw = get(d, payload, "customTitle");
        if trimmed(&raw).is_empty() {
            return no_title();
        }
        return Title {
            rank: 1,
            text: line(&raw),
        };
    }

    let rank;
    let mut raw;
    if is(d, 0, "type", "custom-title") {
        rank = 3;
        raw = get(d, 0, "customTitle");
    } else if is(d, 0, "type", "ai-title") {
        rank = 2;
        raw = get(d, 0, "aiTitle");
    } else if is(d, 0, "type", "summary") {
        rank = 1;
        raw = get(d, 0, "summary");
    } else {
        return no_title();
    }
    if trimmed(&raw).is_empty() {
        raw = get(d, 0, "title");
    }
    if trimmed(&raw).is_empty() {
        return no_title();
    }
    Title {
        rank,
        text: line(&raw),
    }
}

// Grok filters empty strings before joining, regardless of block type.
fn content_text(d: &JsonDocument<'_>, content: i64) -> String {
    let k = kind(d, content);
    if k == 4 {
        return text(d, content);
    }
    if k != 5 {
        return String::new();
    }
    let mut out = String::new();
    let mut i = first(d, content);
    while i >= 0 {
        if kind(d, i) == 6 {
            let piece = get(d, i, "text");
            if !piece.is_empty() {
                join(&mut out, &piece);
            }
        }
        i = next(d, i);
    }
    out
}

// Remove at most one LF or CRLF from each edge of the query body.
fn grok_prompt(s: &str, indexed: bool) -> &str {
    let t = trimmed(s);
    let n = t.len() as i64;
    if n >= 25 && literal_at(t, 0, "<user_query>") && literal_at(t, n - 13, "</user_query>") {
        let mut lo = 12i64;
        let mut hi = n - 13;
        if hi - lo >= 2 && literal_at(t, lo, "\r\n") {
            lo += 2;
        } else if hi > lo && literal_at(t, lo, "\n") {
            lo += 1;
        }
        if hi - lo >= 2 && literal_at(t, hi - 2, "\r\n") {
            hi -= 2;
        } else if hi > lo && literal_at(t, hi - 1, "\n") {
            hi -= 1;
        }
        return &t[lo as usize..hi as usize];
    }
    if !indexed && literal_at(t, 0, "<user_info>") {
        return &s[0..0];
    }
    s
}

fn consume_grok(d: &JsonDocument<'_>, c: &mut turns::Collector, at: &str) {
    if is(d, 0, "type", "user") {
        let reason = field(d, 0, "synthetic_reason");
        if kind(d, reason) > 0 {
            return;
        }
        let content = content_text(d, field(d, 0, "content"));
        let indexed = kind(d, field(d, 0, "prompt_index")) > 0;
        let prompt = grok_prompt(&content, indexed);
        if !trimmed(prompt).is_empty() {
            turns::begin(c, prompt, stamp(at));
        }
    } else if is(d, 0, "type", "assistant") {
        let content = content_text(d, field(d, 0, "content"));
        turns::answer(c, &content, stamp(at));
        let calls = field(d, 0, "tool_calls");
        if kind(d, calls) == 5 {
            let mut count = 0i64;
            let mut i = first(d, calls);
            while i >= 0 {
                count += 1;
                i = next(d, i);
            }
            turns::tool(c, count);
        }
    }
}

fn consume_parts(d: &JsonDocument<'_>, parts: i64, qwen: bool, c: &mut turns::Collector, at: &str) {
    let mut i = first(d, parts);
    while i >= 0 {
        if kind(d, i) == 6 {
            if qwen {
                if !flag(d, i, "thought") {
                    let id = field(d, i, "text");
                    if kind(d, id) == 4 {
                        let piece = text(d, id);
                        turns::answer(c, &piece, stamp(at));
                    } else if kind(d, field(d, i, "functionCall")) == 6 {
                        turns::tool(c, 1);
                    }
                }
            } else if is(d, i, "type", "text") {
                let id = field(d, i, "text");
                if kind(d, id) == 4 {
                    let piece = text(d, id);
                    turns::answer(c, &piece, stamp(at));
                }
            } else if is(d, i, "type", "tool_use") {
                turns::tool(c, 1);
            }
        }
        i = next(d, i);
    }
}

pub fn consume(
    d: &JsonDocument<'_>,
    engine: &str,
    c: &mut turns::Collector,
    model: &mut String,
    plan: &mut Plan,
) {
    let grok = engine.len() == 4 && literal_at(engine, 0, "grok");
    let qwen = engine.len() == 4 && literal_at(engine, 0, "qwen");
    let claude = engine.len() == 6 && literal_at(engine, 0, "claude");
    if !grok && !qwen && !claude {
        return;
    }
    let mut time = field(d, 0, "timestamp");
    if grok && kind(d, time) <= 0 {
        time = field(d, 0, "created_at");
    }
    let at = iso(d, time);
    if grok {
        consume_grok(d, c, &at);
        return;
    }

    let prompt = human(d, qwen);
    if !prompt.is_empty() {
        turns::begin(c, &prompt, stamp(&at));
        return;
    }
    if !is(d, 0, "type", "assistant") {
        return;
    }
    let message = field(d, 0, "message");
    if qwen {
        let model_id = get(d, 0, "model");
        if !model_id.is_empty() {
            *model = model_id;
        }
        if kind(d, message) != 6 {
            return;
        }
        let parts = field(d, message, "parts");
        if kind(d, parts) != 5 {
            return;
        }
        crate::plan::parts_plan(plan, d, parts, &at, true, c.lim);
        consume_parts(d, parts, true, c, &at);
        return;
    }

    if flag(d, 0, "isSidechain") || kind(d, message) != 6 {
        return;
    }
    let model_id = get(d, message, "model");
    let synthetic = model_id.len() == 11 && literal_at(&model_id, 0, "<synthetic>");
    if synthetic && !flag(d, 0, "isApiErrorMessage") {
        return;
    }
    if !model_id.is_empty() && !synthetic {
        *model = model_id;
    }
    let content = field(d, message, "content");
    let k = kind(d, content);
    if k == 4 {
        let piece = text(d, content);
        turns::answer(c, &piece, stamp(&at));
    } else if k == 5 {
        consume_parts(d, content, false, c, &at);
    }
}
