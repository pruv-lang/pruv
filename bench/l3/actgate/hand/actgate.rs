// LMAP-VJ: app action arg type check, child-chat relation, instruction refusal order, chain count / limit step and
// approval-card arg lines from Lair afb593333 src/backend/app-actions.ts. Hand Rust first, same shape as root.pruv
// (bytes as u8 / usize, enums for verdicts, Vec<Struct>, Option instead of flags).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Null, Array, Integer, Number, Text, Boolean, Object, Absent }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key { RequiredArgsField, RequiredArgsFieldValues, FieldType }
#[derive(Clone, Debug)]
pub struct Prop { pub field: String, pub types: Vec<String>, pub declared: String, pub values: String }
#[derive(Clone, Debug)]
pub struct Variant { pub matches: bool, pub required: Vec<String> }
#[derive(Clone, Debug)]
pub struct ArgKind { pub field: String, pub kind: Kind }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem { pub field: String, pub expected: String, pub message: String, pub key: Key, pub values: String }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { CreateSession, SetParent, DetachParent, Children, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deny { ParentOnlyThis, AttachOnlyFree, DetachOnlyOwn, ChildrenOnlyOwn }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Relation { pub deny: Option<Deny>, pub parent_by_ai: bool }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin { Unknown, User, Ai }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Instruct { Skip, NotFound, Closed, OriginUnknown, SendAi, SendTurn }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chain { Go(usize), Ask(usize, usize), Refuse(usize) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Val { Absent, Text, Array, Other }
// One chat id of sessionId / sessionIds and its title (host.session(id)?.title; None when no chat or no title).
#[derive(Clone, Debug, PartialEq)]
pub struct Id { pub id: String, pub title: Option<String> }

#[derive(Clone, Debug)]
pub struct Arg {
    pub key: String, pub label_key: Option<String>, pub val: Val, pub text: String, pub ids: Vec<Id>,
    pub expiry: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part { pub this_chat: bool, pub text: String }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line { pub label: String, pub label_is_key: bool, pub parts: Vec<Part> }

// ---- paramProblem (:1464-1502)
// STRIPPED_ARGS (:218)
fn stripped(field: &str) -> bool {
    let table: [&str; 17] = [
        "participant", "by", "byDevice", "byFrom", "remote", "actor", "sentFrom", "kind", "appAction", "tempVisible",
        "noApprovalMode", "noRequestMode", "noElicitation", "allowParent", "planStepToken", "budgetSize", "omitMissingFolders",
    ];
    let mut i: usize = 0;
    while i < table.len() {
        if field == table[i] { return true; }
        i += 1;
    }
    false
}

fn listed(list: &[String], field: &str) -> bool {
    let mut i: usize = 0;
    while i < list.len() {
        if list[i] == field { return true; }
        i += 1;
    }
    false
}

// The schema property of `field` (properties[field]; inherited names are not own entries, so the host never lists them).
fn prop_of(props: &[Prop], field: &str) -> Option<usize> {
    let mut i: usize = 0;
    while i < props.len() {
        if props[i].field == field { return Some(i); }
        i += 1;
    }
    None
}

// args[field] === undefined: absent from the entries or present with an undefined value.
fn arg_absent(args: &[ArgKind], field: &str) -> bool {
    let mut i: usize = 0;
    while i < args.len() {
        if args[i].field == field { return args[i].kind == Kind::Absent; }
        i += 1;
    }
    true
}

fn missing(props: &[Prop], field: &str, ko: bool) -> Problem {
    match prop_of(props, field) {
        Some(p) => missing_text(field, &props[p].declared, &props[p].values, ko),
        None => missing_text(field, "required", "", ko),
    }
}

fn missing_text(field: &str, declared: &str, values: &str, ko: bool) -> Problem {
    let mut message = String::new();
    if !values.is_empty() {
        if ko {
            message.push_str("필수 칸 args.");
            message.push_str(field);
            message.push_str(" 이(가) 없습니다. 단계의 action(동작 이름)이 아니라 이 동작의 args 안에 ");
            message.push_str(field);
            message.push_str(" 를 넣으세요(");
            message.push_str(values);
            message.push_str(" 중 하나).");
        } else {
            message.push_str("The required field args.");
            message.push_str(field);
            message.push_str(" is missing. It goes inside this action's args, not the step's action name (one of ");
            message.push_str(values);
            message.push_str(").");
        }
    } else if ko {
        message.push_str("필수 칸 args.");
        message.push_str(field);
        message.push_str(" 이(가) 없습니다. 단계의 action(동작 이름)이 아니라 이 동작의 args 안에 넣으세요.");
    } else {
        message.push_str("The required field args.");
        message.push_str(field);
        message.push_str(" is missing. Put it inside this action's args, not in the step's action name.");
    }
    let key = if values.is_empty() { Key::RequiredArgsField } else { Key::RequiredArgsFieldValues };
    Problem { field: field.to_string(), expected: declared.to_string(), message, key, values: values.to_string() }
}

// The first required field (not app-filled, not stripped) whose arg is undefined.
fn first_missing(required: &[String], skip: &[String], args: &[ArgKind]) -> Option<usize> {
    let mut i: usize = 0;
    while i < required.len() {
        let field: &str = &required[i];
        if !listed(skip, field) && !stripped(field) && arg_absent(args, field) { return Some(i); }
        i += 1;
    }
    None
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Null => "null",
        Kind::Array => "array",
        Kind::Integer => "integer",
        Kind::Number => "number",
        Kind::Text => "string",
        Kind::Boolean => "boolean",
        Kind::Object => "object",
        Kind::Absent => "undefined",
    }
}

fn known_type(name: &str) -> bool {
    name == "string" || name == "number" || name == "integer" || name == "boolean" || name == "object" || name == "array" || name == "null"
}

// The type list allows the value (integer also counts as number), or names a type outside the known seven.
fn type_ok(types: &[String], kind: Kind) -> bool {
    let actual: &str = kind_name(kind);
    let mut all_known = true;
    let mut i: usize = 0;
    while i < types.len() {
        let t: &str = &types[i];
        if t == actual || (kind == Kind::Integer && t == "number") { return true; }
        if !known_type(t) { all_known = false; }
        i += 1;
    }
    !all_known
}

fn joined_types(types: &[String]) -> String {
    let mut out = String::new();
    let mut i: usize = 0;
    while i < types.len() {
        if i > 0 { out.push('|'); }
        out.push_str(&types[i]);
        i += 1;
    }
    out
}

fn wrong_type(field: &str, types: &[String], ko: bool) -> Problem {
    let expected = joined_types(types);
    let mut message = String::new();
    message.push_str(field);
    if ko {
        message.push_str(" 의 형식이 올바르지 않습니다(");
        message.push_str(&expected);
        message.push_str(" 이어야 합니다).");
    } else {
        message.push_str(" has the wrong type (expected ");
        message.push_str(&expected);
        message.push_str(").");
    }
    Problem { field: field.to_string(), expected, message, key: Key::FieldType, values: String::new() }
}

pub fn param_problem(required: &[String], variants: &[Variant], props: &[Prop], args: &[ArgKind], skip: &[String], ko: bool) -> Option<Problem> {
    if let Some(i) = first_missing(required, skip, args) { return Some(missing(props, &required[i], ko)); }
    let mut v: usize = 0;
    while v < variants.len() {
        if variants[v].matches {
            if let Some(i) = first_missing(&variants[v].required, skip, args) {
                return Some(missing(props, &variants[v].required[i], ko));
            }
            break;
        }
        v += 1;
    }
    let mut a: usize = 0;
    while a < args.len() {
        let arg: &ArgKind = &args[a];
        if arg.kind != Kind::Absent {
            if let Some(p) = prop_of(props, &arg.field) {
                let types: &[String] = &props[p].types;
                if !types.is_empty() && !type_ok(types, arg.kind) { return Some(wrong_type(&arg.field, types, ko)); }
            }
        }
        a += 1;
    }
    None
}

// ---- childRelation (:1444-1458)
pub fn child_relation(act: Act, self_id: &str, parent_given: bool, parent_id: Option<&str>, session_id: Option<&str>, owner: Option<&str>) -> Relation {
    let parent_is_self: bool = parent_id == Some(self_id);
    let mut parent_by_ai = false;
    if act == Act::CreateSession && parent_given {
        if !parent_is_self { return Relation { deny: Some(Deny::ParentOnlyThis), parent_by_ai: false }; }
        parent_by_ai = true;
    }
    if act == Act::SetParent {
        if !parent_is_self { return Relation { deny: Some(Deny::ParentOnlyThis), parent_by_ai }; }
        // owner is None when args.sessionId is not a string (host lookup skipped).
        if let Some(o) = owner {
            if o != self_id { return Relation { deny: Some(Deny::AttachOnlyFree), parent_by_ai }; }
        }
    }
    let foreign: bool = match session_id {
        Some(s) => s != self_id && owner != Some(self_id),
        None => false,
    };
    if foreign && act == Act::DetachParent { return Relation { deny: Some(Deny::DetachOnlyOwn), parent_by_ai }; }
    if foreign && act == Act::Children { return Relation { deny: Some(Deny::ChildrenOnlyOwn), parent_by_ai }; }
    Relation { deny: None, parent_by_ai }
}

// ---- instructInfo (:1508-1534) refusal order; branchStartsRun (:907-910) on host record flags.
fn instructing(name: &str) -> bool {
    let table: [&str; 8] = [
        "request.send", "request.prepare-send", "request.repeat-turn", "request.approve-plan",
        "request.queue-send", "request.queue-resume", "request.queue-edit", "request.branch-create",
    ];
    let mut i: usize = 0;
    while i < table.len() {
        if name == table[i] { return true; }
        i += 1;
    }
    false
}

pub fn instruct_refusal(name: &str, input_record: bool, send_record: bool, remote: bool, target_found: bool, temporary: bool, run_as: bool, origin: Origin) -> Instruct {
    if !(instructing(name) && (name != "request.branch-create" || (input_record && send_record))) { return Instruct::Skip; }
    if !remote && !target_found { return Instruct::NotFound; }
    if !remote && (temporary || run_as) { return Instruct::Closed; }
    match origin {
        Origin::Unknown => Instruct::OriginUnknown,
        Origin::Ai => Instruct::SendAi,
        Origin::User => Instruct::SendTurn,
    }
}

// ---- chainCountOf (:1537-1539) and the chain step of claim (:1555-1571)
// APP_ACTION_CHAIN_LIMIT (src/shared/app-action-wire.ts:165)
pub fn chain_limit_default() -> usize { 100 }

pub fn chain_count_of(stored: Option<usize>, from_ai: bool, from_count: usize) -> usize {
    let kept: usize = match stored { Some(n) => n, None => 0 };
    let sent: usize = if from_ai { from_count } else { 0 };
    if kept >= sent { kept } else { sent }
}

// `limit` is this.limits.get(chainId); after an accepted ask the host calls again with `after_ask` and the limit it read
// then (`?? limit`: the limit of the first call when the map has none).
pub fn chain_step(stored: Option<usize>, from_ai: bool, from_count: usize, limit: Option<usize>, auto: bool, has_target: bool, after_ask: bool) -> Chain {
    let lim: usize = match limit { Some(l) => l, None => chain_limit_default() };
    let count: usize = chain_count_of(stored, from_ai, from_count) + 1;
    if count > lim {
        if after_ask { return Chain::Refuse(lim); }
        if !auto {
            if !has_target { return Chain::Refuse(lim); }
            return Chain::Ask(count - 1, lim);
        }
    }
    Chain::Go(count)
}

// ---- describeArgs (:878-901)
// UTF-16 length of text[lo..hi] from UTF-8 bytes (4-byte sequences are two units), stopping once past `cap`.
// (copied from bench/l3/actionpick, LMAP-UW)
fn units_over(text: &str, lo: usize, hi: usize, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    for &c in &b[lo..hi] {
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}

// UTF-16 prefix cut (copied from actionpick). KD: when `cap` falls inside an astral pair JS keeps the lone high
// surrogate, this drops the char.
fn units_prefix(text: &str, cap: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            let w: usize = if c >= 240 { 2 } else { 1 };
            if units + w > cap { return cut; }
            units += w;
        }
        i += 1;
    }
    n
}

// clip (:298) into `out` (copied from actionpick).
fn push_clipped(mut out: String, value: &str, max: usize) -> String {
    let n: usize = value.len();
    if units_over(value, 0, n, max) {
        let cut: usize = if max > 0 { max - 1 } else { 0 };
        let p: usize = units_prefix(value, cut);
        out.push_str(&value[..p]);
        out.push('\u{2026}');
        return out;
    }
    out.push_str(value);
    out
}

// JS String.prototype.trim set (copied from bench/l3/actionpick, LMAP-UW, which copied schedpick; `wide` is false here).
fn space_width(text: &str, i: usize, wide: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if wide {
        if a < 32 || a == 127 { return 1; }
        if a == 194 && b.len() - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return 2; }
    }
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    if space_width(text, hi - 1, wide) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2, wide) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3, wide) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start, wide);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end, wide);
        if width == 0 { break; }
        end -= width;
    }
    end
}

// fold(c) == lit at text[at..] for an ASCII lowercase literal.
fn fold_at(b: &[u8], at: usize, lit: &str) -> bool {
    let l: &[u8] = lit.as_bytes();
    if b.len() - at < l.len() { return false; }
    let mut k: usize = 0;
    while k < l.len() {
        let mut c: u8 = b[at + k];
        if 65 <= c && c <= 90 { c += 32; }
        if c != l[k] { return false; }
        k += 1;
    }
    true
}

// SECRET_KEY (:238): /token|secret|password|apikey|(?<!tab|set|pane)key|auth|credential/i. Without the `u` flag the
// case fold maps no non-ASCII letter to ASCII, so an ASCII fold is exact.
fn secret_key(key: &str) -> bool {
    let b: &[u8] = key.as_bytes();
    let mut at: usize = 0;
    while at < b.len() {
        if fold_at(b, at, "token") || fold_at(b, at, "secret") || fold_at(b, at, "password") || fold_at(b, at, "apikey")
            || fold_at(b, at, "auth") || fold_at(b, at, "credential") { return true; }
        if fold_at(b, at, "key") {
            let after_word = (at >= 3 && (fold_at(b, at - 3, "tab") || fold_at(b, at - 3, "set"))) || (at >= 4 && fold_at(b, at - 4, "pane"));
            if !after_word { return true; }
        }
        at += 1;
    }
    false
}

// titleOf(id)?.trim() || id, pushed into `out` (clipped to 300 UTF-16 units when `clipped`).
fn push_shown(mut out: String, e: &Id, clipped: bool) -> String {
    match &e.title {
        Some(t) => {
            let n: usize = t.len();
            let start: usize = trim_start(t, 0, n, false);
            let end: usize = trim_end(t, start, n, false);
            if end > start {
                if clipped { return push_clipped(out, &t[start..end], 300); }
                out.push_str(&t[start..end]);
                return out;
            }
        }
        None => {}
    }
    if clipped { return push_clipped(out, &e.id, 300); }
    out.push_str(&e.id);
    out
}

fn listed_self(ids: &[Id], self_id: &str) -> bool {
    let mut i: usize = 0;
    while i < ids.len() {
        if ids[i].id == self_id { return true; }
        i += 1;
    }
    false
}

fn id_parts(ids: &[Id], self_id: &str) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    if listed_self(ids, self_id) {
        let mut i: usize = 0;
        while i < ids.len() {
            if i > 0 { parts.push(Part { this_chat: false, text: String::from(", ") }); }
            if ids[i].id == self_id {
                parts.push(Part { this_chat: true, text: String::new() });
            } else {
                parts.push(Part { this_chat: false, text: push_shown(String::new(), &ids[i], true) });
            }
            i += 1;
        }
        return parts;
    }
    let mut joined = String::new();
    let mut i: usize = 0;
    while i < ids.len() {
        if i > 0 { joined.push_str(", "); }
        joined = push_shown(joined, &ids[i], false);
        i += 1;
    }
    parts.push(Part { this_chat: false, text: push_clipped(String::new(), &joined, 300) });
    parts
}

// The value parts of one arg line: masked, chat ids, local expiry text, or the clipped JSON text.
fn arg_parts(arg: &Arg, self_id: &str) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    if secret_key(&arg.key) {
        parts.push(Part { this_chat: false, text: String::from("***") });
        return parts;
    }
    if (arg.key == "sessionId" || arg.key == "sessionIds") && (arg.val == Val::Text || arg.val == Val::Array) {
        return id_parts(&arg.ids, self_id);
    }
    if arg.key == "expiresAt" && arg.val == Val::Text {
        match &arg.expiry {
            Some(e) => {
                parts.push(Part { this_chat: false, text: e.clone() });
                return parts;
            }
            None => {}
        }
    }
    parts.push(Part { this_chat: false, text: push_clipped(String::new(), &arg.text, 300) });
    parts
}

pub fn describe_args(args: &[Arg], self_id: &str, skip: &[String]) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut a: usize = 0;
    while a < args.len() {
        let arg: &Arg = &args[a];
        a += 1;
        if listed(skip, &arg.key) || arg.val == Val::Absent { continue; }
        let (label, label_is_key) = match &arg.label_key {
            Some(k) => (k.clone(), true),
            None => (push_clipped(String::new(), &arg.key, 60), false),
        };
        let parts: Vec<Part> = arg_parts(arg, self_id);
        lines.push(Line { label, label_is_key, parts });
    }
    lines
}
