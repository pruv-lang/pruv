use std::collections::{HashMap, HashSet};

pub fn is_tool_kind(code: i64) -> bool {
    3 <= code && code <= 8
}

pub fn candidates(auto: &[bool], accepted: &[bool]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < auto.len() {
        if auto[i] && accepted[i] {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}

pub fn shown(has_item: bool, in_tools: bool, last_index: i64, index: i64) -> bool {
    has_item && in_tools && last_index == index
}

fn approval_row_tools<'a>(act_ids: &'a [String], tool_kind: &[bool]) -> HashSet<&'a str> {
    let mut tools = HashSet::new();
    let mut i = 0;
    while i < act_ids.len() {
        if tool_kind[i] {
            tools.insert(act_ids[i].as_str());
        }
        i += 1;
    }
    tools
}

fn approval_row_index(item_ids: &[String]) -> HashMap<&str, i64> {
    let mut last = HashMap::new();
    let mut i = 0;
    while i < item_ids.len() {
        if !item_ids[i].is_empty() {
            last.insert(item_ids[i].as_str(), i as i64);
        }
        i += 1;
    }
    last
}

fn approval_shown_in_row(
    tools: &HashSet<&str>, last: &HashMap<&str, i64>, item: &str, index: i64,
) -> bool {
    if item.is_empty() || !tools.contains(item) {
        return false;
    }
    match last.get(item) {
        Some(&last_index) => shown(true, true, last_index, index),
        None => false,
    }
}

pub fn unlisted(
    act_ids: &[String], tool_kind: &[bool], item_ids: &[String], auto: &[bool], accepted: &[bool],
) -> Vec<i64> {
    let pending = candidates(auto, accepted);
    if pending.is_empty() {
        return pending;
    }
    let tools = approval_row_tools(act_ids, tool_kind);
    let last = approval_row_index(item_ids);
    let mut out = Vec::new();
    let mut i = 0;
    while i < pending.len() {
        let index = pending[i];
        if !approval_shown_in_row(&tools, &last, &item_ids[index as usize], index) {
            out.push(index);
        }
        i += 1;
    }
    out
}
