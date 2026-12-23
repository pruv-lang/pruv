use crate::data::*;
use crate::Limits;
use crate::json::JsonDocument;
use crate::plan;
use crate::turns;

fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| {
        matches!(
            c as u32,
            9..=13 | 32 | 160 | 5760 | 8192..=8202 | 8232 | 8233
                | 8239 | 8287 | 12288 | 65279
        )
    })
}

pub fn clean(title: &str) -> String {
    if title.is_empty()
        || title.starts_with("New session - ")
        || title.starts_with("Child session - ")
    {
        return String::new();
    }
    line(title)
}

fn array_start(d: &JsonDocument<'_>, id: i64) -> i64 {
    if kind(d, id) != 5 {
        return -1;
    }
    first(d, id)
}

fn item_text(d: &JsonDocument<'_>, item: i64) -> String {
    let direct = field(d, item, "text");
    if kind(d, direct) == 4 {
        return text(d, direct);
    }
    let mut out = String::new();
    let mut part = array_start(d, field(d, item, "content"));
    while part >= 0 {
        if kind(d, part) == 6 {
            let piece = get(d, part, "text");
            if !piece.is_empty() {
                join(&mut out, &piece);
            }
        }
        part = next(d, part);
    }
    out
}

struct RawTurn {
    prompt: String,
    replies: Vec<String>,
    tools: i64,
    plan_text: String,
    created: String,
    completed: String,
    reply_bytes: i64,
}

fn read_turn(d: &JsonDocument<'_>, turn: i64, reply: i64) -> RawTurn {
    let mut prompt = String::new();
    let mut replies: Vec<String> = Vec::new();
    let mut tools: i64 = 0;
    let mut plan_text = String::new();
    let mut reply_bytes: i64 = 0;
    let mut item = array_start(d, field(d, turn, "items"));
    while item >= 0 {
        if kind(d, item) == 6 {
            if is(d, item, "type", "userMessage") {
                let piece = item_text(d, item);
                if !js_trim(&piece).is_empty() {
                    join(&mut prompt, &piece);
                }
            } else if is(d, item, "type", "agentMessage") {
                if !is(d, item, "phase", "commentary") {
                    let piece = item_text(d, item);
                    if !js_trim(&piece).is_empty() {
                        reply_bytes += piece.len() as i64;
                        if reply_bytes > reply {
                            reply_bytes = reply;
                        }
                        replies.push(piece);
                    }
                }
            } else if is(d, item, "type", "plan") {
                let piece = get(d, item, "text");
                if !js_trim(&piece).is_empty() {
                    plan_text = piece;
                }
            } else if !is(d, item, "type", "reasoning") {
                tools += 1;
            }
        }
        item = next(d, item);
    }
    let created = iso(d, field(d, turn, "startedAt"));
    let completed = iso(d, field(d, turn, "completedAt"));
    RawTurn {
        prompt,
        replies,
        tools,
        plan_text,
        created,
        completed,
        reply_bytes,
    }
}

fn collect_turn(c: &mut turns::Collector, turn: &RawTurn) {
    turns::begin(c, &turn.prompt, stamp(&turn.created));
    let mut i: usize = 0;
    while i < turn.replies.len() {
        turns::answer(c, &turn.replies[i], stamp(&turn.completed));
        i += 1;
    }
    turns::tool(c, turn.tools);
}

fn codex_model(d: &JsonDocument<'_>, meta: i64) -> String {
    let model = field(d, meta, "model");
    let mut id = String::new();
    if kind(d, model) == 4 {
        id = text(d, model);
    } else if kind(d, model) == 6 {
        id = get(d, model, "id");
    }
    if units(&id) > 200 {
        return String::new();
    }
    copy(js_trim(&id))
}

fn has_phrase(s: &str, phrase: &str) -> bool {
    s.as_bytes()
        .windows(phrase.len())
        .any(|w| w.eq_ignore_ascii_case(phrase.as_bytes()))
}

pub fn codex(d: &JsonDocument<'_>, folder: &str, lim: Limits) -> Record {
    let meta = field(d, 0, "thread");
    let cwd_id = field(d, meta, "cwd");
    if kind(d, field(d, meta, "rpcError")) == 6 || kind(d, meta) != 6 || kind(d, cwd_id) != 4 {
        return fail("not-found");
    }
    let cwd = text(d, cwd_id);
    if !same_folder(&cwd, folder) {
        return fail("not-found");
    }

    let mut last_plan = empty_plan();
    let mut plan_seen = false;
    let mut newest: Vec<RawTurn> = Vec::new();
    let mut bytes: i64 = 0;
    let mut more = false;
    let mut page_count: i64 = 0;
    let mut page = array_start(d, field(d, 0, "pages"));

    while page >= 0 && page_count < 40 {
        page_count += 1;
        let err = field(d, page, "rpcError");
        if kind(d, err) == 6 {
            if num(d, field(d, err, "code"), 0) == -32601 {
                return fail("codex-unsupported");
            }
            let msg = get(d, err, "message");
            if has_phrase(&msg, "not found")
                || has_phrase(&msg, "no rollout")
                || has_phrase(&msg, "unknown thread")
            {
                return fail("not-found");
            }
            return fail("read-failed");
        }
        let data = field(d, page, "data");
        let mut turn = array_start(d, data);
        let has_data = turn >= 0;
        while turn >= 0 {
            if kind(d, turn) == 6 {
                let raw = read_turn(d, turn, lim.reply);

                // Inspect plans before filtering turns or applying the budget.
                if !plan_seen && !raw.plan_text.is_empty() {
                    plan_seen = true;
                    if !raw.completed.is_empty() {
                        last_plan = plan::codex_plan(&raw.plan_text, &raw.completed, lim);
                    } else {
                        last_plan = plan::codex_plan(&raw.plan_text, &raw.created, lim);
                    }
                }

                if !raw.prompt.is_empty() || !raw.replies.is_empty() {
                    let size = raw.prompt.len() as i64 + raw.reply_bytes;
                    if newest.len() as i64 >= lim.turns || bytes + size > lim.total {
                        more = true;
                        break;
                    }
                    bytes += size;
                    newest.push(raw);
                }
            }
            turn = next(d, turn);
        }
        if more {
            break;
        }
        let cursor = get(d, page, "nextCursor");
        if cursor.is_empty() || !has_data {
            break;
        }
        if page_count == 40 {
            more = true;
            break;
        }
        page = next(d, page);
    }

    let mut c = turns::new_collector(lim);
    let mut left = newest.len();
    while left > 0 {
        left -= 1;
        collect_turn(&mut c, &newest[left]);
    }
    let model = codex_model(d, meta);
    let name = get(d, meta, "name");
    let title = line(js_trim(&name));
    finish(c, more, title, model, last_plan)
}

struct MessageParts {
    body: String,
    tools: i64,
}

fn message_parts(d: &JsonDocument<'_>, parts: i64, skip_marked: bool) -> MessageParts {
    let mut body = String::new();
    let mut tools: i64 = 0;
    let mut part = array_start(d, parts);
    while part >= 0 {
        if kind(d, part) == 6 {
            if is(d, part, "type", "text") {
                let marked =
                    skip_marked && (flag(d, part, "synthetic") || flag(d, part, "ignored"));
                if !marked {
                    let piece = get(d, part, "text");
                    if !js_trim(&piece).is_empty() {
                        join(&mut body, &piece);
                    }
                }
            } else if is(d, part, "type", "tool") {
                tools += 1;
            }
        }
        part = next(d, part);
    }
    MessageParts { body, tools }
}

pub fn opencode(d: &JsonDocument<'_>, fallback: &str, lim: Limits) -> Record {
    let messages = field(d, 0, "messages");
    if kind(d, 0) != 6 || kind(d, messages) != 5 {
        return fail("read-failed");
    }

    let mut c = turns::new_collector(lim);
    let mut last_plan = empty_plan();
    let mut model = String::new();
    let mut open = false;
    let mut message = first(d, messages);
    while message >= 0 {
        let info = field(d, message, "info");
        let parts = field(d, message, "parts");
        if kind(d, message) != 6 || kind(d, info) != 6 || kind(d, parts) != 5 {
            return fail("read-failed");
        }
        let time = field(d, info, "time");
        if is(d, info, "role", "user") {
            let input = message_parts(d, parts, true);
            open = !input.body.is_empty();
            if open {
                let created = iso(d, field(d, time, "created"));
                turns::begin(&mut c, &input.body, stamp(&created));
            }
        } else if is(d, info, "role", "assistant") && !flag(d, info, "summary") {
            let completed = iso(d, field(d, time, "completed"));
            let mut provider = get(d, info, "providerID");
            let model_id = get(d, info, "modelID");
            if !provider.is_empty() && !model_id.is_empty() {
                provider.push('/');
                provider.push_str(&model_id);
                model = provider;
            }

            // Model and plan updates also apply outside an open user turn.
            if !completed.is_empty() {
                plan::parts_plan(&mut last_plan, d, parts, &completed, false, lim);
            } else {
                let created = iso(d, field(d, time, "created"));
                plan::parts_plan(&mut last_plan, d, parts, &created, false, lim);
            }

            if open {
                let output = message_parts(d, parts, false);
                turns::answer(&mut c, &output.body, stamp(&completed));
                if output.tools > 0 {
                    turns::tool(&mut c, output.tools);
                }
            }
        }
        message = next(d, message);
    }

    let info = field(d, 0, "info");
    let raw_title = get(d, info, "title");
    let mut title = clean(&raw_title);
    if title.is_empty() {
        title = copy(fallback);
    }
    finish(c, false, title, model, last_plan)
}
