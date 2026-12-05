pub fn output_cap() -> i64 { 32000 }
pub fn engine_base() -> i64 { 16000 }
pub fn min_room() -> i64 { 8000 }
pub fn reserve_cap() -> i64 { 20000 }
pub fn compact_buffer() -> i64 { 13000 }
pub fn full_base() -> i64 { 21000 }
pub fn light_base() -> i64 { 15000 }
pub fn warn_threshold() -> i64 { 32768 }
pub fn max_safe() -> i64 { 9007199254740991 }

fn min(a: i64, b: i64) -> i64 { if a < b { return a; } return b; }
fn max(a: i64, b: i64) -> i64 { if a > b { return a; } return b; }

pub fn local_compact(context: i64) -> i64 { return context * 13 / 20; }
pub fn local_output(context: i64) -> i64 { return min(output_cap(), max(256, context / 8)); }
pub fn local_compact_percent() -> i64 { 65 }
pub fn light_context(context: i64) -> bool { return local_compact(context) - full_base() < min_room(); }
pub fn tool_burst(context: i64) -> i64 { return max(2000, min(25000, context / 8)); }
pub fn light_compact_at(context: i64) -> i64 { return context - local_output(context) - tool_burst(context); }

pub fn engine_compact_at(engine: i64, context: i64) -> i64 {
    if light_context(context) { return light_compact_at(context); }
    if engine == 0 { return context - min(local_output(context), reserve_cap()) - compact_buffer(); }
    return local_compact(context);
}
pub fn base_load_tokens(context: i64) -> i64 {
    if light_context(context) { return light_base(); }
    return engine_base();
}
pub fn context_room(engine: i64, context: i64) -> i64 {
    return engine_compact_at(engine, context) - base_load_tokens(context);
}
fn floor_div(n: i64, d: i64) -> i64 {
    if n < 0 { return -1 - (-1 - n) / d; }
    return n / d;
}
pub fn compact_percent_of(context: i64) -> i64 {
    if light_context(context) { return floor_div(200 * light_compact_at(context) + context, 2 * context); }
    return local_compact_percent();
}
pub fn has_declared_context(context: i64) -> bool { return light_context(context); }
pub fn claude_declared_context(context: i64) -> i64 {
    if light_context(context) {
        return light_compact_at(context) + min(local_output(context), reserve_cap()) + compact_buffer();
    }
    return -1;
}
pub fn light_bash_output_chars(context: i64) -> i64 { return tool_burst(context) * 3; }
pub fn context_fits(engine: i64, context: i64) -> bool { return context_room(engine, context) >= min_room(); }

pub fn recommended_context(engine: i64) -> i64 {
    let mut context: i64 = 4096;
    while !context_fits(engine, context) && context < 1048576 {
        context = context * 2;
    }
    return context;
}
pub fn context_too_tight(context: i64) -> bool {
    return !context_fits(0, context) || !context_fits(1, context);
}
pub fn context_warn(has_context: bool, context: i64, engine: i64) -> i64 {
    if !has_context { return 1; }
    if engine == -1 {
        if context_too_tight(context) { return 2; }
    } else if !context_fits(engine, context) { return 2; }
    if context < warn_threshold() { return 3; }
    return 0;
}
pub fn claude_tool_output_tokens(context: i64) -> i64 {
    if light_context(context) { return tool_burst(context); }
    return max(2000, min(25000, floor_div(context_room(0, context), 2)));
}
pub fn local_compact_tokens(user: i64, has_context: bool, context: i64) -> i64 {
    if !has_context || context == 0 { return user; }
    if light_context(context) { return min(user, light_compact_at(context)); }
    return min(user, local_compact(context));
}
pub fn local_light_run(has_context: bool, context: i64) -> bool {
    return has_context && light_context(context);
}

pub fn light_tool_kept(name: &str, keep_browser: bool) -> bool {
    if name == "delegate" || name == "work_card" || name == "ai_targets" || name == "apply_delegation" {
        return false;
    }
    return keep_browser || !name.starts_with("browser_");
}
pub fn light_claude_tool_disallowed(name: &str) -> bool {
    return name == "Agent" || name == "Task" || name == "AskUserQuestion" || name == "NotebookEdit"
        || name == "WebFetch" || name == "WebSearch" || name == "TodoWrite";
}

fn context_suffix() -> [u8; 15] { *b".context_length" }
fn num_key() -> [u8; 7] { *b"num_ctx" }

fn bytes_at(bytes: &[u8], start: usize, key: &[u8]) -> bool {
    let mut j: usize = 0;
    while j < key.len() {
        if bytes[start + j] != key[j] { return false; }
        j = j + 1;
    }
    return true;
}
pub fn context_length_key(name: &str) -> bool {
    let bytes = name.as_bytes();
    let key = context_suffix();
    return bytes.len() >= key.len() && bytes_at(bytes, bytes.len() - key.len(), &key);
}
fn line_break(b: u8) -> bool { return b == 10 || b == 13; }
fn space(b: u8) -> bool { return b == 32 || (b >= 9 && b <= 13); }
fn digit(b: u8) -> bool { return b >= 48 && b <= 57; }

pub fn positive(value: i64) -> i64 {
    if value > 0 && value <= max_safe() { return value; }
    return -1;
}

// -2 marks a syntactic mismatch. -1 marks a match with an invalid value.
fn num_value(bytes: &[u8], start: usize) -> i64 {
    if start == bytes.len() || !space(bytes[start]) { return -2; }
    let mut i = start + 1;
    while i < bytes.len() && space(bytes[i]) { i = i + 1; }
    if i == bytes.len() || !digit(bytes[i]) { return -2; }
    let mut value: i64 = 0;
    while i < bytes.len() && digit(bytes[i]) {
        if value <= max_safe() { value = value * 10 + (i64::from(bytes[i]) - 48); }
        i = i + 1;
    }
    while i < bytes.len() && space(bytes[i]) {
        if line_break(bytes[i]) { return positive(value); }
        i = i + 1;
    }
    if i == bytes.len() { return positive(value); }
    return -2;
}
pub fn num_ctx_of(parameters: &str) -> i64 {
    let bytes = parameters.as_bytes();
    let key = num_key();
    let mut at_line_start = true;
    let mut i: usize = 0;
    while i < bytes.len() {
        if at_line_start && bytes.len() - i >= key.len() && bytes_at(bytes, i, &key) {
            let value = num_value(bytes, i + key.len());
            if value != -2 { return value; }
        }
        let b = bytes[i];
        at_line_start = line_break(b) || (at_line_start && space(b));
        i = i + 1;
    }
    return -1;
}
pub fn running_context(names: &[String], models: &[String], contexts: &[i64], model: &str) -> i64 {
    if names.len() != models.len() || names.len() != contexts.len() { return -1; }
    let mut i: usize = 0;
    while i < names.len() {
        if names[i] == model || models[i] == model { return positive(contexts[i]); }
        i = i + 1;
    }
    return -1;
}

// Benchmark cells consume each value inside the entry.
fn bit(value: bool) -> i64 { if value { return 1; } return 0; }

pub fn table_cell(end: i64) -> i64
{
    let mut result: i64 = 0;
    let mut c: i64 = 1;
    while c <= end
    {
        let engine: i64 = c % 4 - 1;
        result = result.wrapping_mul(31).wrapping_add(local_compact(c));
        result = result.wrapping_mul(31).wrapping_add(local_output(c));
        result = result.wrapping_mul(31).wrapping_add(local_compact_percent());
        result = result.wrapping_mul(31).wrapping_add(bit(light_context(c)));
        result = result.wrapping_mul(31).wrapping_add(tool_burst(c));
        result = result.wrapping_mul(31).wrapping_add(light_compact_at(c));
        result = result.wrapping_mul(31).wrapping_add(base_load_tokens(c));
        result = result.wrapping_mul(31).wrapping_add(compact_percent_of(c));
        result = result.wrapping_mul(31).wrapping_add(bit(has_declared_context(c)));
        result = result.wrapping_mul(31).wrapping_add(claude_declared_context(c));
        result = result.wrapping_mul(31).wrapping_add(light_bash_output_chars(c));
        result = result.wrapping_mul(31).wrapping_add(bit(context_too_tight(c)));
        result = result.wrapping_mul(31).wrapping_add(claude_tool_output_tokens(c));
        result = result.wrapping_mul(31).wrapping_add(local_compact_tokens(12345, true, c));
        result = result.wrapping_mul(31).wrapping_add(bit(local_light_run(true, c)));
        result = result.wrapping_mul(31).wrapping_add(engine_compact_at(engine, c));
        result = result.wrapping_mul(31).wrapping_add(context_room(engine, c));
        result = result.wrapping_mul(31).wrapping_add(bit(context_fits(engine, c)));
        result = result.wrapping_mul(31).wrapping_add(context_warn(true, c, engine));
        result = result.wrapping_mul(31).wrapping_add(recommended_context(engine));
        c = c + 1;
    }
    return result;
}

pub fn parameters_cell(texts: &[String]) -> i64 {
    let mut result: i64 = 0;
    let mut i: usize = 0;
    while i < texts.len()
    {
        result = result.wrapping_mul(31).wrapping_add(num_ctx_of(&texts[i]));
        i = i + 1;
    }
    return result;
}

pub fn tools_cell(texts: &[String]) -> i64 {
    let mut result: i64 = 0;
    let mut i: usize = 0;
    while i < texts.len()
    {
        result = result.wrapping_mul(31).wrapping_add(bit(light_tool_kept(&texts[i], i % 2 == 0)));
        i = i + 1;
    }
    return result;
}
