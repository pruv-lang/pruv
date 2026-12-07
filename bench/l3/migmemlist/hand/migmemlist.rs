// Normalization copied from bench/l3/memtext.
pub fn is_ws(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

/// First index in a..b whose byte is not whitespace (b if none).
fn trim_start(s: &[u8], a: usize, b: usize) -> usize {
    let mut i = a;
    while i < b && is_ws(s[i]) {
        i += 1;
    }
    i
}

/// End of s[a..b] without trailing whitespace (a if all whitespace).
fn trim_end(s: &[u8], a: usize, b: usize) -> usize {
    let mut j = b;
    while j > a && is_ws(s[j - 1]) {
        j -= 1;
    }
    j
}

/// Width of the whitespace char at i (1 for ASCII, 3 for U+2028 / U+2029), 0 if not whitespace.
fn ws_width(s: &[u8], i: usize) -> usize {
    if is_ws(s[i]) {
        return 1;
    }
    if s[i] == 0xE2 && i + 2 < s.len() && s[i + 1] == 0x80 && (s[i + 2] == 0xA8 || s[i + 2] == 0xA9) {
        return 3;
    }
    0
}

/// CR, LF, or the lead byte of U+2028 / U+2029 (called only where ws_width > 0).
fn is_break(s: &[u8], i: usize) -> bool {
    s[i] == 13 || s[i] == 10 || s[i] == 0xE2
}

/// Width of the control char at i (1 for U+0000-U+001F and U+007F, 2 for U+0080-U+009F), 0 if not a control.
fn control_width(s: &[u8], i: usize) -> usize {
    if s[i] < 32 || s[i] == 127 {
        return 1;
    }
    if s[i] == 0xC2 && i + 1 < s.len() && s[i + 1] >= 0x80 && s[i + 1] <= 0x9F {
        return 2;
    }
    0
}

/// Pass 1, /\s*[\r\n\u2028\u2029]+\s*/g -> ' ': a whitespace run holding a line break becomes one space.
fn join_breaks(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut start = 0;
    let mut i = 0;
    while i < n {
        if ws_width(s, i) == 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        let mut brk = false;
        while j < n && ws_width(s, j) > 0 {
            if is_break(s, j) {
                brk = true;
            }
            j += ws_width(s, j);
        }
        if brk {
            out.push_str(&text[start..i]);
            out.push(' ');
            start = j;
        }
        i = j;
    }
    out.push_str(&text[start..n]);
    out
}

/// Pass 2, /[\u0000-\u001f\u007f-\u009f]/g -> '': controls removed.
fn drop_controls(text: &str) -> String {
    let s = text.as_bytes();
    let n = s.len();
    let mut out = String::with_capacity(n);
    let mut start = 0;
    let mut i = 0;
    while i < n {
        let w = control_width(s, i);
        if w > 0 {
            out.push_str(&text[start..i]);
            start = i + w;
            i += w;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[start..n]);
    out
}

/// join_breaks, then drop_controls, then trim; empty -> None.
pub fn normalize_memory_text(text: &str) -> Option<String> {
    let joined = join_breaks(text);
    let clean = drop_controls(&joined);
    let c = clean.as_bytes();
    let lo = trim_start(c, 0, c.len());
    let hi = trim_end(c, lo, c.len());
    if lo == hi {
        return None;
    }
    let mut o = String::with_capacity(hi - lo);
    o.push_str(&clean[lo..hi]);
    Some(o)
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope { Global, Project }

#[derive(Clone, Copy, Debug)]
pub enum Why { Empty, Over }

#[derive(Clone, Copy, Debug)]
pub enum BarWhy { Unset, Over, TooMany }

#[derive(Clone, Copy, Debug)]
pub enum MemoryCode { MemoryStale, Sensitive, Limit, TooLong, Empty, ProjectUnregistered, WriteFailed }

pub struct Origin {
    pub tool: Option<String>,
    pub app: Option<String>,
    pub display: Option<String>,
    pub section: Option<String>,
}

pub struct ScopeIn { pub scope: Scope, pub project_id: String, pub used: u32 }
pub struct ScopeOpt { pub scope: Scope, pub key: String, pub project_id: String, pub used: u32 }

pub struct RowFacts {
    pub key: String,
    pub scope_key: String,
    pub text: String,
    pub draft: String,
    pub chars: u32,
    pub ready: bool,
    pub editing: bool,
    pub original_sensitive: bool,
    pub draft_sensitive: bool,
}

#[derive(Debug)]
pub struct Effective { pub chars: u32, pub edited: bool, pub ok: bool, pub why: Option<Why> }

pub struct UsageLine { pub key: String, pub used: u32, pub add: u64, pub exceeded: bool }
pub struct BarVerdict { pub why: BarWhy, pub run_disabled: bool }
pub struct ApplyItem {
    pub key: String,
    pub scope: Scope,
    pub scope_key: String,
    pub project_id: Option<String>,
    pub text: Option<String>,
    pub confirm_sensitive: bool,
    pub title: String,
}

pub fn memory_tool_name(tool: &str) -> &str {
    match tool {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "qwen" => "Qwen Code",
        "gemini" => "Gemini CLI",
        "grok" => "Grok",
        "windsurf" => "Windsurf",
        _ => tool,
    }
}

pub fn memory_app_name(app: &str) -> &str {
    match app {
        "chatgpt" => "ChatGPT",
        "claude" => "Claude",
        "gemini" => "Gemini",
        "copilot" => "Copilot",
        "perplexity" => "Perplexity",
        "other" => "migrate.mem.app.other",
        _ => app,
    }
}

pub fn origin_text(origin: Origin) -> String {
    let who = match origin.tool.as_deref().filter(|tool| !tool.is_empty()) {
        Some(tool) => memory_tool_name(tool),
        None => memory_app_name(origin.app.as_deref().unwrap_or("")),
    };
    let mut out = String::new();
    for part in [who, origin.display.as_deref().unwrap_or(""), origin.section.as_deref().unwrap_or("")] {
        if !part.is_empty() {
            if !out.is_empty() { out.push_str(" · "); }
            out.push_str(part);
        }
    }
    out
}

pub fn memory_code(code: &str) -> Option<MemoryCode> {
    use MemoryCode::*;
    Some(match code {
        "memory-stale" => MemoryStale,
        "sensitive" => Sensitive,
        "limit" => Limit,
        "too-long" => TooLong,
        "empty" => Empty,
        "project-unregistered" => ProjectUnregistered,
        "write-failed" => WriteFailed,
        _ => return None,
    })
}

pub fn snippet(text: &str, max: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(max) {
        let mut out = text[..end].to_owned();
        out.push('…');
        return out;
    }
    text.to_owned()
}

pub fn scope_options(scopes: &[ScopeIn]) -> Vec<ScopeOpt> {
    let mut options = Vec::new();
    if !scopes.iter().any(|item| item.scope == Scope::Global) {
        options.push(ScopeOpt { scope: Scope::Global, key: "global".into(), project_id: String::new(), used: 0 });
    }
    for item in scopes {
        if item.scope == Scope::Global {
            options.push(ScopeOpt { scope: Scope::Global, key: "global".into(), project_id: String::new(), used: item.used });
        } else if !item.project_id.is_empty() {
            let mut key = String::from("p:");
            key.push_str(&item.project_id);
            options.push(ScopeOpt { scope: Scope::Project, key, project_id: item.project_id.clone(), used: item.used });
        }
    }
    options
}

fn edited(row: &RowFacts) -> bool {
    row.editing && row.draft != row.text
}

pub fn effective(row: &RowFacts, item_max: u32) -> Effective {
    if !row.editing {
        return Effective { chars: row.chars, edited: false, ok: row.ready, why: None };
    }
    let chars = normalize_memory_text(&row.draft).map_or(0, |norm| norm.chars().count() as u32);
    let why = if chars == 0 { Some(Why::Empty) } else if chars > item_max { Some(Why::Over) } else { None };
    Effective { chars, edited: edited(row), ok: why.is_none(), why }
}

pub fn sensitive_now(row: &RowFacts) -> bool {
    if edited(row) { row.draft_sensitive } else { row.original_sensitive }
}

fn find_row<'a>(rows: &'a [RowFacts], key: &str) -> Option<&'a RowFacts> {
    rows.iter().rev().find(|row| row.key == key)
}

pub fn bar_lines(rows: &[RowFacts], picked: &[String], options: &[ScopeOpt], item_max: u32, scope_max: u32) -> Vec<UsageLine> {
    let mut adds = Vec::new();
    for key in picked {
        if let Some(row) = find_row(rows, key) {
            adds.push((row.scope_key.clone(), effective(row, item_max).chars));
        }
    }
    let mut lines = Vec::new();
    for option in options {
        let add = adds.iter().filter(|(key, _)| *key == option.key).map(|(_, n)| u64::from(*n)).sum::<u64>();
        if add != 0 || option.key == "global" {
            let exceeded = u64::from(option.used) + add > u64::from(scope_max);
            lines.push(UsageLine { key: option.key.clone(), used: option.used, add, exceeded });
        }
    }
    lines
}

pub fn bar_over(lines: &[UsageLine]) -> Vec<String> {
    lines.iter().filter(|line| line.exceeded).map(|line| line.key.clone()).collect()
}

pub fn bar_verdict(picked: u32, over: bool, apply_max: u32, busy: bool) -> BarVerdict {
    let why = if over { BarWhy::Over } else if picked > apply_max { BarWhy::TooMany } else { BarWhy::Unset };
    BarVerdict { why, run_disabled: busy || picked == 0 || over || picked > apply_max }
}

pub fn apply_items(rows: &[RowFacts], picked: &[String], options: &[ScopeOpt]) -> Vec<ApplyItem> {
    let mut items = Vec::new();
    for key in picked {
        let Some(row) = find_row(rows, key) else { continue };
        let option = options.iter().rev().find(|option| option.key == row.scope_key).unwrap_or(&options[0]);
        let project_id = (option.scope == Scope::Project && !option.project_id.is_empty()).then(|| option.project_id.clone());
        let (text, title) = if edited(row) {
            let norm = normalize_memory_text(&row.draft).unwrap_or_default();
            (Some(row.draft.clone()), snippet(&norm, 80))
        } else {
            (None, snippet(&row.text, 80))
        };
        items.push(ApplyItem {
            key: key.clone(), scope: option.scope, scope_key: option.key.clone(),
            project_id, text, confirm_sensitive: sensitive_now(row), title,
        });
    }
    items
}
