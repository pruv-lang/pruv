use std::collections::HashMap;

fn choice(code: i64, index: i64) -> Vec<i64> {
    let mut out = Vec::with_capacity(2);
    out.push(code);
    out.push(index);
    out
}

pub fn pick(has_same: bool, same_alive: bool, has_last: bool, last_alive: bool,
            run_alive: &[i64], done: bool, chat_none: bool) -> Vec<i64> {
    if done || chat_none { return choice(0, -1); }
    if has_same && same_alive { return choice(1, -1); }
    if has_last && last_alive { return choice(2, -1); }
    let mut i = 0i64;
    while i < run_alive.len() as i64 {
        if run_alive[i as usize] == 1 { return choice(3, i); }
        i += 1;
    }
    choice(0, -1)
}

pub fn mark_kind(has_same: bool, picked_equals_same: bool) -> i64 {
    if has_same && picked_equals_same { return 0; }
    1
}

fn own(id: &str) -> String {
    id.to_owned()
}

fn empty(id: &str) -> bool {
    id.is_empty()
}

struct Groups {
    group_of: Vec<i64>,
    members: Vec<i64>,
}

fn group(ids: &Vec<String>, flags: &[bool], skip_flag: bool) -> Groups {
    let n = ids.len() as i64;
    let mut by_id = HashMap::<String, i64>::new();
    let mut group_of = Vec::with_capacity(n as usize);
    let mut counts = vec![0i64; n as usize];
    let mut groups = 0i64;
    let mut total = 0i64;
    let mut i = 0i64;
    while i < n {
        let mut g = -1;
        if flags[i as usize] != skip_flag && !empty(&ids[i as usize]) {
            match by_id.get(ids[i as usize].as_str()) {
                Some(&existing) => { g = existing; }
                None => {
                    g = groups;
                    by_id.insert(own(&ids[i as usize]), g);
                    groups += 1;
                }
            }
            counts[g as usize] += 1;
            total += 1;
        }
        group_of.push(g);
        i += 1;
    }

    let mut offsets = vec![0i64; groups as usize];
    let mut start = 0i64;
    let mut bucket = 0i64;
    while bucket < groups {
        offsets[bucket as usize] = start;
        start += counts[bucket as usize];
        bucket += 1;
    }

    let mut members = vec![0; total as usize];
    i = 0;
    while i < n {
        let g = group_of[i as usize];
        if g >= 0 {
            let position = offsets[g as usize];
            members[position as usize] = i;
            offsets[g as usize] = position + 1;
        }
        i += 1;
    }
    Groups { group_of, members }
}

pub fn group_marks(session_ids: &Vec<String>, has: &[bool]) -> Vec<i64> {
    let n = session_ids.len() as i64;
    if n != has.len() as i64 { return Vec::new(); }
    let Groups { group_of: mut out, members } = group(session_ids, has, false);
    let mut i = 0i64;
    while i < members.len() as i64 {
        out.push(members[i as usize]);
        i += 1;
    }
    out
}

fn seen_in_group(seen: &HashMap<String, i64>, id: &str, group: i64) -> bool {
    match seen.get(id) {
        Some(&last) => last == group,
        None => false,
    }
}

pub fn group_linked(same_ids: &Vec<String>, schedule_ids: &Vec<String>, skip: &[bool]) -> Vec<i64> {
    let n = same_ids.len() as i64;
    if n != schedule_ids.len() as i64 || n != skip.len() as i64 { return Vec::new(); }
    let Groups { group_of: mut out, members } = group(same_ids, skip, true);
    let mut seen = HashMap::<String, i64>::new();
    let mut i = 0i64;
    while i < members.len() as i64 {
        let member = members[i as usize];
        let group = out[member as usize];
        if !seen_in_group(&seen, &schedule_ids[member as usize], group) {
            seen.insert(own(&schedule_ids[member as usize]), group);
            out.push(member);
        }
        i += 1;
    }
    out
}
