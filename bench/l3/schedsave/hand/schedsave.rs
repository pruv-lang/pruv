// LMAP-VD hand Rust: schedule-save card lines and the schedule input check order of Lair src/backend/schedules.ts at
// afb593333 (scheduleSaveDetails 229-278, taskImportDetails 280-292, scheduleLinkDetails 297-302, describeChat 305-311,
// describeScriptChat 317-329, checkScheduleInput 405-480, checkScheduleSaveInput 496-505, checkScheduleChat 593-602).
// The host reads every `unknown` field into `Raw`, runs the ported callees whose inputs it owns (checkRepeat,
// checkLocalInput, checkPrecheck, checkScheduleStop, checkScriptTrigger, repeatText, describeStop) and builds the wire
// texts from the `Key` lines.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Has { Missing, Null, Value, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClearIn { Missing, True, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Ai, Script, Local }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier { Cheap, Mid, Strong }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Iso { Worktree, Copy }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChatKind { New, Off, Same }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChatSeen { Unset, New, Off, Same, Shape }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bad {
    Input, NameLength, AnyShape, AnyTask, FallbackShape, ScriptWithLocal, ScriptShape, ScriptUrl, ScriptProfile, Trigger,
    Local, ChatShape, ScriptChatNone, NotifyNeedsSame, LocalNoChat, PromptLength, Engine, ModelMissing, Model, ProjectPath,
    AccountShape, AnyAccount, Repeat, Precheck, PrecheckInvalid, Stop, AnySameChat,
}

// One schedule input as the host reads it. `*_bad` are the verdicts of ported callees the host runs (see README).
#[derive(Clone, Debug)]
pub struct Raw {
    pub object: bool,
    pub name: Option<String>,
    pub any: Has,
    pub any_tier: Option<String>,
    pub fallback: Has,
    pub script: Has,
    pub url: Option<String>,
    pub url_given: bool,
    pub url_ok: bool,
    pub profile: Option<String>,
    pub profile_given: bool,
    pub trigger_bad: bool,
    pub local: Has,
    pub every: bool,
    pub script_local_bad: bool,
    pub local_bad: bool,
    pub chat: Has,
    pub chat_kind: Option<String>,
    pub chat_id: Option<String>,
    pub chat_id_other: bool,
    pub notify: NotifyIn,
    pub notify_true: bool,
    pub prompt: Option<String>,
    pub engine: Option<String>,
    pub model: Option<String>,
    pub model_given: bool,
    pub path: Option<String>,
    pub account: Option<String>,
    pub account_given: bool,
    pub repeat_bad: bool,
    pub precheck_bad: bool,
    pub precheck_set: bool,
    pub precheck_null: bool,
    pub clear: ClearIn,
    pub stop_bad: bool,
    pub iso: Option<String>,
}

// The saved schedule an edit falls back to (ScheduleSaveDefaults).
#[derive(Clone, Debug)]
pub struct Saved { pub any: bool, pub account: Option<String>, pub chat_same: bool }

// ---- JS String.prototype.trim set, UTF-16 unit counts (copied from bench/l3/schedtext, LMAP-UV, which copied
// bench/l3/schedpick, LMAP-TG). `wide` also takes the controls the name check replaces with a space before it trims.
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

fn trim_range_empty(text: &str, wide: bool) -> bool {
    let n: usize = text.len();
    trim_start(text, 0, n, wide) == n
}

fn trimmed(text: &str) -> String {
    let n: usize = text.len();
    let start: usize = trim_start(text, 0, n, false);
    let end: usize = trim_end(text, start, n, false);
    text[start..end].to_string()
}

// ---- checkScheduleEngineAccount / Chat, checkScheduleModel, checkNotifyParent (copied from bench/l3/schedtext, LMAP-UV).
pub fn check_engine_account(engine_any: bool, account_auto: bool) -> bool { !(engine_any && !account_auto) }
pub fn check_engine_chat(engine_any: bool, chat_same: bool) -> bool { !(engine_any && chat_same) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot { Missing, Text, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModelVerdict { Keep, Empty, MissingBad, Bad }

pub fn check_model(slot: Slot, text: &str, allow_missing: bool) -> ModelVerdict {
    match slot {
        Slot::Missing => if allow_missing { ModelVerdict::Empty } else { ModelVerdict::MissingBad },
        Slot::Other => ModelVerdict::Bad,
        Slot::Text => {
            if trim_range_empty(text, false) {
                return if allow_missing { ModelVerdict::Empty } else { ModelVerdict::MissingBad };
            }
            if units_over(text, 0, text.len(), 128) { return ModelVerdict::Bad; }
            ModelVerdict::Keep
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotifyIn { Unset, Bool, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotifyVerdict { Good, Shape, NeedsSameChat }

pub fn check_notify(notify: NotifyIn, chat_same: bool) -> NotifyVerdict {
    match notify {
        NotifyIn::Unset => NotifyVerdict::Good,
        NotifyIn::Other => NotifyVerdict::Shape,
        NotifyIn::Bool => if !chat_same { NotifyVerdict::NeedsSameChat } else { NotifyVerdict::Good },
    }
}

// ---- tables (ENGINE_IDS contracts.ts:466, SCHEDULE_MODEL_TIERS role-policy.ts:103), compared in place.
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

fn clip_value(text: &str, max: usize) -> String {
    let n: usize = text.len();
    if units_over(text, 0, n, max) {
        let p: usize = units_prefix(text, max);
        let mut out = String::from(&text[0..p]);
        out.push('…');
        return out;
    }
    text.to_string()
}

fn js_space(v: i64) -> bool {
    if v == 32 || (9 <= v && v <= 13) || v == 160 || v == 5760 || (8192 <= v && v <= 8202) { return true; }
    v == 8232 || v == 8233 || v == 8239 || v == 8287 || v == 12288 || v == 65279
}

fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if js_space(c as i64) {
            if !in_space { out.push(' '); in_space = true; }
        } else {
            in_space = false;
            out.push(c);
        }
    }
    out
}

fn has_nul(text: &str, lo: usize, hi: usize) -> bool { text.as_bytes()[lo..hi].iter().any(|&b| b == 0) }

fn engine_known(id: &str) -> bool {
    id == "codex" || id == "claude" || id == "agy" || id == "grok" || id == "opencode" || id == "kiro" || id == "qwen"
        || id == "gemini" || id == "copilot" || id == "cursor"
}

fn tier_of(text: &Option<String>) -> Option<Tier> {
    match text {
        Some(t) => {
            if t == "cheap" { return Some(Tier::Cheap); }
            if t == "mid" { return Some(Tier::Mid); }
            if t == "strong" { return Some(Tier::Strong); }
            None
        }
        None => None,
    }
}

fn notify_bad(notify: NotifyIn, chat: ChatSeen) -> Option<Bad> {
    match check_notify(notify, chat == ChatSeen::Same) {
        NotifyVerdict::Good => None,
        NotifyVerdict::Shape => Some(Bad::ChatShape),
        NotifyVerdict::NeedsSameChat => Some(Bad::NotifyNeedsSame),
    }
}

// ---- checkScheduleChat 593-602 (kind only; the session id stays the host's).
pub fn check_chat(raw: &Raw) -> ChatSeen {
    match raw.chat {
        Has::Missing | Has::Null => return ChatSeen::Unset,
        Has::Other => return ChatSeen::Shape,
        Has::Value => {}
    }
    match &raw.chat_kind {
        Some(k) => {
            if k == "new" { return ChatSeen::New; }
            if k == "none" { return ChatSeen::Off; }
            if k != "same" { return ChatSeen::Shape; }
        }
        None => return ChatSeen::Shape,
    }
    if raw.chat_id_other { return ChatSeen::Shape; }
    match &raw.chat_id {
        Some(id) => {
            if units_over(id, 0, id.len(), 128) { return ChatSeen::Shape; }
            ChatSeen::Same
        }
        None => ChatSeen::Same,
    }
}

// The name after the control-to-space replace and trim (NFC is the host's).
pub fn clean_name(name: &str) -> String {
    let n: usize = name.len();
    let start: usize = trim_start(name, 0, n, true);
    let end: usize = trim_end(name, start, n, true);
    controls_to_space(&name[start..end])
}

fn controls_to_space(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    for c in body.chars() {
        let v: u32 = c as u32;
        if v < 32 || (127 <= v && v <= 159) || v == 8232 || v == 8233 { out.push(' '); } else { out.push(c); }
    }
    out
}

fn name_bad(name: &Option<String>) -> bool {
    match name {
        Some(text) => {
            let n: usize = text.len();
            let start: usize = trim_start(text, 0, n, true);
            let end: usize = trim_end(text, start, n, true);
            start == end || units_over(text, start, end, 80)
        }
        None => true,
    }
}

pub fn input_kind(raw: &Raw) -> Kind {
    if raw.script != Has::Missing { return Kind::Script; }
    if raw.local == Has::Value || raw.local == Has::Other || raw.every { return Kind::Local; }
    Kind::Ai
}

pub fn isolation(raw: &Raw) -> Option<Iso> {
    match &raw.iso {
        Some(k) => {
            if k == "worktree" { return Some(Iso::Worktree); }
            if k == "copy" { return Some(Iso::Copy); }
            None
        }
        None => None,
    }
}

pub fn clear_precheck(raw: &Raw) -> bool { !raw.precheck_set && (raw.precheck_null || raw.clear == ClearIn::True) }

fn script_bad(raw: &Raw) -> Option<Bad> {
    if raw.local == Has::Value || raw.local == Has::Other { return Some(Bad::ScriptWithLocal); }
    if raw.script != Has::Value { return Some(Bad::ScriptShape); }
    if raw.url_given {
        let ok: bool = match &raw.url {
            Some(u) => {
                let n: usize = u.len();
                let start: usize = trim_start(u, 0, n, false);
                let end: usize = trim_end(u, start, n, false);
                start < end && !units_over(u, start, end, 4000) && !has_nul(u, start, end) && raw.url_ok
            }
            None => false,
        };
        if !ok { return Some(Bad::ScriptUrl); }
    }
    if raw.profile_given {
        let ok: bool = match &raw.profile {
            Some(p) => {
                let n: usize = p.len();
                let start: usize = trim_start(p, 0, n, false);
                let end: usize = trim_end(p, start, n, false);
                start < end && !units_over(p, start, end, 128) && !has_nul(p, start, end)
            }
            None => false,
        };
        if !ok { return Some(Bad::ScriptProfile); }
    }
    if raw.trigger_bad { return Some(Bad::Trigger); }
    if raw.script_local_bad { return Some(Bad::Local); }
    let chat: ChatSeen = check_chat(raw);
    if chat == ChatSeen::Shape { return Some(Bad::ChatShape); }
    if chat == ChatSeen::Off { return Some(Bad::ScriptChatNone); }
    notify_bad(raw.notify, chat)
}

fn local_bad(raw: &Raw) -> Option<Bad> {
    if raw.local_bad { return Some(Bad::Local); }
    let chat: ChatSeen = check_chat(raw);
    if chat == ChatSeen::Shape { return Some(Bad::ChatShape); }
    if (chat != ChatSeen::Unset && chat != ChatSeen::New) || raw.notify_true { return Some(Bad::LocalNoChat); }
    None
}

fn ai_bad(raw: &Raw, editing: bool, tier: Option<Tier>) -> Option<Bad> {
    let prompt_ok: bool = match &raw.prompt {
        Some(p) => !trim_range_empty(p, false) && !units_over(p, 0, p.len(), 20000),
        None => false,
    };
    if !prompt_ok { return Some(Bad::PromptLength); }
    let engine_ok: bool = match &raw.engine { Some(e) => engine_known(e), None => false };
    if !engine_ok { return Some(Bad::Engine); }
    let verdict: ModelVerdict = match &raw.model {
        Some(m) => check_model(Slot::Text, m, true),
        None => check_model(if raw.model_given { Slot::Other } else { Slot::Missing }, "", true),
    };
    if verdict == ModelVerdict::MissingBad { return Some(Bad::ModelMissing); }
    if verdict == ModelVerdict::Bad { return Some(Bad::Model); }
    let path_ok: bool = match &raw.path { Some(p) => p.len() > 0 && !units_over(p, 0, p.len(), 8192), None => false };
    if !path_ok { return Some(Bad::ProjectPath); }
    let auto: bool = match &raw.account {
        Some(a) => {
            if units_over(a, 0, a.len(), 128) { return Some(Bad::AccountShape); }
            a == "auto"
        }
        None => {
            if raw.account_given { return Some(Bad::AccountShape); }
            false
        }
    };
    if (raw.account_given || !editing) && !check_engine_account(tier.is_some(), auto) { return Some(Bad::AnyAccount); }
    if raw.repeat_bad { return Some(Bad::Repeat); }
    if raw.precheck_bad { return Some(Bad::Precheck); }
    if raw.clear == ClearIn::Other { return Some(Bad::PrecheckInvalid); }
    if raw.stop_bad { return Some(Bad::Stop); }
    let chat: ChatSeen = check_chat(raw);
    if chat == ChatSeen::Shape { return Some(Bad::ChatShape); }
    if !check_engine_chat(tier.is_some(), chat == ChatSeen::Same) { return Some(Bad::AnySameChat); }
    notify_bad(raw.notify, chat)
}

// checkScheduleInput 405-480: the first failing rule in Lair order, or None.
pub fn check_input(raw: &Raw, editing: bool) -> Option<Bad> {
    if !raw.object { return Some(Bad::Input); }
    if name_bad(&raw.name) { return Some(Bad::NameLength); }
    let tier: Option<Tier> = tier_of(&raw.any_tier);
    if (raw.any == Has::Value || raw.any == Has::Other) && (tier.is_none() || raw.any == Has::Other) { return Some(Bad::AnyShape); }
    if tier.is_some() && (raw.script != Has::Missing || raw.local == Has::Value || raw.local == Has::Other || raw.every) {
        return Some(Bad::AnyTask);
    }
    if raw.fallback == Has::Other { return Some(Bad::FallbackShape); }
    match input_kind(raw) {
        Kind::Script => script_bad(raw),
        Kind::Local => local_bad(raw),
        Kind::Ai => ai_bad(raw, editing, tier),
    }
}

// checkScheduleSaveInput 496-505: checkScheduleInput, then the edit fallbacks for engineAny / account / chat.
pub fn check_save(raw: &Raw, editing: bool, saved: &Saved) -> Option<Bad> {
    let first: Option<Bad> = check_input(raw, editing);
    if first.is_some() { return first; }
    if input_kind(raw) != Kind::Ai { return None; }
    let any: bool = tier_of(&raw.any_tier).is_some() || (raw.any == Has::Missing && saved.any);
    let auto: bool = match &raw.account {
        Some(a) => a == "auto",
        None => match &saved.account { Some(a) => a == "auto", None => false },
    };
    if !check_engine_account(any, auto) { return Some(Bad::AnyAccount); }
    let chat: ChatSeen = check_chat(raw);
    let same: bool = if chat == ChatSeen::Unset { saved.chat_same } else { chat == ChatSeen::Same };
    if !check_engine_chat(any, same) { return Some(Bad::AnySameChat); }
    None
}

// ---- card lines. The host joins them with '\n' parts (joinCardLines) and builds each wire text from `key`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    New, Edit, Repeat, Stop, Folder, FolderWorktree, FolderCopy, ScriptUrl, ScriptProfile, Shell, ScriptChatHere, ScriptChatSame,
    ScriptChatNew, ScriptChatNextNew, NotifyOn, NotifyOff, LocalCommand, Engine, EngineAccount, EngineAny, PrecheckCommand,
    PrecheckClear, Prompt, ChatEveryNew, ChatNone, ChatNextNew, ChatSame, LinkHead,
}
#[derive(Clone, Debug)]
pub struct Line { pub key: Key, pub a: String, pub b: String }

// The checked schedule input the card shows (ScheduleInput after checkScheduleInput).
#[derive(Clone, Debug)]
pub struct Input {
    pub kind: Kind,
    pub name: String,
    pub path: String,
    pub github: bool,
    pub has_stop: bool,
    pub url: Option<String>,
    pub profile: Option<String>,
    pub connector: Option<String>,
    pub command: String,
    pub timeout: Option<u64>,
    pub engine: String,
    pub model: String,
    pub effort: Option<String>,
    pub tier: Option<Tier>,
    pub account: Option<String>,
    pub iso: Option<Iso>,
    pub precheck: Option<String>,
    pub precheck_clear: bool,
    pub prompt: String,
    pub chat: Option<ChatKind>,
    pub chat_id: Option<String>,
    pub notify: Option<bool>,
}

// Card facts: the edited id, `args.command`, the host title of the picked chat, the caller id and sameChatUsable(caller).
#[derive(Clone, Debug)]
pub struct Card { pub id: Option<String>, pub command: Option<String>, pub title: Option<String>, pub caller: Option<String>, pub caller_usable: bool }

fn line(key: Key, a: String, b: String) -> Line { Line { key, a, b } }
fn bare(key: Key) -> Line { Line { key, a: String::new(), b: String::new() } }

fn short_id(id: &str) -> String { id[0..units_prefix(id, 8)].to_string() }

fn chat_title(title: &Option<String>, id: &str) -> String {
    match title {
        Some(t) => clip_value(t, 80),
        None => clip_value(&id[0..units_prefix(id, 8)], 80),
    }
}

// describeChat 305-311.
pub fn describe_chat(chat: Option<ChatKind>, id: &Option<String>, creating: bool, title: &Option<String>) -> Option<Line> {
    match chat {
        None => if creating { Some(bare(Key::ChatEveryNew)) } else { None },
        Some(ChatKind::New) => Some(bare(Key::ChatEveryNew)),
        Some(ChatKind::Off) => Some(bare(Key::ChatNone)),
        Some(ChatKind::Same) => match id {
            None => Some(bare(Key::ChatNextNew)),
            Some(s) => Some(line(Key::ChatSame, chat_title(title, s), String::new())),
        },
    }
}

// describeScriptChat 317-329.
pub fn describe_script_chat(chat: Option<ChatKind>, id: &Option<String>, creating: bool, title: &Option<String>, caller: &Option<String>, caller_usable: bool) -> Option<Line> {
    if chat.is_none() && !creating { return None; }
    if chat == Some(ChatKind::Same) {
        if let Some(picked) = id {
            let here: bool = match caller { Some(c) => c == picked, None => false };
            if here { return Some(bare(Key::ScriptChatHere)); }
            return Some(line(Key::ScriptChatSame, chat_title(title, picked), String::new()));
        }
    }
    if chat == Some(ChatKind::New) { return Some(bare(Key::ScriptChatNew)); }
    if creating && caller_usable { return Some(bare(Key::ScriptChatHere)); }
    if chat.is_some() && !creating { Some(bare(Key::ScriptChatNextNew)) } else { Some(bare(Key::ScriptChatNew)) }
}

fn shell_line(command: &str) -> Line {
    let mut text = String::with_capacity(command.len() + 2);
    text.push_str("$ ");
    text.push_str(command);
    line(Key::Shell, text, String::new())
}

fn notify_line(on: bool) -> Line { bare(if on { Key::NotifyOn } else { Key::NotifyOff }) }

fn tier_name(tier: Tier) -> String {
    match tier {
        Tier::Cheap => "cheap".to_string(),
        Tier::Mid => "mid".to_string(),
        Tier::Strong => "strong".to_string(),
    }
}

fn prompt_text(prompt: &str) -> String {
    let squeezed: String = squeeze(prompt);
    clip_trimmed(&squeezed, 300)
}

// clipValue(text.trim(), max) without the trimmed copy.
fn clip_trimmed(text: &str, max: usize) -> String {
    let n: usize = text.len();
    let start: usize = trim_start(text, 0, n, false);
    let end: usize = trim_end(text, start, n, false);
    clip_value(&text[start..end], max)
}

fn command_line(command: &str) -> Line { shell_line(&clip_trimmed(command, 2000)) }

// scheduleSaveDetails 229-278 after the check passed.
pub fn save_details(input: &Input, card: &Card) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(12);
    let name: String = clip_value(&input.name, 300);
    match &card.id {
        Some(id) => out.push(line(Key::Edit, name, short_id(id))),
        None => out.push(line(Key::New, name, String::new())),
    }
    out.push(bare(Key::Repeat));
    let creating: bool = card.id.is_none();
    if input.kind == Kind::Script {
        out.push(line(Key::Folder, clip_value(&input.path, 300), String::new()));
        if let Some(u) = &input.url { if !u.is_empty() { out.push(line(Key::ScriptUrl, clip_value(u, 300), String::new())); } }
        if let Some(p) = &input.profile { if !p.is_empty() { out.push(line(Key::ScriptProfile, clip_value(p, 300), String::new())); } }
        if let Some(c) = &input.connector { out.push(shell_line(c)); }
        if let Some(c) = &card.command { out.push(command_line(c)); }
        if let Some(l) = describe_script_chat(input.chat, &input.chat_id, creating, &card.title, &card.caller, card.caller_usable) { out.push(l); }
        if let Some(n) = input.notify { out.push(notify_line(n)); }
        return out;
    }
    if input.kind == Kind::Local {
        out.push(line(Key::Folder, clip_value(&input.path, 300), String::new()));
        let seconds: u64 = match input.timeout { Some(s) => s, None => 60 };
        out.push(line(Key::LocalCommand, clip_value(&input.command, 2000), seconds.to_string()));
        return out;
    }
    if input.has_stop { out.push(bare(Key::Stop)); }
    if let Some(l) = describe_chat(input.chat, &input.chat_id, creating, &card.title) { out.push(l); }
    if let Some(n) = input.notify { out.push(notify_line(n)); }
    let mut engine: String = clip_value(&input.engine, 300);
    if !input.model.is_empty() {
        engine.push_str(" · ");
        engine.push_str(&clip_value(&input.model, 300));
    }
    if let Some(e) = &input.effort {
        if !e.is_empty() {
            engine.push_str(" · ");
            engine.push_str(&clip_value(e, 300));
        }
    }
    match input.tier {
        Some(t) => out.push(line(Key::EngineAny, tier_name(t), String::new())),
        None => {
            let account: &str = match &input.account { Some(a) => a, None => "" };
            if !account.is_empty() {
                out.push(line(Key::EngineAccount, engine, clip_value(account, 300)));
            } else {
                out.push(line(Key::Engine, engine, String::new()));
            }
        }
    }
    let path: String = clip_value(&input.path, 300);
    match input.iso {
        Some(Iso::Worktree) => out.push(line(Key::FolderWorktree, path, String::new())),
        Some(Iso::Copy) => out.push(line(Key::FolderCopy, path, String::new())),
        None => out.push(line(Key::Folder, path, String::new())),
    }
    match &input.precheck {
        Some(c) => out.push(line(Key::PrecheckCommand, c.clone(), String::new())),
        None => if !creating && (input.precheck_clear || input.github) { out.push(bare(Key::PrecheckClear)); },
    }
    out.push(line(Key::Prompt, prompt_text(&input.prompt), String::new()));
    out
}

// scheduleLinkDetails 297-302: the head and the chat line, or no lines (Lair undefined).
pub fn link_details(id: &Option<String>, chat: Option<ChatKind>, chat_id: &Option<String>, title: &Option<String>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let head: &str = match id { Some(s) => s, None => return out };
    if chat.is_none() { return out; }
    if let Some(l) = describe_chat(chat, chat_id, false, title) {
        out.reserve(2);
        out.push(line(Key::LinkHead, short_id(head), String::new()));
        out.push(l);
    }
    out
}

// taskImportDetails 280-292: per task its clipped name, then a `$ ` line for each string command in Lair order
// (action, local, precheck, connector source). The host reads the task object and passes '' for a non-string name.
#[derive(Clone, Debug)]
pub struct Task { pub name: String, pub action: Option<String>, pub local: Option<String>, pub precheck: Option<String>, pub connector: Option<String> }

fn push_command(out: &mut Vec<String>, command: &str) {
    let clipped: String = clip_trimmed(command, 2000);
    let mut text = String::with_capacity(clipped.len() + 2);
    text.push_str("$ ");
    text.push_str(&clipped);
    out.push(text);
}

// One task's lines appended to `out`; the host walks the task list (the Pruv side has the same entry, GAPS LMAPVD-G1).
pub fn task_lines(out: &mut Vec<String>, task: &Task) {
    out.push(clip_value(&task.name, 300));
    if let Some(c) = &task.action { push_command(out, c); }
    if let Some(c) = &task.local { push_command(out, c); }
    if let Some(c) = &task.precheck { push_command(out, c); }
    if let Some(c) = &task.connector { push_command(out, c); }
}
