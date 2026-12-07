// LMAP-RS: Lair c324aeda src/renderer/model-picker-local.ts, the pure parts. Hand Rust shaped as the Pruv port (root.pruv).
// The host keeps URL parsing (loopback / port / product facts), i18n text, the scan IPC, HTML and the promise plumbing.

/// ENGINE_IDS order at c324aeda (src/shared/contracts.ts:463).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }

const ENGINES: [Engine; 10] = [Engine::Codex, Engine::Claude, Engine::Agy, Engine::Grok, Engine::Opencode,
    Engine::Kiro, Engine::Qwen, Engine::Gemini, Engine::Copilot, Engine::Cursor];

fn engine_at(k: usize) -> Engine { ENGINES[k] }

/// One account of the flattened snapshot: its engine, `provider.kind === 'local'` and a non-empty base url.
pub struct AccountFacts { pub engine: Engine, pub local: bool, pub has_base_url: bool }
/// A kept row: its engine and the index of the account in the host's list.
pub struct RowRef { pub engine: Engine, pub index: u32 }

/// localRows 28: engines in ENGINE_IDS order, accounts in list order.
pub fn local_rows(accounts: &Vec<AccountFacts>) -> Vec<RowRef> {
    assert!(accounts.len() <= 100_000);
    let mut out: Vec<RowRef> = Vec::new();
    let mut k: usize = 0;
    while k < 10 {
        let engine = engine_at(k);
        let mut i: usize = 0;
        while i < accounts.len() {
            let a = &accounts[i];
            if a.engine == engine && a.local && a.has_base_url { out.push(RowRef { engine, index: i as u32 }); }
            i += 1;
        }
        k += 1;
    }
    out
}

/// isLocalAccount 39.
pub fn is_local_account(has_id: bool, found: bool, local: bool, has_base_url: bool) -> bool {
    if !has_id { return false; }
    found && local && has_base_url
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowStatus { Checking, Failed, On, Off }
/// no scan state for the engine, url asked, url pending, url failed, url in err, url in on
pub struct ScanFacts { pub has_state: bool, pub asked: bool, pub pending: bool, pub failed: bool, pub err: bool, pub on: bool }

/// statusOf 112.
pub fn row_status(f: ScanFacts) -> RowStatus {
    if !f.has_state || !f.asked || f.pending { return RowStatus::Checking; }
    if f.failed || f.err { return RowStatus::Failed; }
    if f.on { return RowStatus::On; }
    RowStatus::Off
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Product { Ollama, LmStudio, LlamaCpp, Vllm, Jan, Sglang, KoboldCpp, TgWebui, Lemonade }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServerName { Known(Product), Unknown, Host }
/// parsed: `new URL` succeeded; loopback: thisComputer(url); product: productOf(baseUrl), None when unknown
pub struct HostFacts { pub parsed: bool, pub loopback: bool, pub product: Option<Product> }

/// serverName 120.
pub fn server_name(f: HostFacts) -> ServerName {
    if !f.parsed { return ServerName::Unknown; }
    if !f.loopback { return ServerName::Host; }
    match f.product {
        None => ServerName::Unknown,
        Some(p) => ServerName::Known(p),
    }
}

pub struct RowFacts { pub engine: Engine, pub account: String, pub status: RowStatus }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectedRow { NoRow, At(usize) }

fn text_eq(a: &str, b: &str) -> bool { a == b }

fn same_key(rows: &Vec<RowFacts>, i: usize, engine: Engine, account: &str) -> bool {
    rows[i].engine == engine && text_eq(&rows[i].account, account)
}

/// selectedRow 128: picked row, then the chat's own row, then the first On row, then the first row.
pub fn selected_row(rows: &Vec<RowFacts>, picked_engine: Engine, picked: &Option<String>, own_engine: Engine, own: &Option<String>) -> SelectedRow {
    assert!(rows.len() <= 100_000);
    match picked {
        None => {}
        Some(id) => {
            let mut i: usize = 0;
            while i < rows.len() {
                if same_key(rows, i, picked_engine, id) { return SelectedRow::At(i); }
                i += 1;
            }
        }
    }
    match own {
        None => {}
        Some(id) => {
            let mut i: usize = 0;
            while i < rows.len() {
                if same_key(rows, i, own_engine, id) { return SelectedRow::At(i); }
                i += 1;
            }
        }
    }
    let mut j: usize = 0;
    while j < rows.len() {
        if rows[j].status == RowStatus::On { return SelectedRow::At(j); }
        j += 1;
    }
    if rows.len() > 0 { return SelectedRow::At(0); }
    SelectedRow::NoRow
}

fn copy_of(s: &str) -> String { s.to_string() }

pub struct Item { pub label: String, pub id: String }

/// idResolver 140: the first item with that label wins; else the name when it is one of the ids; else none.
pub fn resolve_id(items: &Vec<Item>, name: &str) -> Option<String> {
    assert!(items.len() <= 100_000 && name.len() <= 1_073_741_824);
    let mut i: usize = 0;
    while i < items.len() {
        if text_eq(&items[i].label, name) { return Some(copy_of(&items[i].id)); }
        i += 1;
    }
    let mut j: usize = 0;
    while j < items.len() {
        if text_eq(&items[j].id, name) { return Some(copy_of(name)); }
        j += 1;
    }
    None
}

/// modelNames 148: On gives the server's list in server order, anything else is empty.
pub fn model_names(status: RowStatus, on: &Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if status != RowStatus::On { return out; }
    let mut i: usize = 0;
    while i < on.len() {
        out.push(copy_of(&on[i]));
        i += 1;
    }
    out
}
