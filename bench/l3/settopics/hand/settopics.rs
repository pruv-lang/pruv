pub fn count() -> i64 { 6 }
pub fn review(topic: i64) -> bool { topic == 0 }
pub fn session_only(topic: i64) -> bool { topic == 5 }

pub fn topic_of_turn(turn_ids: &[String], topics: &[i64], turn_id: &str) -> i64 {
    let mut index = 0;
    while index < turn_ids.len() {
        if turn_ids[index] == turn_id {
            let mut end = index + 1;
            while end > 0 {
                let topic = topics[end - 1];
                if topic >= 0 { return topic; }
                end -= 1;
            }
            return -1;
        }
        index += 1;
    }
    -1
}

pub struct TopicRows {
    topics: Vec<i64>,
    completed: Vec<bool>,
    prop_topics: Vec<i64>,
    item_states: Vec<i64>,
    item_ends: Vec<i64>,
}

pub fn topic_rows_new(
    topics: &[i64],
    completed: &[bool],
    prop_topics: &[i64],
    item_states: &[i64],
    item_ends: &[i64],
) -> TopicRows {
    assert_eq!(topics.len(), completed.len());
    assert_eq!(prop_topics.len(), item_ends.len());
    assert!(item_ends.iter().enumerate().all(|(k, &end)| {
        end >= 0 && end as u64 <= item_states.len() as u64 && (k == 0 || item_ends[k - 1] <= end)
    }));
    TopicRows {
        topics: topics.to_vec(),
        completed: completed.to_vec(),
        prop_topics: prop_topics.to_vec(),
        item_states: item_states.to_vec(),
        item_ends: item_ends.to_vec(),
    }
}

pub fn topic_done(rows: &TopicRows, topic: i64) -> bool {
    assert!(topic >= 0);
    let mut found = false;
    let mut applied = false;
    let mut start = 0;
    let mut p = 0;
    while p < rows.prop_topics.len() {
        let end = rows.item_ends[p] as usize;
        if rows.prop_topics[p] == topic {
            found = true;
            let mut item = start;
            while item < end {
                let state = rows.item_states[item];
                if state == 0 { return false; }
                if state == 1 { applied = true; }
                item += 1;
            }
        }
        start = end;
        p += 1;
    }
    if found { return applied; }
    if review(topic) {
        let mut i = 0;
        while i < rows.topics.len() {
            if rows.topics[i] == topic && rows.completed[i] { return true; }
            i += 1;
        }
    }
    false
}

fn show_end(turn_ids: &[String], turn_topics: &[i64], last_status: i64, busy: bool,
            has_assistant: bool, has_stored: bool, stored_turn_id: &str, stored_show: bool,
            prop_turn_ids: &[String], item_states: &[i64], item_ends: &[i64]) -> bool {
    if !has_assistant || turn_ids.is_empty() || busy || last_status != 0 { return false; }
    let last_id = turn_ids[turn_ids.len() - 1].as_str();
    if has_stored && stored_turn_id == last_id { return stored_show; }
    let mut found = false;
    let mut start = 0;
    let mut p = 0;
    while p < prop_turn_ids.len() {
        let end = item_ends[p] as usize;
        if prop_turn_ids[p] == last_id {
            found = true;
            let mut item = start;
            while item < end {
                if item_states[item] == 0 { return false; }
                item += 1;
            }
        }
        start = end;
        p += 1;
    }
    if found { return true; }
    review(topic_of_turn(turn_ids, turn_topics, last_id))
}

fn listed(topics: &[i64], topic: i64) -> bool {
    let mut i = 0;
    while i < topics.len() {
        if topics[i] == topic { return true; }
        i += 1;
    }
    false
}

fn flag(value: bool) -> i64 {
    if value { return 1; }
    0
}

pub fn view(turn_ids: &[String], turn_topics: &[i64], last_status: i64, busy: bool,
            has_assistant: bool, from_session: bool, done_topics: &[i64], has_stored: bool,
            stored_turn_id: &str, stored_show: bool, prop_turn_ids: &[String],
            item_states: &[i64], item_ends: &[i64]) -> Vec<i64> {
    let mut current = -1;
    if !turn_ids.is_empty() && last_status == 1 {
        current = topic_of_turn(turn_ids, turn_topics, &turn_ids[turn_ids.len() - 1]);
    }
    let show = show_end(turn_ids, turn_topics, last_status, busy, has_assistant,
                        has_stored, stored_turn_id, stored_show, prop_turn_ids, item_states, item_ends);
    let mut out = Vec::with_capacity(20);
    out.push(flag(show));
    out.push(current);
    let mut code = 0usize;
    while code < count() as usize {
        let topic = code as i64;
        if !session_only(topic) || (has_assistant && from_session) {
            out.push(topic);
            out.push(flag(has_assistant && listed(done_topics, topic)));
            out.push(flag(current == topic));
        }
        code += 1;
    }
    out
}
