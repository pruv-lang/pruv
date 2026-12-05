pub fn engine_id(k: i64) -> String {
    let names: [&str; 10] = ["codex", "claude", "agy", "grok", "opencode", "kiro", "qwen", "gemini", "copilot", "cursor"];
    String::from(names[k as usize])
}

pub fn thread_slot(engine: i64, account: &Option<String>) -> String {
    let mut s = engine_id(engine);
    if let Some(a) = account {
        if !a.is_empty() {
            s.push(':');
            s.push_str(a);
        }
    }
    s
}

fn target_of<'a>(has_account: bool, account: &'a str) -> &'a str {
    if has_account {
        return account;
    }
    return "home";
}

pub fn imported_left(
    has_external: bool, any_imported: bool, external_engine: i64, source: &str,
    to_engine: i64, has_account: bool, account: &str,
) -> bool {
    if !has_external || !any_imported {
        return false;
    }
    if external_engine != to_engine {
        return true;
    }
    let target = target_of(has_account, account);
    let mut start = 0;
    let mut i = 0;
    while i < source.len() {
        if source.as_bytes()[i] == 58 {
            start = i + 1;
            break;
        }
        i += 1;
    }
    if source.len() - start != target.len() {
        return true;
    }
    let mut j = 0;
    while j < target.len() {
        if source.as_bytes()[start + j] != target.as_bytes()[j] {
            return true;
        }
        j += 1;
    }
    false
}

pub fn summary_record(has_summary: &[bool], discarded: &[bool]) -> i64 {
    let mut i = has_summary.len();
    while i > 0 {
        i -= 1;
        if has_summary[i] && !discarded[i] {
            return i as i64;
        }
    }
    -1
}

fn has_confirmation(
    engine: i64, has_account: bool, account: &str, record: i64,
    conf_engine: &[i64], conf_has_account: &[bool], conf_account: &[String], ends: &[i64],
) -> bool {
    let mut i = 0;
    if record > 0 {
        i = ends[(record - 1) as usize];
    }
    let end = ends[record as usize];
    while i < end {
        let k = i as usize;
        if conf_engine[k] == engine && conf_has_account[k] == has_account {
            if !has_account {
                return true;
            }
            let entry: &str = &conf_account[k];
            if entry == account {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn state_pair(state: i64, record: i64) -> Vec<i64> {
    let mut out = Vec::new();
    out.push(state);
    out.push(record);
    out
}

pub fn state_for(
    has_external: bool, any_imported: bool, external_engine: i64, source: &str,
    to_engine: i64, has_account: bool, account: &str, thread_slots: &[String],
    has_summary: &[bool], discarded: &[bool], status: &[i64],
    conf_engine: &[i64], conf_has_account: &[bool], conf_account: &[String], ends: &[i64],
) -> Vec<i64> {
    if !imported_left(has_external, any_imported, external_engine, source, to_engine, has_account, account) {
        return state_pair(0, -1);
    }
    let mut owned_account = None;
    if has_account {
        owned_account = Some(String::from(account));
    }
    let slot = thread_slot(to_engine, &owned_account);
    let mut i = 0;
    while i < thread_slots.len() {
        let e: &str = &thread_slots[i];
        if e == slot.as_str() {
            return state_pair(0, -1);
        }
        i += 1;
    }
    let record = summary_record(has_summary, discarded);
    if record < 0 {
        return state_pair(1, -1);
    }
    if status[record as usize] == 0 {
        return state_pair(2, record);
    }
    if status[record as usize] != 1 {
        return state_pair(1, record);
    }
    if has_confirmation(to_engine, has_account, account, record, conf_engine, conf_has_account, conf_account, ends) {
        return state_pair(4, record);
    }
    state_pair(3, record)
}

pub fn confirmed_record(
    engine: i64, has_account: bool, account: &str,
    has_summary: &[bool], discarded: &[bool], status: &[i64], has_text: &[bool],
    conf_engine: &[i64], conf_has_account: &[bool], conf_account: &[String], ends: &[i64],
) -> i64 {
    let mut i = has_summary.len();
    while i > 0 {
        i -= 1;
        if has_summary[i] && !discarded[i] && status[i] == 1 && has_text[i] {
            if has_confirmation(engine, has_account, account, i as i64, conf_engine, conf_has_account, conf_account, ends) {
                return i as i64;
            }
        }
    }
    -1
}
