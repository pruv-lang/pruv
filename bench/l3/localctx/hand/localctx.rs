// The local context budget decisions of Lair dc75b4738, src/backend/local-context.ts and
// src/shared/engine-model.ts, written by hand in the shape of root.pruv.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalEngine { Claude, Codex, Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalModelWarn { ContextTight, ContextSmall, ContextUnknown }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalLimits {
    pub compact: i64,
    pub output: i64,
    pub compact_percent: i64,
}
#[derive(Clone, Debug)]
pub struct RunningModel {
    pub name: Option<String>,
    pub model: Option<String>,
    pub context: Option<i64>,
}
#[derive(Clone, Copy)]
enum NumMatch { Miss, Found(Option<u64>) }

pub fn output_cap() -> i64 {
    32000
}
pub fn engine_base() -> i64 {
    16000
}
pub fn min_room() -> i64 {
    8000
}
pub fn reserve_cap() -> i64 {
    20000
}
pub fn compact_buffer() -> i64 {
    13000
}
pub fn full_base() -> i64 {
    21000
}
pub fn light_base() -> i64 {
    15000
}
pub fn warn_threshold() -> usize {
    32768
}
pub fn max_safe() -> i64 {
    9007199254740991
}

fn min(a: i64, b: i64) -> i64 {
    if a < b {
        return a;
    }
    b
}
fn max(a: i64, b: i64) -> i64 {
    if a > b {
        return a;
    }
    b
}

pub fn local_limits(context: usize) -> LocalLimits {
    let c = context as i64;
    LocalLimits { compact: c * 13 / 20, output: min(output_cap(), max(256, c / 8)), compact_percent: 65 }
}
pub fn light_context(context: usize) -> bool {
    local_limits(context).compact - full_base() < min_room()
}
pub fn tool_burst(context: usize) -> i64 {
    max(2000, min(25000, context as i64 / 8))
}
pub fn light_compact_at(context: usize) -> i64 {
    context as i64 - local_limits(context).output - tool_burst(context)
}

pub fn engine_compact_at(engine: Option<LocalEngine>, context: usize) -> i64 {
    if light_context(context) {
        return light_compact_at(context);
    }
    let limits = local_limits(context);
    match engine {
        None => {}
        Some(e) => {
            match e {
                LocalEngine::Claude => {
                    return context as i64 - min(limits.output, reserve_cap()) - compact_buffer();
                }
                LocalEngine::Codex => {}
                LocalEngine::Other => {}
            }
        }
    }
    limits.compact
}
pub fn base_load_tokens(context: usize) -> i64 {
    if light_context(context) {
        return light_base();
    }
    engine_base()
}
pub fn context_room(engine: Option<LocalEngine>, context: usize) -> i64 {
    engine_compact_at(engine, context) - base_load_tokens(context)
}
fn floor_div(n: i64, d: i64) -> i64 {
    if n < 0 {
        return -1 - (-1 - n) / d;
    }
    n / d
}
pub fn compact_percent_of(context: usize) -> i64 {
    if light_context(context) {
        return floor_div(200 * light_compact_at(context) + context as i64, 2 * context as i64);
    }
    local_limits(context).compact_percent
}
pub fn claude_declared_context(context: usize) -> Option<i64> {
    if light_context(context) {
        let output = local_limits(context).output;
        return Some(light_compact_at(context) + min(output, reserve_cap()) + compact_buffer());
    }
    None
}
pub fn light_bash_output_chars(context: usize) -> i64 {
    tool_burst(context) * 3
}
pub fn context_fits(engine: Option<LocalEngine>, context: usize) -> bool {
    context_room(engine, context) >= min_room()
}

pub fn recommended_context(engine: Option<LocalEngine>) -> usize {
    let mut context: usize = 4096;
    while !context_fits(engine, context) && context < 1048576 {
        context *= 2;
    }
    context
}
pub fn context_too_tight(context: usize) -> bool {
    !context_fits(Some(LocalEngine::Claude), context) || !context_fits(Some(LocalEngine::Codex), context)
}
pub fn context_warn(context: Option<usize>, engine: Option<LocalEngine>) -> Option<LocalModelWarn> {
    match context {
        None => Some(LocalModelWarn::ContextUnknown),
        Some(c) => {
            match engine {
                None => {
                    if context_too_tight(c) {
                        return Some(LocalModelWarn::ContextTight);
                    }
                }
                Some(e) => {
                    if !context_fits(Some(e), c) {
                        return Some(LocalModelWarn::ContextTight);
                    }
                }
            }
            if c < warn_threshold() {
                return Some(LocalModelWarn::ContextSmall);
            }
            None
        }
    }
}
pub fn claude_tool_output_tokens(context: usize) -> i64 {
    if light_context(context) {
        return tool_burst(context);
    }
    max(2000, min(25000, floor_div(context_room(Some(LocalEngine::Claude), context), 2)))
}
pub fn local_compact_tokens(user: i64, context: Option<usize>) -> i64 {
    match context {
        None => user,
        Some(c) => {
            if c == 0 {
                return user;
            }
            if light_context(c) {
                return min(user, light_compact_at(c));
            }
            min(user, local_limits(c).compact)
        }
    }
}
pub fn local_light_run(context: Option<usize>) -> bool {
    match context {
        None => false,
        Some(c) => light_context(c),
    }
}

pub fn light_tool_kept(name: &str, keep_browser: bool) -> bool {
    if name == "delegate" || name == "work_card" || name == "ai_targets" || name == "apply_delegation" {
        return false;
    }
    keep_browser || !name.starts_with("browser_")
}
pub fn light_claude_tool_disallowed(name: &str) -> bool {
    name == "Agent" || name == "Task" || name == "AskUserQuestion" || name == "NotebookEdit"
        || name == "WebFetch" || name == "WebSearch" || name == "TodoWrite"
}

fn context_suffix() -> [u8; 15] {
    *b".context_length"
}
fn num_key() -> [u8; 7] {
    *b"num_ctx"
}

fn bytes_at(bytes: &[u8], start: usize, key: &[u8]) -> bool {
    let mut j: usize = 0;
    while j < key.len() {
        if bytes[start + j] != key[j] {
            return false;
        }
        j += 1;
    }
    true
}
pub fn context_length_key(name: &str) -> bool {
    let bytes = name.as_bytes();
    let key = context_suffix();
    bytes.len() >= key.len() && bytes_at(bytes, bytes.len() - key.len(), &key)
}
fn line_break(b: u8) -> bool {
    b == 10 || b == 13
}
fn space(b: u8) -> bool {
    b == 32 || (b >= 9 && b <= 13)
}
fn digit(b: u8) -> bool {
    b >= 48 && b <= 57
}

pub fn positive(value: i64) -> Option<u64> {
    if value > 0 && value <= max_safe() {
        return Some(value as u64);
    }
    None
}

// Miss: the text after the key is not a number line. Found(None): it is, but the value is not usable.
fn num_value(bytes: &[u8], start: usize) -> NumMatch {
    if start == bytes.len() || !space(bytes[start]) {
        return NumMatch::Miss;
    }
    let mut i = start + 1;
    while i < bytes.len() && space(bytes[i]) {
        i += 1;
    }
    if i == bytes.len() || !digit(bytes[i]) {
        return NumMatch::Miss;
    }
    let mut value: i64 = 0;
    while i < bytes.len() && digit(bytes[i]) {
        if value <= max_safe() {
            value = value * 10 + (i64::from(bytes[i]) - 48);
        }
        i += 1;
    }
    while i < bytes.len() && space(bytes[i]) {
        if line_break(bytes[i]) {
            return NumMatch::Found(positive(value));
        }
        i += 1;
    }
    if i == bytes.len() {
        return NumMatch::Found(positive(value));
    }
    NumMatch::Miss
}
pub fn num_ctx_of(parameters: &str) -> Option<u64> {
    let bytes = parameters.as_bytes();
    let key = num_key();
    let mut at_line_start = true;
    let mut i: usize = 0;
    while i < bytes.len() {
        if at_line_start && bytes.len() - i >= key.len() && bytes_at(bytes, i, &key) {
            match num_value(bytes, i + key.len()) {
                NumMatch::Miss => {}
                NumMatch::Found(value) => {
                    return value;
                }
            }
        }
        let b = bytes[i];
        at_line_start = line_break(b) || (at_line_start && space(b));
        i += 1;
    }
    None
}
fn field_is(field: &Option<String>, model: &str) -> bool {
    match field {
        None => false,
        Some(text) => text == model,
    }
}
pub fn running_context(models: &[RunningModel], model: &str) -> Option<u64> {
    let mut i: usize = 0;
    while i < models.len() {
        let row = &models[i];
        if field_is(&row.name, model) || field_is(&row.model, model) {
            match row.context {
                None => {
                    return None;
                }
                Some(c) => {
                    return positive(c);
                }
            }
        }
        i += 1;
    }
    None
}

// Benchmark cells consume each value inside the entry, so they fold the typed results back into integers.
fn bit(value: bool) -> i64 {
    if value {
        return 1;
    }
    0
}
fn cell_engine(c: i64) -> Option<LocalEngine> {
    let k = c % 4;
    if k == 1 {
        return Some(LocalEngine::Claude);
    }
    if k == 2 {
        return Some(LocalEngine::Codex);
    }
    if k == 3 {
        return Some(LocalEngine::Other);
    }
    None
}
fn declared_fold(value: Option<i64>) -> i64 {
    match value {
        None => -1,
        Some(v) => v,
    }
}
fn warn_fold(value: Option<LocalModelWarn>) -> i64 {
    match value {
        None => 0,
        Some(w) => {
            match w {
                LocalModelWarn::ContextUnknown => 1,
                LocalModelWarn::ContextTight => 2,
                LocalModelWarn::ContextSmall => 3,
            }
        }
    }
}
fn found_fold(value: Option<u64>) -> i64 {
    match value {
        None => -1,
        Some(v) => v as i64,
    }
}
fn is_declared(value: Option<i64>) -> bool {
    match value {
        None => false,
        Some(_) => true,
    }
}

pub fn table_cell(end: i64) -> i64 {
    let mut result: i64 = 0;
    let mut c: i64 = 1;
    while c <= end {
        let engine = cell_engine(c);
        let n = c as usize;
        let limits = local_limits(n);
        let declared = claude_declared_context(n);
        result = result.wrapping_mul(31).wrapping_add(limits.compact);
        result = result.wrapping_mul(31).wrapping_add(limits.output);
        result = result.wrapping_mul(31).wrapping_add(limits.compact_percent);
        result = result.wrapping_mul(31).wrapping_add(bit(light_context(n)));
        result = result.wrapping_mul(31).wrapping_add(tool_burst(n));
        result = result.wrapping_mul(31).wrapping_add(light_compact_at(n));
        result = result.wrapping_mul(31).wrapping_add(base_load_tokens(n));
        result = result.wrapping_mul(31).wrapping_add(compact_percent_of(n));
        result = result.wrapping_mul(31).wrapping_add(bit(is_declared(declared)));
        result = result.wrapping_mul(31).wrapping_add(declared_fold(declared));
        result = result.wrapping_mul(31).wrapping_add(light_bash_output_chars(n));
        result = result.wrapping_mul(31).wrapping_add(bit(context_too_tight(n)));
        result = result.wrapping_mul(31).wrapping_add(claude_tool_output_tokens(n));
        result = result.wrapping_mul(31).wrapping_add(local_compact_tokens(12345, Some(n)));
        result = result.wrapping_mul(31).wrapping_add(bit(local_light_run(Some(n))));
        result = result.wrapping_mul(31).wrapping_add(engine_compact_at(engine, n));
        result = result.wrapping_mul(31).wrapping_add(context_room(engine, n));
        result = result.wrapping_mul(31).wrapping_add(bit(context_fits(engine, n)));
        result = result.wrapping_mul(31).wrapping_add(warn_fold(context_warn(Some(n), engine)));
        result = result.wrapping_mul(31).wrapping_add(recommended_context(engine) as i64);
        c += 1;
    }
    result
}

pub fn parameters_cell(texts: &[String]) -> i64 {
    let mut result: i64 = 0;
    let mut i: usize = 0;
    while i < texts.len() {
        result = result.wrapping_mul(31).wrapping_add(found_fold(num_ctx_of(&texts[i])));
        i += 1;
    }
    result
}

pub fn tools_cell(texts: &[String]) -> i64 {
    let mut result: i64 = 0;
    let mut i: usize = 0;
    while i < texts.len() {
        result = result.wrapping_mul(31).wrapping_add(bit(light_tool_kept(&texts[i], i % 2 == 0)));
        i += 1;
    }
    result
}

pub fn running_cell(models: &[RunningModel], queries: &[String]) -> i64 {
    let mut result: i64 = 0;
    let mut i: usize = 0;
    while i < queries.len() {
        result = result.wrapping_mul(31).wrapping_add(found_fold(running_context(models, &queries[i])));
        i += 1;
    }
    result
}
