// LMAP-VV hand Rust: Lair src/remote/phone-push.ts at ef6c8adb0: PROGRESS_STATE (57-60), progressOf (188-198), cleanLanguage (252-254).
// clip_chars and its helpers are copied unchanged from bench/l3/pushtext/hand/pushtext.rs (TS `clip` line 74).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Running, Done, Failed, Stopped }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang { Ko, En }
pub struct Activity { pub title: String, pub status: String }
// has_list + activity in place of `activity: Option<Vec<Activity>>` (GAPFIX11-D1 / LG-11 on the Pruv side; same shape here).
// activity_dropped is the host's `activityDropped ?? 0` (LMAPVV-G1 on the Pruv side; same shape here).
pub struct ProgressTurn { pub id: String, pub status: String, pub created_at: String, pub completed_at: Option<String>, pub has_list: bool,
    pub activity: Vec<Activity>, pub activity_dropped: i64 }
#[derive(PartialEq, Eq, Debug)]
pub struct Progress { pub turn_id: String, pub state: State, pub started_at: String, pub updated_at: String, pub steps: Option<i64>, pub step: Option<String> }

fn space(text: &str, i: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let x: u8 = b[i];
    if (9 <= x && x <= 13) || x == 32 { return 1; }
    if i + 1 >= b.len() { return 0; }
    let y: u8 = b[i + 1];
    if x == 194 && y == 160 { return 2; }
    if i + 2 >= b.len() { return 0; }
    let z: u8 = b[i + 2];
    if x == 225 && y == 154 && z == 128 { return 3; }
    if x == 226 && y == 128 && ((128 <= z && z <= 138) || z == 168 || z == 169 || z == 175) { return 3; }
    if x == 226 && y == 129 && z == 159 { return 3; }
    if x == 227 && y == 128 && z == 128 { return 3; }
    if x == 239 && y == 187 && z == 191 { return 3; }
    return 0;
}

fn skip_space(text: &str, start: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let mut i: usize = start;
    while i < b.len() {
        let width: usize = space(text, i);
        if width == 0 { break; }
        i = i + width;
    }
    return i;
}

fn cut_end(text: &str, limit: usize, utf16: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let mut i: usize = 0;
    let mut left: usize = limit;
    while i < b.len() {
        let x: u8 = b[i];
        let mut units: usize = 1;
        if utf16 && x >= 240 { units = 2; }
        if left < units { return i; }
        left = left - units;
        let mut width: usize = 1;
        if x >= 240 { width = 4; }
        else if x >= 224 { width = 3; }
        else if x >= 192 { width = 2; }
        i = i + width;
    }
    return i;
}

pub fn clip_chars(text: &str) -> String {
    let b: &[u8] = text.as_bytes();
    let start: usize = skip_space(text, 0);
    let mut end: usize = start;
    let mut i: usize = start;
    while i < b.len() {
        let width: usize = space(text, i);
        if width != 0 {
            i = i + width;
        } else {
            i = i + 1;
            end = i;
        }
    }
    let trimmed: &str = &text[start..end];
    let cut: usize = cut_end(trimmed, 80, false);
    return trimmed[0..cut].to_owned();
}


fn state_of(status: &str) -> Option<State> {
    match status {
        "running" | "waiting-approval" | "stopping" => Some(State::Running),
        "completed" => Some(State::Done),
        "failed" | "unknown" => Some(State::Failed),
        "interrupted" => Some(State::Stopped),
        _ => None,
    }
}

pub fn progress_of(turn: &ProgressTurn, now: &str) -> Option<Progress> {
    let state: State = state_of(&turn.status)?;
    let n: usize = turn.activity.len();
    let mut current: Option<usize> = n.checked_sub(1);
    let mut at: usize = n;
    while at > 0 {
        at -= 1;
        if turn.activity[at].status == "running" {
            current = Some(at);
            break;
        }
    }
    let updated_at: String = match (&turn.completed_at, state) {
        (Some(c), s) if s != State::Running => c.clone(),
        _ => now.to_owned(),
    };
    let steps: Option<i64> = if turn.has_list { Some(n as i64 + turn.activity_dropped) } else { None };
    let mut step: Option<String> = None;
    if let Some(i) = current {
        let title: &str = &turn.activity[i].title;
        // the Pruv side guards the clip_chars length bound (LMAPVV-G2); mirrored so both do the same compare
        if !title.is_empty() && title.len() <= 1099511627775 {
            step = Some(clip_chars(title));
        }
    }
    Some(Progress { turn_id: turn.id.clone(), state, started_at: turn.created_at.clone(), updated_at, steps, step })
}

pub fn clean_language(raw: &str) -> Option<Lang> {
    match raw {
        "ko" => Some(Lang::Ko),
        "en" => Some(Lang::En),
        _ => None,
    }
}
