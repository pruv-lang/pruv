// Typed Codex tool events. The action dictionary and clock are explicit inputs.
#[path = "../browdisp/hand/browdisp.rs"]
mod browdisp;
#[path = "hand/codexact.rs"]
mod root;
pub use root::{content_text, ActivityState, ContentPart};
use std::collections::HashMap;
use std::fmt::Write;

pub enum Value {
    Text(String),
    Integer(i64),
    Flag(bool),
    Strings(Vec<String>),
    Null,
}
pub struct Field {
    pub key: String,
    pub value: Value,
}
pub struct Object {
    pub fields: Vec<Field>,
}
pub enum Argument {
    Scalar(Value),
    Record(Object),
    List(Vec<Object>),
}
pub struct Member {
    pub key: String,
    pub value: Argument,
}
pub enum Input {
    Absent,
    Raw(Value),
    Args(Vec<Member>),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Method {
    Start,
    Complete,
    Close,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Endpoint {
    Mcp,
    Dynamic,
}
pub struct Failure {
    pub ko: String,
    pub en: String,
}
pub struct Label {
    pub key: String,
    pub ko: String,
    pub en: String,
}
pub struct ToolCall {
    pub method: Method,
    pub endpoint: Endpoint,
    pub id: String,
    pub started: Option<i64>,
    pub completed: Option<i64>,
    pub duration: Option<f64>,
    pub status: String,
    pub server: String,
    pub namespace: Option<String>,
    pub tool: String,
    pub success: Option<bool>,
    pub input: Input,
    pub result_parts: Vec<ContentPart>,
    pub items: Vec<ContentPart>,
    pub error: Option<String>,
    pub failure: Option<Failure>,
}
pub struct TitleWire {
    pub key: String,
    pub suffix_ko: String,
    pub suffix_en: String,
}
pub struct DetailWire {
    pub key: String,
    pub ko: String,
    pub en: String,
}
pub struct ToolRow {
    pub id: String,
    pub started: i64,
    pub completed: Option<i64>,
    pub duration: Option<f64>,
    pub status: Option<ActivityState>,
    pub title: String,
    pub title_wire: Option<TitleWire>,
    pub detail: String,
    pub detail_wire: Option<DetailWire>,
    pub truncated: bool,
}

pub fn add(out: &mut String, s: &str) {
    out.push_str(s);
}
fn hex_digit(v: u8) -> u8 {
    if v < 10 {
        b'0' + v
    } else {
        b'a' + (v - 10)
    }
}
fn push_escaped(mut out: String, s: &str) -> String {
    let mut start = 0;
    for (i, b) in s.bytes().enumerate() {
        if b < 32 || b == b'"' || b == b'\\' {
            out.push_str(&s[start..i]);
            match b {
                34 => out.push_str("\\\""),
                92 => out.push_str("\\\\"),
                8 => out.push_str("\\b"),
                9 => out.push_str("\\t"),
                10 => out.push_str("\\n"),
                12 => out.push_str("\\f"),
                13 => out.push_str("\\r"),
                _ => {
                    out.push_str("\\u00");
                    out.push(hex_digit(b / 16) as char);
                    out.push(hex_digit(b % 16) as char);
                }
            }
            start = i + 1;
        }
    }
    out.push_str(&s[start..]);
    out
}
fn quoted(out: &mut String, s: &str) {
    out.push('"');
    *out = push_escaped(std::mem::take(out), s);
    out.push('"');
}
fn summary(ko: &str, en: &str, n: usize, english: bool, count: bool) -> String {
    let mut out = String::new();
    if english {
        out.push_str(en);
    } else {
        out.push_str(ko);
    }
    write!(out, "{n}").unwrap();
    out.push_str(match (english, count, n == 1) {
        (true, true, true) => " item",
        (true, true, false) => " items",
        (true, false, true) => " char",
        (true, false, false) => " chars",
        (false, true, _) => "개",
        (false, false, _) => "자",
    });
    out
}
fn omitted(out: &mut String, en: bool) {
    quoted(out, if en { "value omitted" } else { "값 생략" });
}
fn member(out: &mut String, empty: bool, indent: &str, key: &str) {
    if !empty {
        add(out, ",");
    }
    add(out, indent);
    quoted(out, key);
    add(out, ": ");
}
pub fn allowed(tool: &str, key: &str) -> bool {
    if tool == "browser_list" {
        return key == "candidates";
    }
    if tool == "browser_open" {
        return key == "url" || key == "keep" || key == "target" || key == "browserId";
    }
    if tool == "browser_navigate" {
        return key == "tabId" || key == "url" || key == "action";
    }
    if tool == "browser_read" {
        return key == "tabId"
            || key == "mode"
            || key == "offset"
            || key == "whole"
            || key == "ref"
            || key == "selector";
    }
    if tool == "browser_click" {
        return key == "tabId"
            || key == "ref"
            || key == "selector"
            || key == "x"
            || key == "y"
            || key == "button"
            || key == "double";
    }
    if tool == "browser_type" {
        return key == "tabId"
            || key == "ref"
            || key == "text"
            || key == "html"
            || key == "submit"
            || key == "paste";
    }
    if tool == "browser_press" {
        return key == "tabId" || key == "key";
    }
    if tool == "browser_dialog" {
        return key == "tabId" || key == "accept" || key == "text";
    }
    if tool == "browser_screenshot" {
        return key == "tabId" || key == "boardId";
    }
    if tool == "browser_console" {
        return key == "tabId" || key == "devtools";
    }
    if tool == "browser_hover" {
        return key == "tabId" || key == "ref" || key == "selector";
    }
    if tool == "browser_scroll" {
        return key == "tabId" || key == "ref" || key == "direction" || key == "pages";
    }
    if tool == "browser_fill" {
        return key == "tabId" || key == "fields";
    }
    if tool == "browser_upload" {
        return key == "tabId" || key == "ref" || key == "paths";
    }
    if tool == "browser_network" {
        return key == "tabId"
            || key == "requestId"
            || key == "failedOnly"
            || key == "contains"
            || key == "all";
    }
    if tool == "browser_wait" {
        return key == "tabId"
            || key == "text"
            || key == "selector"
            || key == "ref"
            || key == "gone"
            || key == "seconds";
    }
    if tool == "browser_close" {
        return key == "tabId";
    }
    if tool == "browser_resize" {
        return key == "tabId" || key == "width";
    }
    if tool == "browser_handoff" {
        return key == "tabId" || key == "reason";
    }
    if tool == "browser_evaluate" {
        return key == "tabId" || key == "expression";
    }
    if tool == "browser_drag" {
        return key == "tabId" || key == "from" || key == "to";
    }
    if tool == "browser_downloads" {
        return key == "wait" || key == "cancel" || key == "tabId";
    }
    if tool == "browser_logins" {
        return key == "tabId";
    }
    if tool == "browser_fill_login" {
        return key == "tabId" || key == "id" || key == "part";
    }
    if tool == "browser_profiles" {
        return key == "tabId";
    }
    if tool == "browser_cookies" {
        return key == "tabId";
    }
    if tool == "browser_clear_site_data" {
        return key == "tabId" || key == "kinds";
    }
    if tool == "browser_fill_profile" {
        return key == "tabId" || key == "id" || key == "section";
    }
    if tool == "browser_run" {
        return key == "steps" || key == "tabId";
    }
    return false;
}
fn hidden(name: &str, key: &str) -> bool {
    if name == "request.sync-create" {
        return key == "passphrase";
    }
    if name == "request.sync-join" {
        return key == "passphrase";
    }
    if name == "request.sync-rejoin" {
        return key == "passphrase";
    }
    if name == "request.sync-unlock" {
        return key == "passphrase";
    }
    if name == "request.sync-passphrase" {
        return key == "current" || key == "next";
    }
    if name == "request.account-login" {
        return key == "code";
    }
    if name == "request.engine-login" {
        return key == "code";
    }
    if name == "request.mcp-login-finish" {
        return key == "url";
    }
    if name == "app.remote-update-address" {
        return key == "code" || key == "password";
    }
    if name == "app.remote-reregister" {
        return key == "code" || key == "password";
    }
    if name == "app.host-admin-oidc-set" {
        return key == "secret";
    }
    if name == "app.browser-import-cancel" {
        return key == "token";
    }
    if name == "request.secret-store" {
        return key == "value";
    }
    if name == "app.provider-key-set" {
        return key == "key";
    }
    if name == "app.mcp-secret-set" {
        return key == "value";
    }
    if name == "app.remote-connect" {
        return key == "code" || key == "password";
    }
    if name == "app.remote-ssh-register" {
        return key == "link" || key == "password";
    }
    if name == "app.remote-cloudflare-save-token" {
        return key == "token";
    }
    if name == "app.browser-vault-code" {
        return key == "text";
    }
    if name == "app.browser-import-start" {
        return key == "primaryPassword" || key == "token";
    }
    if name == "app.browser-import-delete-file" {
        return key == "token";
    }
    return false;
}

fn app_input(tool: &str) -> bool {
    tool == "run_app_action"
        || tool.ends_with(".run_app_action")
        || tool.ends_with("__run_app_action")
}
pub fn app_title(name: &str) -> bool {
    matches!(
        name,
        "run_app_action"
            | "lair_app.run_app_action"
            | "lair_app__run_app_action"
            | "lair_app_run_app_action"
            | "lair_app/run_app_action"
            | "mcp__lair_app.run_app_action"
            | "mcp__lair_app__run_app_action"
            | "mcp__lair_app_run_app_action"
            | "mcp__lair_app/run_app_action"
    )
}
pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace()))
}
fn action_name(args: &[Member]) -> String {
    for arg in args {
        if arg.key == "name" {
            if let Argument::Scalar(Value::Text(s)) = &arg.value {
                return trim(s).to_owned();
            }
        }
    }
    String::new()
}
pub fn suffix(labels: &[Label], key: &str) -> TitleWire {
    let mut wire = TitleWire {
        key: "wireWork.activity.runAppAction".into(),
        suffix_ko: String::new(),
        suffix_en: String::new(),
    };
    if key.is_empty() {
        return wire;
    }
    let mut last = 0;
    for (i, b) in key.bytes().enumerate() {
        if b == 46 {
            last = i + 1;
        }
    }
    for pass in 0..2 {
        for label in labels {
            if label.key == (if pass == 0 { key } else { &key[last..] }) {
                add(&mut wire.suffix_ko, " · ");
                add(&mut wire.suffix_ko, &label.ko);
                add(&mut wire.suffix_en, " · ");
                add(&mut wire.suffix_en, &label.en);
                return wire;
            }
        }
    }
    wire
}
fn secret_values(args: &[Member], action: &str) -> Vec<String> {
    let mut found = Vec::new();
    for arg in args {
        if arg.key == "args" {
            if let Argument::Record(obj) = &arg.value {
                for f in &obj.fields {
                    if hidden(action, &f.key) {
                        if let Value::Text(s) = &f.value {
                            if !s.is_empty() {
                                found.push(s.clone());
                            }
                        }
                    }
                }
            }
        }
    }
    found
}
fn masked(out: &mut String, s: &str, secrets: &[String]) {
    if secrets.is_empty() {
        quoted(out, s);
        return;
    }
    let mut safe = String::new();
    let mut start = 0;
    for i in 0..s.len() {
        if i < start || !s.is_char_boundary(i) {
            continue;
        }
        let mut longest = 0;
        for secret in secrets {
            if secret.len() > longest && s[i..].starts_with(secret) {
                longest = secret.len();
            }
        }
        if longest > 0 {
            add(&mut safe, &s[start..i]);
            add(&mut safe, "***");
            start = i + longest;
        }
    }
    add(&mut safe, &s[start..]);
    quoted(out, &safe);
}

// Canonical ASCII HTTP(S) addresses. Do not display opaque or nested query values.
fn pair_text(out: &mut String, name: &str, raw: &str) {
    add(out, name);
    add(out, "=");
    if name.contains('%')
        || raw.contains('%')
        || !matches!(browdisp::query_value(name, raw), browdisp::QueryValue::Keep)
    {
        add(out, "***");
    } else {
        add(out, raw);
    }
}
fn address(out: &mut String, s: &str, en: bool) {
    let base = if s.starts_with("https://") {
        8
    } else if s.starts_with("http://") {
        7
    } else {
        0
    };
    if base == 0 || s.len() <= base {
        add(
            out,
            &summary("주소 ", "address, ", s.encode_utf16().count(), en, false),
        );
        return;
    }
    let mut host = base;
    let mut end = s.len();
    let mut query = s.len();
    let mut hash = s.len();
    for (i, b) in s.bytes().enumerate().skip(base) {
        if b == 35 {
            hash = i;
            break;
        }
        if b == 63 && query == s.len() {
            query = i;
        }
        if end == s.len() && (b == 47 || b == 63) {
            end = i;
        }
        if b == 64 && end == s.len() {
            host = i + 1;
        }
    }
    add(out, &s[..base]);
    if host > base {
        add(out, "***@");
    }
    let cut = query.min(hash);
    add(out, &s[host..cut]);
    if end >= cut {
        add(out, "/");
    }
    if query < hash {
        let mut first = true;
        for pair in s[query + 1..hash].split('&') {
            if pair.is_empty() {
                continue;
            }
            let (name, raw) = pair.split_once('=').unwrap_or((pair, ""));
            add(out, if first { "?" } else { "&" });
            first = false;
            pair_text(out, name, raw);
        }
    }
    if hash < s.len() {
        add(out, "#***");
    }
}
pub fn result_text(out: &mut String, s: &str, tool: &str, en: bool) {
    if tool == "browser_evaluate" {
        add(
            out,
            &summary("결과 ", "result, ", s.encode_utf16().count(), en, false),
        );
        return;
    }
    let mut pos = 0;
    for span in browdisp::url_spans(s) {
        add(out, &s[pos..span.start]);
        address(out, &s[span.start..span.end], en);
        pos = span.end;
    }
    add(out, &s[pos..]);
}
fn scalar(out: &mut String, v: &Value, secrets: &[String], raw: bool, indent: &str) {
    match v {
        Value::Text(s) => {
            if raw {
                add(out, s);
            } else {
                masked(out, s, secrets);
            }
        }
        Value::Integer(n) => write!(out, "{n}").unwrap(),
        Value::Flag(b) => add(out, if *b { "true" } else { "false" }),
        Value::Null => {
            if !raw {
                add(out, "null");
            }
        }
        Value::Strings(items) => {
            add(out, "[");
            for (i, s) in items.iter().enumerate() {
                if i > 0 {
                    add(out, ",");
                }
                add(out, indent);
                add(out, "  ");
                masked(out, s, secrets);
            }
            if !items.is_empty() {
                add(out, indent);
            }
            add(out, "]");
        }
    }
}
fn display_value(out: &mut String, v: &Value, tool: &str, key: &str, en: bool) {
    if let Value::Text(s) = v {
        let n = s.encode_utf16().count();
        if tool == "browser_evaluate" && key == "expression" {
            quoted(out, &summary("스크립트 ", "script, ", n, en, false));
        } else if ((tool == "browser_type" || tool == "browser_dialog")
            && (key == "text" || key == "html"))
            || (tool == "browser_fill" && key == "value")
        {
            quoted(out, &summary("글 ", "text, ", n, en, false));
        } else if key == "url" {
            let mut url = String::new();
            address(&mut url, s, en);
            quoted(out, &url);
        } else if n > 300 {
            let mut t = s[..browdisp::plain_cut(s).unwrap_or(s.len())].to_owned();
            add(&mut t, "…");
            quoted(out, &t);
        } else {
            quoted(out, s);
        }
    } else if let Value::Strings(items) = v {
        if tool == "browser_fill" && key == "values" {
            quoted(out, &summary("", "", items.len(), en, true));
        } else {
            omitted(out, en);
        }
    } else if key == "expression"
        || key == "url"
        || (key == "text" && tool != "browser_wait")
        || key == "html"
        || key == "value"
        || key == "values"
        || matches!(v, Value::Null)
    {
        omitted(out, en);
    } else {
        scalar(out, v, &[], false, "\n  ");
    }
}

fn expected(tool: &str, pass: usize, key: &str) -> bool {
    match tool {
        "browser_drag" => key == ["ref", "selector", "x", "y"][pass],
        "browser_fill" => key == ["ref", "value", "values"][pass],
        _ => true,
    }
}
fn record(
    out: &mut String,
    obj: &Object,
    tool: &str,
    action: &str,
    secrets: &[String],
    en: bool,
    list: bool,
) {
    add(out, "{");
    let mut first = true;
    let mut both = false;
    if tool == "browser_drag" {
        let (mut x, mut y) = (false, false);
        for f in &obj.fields {
            if matches!(f.value, Value::Integer(_)) {
                if f.key == "x" {
                    x = true;
                }
                if f.key == "y" {
                    y = true;
                }
            }
        }
        both = x && y;
    }
    let passes = match tool {
        "browser_drag" => 4,
        "browser_fill" => 3,
        _ => 1,
    };
    for pass in 0..passes {
        for f in &obj.fields {
            if !expected(tool, pass, &f.key) {
                continue;
            }
            if !both && tool == "browser_drag" && (f.key == "x" || f.key == "y") {
                continue;
            }
            member(out, first, if list { "\n      " } else { "\n    " }, &f.key);
            first = false;
            if tool == "browser_fill" || tool == "browser_drag" {
                if f.key == "ref" || f.key == "selector" {
                    let limit = if f.key == "ref" { 200 } else { 300 };
                    if let Value::Text(s) = &f.value {
                        if s.encode_utf16().count() <= limit {
                            quoted(out, s);
                        } else {
                            omitted(out, en);
                        }
                    } else {
                        omitted(out, en);
                    }
                } else {
                    display_value(out, &f.value, tool, &f.key, en);
                }
            } else if hidden(action, &f.key) {
                quoted(out, "***");
            } else {
                scalar(
                    out,
                    &f.value,
                    secrets,
                    false,
                    if list { "\n      " } else { "\n    " },
                );
            }
        }
    }
    if !first {
        add(out, if list { "\n    " } else { "\n  " });
    }
    add(out, "}");
}
pub fn arguments(out: &mut String, input: &Input, tool: &str, browser: bool, en: bool) {
    let mut secrets = Vec::new();
    let args = match input {
        Input::Absent => return,
        Input::Raw(v) => {
            scalar(out, v, &secrets, true, "\n");
            return;
        }
        Input::Args(args) => args,
    };
    let mut action = String::new();
    if app_input(tool) {
        action = action_name(args);
        secrets = secret_values(args, &action);
    }
    add(out, "{");
    let mut dropped = 0;
    let mut first = true;
    for arg in args {
        if browser && !allowed(tool, &arg.key) {
            dropped += 1;
            continue;
        }
        member(out, first, "\n  ", &arg.key);
        first = false;
        match &arg.value {
            Argument::Scalar(v) => {
                if browser {
                    display_value(out, v, tool, &arg.key, en);
                } else {
                    scalar(out, v, &secrets, false, "\n  ");
                }
            }
            Argument::Record(obj) => {
                if browser && tool != "browser_drag" {
                    omitted(out, en);
                } else {
                    record(
                        out,
                        obj,
                        if browser { tool } else { "" },
                        if arg.key == "args" { &action } else { "" },
                        &secrets,
                        en,
                        false,
                    );
                }
            }
            Argument::List(rows) => {
                if browser && tool != "browser_fill" && tool != "browser_run" {
                    omitted(out, en);
                } else {
                    add(out, "[");
                    for (i, obj) in rows.iter().enumerate() {
                        if browser && tool == "browser_run" && i >= 20 {
                            break;
                        }
                        if i > 0 {
                            add(out, ",");
                        }
                        add(out, "\n    ");
                        record(
                            out,
                            obj,
                            if browser { tool } else { "" },
                            "",
                            &secrets,
                            en,
                            true,
                        );
                    }
                    if !rows.is_empty() {
                        add(out, "\n  ");
                    }
                    add(out, "]");
                }
            }
        }
    }
    if dropped > 0 {
        member(
            out,
            first,
            "\n  ",
            if en { "other fields" } else { "다른 칸" },
        );
        first = false;
        quoted(out, &summary("", "", dropped, en, true));
    }
    if !first {
        add(out, "\n");
    }
    add(out, "}");
}

fn tool_name(ev: &ToolCall, browser: bool) -> String {
    let mut name = String::new();
    if ev.endpoint == Endpoint::Mcp {
        add(&mut name, &ev.server);
    } else if let Some(ns) = &ev.namespace {
        add(&mut name, ns);
    } else if browser {
        add(&mut name, "lair_app");
    }
    if !name.is_empty() && !ev.tool.is_empty() {
        add(&mut name, ".");
    }
    add(&mut name, &ev.tool);
    name
}
pub fn app_wire(input: &Input, labels: &[Label]) -> TitleWire {
    if let Input::Args(args) = input {
        if args.iter().any(|a| a.key == "plan") {
            return suffix(labels, "");
        }
        return suffix(labels, &action_name(args));
    }
    suffix(labels, "")
}
struct Head {
    text: String,
    cut: bool,
}
fn head(ev: &ToolCall, body: &str, browser: bool, en: bool) -> Head {
    let mut out = String::new();
    arguments(&mut out, &ev.input, &ev.tool, browser, en);
    if !out.is_empty() && (!body.is_empty() || (browser && ev.tool == "browser_evaluate")) {
        add(&mut out, "\n\n");
    }
    if browser {
        result_text(&mut out, body, &ev.tool, en);
    } else {
        add(&mut out, body);
    }
    let n = root::head_len(&out);
    let cut = n < out.len();
    if cut {
        out.truncate(n);
    }
    Head { text: out, cut }
}
fn detail(row: &mut ToolRow, ev: &ToolCall, browser: bool, failed: bool, result: &str) {
    let mut ko = Head {
        text: String::new(),
        cut: false,
    };
    let mut en = Head {
        text: String::new(),
        cut: false,
    };
    let mut app = false;
    if ev.method == Method::Complete && failed && ev.tool != "browser_evaluate" {
        if let Some(f) = &ev.failure {
            ko = head(ev, &f.ko, browser, false);
            en = head(ev, &f.en, browser, true);
            app = true;
        }
    }
    if !app {
        ko = head(ev, result, browser, false);
        if browser && matches!(ev.input, Input::Args(_)) {
            en = head(ev, result, true, true);
        }
    }
    row.truncated = ko.cut;
    if browdisp::detail_i18n(&ko.text, &en.text) {
        row.truncated |= en.cut;
        row.detail_wire = Some(DetailWire {
            key: "wireWork.browserDetail".into(),
            ko: ko.text.clone(),
            en: en.text,
        });
    }
    row.detail = ko.text;
}
fn at(ms: Option<i64>, now: i64) -> i64 {
    ms.filter(|m| *m > 0 && *m < 8640000000000000)
        .unwrap_or(now)
}
fn activity(ev: &ToolCall, labels: &[Label], started: i64, now: i64) -> ToolRow {
    let browser = ev.endpoint == Endpoint::Dynamic && ev.tool.starts_with("browser_");
    let failed = ev.endpoint == Endpoint::Dynamic && ev.success == Some(false);
    let done = ev.method == Method::Complete;
    let name = tool_name(ev, browser);
    let mut status = root::status(&ev.status, done);
    if failed {
        status = Some(ActivityState::Failed);
    }
    let mut row = ToolRow {
        id: ev.id.clone(),
        started,
        completed: done.then(|| at(ev.completed, now)),
        duration: ev
            .duration
            .filter(|x| x.is_finite() && *x >= 0.0)
            .map(f64::round),
        status,
        title: root::title(&name),
        title_wire: None,
        detail: String::new(),
        detail_wire: None,
        truncated: false,
    };
    if app_title(&name) {
        let wire = app_wire(&ev.input, labels);
        row.title = "앱 동작 실행".into();
        add(&mut row.title, &wire.suffix_ko);
        row.title_wire = Some(wire);
    }
    let result = root::content_text(if ev.endpoint == Endpoint::Mcp {
        &ev.result_parts
    } else {
        &ev.items
    });
    detail(
        &mut row,
        ev,
        browser,
        failed,
        ev.error.as_deref().unwrap_or(&result),
    );
    row
}
// Activity-only stream. The dropped-event sum type has a separate compiler repro.
pub fn tools_stream(events: &[ToolCall], labels: &[Label], now: i64) -> Vec<ToolRow> {
    let mut rows = Vec::new();
    let mut starts = HashMap::new();
    for ev in events {
        if ev.method == Method::Close {
            break;
        }
        if ev.id.is_empty() || ev.id.encode_utf16().count() > 200 {
            continue;
        }
        let mut started = at(ev.started.or(ev.completed), now);
        if let Some(t) = starts.get(&ev.id) {
            started = *t;
        } else {
            if starts.len() >= 200 {
                continue;
            }
            if ev.method == Method::Start {
                started = at(ev.started, now);
            }
            starts.insert(ev.id.clone(), started);
        }
        rows.push(activity(ev, labels, started, now));
    }
    rows
}
