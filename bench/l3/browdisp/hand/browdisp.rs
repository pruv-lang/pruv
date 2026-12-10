// LMAP-EC / LMAP-YA hand Rust (written first): Lair dc75b4738 src/backend/browser-tools.ts, the display half
// (l159-270): `SECRET_NAME`, `SECRET_PAIR`, `URL_DEPTH`, the verdict half of `urlForDisplay`, `chars`,
// `browserResultForDisplay`, `OMITTED_TEXT`, `browserDetailI18n`, `browserToolShortName`, the decisions of
// `browserInputForDisplay`. root.pruv has the same fns in the same order. The regexes are byte scanners with ASCII case
// folding (`ascii_lower`); `\s` is the exact JS white space set in UTF-8 (`space_len`, copied from LMAP-AZ diagredact /
// LMAP-CM echoredact). The WHATWG URL parse, the JSON walk and the text building stay in the host, which passes enums
// and borrowed texts.
#![allow(dead_code)]

// the frame of urlForDisplay(value, depth): `***`, the length text, or the rebuilt address (hide user / fragment)
#[derive(Clone, Copy)]
pub enum UrlHide {
    Stars,
    Length,
    Show(bool, bool),
}

// a nested address in a query value: `//..` or `scheme://..`
#[derive(Clone, Copy, PartialEq)]
pub enum Nested {
    Slash,
    Scheme,
}

#[derive(Clone, Copy)]
pub enum QueryValue {
    Keep,
    Hide,
    NestedSlash,
    NestedScheme,
}

// a start and the end before the match's tail, in bytes
#[derive(Clone, Copy)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy)]
pub enum Lang {
    Ko,
    En,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    Other,
    Evaluate,
    Drag,
    Type,
    Dialog,
    Fill,
    Open,
    Navigate,
    Run,
}

// an input key: `Unlisted` is not in the tool's schema, `Other` is in it with no rule of its own
#[derive(Clone, Copy, PartialEq)]
pub enum Key {
    Unlisted,
    Other,
    Expression,
    From,
    To,
    Text,
    Html,
    Value,
    Values,
    Fields,
    Url,
    Steps,
}

#[derive(Clone, Copy, PartialEq)]
pub enum VType {
    Str,
    Number,
    Boolean,
    Array,
    Object,
    Null,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Rule {
    Plain,
    ScriptLength,
    DragEntry,
    TextLength,
    ValuesCount,
    Fields,
    Url,
    Steps,
    Dropped,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    Omitted,
    ScriptLength,
    DragEntry,
    TextLength,
    Count,
    Fields,
    Url,
    Steps,
    PlainText,
    KeptScalar,
    Dropped,
}

pub struct InputForms {
    pub forms: Vec<Form>,
    pub dropped: usize,
}

#[derive(Clone, Copy)]
pub enum StepTool {
    Omitted,
    KeptWithArgs,
    KeptNoArgs,
}

// ---------------------------------------------------------------- JS white space (`\s`)
// The JS `\s` char starting at `k`: its UTF-8 length, 0 if none. (LMAP-AZ diagredact `space_len`, unchanged.)
fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let (c1, c2) = (b[k + 1], b[k + 2]);
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    0
}

// `\s*` from `k`: the end of the run of JS white space (LMAP-CM echoredact `skip_space`, unchanged)
fn skip_space(b: &[u8], k: usize) -> usize {
    let mut p = k;
    while p < b.len() {
        let s = space_len(b, p);
        if s == 0 {
            break;
        }
        p += s;
    }
    p
}

// ---------------------------------------------------------------- SECRET_NAME / SECRET_PAIR (l159, l161)
// ASCII lower case
fn ascii_lower(c: u8) -> u8 {
    c.to_ascii_lowercase()
}

// `lit` (lower case ASCII) at `i`, ASCII case folded (`/i` without `u` folds only ASCII)
fn lit_at(b: &[u8], i: usize, lit: &[u8]) -> bool {
    let m = lit.len();
    if i + m > b.len() {
        return false;
    }
    let mut j = 0;
    while j < m {
        if ascii_lower(b[i + j]) != lit[j] {
            return false;
        }
        j += 1;
    }
    true
}

// `token|secret|key|session|auth|password|code|sig` at `i` (each keyword is whole `\w`, so which one does not matter)
fn keyword_at(b: &[u8], i: usize) -> bool {
    let c = ascii_lower(b[i]);
    if c == b't' {
        return lit_at(b, i, b"token");
    }
    if c == b's' {
        return lit_at(b, i, b"secret") || lit_at(b, i, b"session") || lit_at(b, i, b"sig");
    }
    if c == b'k' {
        return lit_at(b, i, b"key");
    }
    if c == b'a' {
        return lit_at(b, i, b"auth");
    }
    if c == b'p' {
        return lit_at(b, i, b"password");
    }
    if c == b'c' {
        return lit_at(b, i, b"code");
    }
    false
}

// SECRET_NAME.test(name)
pub fn secret_name(name: &str) -> bool {
    let b = name.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if keyword_at(b, i) {
            return true;
        }
        i += 1;
    }
    false
}

// `[\w.-]`
fn word_dot_dash(c: u8) -> bool {
    let l = ascii_lower(c);
    (l >= b'a' && l <= b'z') || (c >= b'0' && c <= b'9') || c == b'_' || c == b'.' || c == b'-'
}

// SECRET_PAIR.test(text): a keyword, `[\w.-]*`, `\s*`, then `=` or `:`. The three classes are disjoint, so each step is
// greedy; a keyword that fails skips to the end of its `[\w.-]` run (a later keyword in the run ends there too).
pub fn secret_pair(text: &str) -> bool {
    let b = text.as_bytes();
    let n = b.len();
    let mut i = 0;
    while i < n {
        if keyword_at(b, i) {
            let mut j = i + 1;
            while j < n && word_dot_dash(b[j]) {
                j += 1;
            }
            let k = skip_space(b, j);
            if k < n && (b[k] == b'=' || b[k] == b':') {
                return true;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    false
}

// ---------------------------------------------------------------- urlForDisplay verdicts (l162-185)
// URL_DEPTH
pub fn url_depth() -> usize {
    return 3;
}

// The frame of urlForDisplay(value, depth): `***` when the depth is over URL_DEPTH, the length text when `new URL` threw,
// else the rebuilt address with the user and password / the fragment hidden.
pub fn url_hide(parsed: bool, has_user: bool, has_hash: bool, depth: usize) -> UrlHide {
    if depth > url_depth() {
        return UrlHide::Stars;
    }
    if !parsed {
        return UrlHide::Length;
    }
    UrlHide::Show(has_user, has_hash)
}

// A query value: `//` nested address (/^\/\//), a scheme nested address (/^[a-z][\w+.-]*:\/\//i), or neither
pub fn nested_url_kind(raw: &str) -> Option<Nested> {
    let b = raw.as_bytes();
    let n = b.len();
    if n >= 2 && b[0] == b'/' && b[1] == b'/' {
        return Some(Nested::Slash);
    }
    if n == 0 || ascii_lower(b[0]) < b'a' || ascii_lower(b[0]) > b'z' {
        return None;
    }
    let mut j = 1;
    while j < n && (word_dot_dash(b[j]) || b[j] == b'+') {
        j += 1;
    }
    if j + 3 <= n && b[j] == b':' && b[j + 1] == b'/' && b[j + 2] == b'/' {
        return Some(Nested::Scheme);
    }
    None
}

// /[^\s/]+:[^\s/]*@/.test(raw): inside one run of `[^\s/]` chars, a `:` after the run's first char and an `@` after it
fn userinfo_like(raw: &str) -> bool {
    let b = raw.as_bytes();
    let n = b.len();
    let mut p = 0;
    let mut run_start = true;
    let mut colon = false;
    while p < n {
        let s = space_len(b, p);
        if s > 0 || b[p] == b'/' {
            run_start = true;
            colon = false;
            p += if s > 0 { s } else { 1 };
        } else {
            if b[p] == b'@' && colon {
                return true;
            }
            if b[p] == b':' && !run_start {
                colon = true;
            }
            run_start = false;
            p += 1;
        }
    }
    false
}

// One query pair (decoded name, raw value) of urlForDisplay: `***`, a nested `//` address (the host shows
// urlForDisplay(`https:` + raw, depth + 1) without `https:`), a nested scheme address (urlForDisplay(raw, depth + 1)),
// or keep
pub fn query_value(name: &str, raw: &str) -> QueryValue {
    if secret_name(name) {
        return QueryValue::Hide;
    }
    match nested_url_kind(raw) {
        Some(kind) => {
            if kind == Nested::Slash {
                return QueryValue::NestedSlash;
            }
            return QueryValue::NestedScheme;
        }
        None => {}
    }
    if secret_pair(raw) || userinfo_like(raw) {
        return QueryValue::Hide;
    }
    QueryValue::Keep
}

// ---------------------------------------------------------------- chars (l189), counts
// `1 char` / `N chars`, `1 item` / `N items`: true when the count takes the plural
pub fn plural(count: usize) -> bool {
    count != 1
}

// ---------------------------------------------------------------- browserResultForDisplay (l192-201)
// /(?:^|__|\.)browser_evaluate$/.test(tool)
pub fn is_evaluate(name: &str) -> bool {
    let b = name.as_bytes();
    let n = b.len();
    let lit = b"browser_evaluate";
    if n < 16 || &b[n - 16..] != lit {
        return false;
    }
    let s = n - 16;
    s == 0 || (s >= 2 && b[s - 2] == b'_' && b[s - 1] == b'_') || b[s - 1] == b'.'
}

// `[^\s<>"'`]` at `p`: false on JS white space and the five ASCII stops
fn url_char(b: &[u8], p: usize) -> bool {
    let c = b[p];
    if c == b'<' || c == b'>' || c == b'"' || c == b'\'' || c == b'`' {
        return false;
    }
    space_len(b, p) == 0
}

// `[.,;:!?)\]}]`
fn tail_char(c: u8) -> bool {
    c == b'.' || c == b',' || c == b';' || c == b':' || c == b'!' || c == b'?' || c == b')' || c == b']' || c == b'}'
}

// /https?:\/\/[^\s<>"'`]+/gi over the text: per match the start and the end before its tail /[.,;:!?)\]}]+$/ (the host
// shows urlForDisplay of the span and keeps the tail). Left to right, non-overlapping, the next search from the match end.
pub fn url_spans(text: &str) -> Vec<Span> {
    let b = text.as_bytes();
    let n = b.len();
    let mut out: Vec<Span> = Vec::new();
    let mut i = 0;
    while i + 7 < n {
        if ascii_lower(b[i]) == b'h' && lit_at(b, i, b"http") {
            let mut q = i + 4;
            if ascii_lower(b[q]) == b's' {
                q += 1;
            }
            if q + 3 < n && b[q] == b':' && b[q + 1] == b'/' && b[q + 2] == b'/' && url_char(b, q + 3) {
                let mut e = q + 4;
                while e < n && url_char(b, e) {
                    e += 1;
                }
                let mut t = e;
                while t > q + 3 && tail_char(b[t - 1]) {
                    t -= 1;
                }
                out.push(Span { start: i, end: t });
                i = e;
                continue;
            }
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------- OMITTED_TEXT (l203), browserDetailI18n (l206)
// OMITTED_TEXT[lang]
pub fn omitted_text(lang: Lang) -> String {
    match lang {
        Lang::Ko => String::from("값 생략"),
        Lang::En => String::from("value omitted"),
    }
}

// browserDetailI18n(ko, en) !== undefined (an absent text is ''): both set and different
pub fn detail_i18n(ko: &str, en: &str) -> bool {
    ko.len() > 0 && en.len() > 0 && ko.as_bytes() != en.as_bytes()
}

// ---------------------------------------------------------------- browserToolShortName (l211)
// the byte start of the name after /^(mcp__lair_app__|lair_app__|lair_app\.)/
pub fn short_name(name: &str) -> usize {
    let b = name.as_bytes();
    if b.starts_with(b"mcp__lair_app__") {
        return 15;
    }
    if b.starts_with(b"lair_app__") {
        return 10;
    }
    if b.starts_with(b"lair_app.") {
        return 9;
    }
    0
}

// ---------------------------------------------------------------- browserInputForDisplay (l219-270)
// `s.length` in UTF-16 units, from the UTF-8 bytes (LMAP-CM echoredact `utf16_units`, unchanged)
pub fn utf16_units(s: &str) -> usize {
    let b = s.as_bytes();
    let mut u = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c < 128 || c >= 192 {
            u += 1;
        }
        if c >= 240 {
            u += 1;
        }
        i += 1;
    }
    u
}

// `plain`: value.length > 300 ? value.slice(0, 300) + '…' : value -> the byte end of the 300-unit cut, None if whole. A
// cut inside a surrogate pair ends before the pair (TS keeps a lone high surrogate: KD-1).
pub fn plain_cut(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let n = b.len();
    let mut u: usize = 0;
    let mut i = 0;
    while i < n {
        let c = b[i];
        let w: usize = if c >= 240 { 2 } else if c < 128 || c >= 192 { 1 } else { 0 };
        if w > 0 && u + w > 300 {
            return Some(i);
        }
        u += w;
        i += 1;
    }
    None
}

// item.ref kept when a string of at most 200 units, item.selector at most 300 (drag ends and fill fields)
pub fn ref_kept(text: &str) -> bool {
    utf16_units(text) <= 200
}

pub fn selector_kept(text: &str) -> bool {
    utf16_units(text) <= 300
}

// The rule of a field (op x key); a key outside the schema is dropped.
pub fn field_rule(op: Op, key: Key) -> Rule {
    if key == Key::Unlisted {
        return Rule::Dropped;
    }
    if op == Op::Evaluate && key == Key::Expression {
        return Rule::ScriptLength;
    }
    if op == Op::Drag && (key == Key::From || key == Key::To) {
        return Rule::DragEntry;
    }
    if (op == Op::Type || op == Op::Dialog) && (key == Key::Text || key == Key::Html) {
        return Rule::TextLength;
    }
    if op == Op::Fill && key == Key::Value {
        return Rule::TextLength;
    }
    if op == Op::Fill && key == Key::Values {
        return Rule::ValuesCount;
    }
    if op == Op::Fill && key == Key::Fields {
        return Rule::Fields;
    }
    if key == Key::Url && (op == Op::Open || op == Op::Navigate) {
        return Rule::Url;
    }
    if op == Op::Run && key == Key::Steps {
        return Rule::Steps;
    }
    Rule::Plain
}

// The shown form of a value under a rule.
pub fn value_form(rule: Rule, vtype: VType) -> Form {
    match rule {
        Rule::Dropped => Form::Dropped,
        Rule::DragEntry => Form::DragEntry,
        Rule::ScriptLength => {
            if vtype == VType::Str {
                return Form::ScriptLength;
            }
            Form::Omitted
        }
        Rule::TextLength => {
            if vtype == VType::Str {
                return Form::TextLength;
            }
            Form::Omitted
        }
        Rule::Url => {
            if vtype == VType::Str {
                return Form::Url;
            }
            Form::Omitted
        }
        Rule::ValuesCount => {
            if vtype == VType::Array {
                return Form::Count;
            }
            Form::Omitted
        }
        Rule::Fields => {
            if vtype == VType::Array {
                return Form::Fields;
            }
            Form::Omitted
        }
        Rule::Steps => {
            if vtype == VType::Array {
                return Form::Steps;
            }
            Form::Omitted
        }
        Rule::Plain => {
            if vtype == VType::Str {
                return Form::PlainText;
            }
            if vtype == VType::Number || vtype == VType::Boolean {
                return Form::KeptScalar;
            }
            Form::Omitted
        }
    }
}

// The decisions of one browserInputForDisplay call (the host calls it only for a tool with a spec): the form of each
// field in order, and the dropped count.
pub fn input_forms(op: Op, keys: &[Key], vtypes: &[VType]) -> InputForms {
    let mut forms: Vec<Form> = Vec::new();
    let mut dropped: usize = 0;
    let mut k = 0;
    while k < keys.len() {
        let f = value_form(field_rule(op, keys[k]), vtypes[k]);
        if f == Form::Dropped {
            dropped += 1;
        }
        forms.push(f);
        k += 1;
    }
    InputForms { forms, dropped }
}

// run steps shown: at most 20
pub fn run_step_cap(count: usize) -> usize {
    if count > 20 {
        return 20;
    }
    count
}

// One run step: the tool omitted (not a string or over 100 units), no args; the tool kept, args shown by recursion (the
// host looks the tool up; an unknown tool shows none); or the tool kept, no args (args not an object, or the tool is
// exactly `browser_run`).
pub fn step_tool(is_string: bool, tool: &str, args: VType) -> StepTool {
    if !is_string || utf16_units(tool) > 100 {
        return StepTool::Omitted;
    }
    if args != VType::Object || tool.as_bytes() == b"browser_run" {
        return StepTool::KeptNoArgs;
    }
    StepTool::KeptWithArgs
}
