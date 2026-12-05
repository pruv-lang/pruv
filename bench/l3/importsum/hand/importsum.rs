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

pub struct SummaryRows {
    has_summary: Vec<bool>,
    discarded: Vec<bool>,
    status: Vec<i64>,
    has_text: Vec<bool>,
    conf_engine: Vec<i64>,
    conf_has_account: Vec<bool>,
    conf_account: Vec<String>,
    ends: Vec<i64>,
}

pub fn summary_rows_new(
    has_summary: &[bool],
    discarded: &[bool],
    status: &[i64],
    has_text: &[bool],
    conf_engine: &[i64],
    conf_has_account: &[bool],
    conf_account: Vec<String>,
    ends: &[i64],
) -> SummaryRows {
    let len = has_summary.len();
    assert!(discarded.len() == len && status.len() == len && ends.len() == len);
    assert_eq!(has_text.len(), len);
    assert!(conf_engine.len() == conf_has_account.len() && conf_engine.len() == conf_account.len());
    assert!(ends.iter().all(|&end| end >= 0 && end as u64 <= conf_engine.len() as u64));
    assert!(ends.windows(2).all(|pair| pair[0] <= pair[1]));
    SummaryRows {
        has_summary: has_summary.to_vec(),
        discarded: discarded.to_vec(),
        status: status.to_vec(),
        has_text: has_text.to_vec(),
        conf_engine: conf_engine.to_vec(),
        conf_has_account: conf_has_account.to_vec(),
        conf_account,
        ends: ends.to_vec(),
    }
}

pub fn state_for(
    rows: &SummaryRows, has_external: bool, any_imported: bool, external_engine: i64, source: &str,
    to_engine: i64, has_account: bool, account: &str, thread_slots: &[String],
) -> Vec<i64> {
    assert!((0..10).contains(&to_engine));
    assert!(account.len() as u64 <= 1099511627000);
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
    let record = summary_record(&rows.has_summary, &rows.discarded);
    if record < 0 {
        return state_pair(1, -1);
    }
    if rows.status[record as usize] == 0 {
        return state_pair(2, record);
    }
    if rows.status[record as usize] != 1 {
        return state_pair(1, record);
    }
    if has_confirmation(to_engine, has_account, account, record, &rows.conf_engine, &rows.conf_has_account, &rows.conf_account, &rows.ends) {
        return state_pair(4, record);
    }
    state_pair(3, record)
}

pub fn confirmed_record(rows: &SummaryRows, engine: i64, has_account: bool, account: &str) -> i64 {
    let mut i = rows.has_summary.len();
    while i > 0 {
        i -= 1;
        if rows.has_summary[i] && !rows.discarded[i] && rows.status[i] == 1 && rows.has_text[i] {
            if has_confirmation(engine, has_account, account, i as i64, &rows.conf_engine, &rows.conf_has_account, &rows.conf_account, &rows.ends) {
                return i as i64;
            }
        }
    }
    -1
}
