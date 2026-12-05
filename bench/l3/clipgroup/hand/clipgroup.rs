use std::collections::HashMap;

fn push_sorted(mut all: Vec<i64>, ms: &[i64], start: usize, index: usize) -> Vec<i64> {
    let mut at = all.len();
    all.push(index as i64);
    while at > start {
        let previous = all[at - 1];
        if ms[previous as usize] <= ms[index] {
            return all;
        }
        all[at] = previous;
        all[at - 1] = index as i64;
        at -= 1;
    }
    all
}

pub fn group_attachments(
    has_scene: &[i64], keys: &[String], ms: &[i64], duration: &[i64], pending: i64,
) -> Vec<i64> {
    let n = keys.len();
    assert!(n <= 20_000 && has_scene.len() == n && ms.len() == n && duration.len() == n);
    assert!(0 <= pending && pending <= n as i64);
    let mut by_key: HashMap<&str, i64> = HashMap::new();
    let mut group_of = Vec::with_capacity(n);
    let mut entries = Vec::with_capacity(n);
    let mut durations = Vec::new();
    let mut i = 0;
    while i < n {
        let mut group = -1;
        if has_scene[i] != 0 {
            let key = keys[i].as_str();
            match by_key.get(key) {
                Some(&existing) => group = existing,
                None => {
                    group = durations.len() as i64;
                    by_key.insert(key, group);
                    durations.push(duration[i]);
                    entries.push(-1 - group);
                }
            }
        } else if i < pending as usize {
            entries.push(i as i64);
        }
        group_of.push(group);
        i += 1;
    }

    let groups = durations.len();
    let mut sent_ends = Vec::with_capacity(groups);
    let mut off_ends = Vec::with_capacity(groups);
    let mut sent = Vec::new();
    let mut off = Vec::new();
    let mut all = Vec::new();
    let mut group = 0;
    while group < groups {
        let start = all.len();
        i = 0;
        while i < n {
            if group_of[i] == group as i64 {
                if i < pending as usize {
                    sent.push(i as i64);
                } else {
                    off.push(i as i64);
                }
                all = push_sorted(all, ms, start, i);
            }
            i += 1;
        }
        sent_ends.push(sent.len() as i64);
        off_ends.push(off.len() as i64);
        group += 1;
    }

    let mut out = Vec::with_capacity(2 + entries.len() + 3 * groups + 2 * all.len());
    out.push(entries.len() as i64);
    out.push(groups as i64);
    let start_entries = 2;
    let start_durations = start_entries + entries.len();
    let start_sent_ends = start_durations + durations.len();
    let start_off_ends = start_sent_ends + sent_ends.len();
    let start_sent = start_off_ends + off_ends.len();
    let start_off = start_sent + sent.len();
    let start_all = start_off + off.len();
    let end = start_all + all.len();
    i = 2;
    while i < end {
        if i < start_durations {
            out.push(entries[i - start_entries]);
        } else if i < start_sent_ends {
            out.push(durations[i - start_durations]);
        } else if i < start_off_ends {
            out.push(sent_ends[i - start_sent_ends]);
        } else if i < start_sent {
            out.push(off_ends[i - start_off_ends]);
        } else if i < start_off {
            out.push(sent[i - start_sent]);
        } else if i < start_all {
            out.push(off[i - start_off]);
        } else {
            out.push(all[i - start_all]);
        }
        i += 1;
    }
    out
}
