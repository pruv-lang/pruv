// LMAP-EA hand Rust: the decision half of Lair src/backend/approval-shapes.ts at 38275d93 (README.md). The host reads
// the `unknown` JSON and passes per-field values with kind codes (K_* below; f64 verdicts folded into the number kinds)
// and key bit masks (`onlyKeys`). Refusal codes are 0 = pass, else the first failing check in the TS order (README).
// Lengths are UTF-16 units counted from UTF-8 bytes (bench/l3/chunks "Unit choice"); `trim()` is an ASCII trim (KD-1).
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

// Kind codes of a JSON value read by the host.
pub const K_ABSENT: i64 = 0;
pub const K_STR: i64 = 1;
pub const K_SAFE: i64 = 2; // safe integer number (value passed as i64)
pub const K_INT: i64 = 3; // integer number, not safe
pub const K_FRAC: i64 = 4; // finite non-integer number
pub const K_NONFIN: i64 = 5;
pub const K_BOOL: i64 = 6;
pub const K_ARRAY: i64 = 7;
pub const K_PLAIN: i64 = 8;
pub const K_OTHER: i64 = 9;

// Copied unchanged from bench/l3/elicitform (src/logic/elicitation.ts:9).
pub fn elicitation_text() -> i64 {
    4000
}
pub fn elicitation_fields() -> i64 {
    50
}
pub fn elicitation_options() -> i64 {
    100
}

fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

/// `.length`: UTF-16 units of a UTF-8 text.
pub fn units(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut n = 0;
    let mut k = 0;
    while k < b.len() {
        n += width(b[k]);
        k += 1;
    }
    n
}

/// `!s.trim()`: every byte is ASCII white space (9..13, 32). KD-1: Unicode white space is not blank here.
pub fn blank(s: &str) -> bool {
    let b = s.as_bytes();
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c != 32 && (c < 9 || c > 13) {
            return false;
        }
        k += 1;
    }
    true
}

/// `shortText(value, max)`.
pub fn short_text(kind: i64, s: &str, max: i64) -> bool {
    kind == K_STR && units(s) <= max
}

/// `count(value)`.
pub fn count_ok(kind: i64, v: i64) -> bool {
    kind == K_SAFE && v >= 0
}

// ---------------------------------------------------------------- questions
/// `validQuestions`: per-field params; `multi` 0/1 a boolean, 2 not a boolean. Option `j` of question `i` is at
/// `option_starts[i] <= j < option_starts[i + 1]`.
pub fn valid_questions(questions: &[String], headers: &[String], multi: &[i64], option_starts: &[i64], labels: &[String],
                       descriptions: &[String]) -> bool {
    let n = questions.len();
    if n < 1 || n > 4 {
        return false;
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut i = 0;
    while i < n {
        if blank(questions[i].as_str()) || units(questions[i].as_str()) > 2000 {
            return false;
        }
        let q = own(questions[i].as_str());
        if seen.contains(&q) {
            return false;
        }
        seen.insert(q);
        if units(headers[i].as_str()) > 60 || multi[i] > 1 {
            return false;
        }
        let from = option_starts[i] as usize;
        let to = option_starts[i + 1] as usize;
        if to - from < 2 || to - from > 4 {
            return false;
        }
        let mut j = from;
        while j < to {
            let l = labels[j].as_str();
            if blank(l) || units(l) > 200 || units(descriptions[j].as_str()) > 1000 {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- answers (rs/rust only on the Pruv side)
/// `validAnswers`: the host passes only string-valued answer maps (KD row: a non-string value is refused by the host).
pub fn valid_answers(questions: &[String], answers: &HashMap<String, String>) -> bool {
    if answers.len() != questions.len() {
        return false;
    }
    let mut i = 0;
    while i < questions.len() {
        match answers.get(questions[i].as_str()) {
            Some(v) => {
                if blank(v) || units(v) > 4000 {
                    return false;
                }
            }
            None => return false,
        }
        i += 1;
    }
    true
}

/// `sameAnswers` as map equality. `a_keys` are the keys of `a` (no String-valued map walk in Pruv: LMAPEA-G1), the same
/// list in hand so both walk the same way.
pub fn same_answers(a: &HashMap<String, String>, b: &HashMap<String, String>, a_keys: &[String]) -> bool {
    if a.len() != b.len() || a_keys.len() != a.len() {
        return false;
    }
    let mut i = 0;
    while i < a_keys.len() {
        let k = a_keys[i].as_str();
        match a.get(k) {
            Some(x) => match b.get(k) {
                Some(y) => {
                    if x != y {
                        return false;
                    }
                }
                None => return false,
            },
            None => return false,
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- schema
fn reserved(i: i64) -> &'static str {
    if i == 0 {
        return "__proto__";
    }
    if i == 1 {
        return "constructor";
    }
    "prototype"
}

/// `ELICITATION_NAME.test(name) && !RESERVED_NAMES.includes(name)`.
pub fn field_name_ok(name: &str) -> bool {
    let b = name.as_bytes();
    let mut n = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c < 32 || c == 127 {
            return false;
        }
        n += width(c);
        k += 1;
    }
    if n < 1 || n > 200 {
        return false;
    }
    let mut i = 0;
    while i < 3 {
        if name == reserved(i) {
            return false;
        }
        i += 1;
    }
    true
}

/// An owned copy of a text (the port needs it: a `Vec<String>` element is a borrowed argument only).
fn own(s: &str) -> String {
    String::from(s)
}

/// `onlyKeys`: every key bit set in `keys` is set in `allowed` (the port walks the 16 bits).
fn only_keys(keys: i64, allowed: i64) -> bool {
    keys & !allowed == 0
}

/// Top-level checks (line 63-66). Top key bits: $schema 1, type 2, properties 4, required 8, other 16.
pub fn schema_head_code(schema_kind: i64, top_keys: i64, type_kind: i64, type_text: &str, props_kind: i64, ver_kind: i64,
                        ver: &str, n_names: i64) -> i64 {
    if schema_kind != K_PLAIN {
        return 1;
    }
    if !(type_kind == K_STR && type_text == "object") {
        return 2;
    }
    if top_keys / 16 != 0 {
        return 3;
    }
    if props_kind != K_PLAIN {
        return 4;
    }
    if ver_kind != K_ABSENT && !short_text(ver_kind, ver, 500) {
        return 5;
    }
    if n_names > elicitation_fields() {
        return 6;
    }
    0
}

/// `schema.required` (line 68-71): an array of property names.
pub fn required_code(names: &[String], req_kind: i64, req_kinds: &[i64], req: &[String]) -> i64 {
    if req_kind == K_ABSENT {
        return 0;
    }
    if req_kind != K_ARRAY {
        return 7;
    }
    let mut known: HashSet<String> = HashSet::new();
    let mut i = 0;
    while i < names.len() {
        known.insert(own(names[i].as_str()));
        i += 1;
    }
    let mut j = 0;
    while j < req.len() {
        if req_kinds[j] != K_STR {
            return 8;
        }
        let r = own(req[j].as_str());
        if !known.contains(&r) {
            return 8;
        }
        j += 1;
    }
    0
}

/// `raw.type` dispatch: 1 boolean, 2 number, 3 integer, 4 array, 5 string, 0 none.
pub fn field_type(kind: i64, text: &str) -> i64 {
    if kind != K_STR {
        return 0;
    }
    if text == "boolean" {
        return 1;
    }
    if text == "number" {
        return 2;
    }
    if text == "integer" {
        return 3;
    }
    if text == "array" {
        return 4;
    }
    if text == "string" {
        return 5;
    }
    0
}

/// Per-field checks before the type branch (line 75-76) and the unknown type (line 145).
pub fn field_code(name: &str, raw_kind: i64, title_kind: i64, title: &str, desc_kind: i64, desc: &str, type_kind: i64,
                  type_text: &str) -> i64 {
    if !field_name_ok(name) {
        return 10;
    }
    if raw_kind != K_PLAIN {
        return 11;
    }
    if title_kind != K_ABSENT && !short_text(title_kind, title, 500) {
        return 12;
    }
    if desc_kind != K_ABSENT && !short_text(desc_kind, desc, elicitation_text()) {
        return 13;
    }
    if field_type(type_kind, type_text) == 0 {
        return 14;
    }
    0
}

// Raw key bits: type 1, title 2, description 4, default 8, minimum 16, maximum 32, minItems 64, maxItems 128, items 256,
// oneOf 512, enum 1024, enumNames 2048, minLength 4096, maxLength 8192, format 16384, other 32768.
fn allowed(i: i64) -> i64 {
    if i == 0 {
        return 15; // boolean: common
    }
    if i == 1 {
        return 63; // number / integer: + minimum maximum
    }
    if i == 2 {
        return 463; // array: + minItems maxItems items
    }
    if i == 3 {
        return 527; // string oneOf
    }
    if i == 4 {
        return 3087; // string enum enumNames
    }
    return 28687; // string text: + minLength maxLength format
}

/// Boolean field (line 82).
pub fn boolean_code(keys: i64, default_kind: i64) -> i64 {
    if !only_keys(keys, allowed(0)) {
        return 20;
    }
    if default_kind != K_ABSENT && default_kind != K_BOOL {
        return 21;
    }
    0
}

fn finite(kind: i64) -> bool {
    kind == K_SAFE || kind == K_INT || kind == K_FRAC
}

/// Number / integer field (line 86-90); `ty` 2 number, 3 integer.
pub fn number_code(ty: i64, keys: i64, min_kind: i64, max_kind: i64, default_kind: i64) -> i64 {
    if !only_keys(keys, allowed(1)) {
        return 22;
    }
    if (min_kind != K_ABSENT && !finite(min_kind)) || (max_kind != K_ABSENT && !finite(max_kind))
        || (default_kind != K_ABSENT && !finite(default_kind)) {
        return 23;
    }
    if ty == 3 && (min_kind == K_FRAC || max_kind == K_FRAC || default_kind == K_FRAC) {
        return 24;
    }
    0
}

/// Which option list an array field has (line 98-103): 1 `items.anyOf`, 2 `items.enum`, 0 none. Items key bits:
/// anyOf 1, type 2, enum 4, other 8.
pub fn array_form(items_keys: i64, items_type_kind: i64, items_type_text: &str, anyof_kind: i64, enum_kind: i64) -> i64 {
    if anyof_kind == K_ARRAY && only_keys(items_keys, 1) {
        return 1;
    }
    if (items_type_kind == K_STR && items_type_text == "string") && enum_kind == K_ARRAY && only_keys(items_keys, 6) {
        return 2;
    }
    0
}

/// Array field head (line 96, 104 `!options`).
pub fn array_code(keys: i64, items_kind: i64, form: i64) -> i64 {
    if !only_keys(keys, allowed(2)) {
        return 30;
    }
    if items_kind != K_PLAIN {
        return 31;
    }
    if form == 0 {
        return 32;
    }
    0
}

/// An option list (line 99-105, 118-129): `form` 1 const/title records (option key bits: const 1, title 2, other 4),
/// 2 enum values. Count 1..100, every option well formed, values distinct.
pub fn options_code(form: i64, opt_kinds: &[i64], opt_keys: &[i64], values: &[String], value_kinds: &[i64],
                    title_kinds: &[i64], titles: &[String]) -> i64 {
    let n = values.len() as i64;
    if n < 1 || n > elicitation_options() {
        return 40;
    }
    let mut i = 0;
    while i < values.len() {
        let mut ok = short_text(value_kinds[i], values[i].as_str(), 500);
        if form == 1 {
            ok = ok && opt_kinds[i] == K_PLAIN && only_keys(opt_keys[i], 3)
                && short_text(title_kinds[i], titles[i].as_str(), 500);
        }
        if !ok {
            return 41;
        }
        i += 1;
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut j = 0;
    while j < values.len() {
        let kj = own(values[j].as_str());
        if seen.contains(&kj) {
            return 42;
        }
        seen.insert(kj);
        j += 1;
    }
    0
}

/// `minItems` / `maxItems` (line 106).
pub fn items_count_code(min_kind: i64, min: i64, max_kind: i64, max: i64) -> i64 {
    if (min_kind != K_ABSENT && !count_ok(min_kind, min)) || (max_kind != K_ABSENT && !count_ok(max_kind, max)) {
        return 43;
    }
    0
}

/// Array `default` (line 107-108): an array of distinct option values.
pub fn multi_default_code(default_kind: i64, values: &[String], item_kinds: &[i64], items: &[String]) -> i64 {
    if default_kind == K_ABSENT {
        return 0;
    }
    if default_kind != K_ARRAY {
        return 44;
    }
    let mut known: HashSet<String> = HashSet::new();
    let mut i = 0;
    while i < values.len() {
        known.insert(own(values[i].as_str()));
        i += 1;
    }
    let mut j = 0;
    while j < items.len() {
        if item_kinds[j] != K_STR {
            return 44;
        }
        let v = own(items[j].as_str());
        if !known.contains(&v) {
            return 44;
        }
        j += 1;
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut k = 0;
    while k < items.len() {
        let kk = own(items[k].as_str());
        if seen.contains(&kk) {
            return 45;
        }
        seen.insert(kk);
        k += 1;
    }
    0
}

/// Which option list a string field has (line 116, 120): 1 `oneOf`, 2 `enum`, 0 none (a text field).
pub fn string_form(oneof_kind: i64, enum_kind: i64) -> i64 {
    if oneof_kind == K_ARRAY {
        return 1;
    }
    if enum_kind == K_ARRAY {
        return 2;
    }
    0
}

/// String field keys (line 117, 121, 134).
pub fn string_keys_code(form: i64, keys: i64) -> i64 {
    let mut t = 5;
    if form == 1 {
        t = 3;
    } else if form == 2 {
        t = 4;
    }
    if !only_keys(keys, allowed(t)) {
        return 50;
    }
    0
}

/// `enumNames` (line 123).
pub fn enum_names_code(names_kind: i64, n_enum: i64, title_kinds: &[i64], titles: &[String]) -> i64 {
    if names_kind == K_ABSENT {
        return 0;
    }
    if names_kind != K_ARRAY || titles.len() as i64 != n_enum {
        return 51;
    }
    let mut i = 0;
    while i < titles.len() {
        if !short_text(title_kinds[i], titles[i].as_str(), 500) {
            return 51;
        }
        i += 1;
    }
    0
}

/// Select `default` (line 130): one of the option values.
pub fn select_default_code(default_kind: i64, default_text: &str, values: &[String]) -> i64 {
    if default_kind == K_ABSENT {
        return 0;
    }
    if default_kind != K_STR {
        return 52;
    }
    let mut i = 0;
    while i < values.len() {
        if values[i].as_str() == default_text {
            return 0;
        }
        i += 1;
    }
    52
}

/// The format whitelist (line 136): email / date / date-time. `uri` is refused at 38275d93.
pub fn format_ok(f: &str) -> bool {
    f == "email" || f == "date" || f == "date-time"
}

/// Text field (line 136-138).
pub fn text_field_code(format_kind: i64, format: &str, minlen_kind: i64, minlen: i64, maxlen_kind: i64, maxlen: i64,
                       default_kind: i64, default_text: &str) -> i64 {
    if format_kind != K_ABSENT && !(format_kind == K_STR && format_ok(format)) {
        return 53;
    }
    if (minlen_kind != K_ABSENT && !count_ok(minlen_kind, minlen)) || (maxlen_kind != K_ABSENT && !count_ok(maxlen_kind, maxlen)) {
        return 54;
    }
    if default_kind != K_ABSENT && !short_text(default_kind, default_text, elicitation_text()) {
        return 55;
    }
    0
}

// ---------------------------------------------------------------- stored requests
/// `validElicitation` (line 153-160) up to the form re-parse, which the host composes from `field_schema_type` /
/// `field_schema_keys` and the schema codes above.
pub fn elicitation_code(value_kind: i64, server_kind: i64, server: &str, msg_kind: i64, msg: &str, mode_kind: i64,
                        mode: &str, fields_kind: i64, n_fields: i64, url_kind: i64, url: &str, id_kind: i64, id: &str) -> i64 {
    if value_kind != K_PLAIN {
        return 60;
    }
    if !short_text(server_kind, server, 200) || server.is_empty() {
        return 61;
    }
    if !short_text(msg_kind, msg, elicitation_text()) {
        return 62;
    }
    if (mode_kind == K_STR && mode == "form") {
        if fields_kind != K_ARRAY || n_fields > elicitation_fields() {
            return 63;
        }
        return 0;
    }
    if (mode_kind == K_STR && mode == "url") {
        if !short_text(url_kind, url, 4096) || url.is_empty() {
            return 64;
        }
        if !short_text(id_kind, id, 500) {
            return 65;
        }
        return 0;
    }
    if (mode_kind == K_STR && mode == "unsupported") {
        return 0;
    }
    66
}

/// `fieldSchema` type: stored field types 1 boolean, 2 number, 3 integer, 4 multiselect, 5 string, 6 select (anything
/// else takes the last branch) -> schema type 1 boolean, 2 number, 3 integer, 4 array, 5 string.
pub fn field_schema_type(field_type: i64) -> i64 {
    if field_type == 1 || field_type == 2 || field_type == 3 || field_type == 4 {
        return field_type;
    }
    5
}

/// `fieldSchema` keys as raw key bits. `has` bits: description truthy 1, default 2, minimum 4, maximum 8, minItems 16,
/// maxItems 32, format truthy 64, minLength 128, maxLength 256.
pub fn field_schema_keys(field_type: i64, has: i64) -> i64 {
    let mut keys = 1 | 2;
    if has & 1 != 0 {
        keys |= 4;
    }
    if has & 2 != 0 {
        keys |= 8;
    }
    if field_type == 1 {
        return keys;
    }
    if field_type == 2 || field_type == 3 {
        if has & 4 != 0 {
            keys |= 16;
        }
        if has & 8 != 0 {
            keys |= 32;
        }
        return keys;
    }
    if field_type == 6 {
        return keys | 512;
    }
    if field_type == 4 {
        keys |= 256;
        if has & 16 != 0 {
            keys |= 64;
        }
        if has & 32 != 0 {
            keys |= 128;
        }
        return keys;
    }
    if has & 64 != 0 {
        keys |= 16384;
    }
    if has & 128 != 0 {
        keys |= 4096;
    }
    if has & 256 != 0 {
        keys |= 8192;
    }
    keys
}
