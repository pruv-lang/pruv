fn copy_text(s: &str) -> String {
    s.to_string()
}

fn lower(b: u8) -> u8 {
    if b >= 65 && b <= 90 { b + 32 } else { b }
}

fn same_at(name: &str, at: usize, lit: &str) -> bool {
    let b = name.as_bytes();
    let w = lit.as_bytes();
    let mut k = 0;
    while k < w.len() {
        if lower(b[at + k]) != w[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn ends_with(name: &str, lit: &str) -> bool {
    name.len() >= lit.len() && same_at(name, name.len() - lit.len(), lit)
}

pub fn completion_blocked_name(path: &str) -> bool {
    let b = path.as_bytes();
    let mut from = b.len();
    while from > 0 && b[from - 1] != 47 && b[from - 1] != 92 {
        from -= 1;
    }
    let name = &path[from..];
    if name.is_empty() {
        return true;
    }
    if name.len() >= 4 && same_at(name, 0, ".env") {
        return true;
    }
    if (name.len() == 9 && same_at(name, 0, ".dev.vars")) || (name.len() == 11 && same_at(name, 0, "secrets.yml")) {
        return true;
    }
    ends_with(name, ".pem") || ends_with(name, ".key") || ends_with(name, ".cert") || ends_with(name, ".crt")
}

// JS trim byte table from acctname (LMAPRB-P2).
fn space_at(t: &[u8], k: usize, hi: usize) -> usize {
    let c = t[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 0xC2 && k + 1 < hi && t[k + 1] == 0xA0 {
        return 2;
    }
    if k + 2 < hi {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 0xE1 && d == 0x9A && e == 0x80)
            || (c == 0xE2 && d == 0x80 && ((e >= 0x80 && e <= 0x8A) || e == 0xA8 || e == 0xA9 || e == 0xAF))
            || (c == 0xE2 && d == 0x81 && e == 0x9F)
            || (c == 0xE3 && d == 0x80 && e == 0x80)
            || (c == 0xEF && d == 0xBB && e == 0xBF)
        {
            return 3;
        }
    }
    0
}

/// Byte length of a JS white space / line terminator char ending at `hi` within t[lo..hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if hi - lo >= 2 && t[hi - 2] == 0xC2 && c == 0xA0 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 0xE1 && d == 0x9A && c == 0x80)
            || (a == 0xE2 && d == 0x80 && ((c >= 0x80 && c <= 0x8A) || c == 0xA8 || c == 0xA9 || c == 0xAF))
            || (a == 0xE2 && d == 0x81 && c == 0x9F)
            || (a == 0xE3 && d == 0x80 && c == 0x80)
            || (a == 0xEF && d == 0xBB && c == 0xBF)
        {
            return 3;
        }
    }
    0
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine { Codex, Grok, Claude }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format { Suffix, Qwen, Codellama, Deepseek, Starcoder }
#[derive(Clone, Copy)]
pub enum MarkKind { Hidden, Blocked, NotReady, Failure, Fine }
pub struct Account {
    pub id: String, pub engine: Engine, pub local: bool,
    pub custom: bool, pub messages: bool, pub models: Vec<String>,
}
pub struct Mark {
    pub kind: MarkKind, pub problem: Option<String>, pub host: Option<String>, pub model: Option<String>,
}
pub struct FormOut {
    pub provider: String, pub base_url: String, pub model: String, pub format: Format,
}
pub struct DirtyIn {
    pub edited: bool, pub has: bool, pub s_account: bool, pub s_id: String, pub s_address: Option<String>,
    pub s_model: String, pub s_format: Format, pub f_provider: String, pub f_address: String,
    pub f_model: String, pub f_format: Format, pub address_id: String,
}
pub struct ModelsIn { pub listed: Vec<String>, pub current: Option<String> }
pub enum Cur { NeedModel, NeedAddress, Address(String), Account(String) }

fn trimmed(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut lo = 0;
    let mut hi = bytes.len();
    while lo < hi {
        let width = space_at(bytes, lo, hi);
        if width == 0 { break; }
        lo += width;
    }
    while lo < hi {
        let width = space_before(bytes, lo, hi);
        if width == 0 { break; }
        hi -= width;
    }
    &text[lo..hi]
}
pub fn address() -> String { "address".to_owned() }
pub fn completion_shown(local: bool, remote: bool, supports: bool, has_view: bool) -> bool {
    local || (remote && supports && has_view)
}
pub fn completion_open(local: bool, shown: bool, input_open: bool) -> bool {
    local || (shown && input_open)
}
pub fn completion_active(open: bool, ready: bool, enabled: bool, path: &str) -> bool {
    open && ready && enabled && !completion_blocked_name(path)
}
pub fn completion_mark(
    open: bool, enabled: bool, path: &str, ready: bool, failure: &Option<String>,
    problem: &Option<String>, host: &str, model: &str,
) -> Mark {
    let (kind, problem, host, model) = if !open || !enabled {
        (MarkKind::Hidden, None, None, None)
    } else if completion_blocked_name(path) {
        (MarkKind::Blocked, None, None, None)
    } else if !ready {
        (MarkKind::NotReady, problem.clone(), None, None)
    } else if let Some(text) = failure {
        (MarkKind::Failure, Some(text.clone()), None, None)
    } else {
        (MarkKind::Fine, None, Some(host.to_owned()), Some(model.to_owned()))
    };
    Mark { kind, problem, host, model }
}
fn eligible(account: &Account) -> bool {
    account.local || (account.custom && account.engine != Engine::Claude
        && !(account.engine == Engine::Grok && account.messages))
}
pub fn usable_accounts(accounts: &[Account]) -> Vec<String> {
    let mut out = Vec::with_capacity(accounts.len());
    for engine in [Engine::Codex, Engine::Grok, Engine::Claude] {
        for account in accounts {
            if account.engine == engine && eligible(account) {
                out.push(account.id.clone());
            }
        }
    }
    out
}
pub fn form_of_setting(is_account: bool, account_id: &str, base_url: &str, model: &str, format: Format) -> FormOut {
    let (provider, base_url) = if is_account {
        (account_id.to_owned(), String::new())
    } else {
        (address(), base_url.to_owned())
    };
    FormOut { provider, base_url, model: model.to_owned(), format }
}
fn differs(d: &DirtyIn, provider: &str, base_url: &str, model: &str, format: Format) -> bool {
    d.f_provider != provider || trimmed(&d.f_model) != trimmed(model) || d.f_format != format
        || (d.f_provider == d.address_id && trimmed(&d.f_address) != trimmed(base_url))
}
pub fn draft_dirty(d: &DirtyIn) -> bool {
    if !d.edited { return false; }
    if !d.has { return differs(d, &d.address_id, "", "", Format::Suffix); }
    if d.s_account { return differs(d, &d.s_id, "", &d.s_model, d.s_format); }
    differs(d, &d.address_id, d.s_address.as_deref().unwrap_or(""), &d.s_model, d.s_format)
}
pub fn current_setting(provider: &str, model: &str, address: &str, address_id: &str) -> Cur {
    if trimmed(model).is_empty() { return Cur::NeedModel; }
    if provider == address_id {
        let url = trimmed(address);
        if url.is_empty() { return Cur::NeedAddress; }
        return Cur::Address(url.to_owned());
    }
    Cur::Account(provider.to_owned())
}
fn contains(ids: &[String], value: &str) -> bool {
    ids.iter().any(|id| id == value)
}
pub fn provider_list(ids: &[String], provider: &str) -> Vec<String> {
    let missing = provider != "address" && !contains(ids, provider);
    let mut out = Vec::with_capacity(ids.len() + 1 + usize::from(missing));
    if missing { out.push(provider.to_owned()); }
    out.extend(ids.iter().cloned());
    out.push(address());
    out
}
pub fn model_list(m: &ModelsIn) -> Vec<String> {
    let extra = m.current.as_ref().filter(|s| !s.is_empty() && !contains(&m.listed, s));
    let mut out = Vec::with_capacity(m.listed.len() + usize::from(extra.is_some()));
    out.extend(extra.cloned());
    out.extend(m.listed.iter().cloned());
    out
}
pub fn disabled(has_snapshot: bool, backend_unavailable: bool, busy: bool, input_open: bool) -> bool {
    !has_snapshot || backend_unavailable || busy || !input_open
}
pub fn load_disabled(disabled: bool, base_url: &str) -> bool {
    disabled || trimmed(base_url).is_empty()
}
pub fn status_pick(status_text: &str, enabled: bool, ready: bool, problem: &Option<String>) -> Option<String> {
    if !status_text.is_empty() { return Some(status_text.to_owned()); }
    if enabled && !ready { return problem.as_ref().filter(|s| !s.is_empty()).cloned(); }
    None
}
pub fn discard_form(has_setting: bool, is_account: bool, account_id: &str, base_url: &str, model: &str, format: Format) -> FormOut {
    if has_setting { return form_of_setting(is_account, account_id, base_url, model, format); }
    form_of_setting(false, "", "", "", Format::Suffix)
}
