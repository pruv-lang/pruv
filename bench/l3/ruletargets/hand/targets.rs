// LMAP-AG hand Rust: src/backend/migrate/rule-targets.ts (whole file) at Lair 657ef63e.
// String unions are i64 codes (LMAPK-N2): engines CLAUDE..QWEN, TargetRel AGENTS..QWEN_MD (0 = none),
// role BODY / LINK, RuleWriteAction CREATE..STRIP, RuleNoteCode HIDDEN_CHARS..LINK_UNKNOWN.
// `TargetFile.line` (always linkLineOf(rel) when present) is the flag `has_line`; the text comes from link_line_of.
// `Set<TargetRel>` (insertion order) is a Vec with a contains check before each push.

pub const CLAUDE: i64 = 1;
pub const CODEX: i64 = 2;
pub const GROK: i64 = 3;
pub const OPENCODE: i64 = 4;
pub const QWEN: i64 = 5;

pub const AGENTS_MD: i64 = 1;
pub const OVERRIDE_MD: i64 = 2;
pub const CLAUDE_MD: i64 = 3;
pub const NESTED_MD: i64 = 4;
pub const QWEN_MD: i64 = 5;

pub const BODY: i64 = 1;
pub const LINK: i64 = 2;

pub const CREATE: i64 = 1;
pub const APPEND: i64 = 2;
pub const LINK_CREATE: i64 = 3;
pub const LINK_APPEND: i64 = 4;

pub const LINK_UNKNOWN: i64 = 9;

// opencodeAbove: 0 absent, 1 'agents', 2 'claude'.
pub const ABOVE_AGENTS: i64 = 1;
pub const ABOVE_CLAUDE: i64 = 2;

#[derive(Clone, Copy)]
pub struct Facts {
    pub agents: bool,
    pub override_md: bool,
    pub claude: bool,
    pub claude_nested: bool,
    pub qwen: bool,
    pub claude_local: bool,
    pub opencode_above: i64,
}

pub struct TargetInput {
    pub engines: Vec<i64>,
    pub has: Facts,
    pub claude_above: bool,
    pub linked: bool,
    pub claude_changed: bool,
}

#[derive(Clone, Copy)]
pub struct TargetFile {
    pub rel: i64,
    pub role: i64,
    pub action: i64,
    pub has_line: bool,
}

pub struct TargetPlan {
    pub files: Vec<TargetFile>,
    pub notes: Vec<i64>,
}

fn exists_of(has: &Facts, rel: i64) -> bool {
    if rel == AGENTS_MD { has.agents } else if rel == OVERRIDE_MD { has.override_md } else if rel == CLAUDE_MD { has.claude } else if rel == QWEN_MD { has.qwen } else { has.claude_nested }
}

pub fn claude_file_of(has: &Facts) -> i64 {
    if !has.claude && has.claude_nested { NESTED_MD } else { CLAUDE_MD }
}

pub fn link_line_of(rel: i64) -> String {
    if rel == NESTED_MD { "@../AGENTS.md".to_string() } else { "@AGENTS.md".to_string() }
}

fn has_engine(engines: &Vec<i64>, e: i64) -> bool {
    let mut i = 0;
    while i < engines.len() {
        if engines[i] == e { return true; }
        i += 1;
    }
    false
}

fn add(body: &mut Vec<i64>, rel: i64) {
    if !has_engine(body, rel) { body.push(rel); }
}

fn any_but_override(body: &Vec<i64>) -> bool {
    let mut i = 0;
    while i < body.len() {
        if body[i] != OVERRIDE_MD { return true; }
        i += 1;
    }
    false
}

pub fn targets_for(input: &TargetInput) -> TargetPlan {
    let has = &input.has;
    let claude = has_engine(&input.engines, CLAUDE);
    let codex = has_engine(&input.engines, CODEX);
    let grok = has_engine(&input.engines, GROK);
    let opencode = has_engine(&input.engines, OPENCODE);
    let qwen = has_engine(&input.engines, QWEN);
    let family = has.claude || has.claude_nested || has.claude_local || input.claude_above;
    let claude_file = claude_file_of(has);
    let mut body: Vec<i64> = Vec::with_capacity(4);
    let mut notes: Vec<i64> = Vec::new();
    let mut link: i64 = 0;
    if !family && !has.override_md {
        add(&mut body, AGENTS_MD);
        if claude && input.claude_changed { notes.push(LINK_UNKNOWN); }
    } else {
        if codex { add(&mut body, if has.override_md { OVERRIDE_MD } else { AGENTS_MD }); }
        if claude {
            if !family {
                add(&mut body, AGENTS_MD);
                if input.claude_changed { notes.push(LINK_UNKNOWN); }
            } else if input.linked {
                add(&mut body, AGENTS_MD);
            } else if codex && !has.override_md {
                link = claude_file;
            } else {
                add(&mut body, claude_file);
            }
        }
        if grok && link == 0 && !any_but_override(&body) {
            add(&mut body, if has.agents { AGENTS_MD } else if has.claude { CLAUDE_MD } else if has.claude_nested { NESTED_MD } else { AGENTS_MD });
        }
        if opencode && !has_engine(&body, AGENTS_MD) {
            add(&mut body, if has.agents || has.opencode_above == ABOVE_AGENTS { AGENTS_MD } else if has.claude || has.opencode_above == ABOVE_CLAUDE { CLAUDE_MD } else { AGENTS_MD });
        }
    }
    if qwen && !has_engine(&body, AGENTS_MD) {
        if has_engine(&body, CLAUDE_MD) && opencode { add(&mut body, QWEN_MD); } else { add(&mut body, AGENTS_MD); }
    }
    if body.is_empty() && link == 0 { add(&mut body, AGENTS_MD); }
    let mut files: Vec<TargetFile> = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let rel = body[i];
        files.push(TargetFile { rel, role: BODY, action: if exists_of(has, rel) { APPEND } else { CREATE }, has_line: false });
        i += 1;
    }
    if link != 0 {
        files.push(TargetFile { rel: link, role: LINK, action: if exists_of(has, link) { LINK_APPEND } else { LINK_CREATE }, has_line: true });
    }
    TargetPlan { files, notes }
}

pub fn link_target_of(has: &Facts) -> TargetFile {
    let rel = claude_file_of(has);
    TargetFile { rel, role: LINK, action: if exists_of(has, rel) { LINK_APPEND } else { LINK_CREATE }, has_line: true }
}

pub fn bridge_source_of(has: &Facts) -> i64 {
    if has.claude { CLAUDE_MD } else if has.claude_nested { NESTED_MD } else { 0 }
}

// One line of `text` ends at the first CR or LF from `start` (split(/\r\n|\n|\r/)); returns the line end.
fn line_end(t: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < t.len() && t[i] != 10 && t[i] != 13 { i += 1; }
    i
}

// `^ {0,3}`: the index after up to three leading spaces, or -1 when a fourth space follows.
fn indent_end(t: &[u8], lo: usize, hi: usize) -> i64 {
    let mut i = lo;
    while i < hi && i - lo < 3 && t[i] == 32 { i += 1; }
    if i < hi && t[i] == 32 { return -1; }
    i as i64
}

fn run_len(t: &[u8], at: usize, hi: usize, ch: u8) -> usize {
    let mut i = at;
    while i < hi && t[i] == ch { i += 1; }
    i - at
}

// outsideFences: the lines outside ``` / ~~~ fences, joined with LF.
fn outside_fences(text: &str) -> String {
    let t = text.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut first = true;
    let mut fence_ch: u8 = 0;
    let mut fence_size: usize = 0;
    let mut start = 0;
    while start <= t.len() {
        let end = line_end(t, start);
        if fence_ch != 0 {
            // close: ^ {0,3}<ch>{size,}[ \t]*$
            let a = indent_end(t, start, end);
            if a >= 0 {
                let a = a as usize;
                let n = run_len(t, a, end, fence_ch);
                let mut k = a + n;
                while k < end && (t[k] == 32 || t[k] == 9) { k += 1; }
                if n >= fence_size && k == end { fence_ch = 0; }
            }
        } else {
            let mut opened = false;
            let a = indent_end(t, start, end);
            if a >= 0 && (a as usize) < end && (t[a as usize] == 96 || t[a as usize] == 126) {
                let a = a as usize;
                let n = run_len(t, a, end, t[a]);
                if n >= 3 { fence_ch = t[a]; fence_size = n; opened = true; }
            }
            if !opened {
                if !first { out.push('\n'); }
                out.push_str(&text[start..end]);
                first = false;
            }
        }
        if end == t.len() {
            start = t.len() + 1;
        } else if t[end] == 13 && end + 1 < t.len() && t[end + 1] == 10 {
            start = end + 2;
        } else {
            start = end + 1;
        }
    }
    out
}

// .replace(/`[^`\n]*`/g, ''): drop each inline code span.
fn strip_code(v: &str) -> String {
    let t = v.as_bytes();
    let mut out = String::with_capacity(t.len());
    let mut from = 0;
    let mut i = 0;
    while i < t.len() {
        let mut next = i + 1;
        if t[i] == 96 {
            let mut j = i + 1;
            while j < t.len() && t[j] != 96 && t[j] != 10 { j += 1; }
            if j < t.len() && t[j] == 96 {
                out.push_str(&v[from..i]);
                next = j + 1;
                from = next;
            }
        }
        i = next;
    }
    out.push_str(&v[from..]);
    out
}

// ASCII `\w` (no `u` flag) and the classes around the link.
fn is_word(b: u8) -> bool { b.is_ascii_digit() || b.is_ascii_uppercase() || b.is_ascii_lowercase() || b == 95 }
fn before_ok(b: u8) -> bool { !(is_word(b) || b == 64 || b == 47 || b == 46 || b == 45) }
fn after_ok(b: u8) -> bool { !(is_word(b) || b == 46 || b == 45) }

fn link_at(t: &[u8], at: usize, path: &[u8]) -> bool {
    let name = b"AGENTS.md";
    let end = at + path.len() + name.len();
    end <= t.len() && &t[at..at + path.len()] == path && &t[at + path.len()..end] == name && (end == t.len() || after_ok(t[end]))
}

fn str_is(a: &str, b: &str) -> bool { a.len() == b.len() && a.as_bytes() == b.as_bytes() }

pub fn has_agents_link(text: &str, declaring_rel: &str) -> bool {
    let nested;
    if str_is(declaring_rel, "CLAUDE.md") {
        nested = false;
    } else if str_is(declaring_rel, ".claude/CLAUDE.md") {
        nested = true;
    } else {
        return false;
    }
    let fenced = outside_fences(text);
    let visible = strip_code(&fenced);
    let t = visible.as_bytes();
    let mut i = 0;
    while i < t.len() {
        if t[i] == 64 && (i == 0 || before_ok(t[i - 1])) {
            let found = if nested { link_at(t, i + 1, b"../") } else { link_at(t, i + 1, b"./") || link_at(t, i + 1, b"") };
            if found { return true; }
        }
        i += 1;
    }
    false
}

// Driver shape (as root.pruv targets_for_codes): `[n, (rel, role, action, has_line) * n, notes...]`.
pub fn targets_for_codes(engines: &[i64], has: Facts, claude_above: bool, linked: bool, claude_changed: bool) -> Vec<i64> {
    let mut list: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < engines.len() { list.push(engines[i]); i += 1; }
    let plan = targets_for(&TargetInput { engines: list, has, claude_above, linked, claude_changed });
    let mut out: Vec<i64> = Vec::new();
    out.push(plan.files.len() as i64);
    let mut k = 0;
    while k < plan.files.len() {
        let f = plan.files[k];
        out.push(f.rel); out.push(f.role); out.push(f.action); out.push(if f.has_line { 1 } else { 0 });
        k += 1;
    }
    let mut j = 0;
    while j < plan.notes.len() { out.push(plan.notes[j]); j += 1; }
    out
}
