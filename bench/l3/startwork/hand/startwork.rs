#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Claude,
    Codex,
    Grok,
    Opencode,
    Qwen,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ScanState {
    Running,
    Paused,
    Idle,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Delay {
    FullPage,
    Running,
    Paused,
    Idle,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Thread,
    Project,
    Other,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Imported,
    Already,
    NeedsAction,
    Failed,
    Other,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Success { index: u32 },
    NeedsAction { index: u32 },
    Failed { index: u32 },
    NoReason,
}

pub struct Position {
    pub index: u32,
}
pub struct EngineValue {
    pub engine: Engine,
}
pub struct EngineCount {
    pub engine: Engine,
    pub count: u32,
    pub approx: bool,
}
pub struct EngineState {
    pub engine: Engine,
    pub probed: bool,
    pub installed: bool,
}
pub struct ScanRow {
    pub id: String,
    pub stamp: Option<i64>,
    pub other: bool,
    pub broad: bool,
    pub engines: Vec<EngineCount>,
    pub name: String,
    pub last_at: String,
    pub branch: String,
}
pub struct Confirmed {
    pub engines: Vec<EngineValue>,
    pub changed: bool,
}
pub struct Visible {
    pub positions: Vec<Position>,
    pub keep_picked: bool,
}
pub struct RunItem {
    pub kind: ItemKind,
    pub outcome: Outcome,
    pub has_session: bool,
    pub has_reason: bool,
}

pub fn order_rows(rows: &[ScanRow]) -> Vec<Position> {
    let mut order = Vec::<Position>::new();
    for (index, row) in rows.iter().enumerate() {
        order.push(Position { index: index as u32 });
        let mut slot = index;
        while slot > 0 && row.stamp > rows[order[slot - 1].index as usize].stamp {
            order.swap(slot - 1, slot);
            slot -= 1;
        }
    }
    order
}

fn contains(engines: &[EngineValue], engine: Engine) -> bool {
    engines.iter().any(|e| e.engine == engine)
}

pub fn visible_rows(
    rows: &[ScanRow],
    order: &[Position],
    confirmed: &[EngineValue],
    picked: &Option<String>,
) -> Visible {
    let mut out = Visible { positions: Vec::new(), keep_picked: false };
    for &Position { index } in order {
        if let Some(row) = rows.get(index as usize) {
            if !row.other && !row.broad && row.engines.iter().any(|e| contains(confirmed, e.engine)) {
                out.positions.push(Position { index });
                if picked.as_deref() == Some(row.id.as_str()) {
                    out.keep_picked = true;
                }
            }
        }
    }
    out
}

pub fn fill_confirmed(states: &[EngineState], old: Vec<EngineValue>) -> Confirmed {
    let mut next = Vec::new();
    for state in states {
        if state.probed && state.installed && !contains(&next, state.engine) {
            next.push(EngineValue { engine: state.engine });
        }
    }
    let changed = next.len() != old.len() || next.iter().any(|e| !contains(&old, e.engine));
    Confirmed { engines: if changed { next } else { old }, changed }
}

pub fn upsert_rows(mut rows: Vec<ScanRow>, incoming: Vec<ScanRow>) -> Vec<ScanRow> {
    for row in incoming {
        if let Some(old) = rows.iter_mut().find(|old| old.id == row.id) {
            *old = row;
        } else {
            rows.push(row);
        }
    }
    rows
}

pub fn scan_delay(more: bool, state: ScanState) -> Delay {
    if more { return Delay::FullPage; }
    match state {
        ScanState::Running => Delay::Running,
        ScanState::Paused => Delay::Paused,
        ScanState::Idle => Delay::Idle,
    }
}

fn engine_text(engine: Engine) -> &'static str {
    match engine {
        Engine::Claude => "claude", Engine::Codex => "codex", Engine::Grok => "grok",
        Engine::Opencode => "opencode", Engine::Qwen => "qwen",
    }
}

pub fn signature(
    rows: &[ScanRow],
    shown: u32,
    language: &str,
    picked: &str,
    run_key: &str,
) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    out.push_str(language);
    out.push('|');
    write!(out, "{}", rows.len()).unwrap();
    out.push('|');
    for (i, row) in rows.iter().take(shown as usize).enumerate() {
        if row.id.len() > 1_000_000 || row.name.len() > 1_000_000 ||
            row.last_at.len() > 1_000_000 || row.branch.len() > 1_000_000 ||
            row.engines.len() > 1_000 {
            return String::new();
        }
        if i > 0 { out.push(','); }
        out.push_str(&row.id);
        out.push(':');
        out.push_str(&row.name);
        out.push(':');
        out.push_str(&row.last_at);
        out.push(':');
        for (j, entry) in row.engines.iter().enumerate() {
            if j > 0 { out.push('+'); }
            out.push_str(engine_text(entry.engine));
            write!(out, "{}", entry.count).unwrap();
            if entry.approx { out.push('~'); }
        }
        out.push(':');
        out.push_str(&row.branch);
    }
    out.push('|');
    write!(out, "{shown}").unwrap();
    out.push('|');
    out.push_str(picked);
    out.push('|');
    out.push_str(run_key);
    out
}

pub fn judge(items: &[RunItem]) -> Verdict {
    let mut thread = None;
    let mut project = None;
    for (index, item) in items.iter().enumerate() {
        let index = index as u32;
        if item.kind == ItemKind::Thread && item.has_session &&
            (item.outcome == Outcome::Imported || item.outcome == Outcome::Already) {
            return Verdict::Success { index };
        }
        if item.has_reason {
            let reason = match item.outcome {
                Outcome::NeedsAction => Some(Verdict::NeedsAction { index }),
                Outcome::Failed => Some(Verdict::Failed { index }),
                _ => None,
            };
            if item.kind == ItemKind::Thread && thread.is_none() { thread = reason; }
            if item.kind == ItemKind::Project && project.is_none() { project = reason; }
        }
    }
    thread.or(project).unwrap_or(Verdict::NoReason)
}
