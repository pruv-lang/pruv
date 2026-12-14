// This file is compiled with process/hand.rs. All tree edges are row indices.
use std::collections::HashSet;

struct Node {
    row: Option<usize>,
    children: Vec<usize>,
}
struct Index {
    nodes: HashMap<i64, Node>,
}
fn child_index(table: &Vec<ProcessRow>) -> Index {
    let mut index = Index {
        nodes: HashMap::new(),
    };
    for (i, row) in table.iter().enumerate() {
        if let Some(node) = index.nodes.get_mut(&row.pid) {
            node.row = Some(i);
        } else {
            index.nodes.insert(
                row.pid,
                Node {
                    row: Some(i),
                    children: Vec::new(),
                },
            );
        }
        if row.pid == row.ppid {
            continue;
        }
        if let Some(group) = index.nodes.get_mut(&row.ppid) {
            group.children.push(i);
        } else {
            let mut children = Vec::new();
            children.push(i);
            index.nodes.insert(
                row.ppid,
                Node {
                    row: None,
                    children,
                },
            );
        }
    }
    index
}
fn lookup(index: &Index, pid: i64) -> Option<usize> {
    index.nodes.get(&pid)?.row
}

fn subtree_of(table: &[ProcessRow], index: &Index, pid: i64) -> Vec<usize> {
    let mut found = Vec::new();
    let Some(root) = lookup(index, pid) else {
        return found;
    };
    let mut seen = HashSet::new();
    seen.insert(pid);
    found.push(root);
    let mut at = 0;
    while at < found.len() {
        let parent = &table[found[at]];
        if let Some(kids) = index.nodes.get(&parent.pid) {
            for &i in &kids.children {
                let child = &table[i];
                if seen.contains(&child.pid) {
                    continue;
                }
                if let (Some(c), Some(p)) = (child.start, parent.start) {
                    if c < p {
                        continue;
                    }
                }
                seen.insert(child.pid);
                found.push(i);
            }
        }
        at += 1;
    }
    found
}

pub fn tree_pids(table: &Vec<ProcessRow>, pid: i64) -> Vec<i64> {
    let index = child_index(table);
    let tree = subtree_of(table, &index, pid);
    let mut out = Vec::new();
    for i in tree {
        out.push(table[i].pid);
    }
    out
}

pub struct Worker {
    pub session_id: String,
    pub delegation_id: String,
    pub task: String,
    pub pid: i64,
    pub started_at: Option<String>,
}
pub struct SessionInfo {
    pub id: String,
    pub title: String,
    pub running: bool,
}
pub struct NvidiaApp {
    pub pid: i64,
    pub name: String,
    pub memory: Option<f64>,
}
pub struct Loaded {
    pub name: String,
    pub base_url: String,
    pub size: f64,
    pub size_vram: f64,
}
pub struct Client {
    pub key: String,
    pub vram: f64,
}
pub struct AmdRead {
    pub clients: Vec<Client>,
}
pub struct DetailInput {
    pub platform: String,
    pub app_pid: i64,
    pub app_parent: i64,
    pub parent_port: bool,
    pub pressure: Option<String>,
    pub gpu_vendors: Vec<String>,
    pub workers: Vec<Worker>,
    pub roots: Vec<EngineRoot>,
    pub sessions: Vec<SessionInfo>,
    pub apps: Vec<NvidiaApp>,
    pub models: Vec<Loaded>,
    pub reads: Vec<StatRead>,
    pub amd: Vec<AmdRead>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum RowKind {
    Delegation,
    Session,
    App,
    LocalModel,
    External,
}
pub struct ResourceRow {
    pub kind: RowKind,
    pub title: String,
    pub session_id: Option<String>,
    pub delegation_id: Option<String>,
    pub running: Option<bool>,
    pub provider: Option<String>,
    pub base_url: Option<String>,
    pub process_count: i64,
    pub cpu_percent: Option<f64>,
    pub memory: Option<f64>,
    pub gpu_percent: Option<f64>,
    pub gpu_memory: Option<f64>,
    pub model_size: Option<f64>,
}
pub struct Detail {
    pub rows: Vec<ResourceRow>,
    pub stat_queries: Vec<i64>,
    pub amd_queries: Vec<i64>,
    pub nvidia_requested: bool,
    pub amd_requested: bool,
    pub leftovers_requested: bool,
}
struct Group {
    kind: RowKind,
    source: usize,
    tree: Vec<usize>,
}
struct Owned {
    slot: usize,
    pids: Vec<i64>,
}
struct StatBatch {
    stats: HashMap<i64, ProcStat>,
    gone: HashSet<i64>,
    queries: Vec<i64>,
}

fn first_line(text: &str) -> String {
    for line in text.lines() {
        let value = line.trim();
        if value.is_empty() {
            continue;
        }
        let mut left = 120;
        for (i, c) in value.char_indices() {
            if left < c.len_utf16() {
                return value[..i].to_owned();
            }
            left -= c.len_utf16();
        }
        return value.to_owned();
    }
    String::new()
}

fn load_one(
    table: &mut Vec<ProcessRow>,
    idx: &Index,
    deps: &DetailInput,
    pid: i64,
    batch: &mut StatBatch,
    requested: &mut HashSet<i64>,
) {
    if !requested.insert(pid) || batch.stats.contains_key(&pid) || batch.gone.contains(&pid) {
        return;
    }
    let Some(slot) = lookup(idx, pid) else { return };
    batch.queries.push(pid);
    let Some(read) = deps.reads.get(slot) else {
        return;
    };
    if let Some(text) = &read.text {
        if let Some(stat) = parse_proc_stat(text) {
            table[slot].start_id = Some(stat.start.to_string());
            batch.stats.insert(pid, stat);
        }
    } else if read.error == "ENOENT" || read.error == "ESRCH" {
        batch.gone.insert(pid);
    }
}

fn load_roots(table: &mut Vec<ProcessRow>, idx: &Index, deps: &DetailInput, batch: &mut StatBatch) {
    let mut requested = HashSet::new();
    for w in &deps.workers {
        load_one(table, idx, deps, w.pid, batch, &mut requested);
    }
    for r in &deps.roots {
        load_one(table, idx, deps, r.pid, batch, &mut requested);
    }
}

fn claim(
    table: &[ProcessRow],
    idx: &Index,
    pid: i64,
    claimed: &mut HashSet<i64>,
    tree: &mut Vec<usize>,
) {
    let found = subtree_of(table, idx, pid);
    for i in found {
        if claimed.insert(table[i].pid) {
            tree.push(i);
        }
    }
}

fn owners_by_session(table: &[ProcessRow], idx: &Index, deps: &DetailInput) -> Vec<Owned> {
    let mut sessions = HashMap::new();
    for (i, s) in deps.sessions.iter().enumerate() {
        sessions.insert(s.id.as_str(), i as i64);
    }
    let mut owned: Vec<Owned> = Vec::new();
    let mut slots = HashMap::new();
    for root in &deps.roots {
        let Some(owner) = root.owner.as_deref() else {
            continue;
        };
        if owner.is_empty() {
            continue;
        }
        let Some(&slot) = sessions.get(owner) else {
            continue;
        };
        if let Some(id) = &root.start_id {
            if let Some(row) = lookup(idx, root.pid) {
                if id.len() > 2097152 {
                    continue;
                }
                if same_start(&deps.platform, &table[row], id) != Some(true) {
                    continue;
                }
            }
        }
        if let Some(&pos) = slots.get(&slot) {
            let entry: &mut Owned = &mut owned[pos as usize];
            entry.pids.push(root.pid);
        } else {
            slots.insert(slot, owned.len() as i64);
            let mut pids = Vec::new();
            pids.push(root.pid);
            owned.push(Owned {
                slot: slot as usize,
                pids,
            });
        }
    }
    owned
}

fn groups_of(
    table: &[ProcessRow],
    idx: &Index,
    deps: &DetailInput,
    claimed: &mut HashSet<i64>,
) -> Vec<Group> {
    let mut groups = Vec::new();
    for (i, w) in deps.workers.iter().enumerate() {
        let Some(slot) = lookup(idx, w.pid) else {
            continue;
        };
        if let Some(id) = &w.started_at {
            if !id.is_empty()
                && (id.len() > 2097152
                    || same_start(&deps.platform, &table[slot], id) != Some(true))
            {
                continue;
            }
        }
        if claimed.contains(&w.pid) {
            continue;
        }
        let mut tree = Vec::new();
        claim(table, idx, w.pid, claimed, &mut tree);
        groups.push(Group {
            kind: RowKind::Delegation,
            source: i,
            tree,
        });
    }
    let owned = owners_by_session(table, idx, deps);
    for owner in &owned {
        let mut tree = Vec::new();
        for &pid in &owner.pids {
            claim(table, idx, pid, claimed, &mut tree);
        }
        if !tree.is_empty() {
            groups.push(Group {
                kind: RowKind::Session,
                source: owner.slot,
                tree,
            });
        }
    }
    let mut app = Vec::new();
    if deps.parent_port && deps.app_parent > 1 {
        claim(table, idx, deps.app_parent, claimed, &mut app);
    }
    claim(table, idx, deps.app_pid, claimed, &mut app);
    if !app.is_empty() {
        groups.push(Group {
            kind: RowKind::App,
            source: 0,
            tree: app,
        });
    }
    groups
}

fn load_members(
    table: &mut Vec<ProcessRow>,
    idx: &Index,
    deps: &DetailInput,
    groups: &[Group],
    external: &[usize],
    batch: &mut StatBatch,
) {
    let mut requested = HashSet::new();
    for group in groups {
        for &slot in &group.tree {
            let pid = table[slot].pid;
            load_one(table, idx, deps, pid, batch, &mut requested);
        }
    }
    for &i in external {
        load_one(table, idx, deps, deps.apps[i].pid, batch, &mut requested);
    }
}

fn inspect_memory(pressure: &Option<String>) -> bool {
    matches!(pressure.as_deref(), Some("warn" | "critical"))
}

fn has_gpu(vendors: &[String], name: &str) -> bool {
    vendors.iter().any(|v| v == name)
}

fn amd_queries(groups: &[Group], table: &[ProcessRow], batch: &StatBatch) -> Vec<i64> {
    let mut pids = Vec::new();
    for group in groups {
        for &slot in &group.tree {
            let pid = table[slot].pid;
            if batch.stats.contains_key(&pid) {
                pids.push(pid);
                if pids.len() == 64 {
                    return pids;
                }
            }
        }
    }
    pids
}

fn by_size(a: &ResourceRow, b: &ResourceRow) -> std::cmp::Ordering {
    let left = a.memory.unwrap_or(-1.0);
    let right = b.memory.unwrap_or(-1.0);
    right
        .partial_cmp(&left)
        .unwrap_or(std::cmp::Ordering::Equal)
}

fn row_of(
    group: &Group,
    table: &[ProcessRow],
    deps: &DetailInput,
    batch: &StatBatch,
    gpu: &HashMap<i64, f64>,
    selected: &HashSet<i64>,
    inspect: bool,
) -> Option<ResourceRow> {
    let mut count = 0;
    let mut memory = 0.0;
    let mut cpu = 0.0;
    let mut complete = true;
    let mut video = 0.0;
    let mut known = false;
    let mut clients = HashSet::new();
    for &slot in &group.tree {
        let row = &table[slot];
        if batch.gone.contains(&row.pid) {
            continue;
        }
        count += 1;
        memory += row.memory;
        if let Some(value) = row.cpu {
            cpu += value;
        } else {
            complete = false;
        }
        if let Some(value) = gpu.get(&row.pid) {
            video += value;
            known = true;
        }
        if selected.contains(&row.pid) {
            if let Some(read) = deps.amd.get(slot) {
                for client in &read.clients {
                    if clients.insert(client.key.as_str()) {
                        video += client.vram;
                        known = true;
                    }
                }
            }
        }
    }
    if count == 0 {
        return None;
    }
    let mut title = String::new();
    let mut session_id = None;
    let mut delegation_id = None;
    let mut running = None;
    if group.kind == RowKind::Delegation {
        let w = deps.workers.get(group.source)?;
        title = first_line(&w.task);
        session_id = Some(w.session_id.clone());
        delegation_id = Some(w.delegation_id.clone());
        running = Some(true);
    } else if group.kind == RowKind::Session {
        let session = deps.sessions.get(group.source)?;
        title = session.title.clone();
        session_id = Some(session.id.clone());
        running = Some(session.running);
    }
    let cpu_percent = if complete {
        Some((cpu * 10.0).round() / 10.0)
    } else {
        None
    };
    let memory = if inspect || group.kind == RowKind::App {
        Some(memory)
    } else {
        None
    };
    let gpu_memory = if known { Some(video) } else { None };
    Some(ResourceRow {
        kind: group.kind,
        title,
        session_id,
        delegation_id,
        running,
        provider: None,
        base_url: None,
        process_count: count,
        cpu_percent,
        memory,
        gpu_percent: None,
        gpu_memory,
        model_size: None,
    })
}

fn model_row(model: &Loaded) -> ResourceRow {
    ResourceRow {
        kind: RowKind::LocalModel,
        title: model.name.clone(),
        session_id: None,
        delegation_id: None,
        running: None,
        provider: Some("ollama".to_owned()),
        base_url: Some(model.base_url.clone()),
        process_count: 0,
        cpu_percent: None,
        memory: Some((model.size - model.size_vram).max(0.0)),
        gpu_percent: None,
        gpu_memory: Some(model.size_vram),
        model_size: Some(model.size),
    }
}

fn external_row(
    app: &NvidiaApp,
    idx: &Index,
    table: &[ProcessRow],
    gpu: &HashMap<i64, f64>,
) -> ResourceRow {
    let mut cpu_percent = None;
    let mut memory = None;
    if let Some(slot) = lookup(idx, app.pid) {
        memory = Some(table[slot].memory);
        cpu_percent = table[slot].cpu;
    }
    ResourceRow {
        kind: RowKind::External,
        title: app.name.clone(),
        session_id: None,
        delegation_id: None,
        running: None,
        provider: None,
        base_url: None,
        process_count: 1,
        cpu_percent,
        memory,
        gpu_percent: None,
        gpu_memory: gpu.get(&app.pid).copied(),
        model_size: None,
    }
}

// Responses are projected at the detail seam. Disk reads and leftover totals
// are passed through by readDetail and tested independently.
pub fn read_detail(
    state: &mut CpuState,
    deps: &DetailInput,
    output: &Option<String>,
    now: f64,
) -> Detail {
    let mut rows = Vec::new();
    let mut table = Vec::new();
    let mut available = false;
    if let Some(value) = output {
        table = parse_table(value, deps.platform == "win32");
        available = true;
    }
    let index = child_index(&table);
    let mut claimed = HashSet::new();
    let mut batch = StatBatch {
        stats: HashMap::new(),
        gone: HashSet::new(),
        queries: Vec::new(),
    };
    let mut groups = Vec::new();
    let linux = deps.platform == "linux";
    let nvidia_requested = has_gpu(&deps.gpu_vendors, "nvidia");
    let amd_requested = linux && has_gpu(&deps.gpu_vendors, "amd");
    let inspect = inspect_memory(&deps.pressure);
    if available {
        if linux {
            load_roots(&mut table, &index, deps, &mut batch);
        }
        groups = groups_of(&table, &index, deps, &mut claimed);
    }
    let mut gpu = HashMap::new();
    let mut external = Vec::new();
    if nvidia_requested && available {
        let mut seen = HashSet::new();
        for (i, app) in deps.apps.iter().enumerate() {
            if let Some(memory) = app.memory {
                let before = gpu.get(&app.pid).copied().unwrap_or(0.0);
                gpu.insert(app.pid, before + memory);
            }
            if !claimed.contains(&app.pid) && seen.insert(app.pid) {
                external.push(i);
            }
        }
    }
    if linux && available {
        load_members(&mut table, &index, deps, &groups, &external, &mut batch);
        state.samples = apply_linux_cpu(&mut table, &batch.stats, &state.samples, now);
    }
    let mut pids = Vec::new();
    if amd_requested {
        pids = amd_queries(&groups, &table, &batch);
    }
    let mut selected = HashSet::new();
    for &pid in &pids {
        selected.insert(pid);
    }
    for group in &groups {
        if let Some(row) = row_of(group, &table, deps, &batch, &gpu, &selected, inspect) {
            rows.push(row);
        }
    }
    for model in &deps.models {
        rows.push(model_row(model));
    }
    for i in external {
        rows.push(external_row(&deps.apps[i], &index, &table, &gpu));
    }
    rows.sort_by(by_size);
    Detail {
        rows,
        stat_queries: batch.queries,
        amd_queries: pids,
        nvidia_requested,
        amd_requested,
        leftovers_requested: available && deps.platform != "win32",
    }
}

pub fn row_kind_text(kind: RowKind) -> &'static str {
    match kind {
        RowKind::Delegation => "delegation",
        RowKind::Session => "session",
        RowKind::App => "app",
        RowKind::LocalModel => "local-model",
        RowKind::External => "external",
    }
}
