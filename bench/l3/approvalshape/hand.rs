// A single allocation for all nodes. Direct children occupy a contiguous range.
// The decoder preserves Object.keys order and emits only the last value of a key.
pub enum Value {
    Null,
    Flag(bool),
    Number(f64),
    Text(String),
    Array(usize, usize),
    Object(usize, usize),
}
pub struct Node {
    pub key: String,
    pub value: Value,
}
pub struct Choice {
    pub value: String,
    pub label: String,
}
pub enum DefaultValue {
    Missing,
    Flag(bool),
    Number(f64),
    Text(String),
    Many(Vec<String>),
}
pub struct Field {
    pub name: String,
    pub label: String,
    pub description: Option<String>,
    pub required: bool,
    pub kind: String,
    pub options: Vec<Choice>,
    pub format: Option<String>,
    pub min_length: Option<f64>,
    pub max_length: Option<f64>,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub min_items: Option<f64>,
    pub max_items: Option<f64>,
    pub initial: DefaultValue,
}
pub struct Answer {
    pub key: String,
    pub value: String,
}
pub struct Question {
    pub question: String,
    pub header: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}
pub struct QuestionOption {
    pub label: String,
    pub description: String,
}
const ELICITATION_TEXT: usize = 4000;
pub fn plain(doc: &[Node], i: usize) -> bool {
    i < doc.len() && matches!(doc[i].value, Value::Object(..))
}
struct Span {
    lo: usize,
    hi: usize,
}
fn span(doc: &[Node], i: usize, object: bool) -> Span {
    if i < doc.len() {
        match doc[i].value {
            Value::Object(lo, hi) if object && lo > 0 && lo <= hi && hi <= doc.len() => {
                return Span { lo, hi }
            }
            Value::Array(lo, hi) if !object && lo > 0 && lo <= hi && hi <= doc.len() => {
                return Span { lo, hi }
            }
            _ => {}
        }
    }
    Span { lo: 0, hi: 0 }
}
fn find(doc: &[Node], i: usize, key: &str) -> usize {
    let r = span(doc, i, true);
    for j in r.lo..r.hi {
        if doc[j].key == key {
            return j;
        }
    }
    doc.len()
}
fn is(doc: &[Node], i: usize, s: &str) -> bool {
    i < doc.len() && matches!(&doc[i].value, Value::Text(t) if t==s)
}
fn nonblank(s: &str) -> bool {
    for c in s.chars() {
        if c != '\u{feff}' && (c == '\u{85}' || !c.is_whitespace()) {
            return true;
        }
    }
    false
}
fn short_text(doc: &[Node], i: usize, max: usize, filled: bool) -> bool {
    i < doc.len()
        && matches!(&doc[i].value, Value::Text(s) if (!filled || nonblank(s)) && s.encode_utf16().count() <= max)
}
fn flag(doc: &[Node], i: usize) -> bool {
    i < doc.len() && matches!(doc[i].value, Value::Flag(_))
}
fn truthy(doc: &[Node], i: usize) -> bool {
    if i >= doc.len() {
        return false;
    }
    match &doc[i].value {
        Value::Null => false,
        Value::Flag(b) => *b,
        Value::Number(n) => *n != 0.,
        Value::Text(s) => !s.is_empty(),
        _ => true,
    }
}
pub fn valid_questions(doc: &[Node]) -> bool {
    let qs = span(doc, 0, false);
    if !(1..=4).contains(&(qs.hi - qs.lo)) {
        return false;
    }
    for i in qs.lo..qs.hi {
        let q = find(doc, i, "question");
        if !short_text(doc, q, 2000, true) {
            return false;
        }
        if let Value::Text(s) = &doc[q].value {
            for j in qs.lo..i {
                if is(doc, find(doc, j, "question"), s) {
                    return false;
                }
            }
        }
        if !short_text(doc, find(doc, i, "header"), 60, false)
            || !flag(doc, find(doc, i, "multiSelect"))
        {
            return false;
        }
        let opts = span(doc, find(doc, i, "options"), false);
        if !(2..=4).contains(&(opts.hi - opts.lo)) {
            return false;
        }
        for j in opts.lo..opts.hi {
            if !short_text(doc, find(doc, j, "label"), 200, true)
                || !short_text(doc, find(doc, j, "description"), 1000, false)
            {
                return false;
            }
        }
    }
    true
}
pub fn valid_answers(qs: &[Question], doc: &[Node]) -> bool {
    let a = span(doc, 0, true);
    if a.lo == 0 || a.hi - a.lo != qs.len() {
        return false;
    }
    for q in qs {
        if !short_text(doc, find(doc, 0, &q.question), 4000, true) {
            return false;
        }
    }
    true
}
// Answer maps have at most four distinct keys. Undefined is the empty map.
pub fn same_answers(left: &Option<Vec<Answer>>, right: &Option<Vec<Answer>>) -> bool {
    let Some(a) = left else {
        if let Some(other) = right {
            return other.is_empty();
        }
        return true;
    };
    let Some(b) = right else { return a.is_empty() };
    if a.len() != b.len() {
        return false;
    }
    for x in a {
        let mut found = false;
        for y in b {
            if x.key == y.key {
                if x.value != y.value {
                    return false;
                }
                found = true;
                break;
            }
        }
        if !found {
            return false;
        }
    }
    true
}
fn name_ok(s: &str) -> bool {
    if s.is_empty()
        || s.encode_utf16().count() > 200
        || matches!(s, "__proto__" | "constructor" | "prototype")
    {
        return false;
    }
    for c in s.chars() {
        if c < ' ' || c == '\u{7f}' {
            return false;
        }
    }
    true
}
fn number(doc: &[Node], i: usize, integer: bool, count: bool) -> Option<f64> {
    if i < doc.len() {
        if let Value::Number(n) = doc[i].value {
            if n.is_finite()
                && (!integer || n.fract() == 0.)
                && (!count || (0.0..=9007199254740991.).contains(&n))
            {
                return Some(n);
            }
        }
    }
    None
}
fn only_keys(doc: &[Node], i: usize, mode: &str) -> bool {
    let r = span(doc, i, true);
    for j in r.lo..r.hi {
        let k = doc[j].key.as_str();
        if mode == "schema" {
            if !matches!(k, "type" | "$schema" | "properties" | "required") {
                return false;
            }
        } else if mode == "item" {
            if !matches!(k, "type" | "enum") {
                return false;
            }
        } else if mode == "any" {
            if k != "anyOf" {
                return false;
            }
        } else if mode == "pair" {
            if !matches!(k, "const" | "title") {
                return false;
            }
        } else if !matches!(k, "type" | "description" | "title" | "default")
            && !(mode == "number" && matches!(k, "minimum" | "maximum"))
            && !(mode == "array" && matches!(k, "items" | "minItems" | "maxItems"))
            && !(mode == "string" && matches!(k, "format" | "minLength" | "maxLength"))
            && !(mode == "one" && k == "oneOf")
            && !(mode == "enum" && matches!(k, "enum" | "enumNames"))
        {
            return false;
        }
    }
    true
}
fn contains(options: &[Choice], doc: &[Node], i: usize) -> bool {
    for o in options {
        if is(doc, i, &o.value) {
            return true;
        }
    }
    false
}
fn choices(
    doc: &[Node],
    list: usize,
    titles: usize,
    pairs: bool,
    stored: bool,
) -> Option<Vec<Choice>> {
    let a = span(doc, list, false);
    let t = span(doc, titles, false);
    if a.hi == a.lo
        || a.hi - a.lo > 100
        || (titles < doc.len() && (t.lo == 0 || t.hi - t.lo != a.hi - a.lo))
    {
        return None;
    }
    let mut out = Vec::new();
    for j in a.lo..a.hi {
        let mut v = j;
        let mut l = doc.len();
        if pairs {
            if !stored && !only_keys(doc, j, "pair") {
                return None;
            }
            v = find(doc, j, if stored { "value" } else { "const" });
            l = find(doc, j, if stored { "label" } else { "title" });
        } else if t.lo != 0 {
            l = t.lo + (j - a.lo)
        }
        if !short_text(doc, v, 500, false)
            || contains(&out, doc, v)
            || ((pairs || t.lo != 0) && !short_text(doc, l, 500, false))
        {
            return None;
        }
        if let Value::Text(s) = &doc[v].value {
            let mut label = String::new();
            if l < doc.len() {
                if let Value::Text(x) = &doc[l].value {
                    label = x.clone()
                }
            }
            if label.is_empty() {
                label = s.clone()
            }
            out.push(Choice {
                value: s.clone(),
                label,
            });
        }
    }
    Some(out)
}
// Read fieldSchema's projection directly, without building a second JSON tree.
fn field_schema(doc: &[Node], i: usize, name: &str, required: bool, stored: bool) -> Option<Field> {
    if !name_ok(name) || !plain(doc, i) {
        return None;
    }
    let n = doc.len();
    let title = find(doc, i, if stored { "label" } else { "title" });
    let d = find(doc, i, "description");
    let mut label = String::new();
    if title < n {
        if !short_text(doc, title, 500, false) {
            return None;
        }
        if let Value::Text(s) = &doc[title].value {
            if nonblank(s) {
                label = s.clone()
            }
        }
    }
    if label.is_empty() {
        label = name.to_owned()
    }
    let mut description = None;
    if d < n && (!stored || truthy(doc, d)) {
        if !short_text(doc, d, ELICITATION_TEXT, false) {
            return None;
        }
        if let Value::Text(s) = &doc[d].value {
            if !s.is_empty() {
                description = Some(s.clone())
            }
        }
    }
    let f = Field {
        name: name.to_owned(),
        label,
        description,
        required,
        kind: String::new(),
        options: Vec::new(),
        format: None,
        min_length: None,
        max_length: None,
        minimum: None,
        maximum: None,
        min_items: None,
        max_items: None,
        initial: DefaultValue::Missing,
    };
    let ty = find(doc, i, "type");
    let def = find(doc, i, "default");
    if is(doc, ty, "boolean") {
        boolean_field(doc, i, def, stored, f)
    } else if is(doc, ty, "number") || is(doc, ty, "integer") {
        numeric_field(doc, i, ty, def, stored, f)
    } else if (stored && is(doc, ty, "multiselect")) || (!stored && is(doc, ty, "array")) {
        multi_field(doc, i, def, stored, f)
    } else if stored || is(doc, ty, "string") {
        string_field(doc, i, ty, def, stored, f)
    } else {
        None
    }
}
fn boolean_field(doc: &[Node], i: usize, def: usize, stored: bool, mut f: Field) -> Option<Field> {
    let n = doc.len();
    if !stored && !only_keys(doc, i, "boolean") {
        return None;
    }
    f.kind = "boolean".into();
    if def < n {
        if let Value::Flag(b) = doc[def].value {
            f.initial = DefaultValue::Flag(b)
        } else {
            return None;
        }
    }
    Some(f)
}
fn numeric_field(
    doc: &[Node],
    i: usize,
    ty: usize,
    def: usize,
    stored: bool,
    mut f: Field,
) -> Option<Field> {
    let n = doc.len();
    if !stored && !only_keys(doc, i, "number") {
        return None;
    }
    let int = is(doc, ty, "integer");
    f.kind = if int { "integer" } else { "number" }.into();
    let lo = find(doc, i, "minimum");
    let hi = find(doc, i, "maximum");
    if lo < n {
        f.minimum = Some(number(doc, lo, int, false)?)
    }
    if hi < n {
        f.maximum = Some(number(doc, hi, int, false)?)
    }
    if def < n {
        f.initial = DefaultValue::Number(number(doc, def, int, false)?)
    }
    Some(f)
}
fn multi_field(doc: &[Node], i: usize, def: usize, stored: bool, mut f: Field) -> Option<Field> {
    let n = doc.len();
    let mut list;
    let mut pairs = true;
    if stored {
        list = find(doc, i, "options");
    } else {
        if !only_keys(doc, i, "array") {
            return None;
        }
        let items = find(doc, i, "items");
        if !plain(doc, items) {
            return None;
        }
        list = find(doc, items, "anyOf");
        if span(doc, list, false).lo == 0 || !only_keys(doc, items, "any") {
            if !is(doc, find(doc, items, "type"), "string") || !only_keys(doc, items, "item") {
                return None;
            }
            list = find(doc, items, "enum");
            pairs = false;
        }
    }
    f.options = choices(doc, list, n, pairs, stored)?;
    f.kind = "multiselect".into();
    let lo = find(doc, i, "minItems");
    let hi = find(doc, i, "maxItems");
    if lo < n {
        f.min_items = Some(number(doc, lo, true, true)?)
    }
    if hi < n {
        f.max_items = Some(number(doc, hi, true, true)?)
    }
    if def < n {
        let a = span(doc, def, false);
        if a.lo == 0 {
            return None;
        }
        let mut values = Vec::new();
        for j in a.lo..a.hi {
            if !contains(&f.options, doc, j) {
                return None;
            }
            if let Value::Text(s) = &doc[j].value {
                if values.contains(s) {
                    return None;
                }
                values.push(s.clone());
            }
        }
        f.initial = DefaultValue::Many(values);
    }
    Some(f)
}
fn string_field(
    doc: &[Node],
    i: usize,
    ty: usize,
    def: usize,
    stored: bool,
    mut f: Field,
) -> Option<Field> {
    let n = doc.len();
    let one = find(doc, i, if stored { "options" } else { "oneOf" });
    let enums = find(doc, i, "enum");
    let pairs = if stored {
        is(doc, ty, "select")
    } else {
        span(doc, one, false).lo != 0
    };
    if pairs || (!stored && span(doc, enums, false).lo != 0) {
        if !stored && !only_keys(doc, i, if pairs { "one" } else { "enum" }) {
            return None;
        }
        let list = if pairs { one } else { enums };
        let titles = if pairs { n } else { find(doc, i, "enumNames") };
        f.options = choices(doc, list, titles, pairs, stored)?;
        f.kind = "select".into();
        if def < n && !contains(&f.options, doc, def) {
            return None;
        }
    } else {
        if !stored && !only_keys(doc, i, "string") {
            return None;
        }
        f.kind = "string".into();
        let fmt = find(doc, i, "format");
        if fmt < n && (!stored || truthy(doc, fmt)) {
            if !is(doc, fmt, "email") && !is(doc, fmt, "date") && !is(doc, fmt, "date-time") {
                return None;
            }
            if let Value::Text(s) = &doc[fmt].value {
                f.format = Some(s.clone())
            }
        }
        let lo = find(doc, i, "minLength");
        let hi = find(doc, i, "maxLength");
        if lo < n {
            f.min_length = Some(number(doc, lo, true, true)?)
        }
        if hi < n {
            f.max_length = Some(number(doc, hi, true, true)?)
        }
        if def < n && !short_text(doc, def, ELICITATION_TEXT, false) {
            return None;
        }
    }
    if def < n {
        if let Value::Text(s) = &doc[def].value {
            f.initial = DefaultValue::Text(s.clone())
        }
    }
    Some(f)
}
pub fn parse_schema(doc: &[Node]) -> Option<Vec<Field>> {
    if !plain(doc, 0) || !is(doc, find(doc, 0, "type"), "object") || !only_keys(doc, 0, "schema") {
        return None;
    }
    let props = find(doc, 0, "properties");
    let schema = find(doc, 0, "$schema");
    if !plain(doc, props) || (schema < doc.len() && !short_text(doc, schema, 500, false)) {
        return None;
    }
    let p = span(doc, props, true);
    if p.hi - p.lo > 50 {
        return None;
    }
    let required = find(doc, 0, "required");
    let r = span(doc, required, false);
    if required < doc.len() && r.lo == 0 {
        return None;
    }
    for j in r.lo..r.hi {
        if let Value::Text(s) = &doc[j].value {
            if find(doc, props, s) == doc.len() {
                return None;
            }
        } else {
            return None;
        }
    }
    let mut fields = Vec::new();
    for i in p.lo..p.hi {
        let name = &doc[i].key;
        let mut req = false;
        for j in r.lo..r.hi {
            if is(doc, j, name) {
                req = true;
                break;
            }
        }
        fields.push(field_schema(doc, i, name, req, false)?);
    }
    Some(fields)
}
pub fn valid_elicitation(doc: &[Node]) -> bool {
    let server = find(doc, 0, "serverName");
    if !plain(doc, 0)
        || !short_text(doc, server, 200, false)
        || is(doc, server, "")
        || !short_text(doc, find(doc, 0, "message"), ELICITATION_TEXT, false)
    {
        return false;
    }
    let mode = find(doc, 0, "mode");
    if is(doc, mode, "form") {
        let fields = span(doc, find(doc, 0, "fields"), false);
        if fields.lo == 0 || fields.hi - fields.lo > 50 {
            return false;
        }
        for i in fields.lo..fields.hi {
            let key = find(doc, i, "name");
            if key >= doc.len() {
                return false;
            }
            if let Value::Text(name) = &doc[key].value {
                let mut replaced = false;
                for j in i + 1..fields.hi {
                    if is(doc, find(doc, j, "name"), name) {
                        replaced = true;
                        break;
                    }
                }
                if !replaced
                    && field_schema(doc, i, name, truthy(doc, find(doc, i, "required")), true)
                        .is_none()
                {
                    return false;
                }
            } else {
                return false;
            }
        }
        return true;
    }
    if is(doc, mode, "url") {
        let url = find(doc, 0, "url");
        return short_text(doc, url, 4096, false)
            && !is(doc, url, "")
            && short_text(doc, find(doc, 0, "elicitationId"), 500, false);
    }
    is(doc, mode, "unsupported")
}
