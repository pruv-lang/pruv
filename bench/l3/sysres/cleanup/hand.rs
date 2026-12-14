use std::collections::HashSet;

#[derive(Copy, Clone)]
pub struct Pick {
    pub row: usize,
    pub root: usize,
}
pub struct Selection {
    pub items: Vec<Pick>,
    pub memory: f64,
}
fn busy(root: &EngineRoot, owners: &Vec<String>) -> bool {
    if let Some(owner) = &root.owner {
        return owners.contains(owner);
    }
    false
}
struct Group {
    indices: Vec<usize>,
}
pub fn select(
    rows: &Vec<ProcessRow>,
    ended: &Vec<EngineRoot>,
    live: &Vec<EngineRoot>,
    running: &Vec<String>,
    me: i64,
) -> Selection {
    let mut present = HashSet::new();
    let mut active = HashSet::new();
    let mut picked = HashSet::new();
    let mut items = Vec::new();
    let mut memory = 0.0;
    let mut groups: HashMap<i64, Group> = HashMap::new();
    for (i, row) in rows.iter().enumerate() {
        present.insert(row.pid);
        if let Some(group) = groups.get_mut(&row.pgid) {
            group.indices.push(i);
        } else {
            groups.insert(row.pgid, Group { indices: vec![i] });
        }
    }
    for root in live {
        active.insert(root.pid);
    }
    for (r, root) in ended.iter().enumerate() {
        let Some(end) = root.ended_at_ms else {
            continue;
        };
        if !root.group_leader || present.contains(&root.pid) {
            continue;
        }
        if busy(root, running) {
            continue;
        }
        let Some(group) = groups.get(&root.pid) else {
            continue;
        };
        let mut members = Vec::new();
        let mut witness = false;
        for &i in &group.indices {
            let row = &rows[i];
            if row.pid == me || active.contains(&row.pid) {
                continue;
            }
            let Some(start) = row.start else { continue };
            if start < root.started_at_ms as f64 - 2000.0 {
                continue;
            }
            members.push(i);
            if start <= end as f64 + 2000.0 {
                witness = true;
            }
        }
        if !witness {
            continue;
        }
        for i in members {
            let row = &rows[i];
            if picked.insert(row.pid) {
                items.push(Pick { row: i, root: r });
                memory += row.memory;
            }
        }
    }
    Selection { items, memory }
}
#[derive(Copy, Clone, PartialEq)]
pub enum Signal {
    Sent,
    Gone,
    Denied,
}
#[derive(Copy, Clone, PartialEq)]
pub enum State {
    Ended,
    Same,
    Unknown,
}
pub struct Probe {
    pub pid: i64,
    pub term: Signal,
    pub alive: Signal,
    pub after: String,
    pub last: Signal,
    pub final_start: String,
}
pub struct Cleanup {
    pub stopped: usize,
    pub skipped: usize,
    pub term: Vec<i64>,
    pub kill: Vec<i64>,
    pub grace: Option<i64>,
    pub kill_wait: Option<i64>,
}

fn state(status: Signal, current: &str, original: &str) -> State {
    if status == Signal::Gone {
        return State::Ended;
    }
    if status == Signal::Denied {
        return State::Unknown;
    }
    let now = normalize_start(current);
    if now == original {
        return State::Same;
    }
    if now.is_empty() {
        return State::Unknown;
    }
    State::Ended
}
fn starts(output: &str, wanted: &HashSet<i64>) -> HashMap<i64, String> {
    let mut result = HashMap::new();
    for line in output.lines() {
        let mut at = 0;
        let id = field(line, &mut at, false);
        if !digits(id, false) {
            continue;
        }
        let Ok(pid) = id.parse() else { continue };
        if !wanted.contains(&pid) {
            continue;
        }
        let text = normalize_start(&line[at..]);
        if !text.is_empty() {
            result.insert(pid, text);
        }
    }
    result
}
pub fn cleanup(
    windows: bool,
    table_ok: bool,
    rows: &Vec<ProcessRow>,
    ended: &Vec<EngineRoot>,
    selected: &Selection,
    free: &Vec<i64>,
    snapshot: &Option<String>,
    probes: &Vec<Probe>,
    at_term: &Vec<String>,
    at_kill: &Vec<String>,
) -> Option<Cleanup> {
    let mut stopped = 0;
    let mut skipped = 0;
    let mut term = Vec::new();
    let mut kill = Vec::new();
    let mut grace = None;
    let mut kill_wait = None;
    if windows {
        return Some(Cleanup {
            stopped,
            skipped,
            term,
            kill,
            grace,
            kill_wait,
        });
    }
    if !table_ok {
        return None;
    }
    let mut candidates = Vec::new();
    for item in selected.items.iter().take(200) {
        if free.contains(&ended[item.root].pid) {
            candidates.push(*item);
        } else {
            skipped += 1;
        }
    }
    if !candidates.is_empty() {
        let mut wanted = HashSet::new();
        for item in &candidates {
            wanted.insert(rows[item.row].pid);
        }
        let starts = starts(snapshot.as_ref()?, &wanted);
        for item in candidates {
            let row = &rows[item.row];
            let root = &ended[item.root];
            let Some(now) = starts.get(&row.pid) else {
                continue;
            };
            if now != &row.start_text {
                skipped += 1;
                continue;
            }
            if busy(root, at_term) {
                continue;
            }
            term.push(row.pid);
            for probe in probes {
                if probe.pid != row.pid {
                    continue;
                }
                if probe.term == Signal::Denied {
                    skipped += 1;
                }
                if probe.term != Signal::Sent {
                    break;
                }
                grace = Some(2000);
                let phase = state(probe.alive, &probe.after, &row.start_text);
                if phase == State::Ended {
                    stopped += 1;
                } else if phase == State::Same && !busy(root, at_kill) {
                    kill_wait = Some(300);
                    kill.push(row.pid);
                    if state(probe.last, &probe.final_start, &row.start_text) == State::Ended {
                        stopped += 1;
                    }
                }
                break;
            }
        }
    }
    Some(Cleanup {
        stopped,
        skipped,
        term,
        kill,
        grace,
        kill_wait,
    })
}
