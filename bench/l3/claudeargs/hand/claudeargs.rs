// LMAP-UK hand Rust (the floor): the same structure as ../root.pruv. is_upper .. host_within are copied from bench/l3/langhint (hostWithin).
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Research, Plan, Work }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Verdict { Scope, Pass, Deny }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SpecError { BadModel, BadResume, EphemeralNoResume, EphemeralNoScratch }
#[derive(Clone, Debug)]
pub struct ArgOpts { pub mode: Option<Mode>, pub effort: Option<String>, pub ephemeral: bool, pub participant: bool, pub user_mcp: bool, pub web_off: bool, pub fork: bool, pub rewind_at: Option<String> }
#[derive(Clone, Debug)]
pub struct MemIn { pub path: Option<String>, pub kind: Option<String> }
// kind: 0 user, 1 project, 2 local, 3 managed, 4 memory, 5 other
#[derive(Clone, Debug)]
pub struct RuleFile { pub path: String, pub kind: i64, pub label: Option<String> }

fn is_upper(b: u8) -> bool { b >= 65 && b <= 90 }
fn lower(b: u8) -> u8 { if is_upper(b) { b + 32 } else { b } }
fn lower_is(a: u8, b: u8) -> bool { (is_upper(a) && b as u16 == a as u16 + 32) || (!is_upper(a) && b == a) }
fn eq_lower(h: &[u8], i: i64, s: &[u8], j: i64, n: i64) -> bool {
    let mut k: i64 = 0;
    while k < n {
        if !lower_is(h[(i + k) as usize], s[(j + k) as usize]) {
            return false;
        }
        k += 1;
    }
    true
}
fn site_hit(host: &str, site: &str) -> bool {
    let h = host.as_bytes();
    let s = site.as_bytes();
    let n = h.len() as i64;
    let m = s.len() as i64;
    if n == m && eq_lower(h, 0, s, 0, m) {
        return true;
    }
    n > m && h[(n - m - 1) as usize] == 46 && eq_lower(h, n - m, s, 0, m)
}
fn host_within(host: &str, sites: &Vec<String>) -> bool {
    let mut i: i64 = 0;
    while i < sites.len() as i64 {
        if site_hit(host, &sites[i as usize]) {
            return true;
        }
        i += 1;
    }
    false
}

fn push_tool(mut v: Vec<String>, name: &str, keep: bool) -> Vec<String> {
    if keep { v.push(name.to_string()); }
    v
}

pub fn tool_list(web_off: bool, participant: bool) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v = push_tool(v, "Task", true);
    v = push_tool(v, "Agent", true);
    v = push_tool(v, "Bash", true);
    v = push_tool(v, "PowerShell", true);
    v = push_tool(v, "Read", true);
    v = push_tool(v, "Glob", true);
    v = push_tool(v, "Grep", true);
    v = push_tool(v, "LS", true);
    v = push_tool(v, "Write", true);
    v = push_tool(v, "Edit", true);
    v = push_tool(v, "MultiEdit", true);
    v = push_tool(v, "NotebookEdit", true);
    v = push_tool(v, "WebFetch", !web_off);
    v = push_tool(v, "WebSearch", !web_off);
    v = push_tool(v, "TodoWrite", true);
    v = push_tool(v, "TaskCreate", true);
    v = push_tool(v, "TaskGet", true);
    v = push_tool(v, "TaskList", true);
    v = push_tool(v, "TaskUpdate", true);
    v = push_tool(v, "TaskStop", true);
    v = push_tool(v, "Skill", !participant);
    v = push_tool(v, "ToolSearch", true);
    v = push_tool(v, "AskUserQuestion", !participant);
    v = push_tool(v, "ExitPlanMode", true);
    v
}

fn push_text(mut s: String, x: &str) -> String {
    s.push_str(x);
    s
}

fn tool_csv(web_off: bool, participant: bool) -> String {
    let tools = tool_list(web_off, participant);
    let mut s = String::new();
    let mut i: usize = 0;
    while i < tools.len() {
        if i > 0 { s.push(','); }
        s = push_text(s, &tools[i]);
        i += 1;
    }
    s
}

fn push_s(mut v: Vec<String>, x: &str) -> Vec<String> {
    v.push(x.to_string());
    v
}

fn has_text(x: &Option<String>) -> bool {
    match x {
        Some(t) => !t.is_empty(),
        None => false,
    }
}

pub fn claude_args(model: &str, thread: &Option<String>, o: &ArgOpts, settings: &str, prompt: &str) -> Vec<String> {
    let mut read_only = false;
    let mut plan = false;
    if let Some(m) = o.mode {
        read_only = m == Mode::Research || m == Mode::Plan;
        plan = m == Mode::Plan;
    }
    let mut v: Vec<String> = Vec::new();
    v = push_s(v, "-p");
    v = push_s(v, "--output-format");
    v = push_s(v, "stream-json");
    v = push_s(v, "--input-format");
    v = push_s(v, "stream-json");
    v = push_s(v, "--verbose");
    v = push_s(v, "--permission-prompt-tool");
    v = push_s(v, "stdio");
    v = push_s(v, "--permission-mode");
    if plan { v = push_s(v, "plan"); } else { v = push_s(v, "manual"); }
    v = push_s(v, "--tools");
    v.push(tool_csv(o.web_off, o.participant));
    v = push_s(v, "--settings");
    v = push_s(v, settings);
    if !(o.user_mcp && !read_only && !o.ephemeral && !o.participant) {
        v = push_s(v, "--strict-mcp-config");
    }
    v = push_s(v, "--append-system-prompt");
    v = push_s(v, prompt);
    v = push_s(v, "--system-prompt-snapshot");
    v = push_s(v, "off");
    if model != "default" {
        v = push_s(v, "--model");
        if plan && model == "haiku" { v = push_s(v, "claude-haiku-4-5"); } else { v = push_s(v, model); }
    }
    if let Some(e) = &o.effort {
        if !e.is_empty() {
            v = push_s(v, "--effort");
            v = push_s(v, e);
        }
    }
    if o.ephemeral {
        v = push_s(v, "--no-session-persistence");
    }
    if let Some(t) = thread {
        if !t.is_empty() {
            v = push_s(v, "--resume");
            v = push_s(v, t);
            if let Some(r) = &o.rewind_at {
                if !r.is_empty() {
                    v = push_s(v, "--resume-session-at");
                    v = push_s(v, r);
                }
            }
            if o.fork {
                v = push_s(v, "--fork-session");
            }
        }
    }
    v
}

pub fn fingerprint_args(args: &Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut i: usize = 0;
    while i < args.len() {
        if args[i] == "--resume" || args[i] == "--resume-session-at" {
            i += 2;
        } else if args[i] == "--fork-session" {
            i += 1;
        } else {
            kept = push_s(kept, &args[i]);
            i += 1;
        }
    }
    kept
}

pub fn web_scope_verdict(tool: &str, host: &Option<String>, sites: &Vec<String>) -> Verdict {
    if tool == "WebSearch" {
        return Verdict::Scope;
    }
    if let Some(h) = host {
        if !h.is_empty() && host_within(h, sites) {
            return Verdict::Pass;
        }
    }
    Verdict::Deny
}

fn rule_kind(t: &str) -> i64 {
    if t == "User" { return 0; }
    if t == "Project" { return 1; }
    if t == "Local" { return 2; }
    if t == "Managed" { return 3; }
    if t == "AutoMem" { return 4; }
    5
}

fn units_over(s: &str, cap: i64) -> bool {
    let mut n: i64 = 0;
    for c in s.chars() {
        if (c as u32) as i64 >= 65536 { n += 2; } else { n += 1; }
        if n > cap { return true; }
    }
    false
}

fn label_of(s: &str) -> String {
    let mut out = String::new();
    let mut n: i64 = 0;
    for c in s.chars() {
        let code = (c as u32) as i64;
        let mut w: i64 = 1;
        if code >= 65536 { w = 2; }
        if n + w > 40 { return out; }
        out.push(c);
        n += w;
    }
    out
}

fn has_nul(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i: usize = 0;
    while i < b.len() {
        if b[i] == 0 { return true; }
        i += 1;
    }
    false
}

pub fn read_context_usage(has_list: bool, items: &Vec<MemIn>) -> Vec<RuleFile> {
    let mut files: Vec<RuleFile> = Vec::new();
    if !has_list { return files; }
    let mut i: usize = 0;
    while i < items.len() && i < 100 {
        if let Some(p) = &items[i].path {
            if !p.is_empty() && p.as_bytes()[0] == 47 && !units_over(p, 4096) && !has_nul(p) {
                let mut name = String::new();
                if let Some(t) = &items[i].kind { name = t.clone(); }
                let k = rule_kind(&name);
                let mut label: Option<String> = None;
                if k == 5 && !name.is_empty() { label = Some(label_of(&name)); }
                files.push(RuleFile { path: p.clone(), kind: k, label });
            }
        }
        i += 1;
    }
    files
}

pub fn relays_on(participant: bool, has_relays: bool, mode: Option<Mode>, ephemeral: bool) -> bool {
    let mut research_plan = false;
    if let Some(m) = mode { research_plan = m == Mode::Research || m == Mode::Plan; }
    !participant && has_relays && !research_plan && !ephemeral
}

fn model_ch(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 46 || b == 95 || b == 58 || b == 47 || b == 91 || b == 93 || b == 45
}

fn model_ok(m: &str) -> bool {
    let b = m.as_bytes();
    if b.len() < 1 || b.len() > 128 { return false; }
    if !((b[0] >= 48 && b[0] <= 57) || (b[0] >= 65 && b[0] <= 90) || (b[0] >= 97 && b[0] <= 122)) { return false; }
    let mut i: usize = 1;
    while i < b.len() {
        if !model_ch(b[i]) { return false; }
        i += 1;
    }
    true
}

fn is_hex(b: u8) -> bool {
    (b >= 48 && b <= 57) || (b >= 65 && b <= 70) || (b >= 97 && b <= 102)
}

fn session_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 { return false; }
    let mut i: usize = 0;
    while i < 36 {
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if b[i] != 45 { return false; }
        } else if !is_hex(b[i]) { return false; }
        i += 1;
    }
    true
}

pub fn spec_check(model: &str, thread: &Option<String>, ephemeral: bool, scratch: &Option<String>) -> Option<SpecError> {
    if !model_ok(model) { return Some(SpecError::BadModel); }
    if let Some(t) = thread {
        if !t.is_empty() && !session_ok(t) { return Some(SpecError::BadResume); }
    }
    if ephemeral && has_text(thread) { return Some(SpecError::EphemeralNoResume); }
    if ephemeral && !has_text(scratch) { return Some(SpecError::EphemeralNoScratch); }
    None
}

pub fn launch_tail(folders: &Vec<String>, participant: bool, light: bool) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v = push_s(v, "--include-partial-messages");
    v = push_s(v, "--replay-user-messages");
    let mut i: usize = 0;
    while i < folders.len() {
        v = push_s(v, "--add-dir");
        v = push_s(v, &folders[i]);
        i += 1;
    }
    if !participant && light {
        v = push_s(v, "--disallowedTools");
        v = push_s(v, "Agent,Task,AskUserQuestion,NotebookEdit,WebFetch,WebSearch,TodoWrite");
        v = push_s(v, "--disable-slash-commands");
    }
    v
}

fn push_dec(mut s: String, n: i64) -> String {
    if n >= 10 {
        s = push_dec(s, n / 10);
    }
    s.push((48 + n % 10) as u8 as char);
    s
}

pub fn compact_window(tokens: Option<i64>) -> Option<String> {
    match tokens {
        Some(t) => {
            if t == 0 { return None; }
            Some(push_dec(String::new(), t + 33000))
        }
        None => None,
    }
}
