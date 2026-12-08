// LMAP-UI hand Rust: Lair src/backend/migrate/work-scan.ts (ScanBudget, insideRoot, inspectFolder order, toRow picks,
// WorkScan page / mainPage / add / publish) and src/backend/migrate/work-checkup.ts (addTo, mergeEntry, verdictOf,
// scopeDirs, listed, claudeRulesMode, extraAccounts, fileView / mcpOtherView display and order, opencodeMcp, factsOf)
// at Lair 18e452470. Bytes are walked as u8 / usize (LMAPHE-S1). Timers, Promises, fs, Maps keyed by folder,
// ISO time text, sha256 keys and JSON reads stay with the host.

// ---------------------------------------------------------------- work-scan.ts

/// WORK_SCAN_BUDGET.stats (work-scan.ts 31)
const BUDGET_STATS: i64 = 200_000;
/// READ_ROWS_MAX (41) and MAIN_ROWS_MAX (43)
const READ_ROWS: usize = 200;
const MAIN_ROWS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget { pub left: i64, pub time_up: bool, pub gate: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spend { pub budget: Budget, pub wait: bool, pub pause: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opened { pub budget: Budget, pub woke: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Other { Temporary, Missing, Automated, Unknown }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Claude, Codex, Grok, Opencode, Qwen }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot { pub engine: Engine, pub count: i64, pub approx: bool }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line { pub engines: Vec<Slot>, pub lair: i64, pub human: i64, pub last_ms: Option<i64> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Add { pub engine: Engine, pub count: i64, pub approx: bool, pub lair: i64, pub human: i64, pub last_ms: Option<i64> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageOut { pub at: usize, pub next: usize, pub more: bool, pub consumed: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Publish { pub remember: bool, pub append: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainKey { pub id: u64, pub last_ms: Option<u64>, pub inspected: bool, pub other: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ranked { pub at: usize, pub id: u64, pub last_ms: Option<u64> }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainOrder { pub order: Vec<usize>, pub folded: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window { pub at: usize, pub next: usize, pub more: bool }

/// spend (89-100): take count off; within budget and time -> go on; else wait at the gate, pausing once per gate
pub fn spend(b: Budget, count: i64) -> Spend {
    let left = b.left - count;
    if left >= 0 && !b.time_up {
        return Spend { budget: Budget { left, time_up: b.time_up, gate: b.gate }, wait: false, pause: false };
    }
    Spend { budget: Budget { left, time_up: b.time_up, gate: true }, wait: true, pause: !b.gate }
}

/// renew (103-108): fresh count, arm() clears timeUp, the gate opens (waiters wake if one was set)
pub fn renew(b: Budget) -> Opened {
    Opened { budget: Budget { left: BUDGET_STATS, time_up: false, gate: false }, woke: b.gate }
}

/// release (111-114): disarm keeps timeUp, the gate opens
pub fn release(b: Budget) -> Opened {
    Opened { budget: Budget { left: b.left, time_up: b.time_up, gate: false }, woke: b.gate }
}

/// insideRoot (148-152) on resolved absolute posix paths: relative(root, path) is '', or not '..' / '../..'
pub fn inside_root(root: &str, path: &str) -> bool {
    let (r, p) = (root.as_bytes(), path.as_bytes());
    if r == p || r == b"/" {
        return true;
    }
    p.len() > r.len() && p[r.len()] == b'/' && &p[..r.len()] == r
}

/// roots.some(root => insideRoot(root, path)) (157)
pub fn in_temp(roots: &[String], path: &str) -> bool {
    let mut i: usize = 0;
    while i < roots.len() {
        if inside_root(&roots[i], path) {
            return true;
        }
        i += 1;
    }
    false
}

/// inspectFolder order (154-161): not absolute > temporary > missing; None = read the git info
pub fn inspect_order(absolute: bool, in_temp: bool, present: bool) -> Option<Other> {
    if !absolute {
        return Some(Other::Unknown);
    }
    if in_temp {
        return Some(Other::Temporary);
    }
    if !present {
        return Some(Other::Missing);
    }
    None
}

/// toRow other (164): the inspected other, else automated when no Lair and no human turn
pub fn row_other(other: Option<Other>, lair: u64, human: u64) -> Option<Other> {
    match other {
        Some(o) => Some(o),
        None => {
            if lair == 0 && human == 0 { Some(Other::Automated) } else { None }
        }
    }
}

/// toRow name (166): posix basename(folder) || folder
pub fn row_name(folder: &str) -> &str {
    let t = folder.as_bytes();
    let mut end: usize = 0;
    let mut i = t.len();
    while i > 0 && t[i - 1] == b'/' {
        i -= 1;
    }
    if i > 0 {
        end = i;
    }
    while i > 0 && t[i - 1] != b'/' {
        i -= 1;
    }
    if end == 0 {
        return folder;
    }
    &folder[i..end]
}

/// add (316-335) merge part: engine slot in Map order, counts, approx, lastMs max
pub fn add(line: &mut Line, entry: &Add) {
    let mut k: usize = 0;
    while k < line.engines.len() && line.engines[k].engine != entry.engine {
        k += 1;
    }
    if k < line.engines.len() {
        let slot = &mut line.engines[k];
        slot.count += entry.count;
        slot.approx = slot.approx || entry.approx;
    } else {
        line.engines.push(Slot { engine: entry.engine, count: entry.count, approx: entry.approx });
    }
    line.lair += entry.lair;
    line.human += entry.human;
    if let Some(ms) = entry.last_ms {
        let later = match line.last_ms {
            Some(old) => ms > old,
            None => true,
        };
        if later {
            line.last_ms = Some(ms);
        }
    }
}

/// publish (341-348): remember main rows; append to the log unless an unread slot already holds the line
pub fn publish(other: Option<Other>, broad: bool, log_at: Option<usize>, consumed: usize) -> Publish {
    let remember = other.is_none() && !broad;
    let append = match log_at {
        Some(at) => at < consumed,
        None => true,
    };
    Publish { remember, append }
}

/// page (269-279): clamp offset, at most READ_ROWS log slots, consumed only grows
pub fn page(log_len: usize, offset: i64, consumed: usize) -> PageOut {
    let at = if offset <= 0 { 0 } else if offset as u64 >= log_len as u64 { log_len } else { offset as usize };
    let end = if log_len - at > READ_ROWS { at + READ_ROWS } else { log_len };
    PageOut { at, next: end, more: end < log_len, consumed: if end > consumed { end } else { consumed } }
}

/// mainPage order (289-297): ISO lastAt desc (missing last; ISO text order = ms order in 0..=9999 years), id asc
fn by_recent(a: &Ranked, b: &Ranked) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.last_ms, b.last_ms) {
        (Some(x), Some(y)) if x != y => return y.cmp(&x),
        (Some(_), None) => return Ordering::Less,
        (None, Some(_)) => return Ordering::Greater,
        _ => {}
    }
    a.id.cmp(&b.id)
}

pub fn main_order(rows: &[MainKey]) -> MainOrder {
    let mut kept: Vec<Ranked> = Vec::with_capacity(rows.len());
    let mut folded: usize = 0;
    let mut i: usize = 0;
    while i < rows.len() {
        let row = &rows[i];
        if row.inspected {
            if row.other {
                folded += 1;
            } else {
                kept.push(Ranked { at: i, id: row.id, last_ms: row.last_ms });
            }
        }
        i += 1;
    }
    kept.sort_by(by_recent);
    let mut order: Vec<usize> = Vec::with_capacity(kept.len());
    let mut k: usize = 0;
    while k < kept.len() {
        order.push(kept[k].at);
        k += 1;
    }
    MainOrder { order, folded }
}

/// mainPage window (298-299)
pub fn main_window(total: usize, offset: i64) -> Window {
    let at = if offset <= 0 { 0 } else if offset as u64 >= total as u64 { total } else { offset as usize };
    let end = if total - at > MAIN_ROWS { at + MAIN_ROWS } else { total };
    Window { at, next: end, more: end < total }
}

// ---------------------------------------------------------------- work-checkup.ts

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prob { Broken, TooLarge }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub dir: String, pub folder: Option<String>, pub id: Option<String>, pub rels: Vec<String>, pub path: String,
    pub link: bool, pub size: Option<u64>, pub problem: Option<Prob>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found { pub link: bool, pub size: Option<u64>, pub problem: Option<Prob>, pub id: Option<String> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FState { Reads, Default, Shadowed, Unknown, Unread }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineState { pub engine: Engine, pub state: FState }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict { Used, Only, Shadowed, Unknown, Unread }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk { Root, Git, Folder }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settings { Missing, Failed, Read }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Files { Unset, ManagedOnly, Standard, Changed }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plugin { pub files: Files, pub disabled: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Plain, Changed, AllUnknown }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display { pub text: String, pub above: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    ClaudeUser, ClaudeProject, CodexUser, CursorUser, CursorProject, WindsurfUser, DevinUser, DevinProject,
    GeminiUser, GeminiProject, CopilotUser, CopilotProject, VscodeUser, VscodeProject, ClineUser, RooUser,
    RooProject, ClaudeDesktop, OpencodeUser, OpencodeProject, QwenUser, QwenProject, KiroUser, KiroProject,
    AgyUser, AgyProject,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McpFile { pub kind: Kind, pub problem: bool, pub count: usize }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpEntry { pub file: usize, pub name: String, pub live: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McpVerdict { Unknown, NoServers, Used }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McpLine { pub verdict: McpVerdict, pub servers: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Above { Agents, Claude }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub agents: bool, pub overrides: bool, pub claude: bool, pub claude_nested: bool, pub claude_local: bool,
    pub qwen: bool, pub opencode_above: Option<Above>, pub claude_above: bool, pub codex_above: u64,
    pub agents_at: Option<usize>,
}

fn has_text(list: &[String], item: &str) -> bool {
    let mut i: usize = 0;
    while i < list.len() {
        if list[i] == item {
            return true;
        }
        i += 1;
    }
    false
}

/// addTo (163-167) for one dir's list: items not yet in it, first seen first
pub fn add_to(list: &mut Vec<String>, items: &[String]) {
    let mut i: usize = 0;
    while i < items.len() {
        if !has_text(list, &items[i]) {
            list.push(items[i].clone());
        }
        i += 1;
    }
}

fn same_opt(a: &Option<String>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y,
        (None, None) => true,
        _ => false,
    }
}

/// mergeEntry (170-177): same dir + dev:ino id + folder -> add the name once; else a new project entry
pub fn merge_entry(entries: &mut Vec<Entry>, dir: &str, folder: Option<&str>, rel: &str, path: &str, found: &Found) {
    if let Some(id) = &found.id {
        let mut k: usize = 0;
        while k < entries.len() {
            let e = &entries[k];
            if e.dir == dir && e.id.as_deref() == Some(id.as_str()) && same_opt(&e.folder, folder) {
                break;
            }
            k += 1;
        }
        if k < entries.len() {
            let same = &mut entries[k];
            if !has_text(&same.rels, rel) {
                same.rels.push(rel.to_string());
            }
            return;
        }
    }
    // `...(base.folder ? ..)` / `...(found.id ? ..)`: an empty folder name or id is left out
    let kept = match folder {
        Some(f) if !f.is_empty() => Some(f.to_string()),
        _ => None,
    };
    let id = match &found.id {
        Some(t) if !t.is_empty() => Some(t.clone()),
        _ => None,
    };
    entries.push(Entry {
        dir: dir.to_string(), folder: kept, id, rels: vec![rel.to_string()], path: path.to_string(),
        link: found.link, size: found.size, problem: found.problem,
    });
}

/// verdictOf (179-185)
pub fn verdict_of(states: &[EngineState]) -> Verdict {
    let mut ok: usize = 0;
    let mut shadowed = false;
    let mut unknown = false;
    let mut i: usize = 0;
    while i < states.len() {
        match states[i].state {
            FState::Reads | FState::Default => ok += 1,
            FState::Shadowed => shadowed = true,
            FState::Unknown => unknown = true,
            FState::Unread => {}
        }
        i += 1;
    }
    if ok > 0 {
        return if ok == states.len() { Verdict::Used } else { Verdict::Only };
    }
    if shadowed {
        return Verdict::Shadowed;
    }
    if unknown {
        return Verdict::Unknown;
    }
    Verdict::Unread
}

/// scopeDirs (221-225): how many chain folders the table reads (a prefix of chain)
pub fn scope_dirs(walk: Walk, chain_len: usize, git_index: Option<usize>) -> usize {
    let want = match walk {
        Walk::Root => return chain_len,
        Walk::Git => match git_index { Some(g) => g + 1, None => 1 },
        Walk::Folder => 1,
    };
    if want < chain_len { want } else { chain_len }
}

/// listed (314-318): project entries whose dev:ino is not one of the user entries (user entries follow on the host)
pub fn listed(project: &[Entry], user: &[Entry]) -> Vec<usize> {
    let mut kept: Vec<usize> = Vec::with_capacity(project.len());
    let mut i: usize = 0;
    while i < project.len() {
        let mut mine = false;
        if let Some(id) = &project[i].id {
            let mut j: usize = 0;
            while j < user.len() {
                if user[j].id.as_deref() == Some(id.as_str()) {
                    mine = true;
                    break;
                }
                j += 1;
            }
        }
        if !mine {
            kept.push(i);
        }
        i += 1;
    }
    kept
}

/// claudeRulesMode (333-351) over the two AGENTS_MD_PLUGINS facts the host read from settings.json
pub fn claude_rules_mode(settings: Settings, plugins: &[Plugin]) -> Mode {
    match settings {
        Settings::Missing => return Mode::Plain,
        Settings::Failed => return Mode::AllUnknown,
        Settings::Read => {}
    }
    let mut changed = false;
    let mut i: usize = 0;
    while i < plugins.len() {
        match plugins[i].files {
            Files::ManagedOnly => return Mode::AllUnknown,
            Files::Changed => changed = true,
            Files::Unset | Files::Standard => {}
        }
        if plugins[i].disabled {
            changed = true;
        }
        i += 1;
    }
    if changed { Mode::Changed } else { Mode::Plain }
}

/// extraAccounts (483-488): line engines that have an account source; a failed source list gives none
pub fn extra_accounts(line: &[Engine], with_account: &[Engine], failed: bool) -> Vec<usize> {
    let mut kept: Vec<usize> = Vec::new();
    if failed {
        return kept;
    }
    let mut i: usize = 0;
    while i < line.len() {
        let mut j: usize = 0;
        while j < with_account.len() && with_account[j] != line[i] {
            j += 1;
        }
        if j < with_account.len() {
            kept.push(i);
        }
        i += 1;
    }
    kept
}

/// Node posix relative(from, to) for resolved absolute paths (path.posix.relative, Node 26), written after `lead`
/// (the `~/` of a home display) so the display is built once
fn relative(from: &str, to: &str, lead: &str) -> String {
    let (f, t) = (from.as_bytes(), to.as_bytes());
    let mut out = String::with_capacity(lead.len() + 2 * f.len() + t.len());
    out.push_str(lead);
    if f == t {
        return out;
    }
    let from_len = f.len() - 1;
    let to_len = t.len() - 1;
    let length = if from_len < to_len { from_len } else { to_len };
    let mut last_sep: isize = -1;
    let mut i: usize = 0;
    while i < length && f[1 + i] == t[1 + i] {
        if f[1 + i] == b'/' {
            last_sep = i as isize;
        }
        i += 1;
    }
    if i == length {
        if to_len > length {
            if t[1 + i] == b'/' {
                out.push_str(&to[2 + i..]);
                return out;
            }
            if i == 0 {
                out.push_str(&to[1..]);
                return out;
            }
        } else if from_len > length {
            if f[1 + i] == b'/' {
                last_sep = i as isize;
            } else if i == 0 {
                last_sep = 0;
            }
        }
    }
    let rest = (1 + last_sep) as usize;
    let mut k = 1 + rest;
    while k <= f.len() {
        if k == f.len() || f[k] == b'/' {
            out.push_str(if out.len() == lead.len() { ".." } else { "/.." });
        }
        k += 1;
    }
    out.push_str(&to[rest..]);
    out
}

/// `rel === '..' || rel.startsWith('../')` on the text after `at`
fn climbs(t: &str, at: usize) -> bool {
    let b = t.as_bytes();
    b.len() >= at + 2 && b[at] == b'.' && b[at + 1] == b'.' && (b.len() == at + 2 || b[at + 2] == b'/')
}

/// fileView / mcpOtherView display (492-499, 524-526): `~/` + relative(home) when inside home, else the path;
/// project scope: relative(folder) and whether it climbs above the folder
pub fn display_of(user: bool, home: &str, folder: &str, path: &str) -> Display {
    if user {
        let part = relative(home, path, "~/");
        if part.len() > 2 && !climbs(&part, 2) {
            return Display { text: part, above: false };
        }
        return Display { text: path.to_string(), above: false };
    }
    let text = relative(folder, path, "");
    let above = climbs(&text, 0);
    Display { text, above }
}

fn user_scope(kind: Kind) -> bool {
    match kind {
        Kind::ClaudeProject | Kind::CursorProject | Kind::DevinProject | Kind::GeminiProject | Kind::CopilotProject
        | Kind::VscodeProject | Kind::RooProject | Kind::OpencodeProject | Kind::QwenProject | Kind::KiroProject
        | Kind::AgyProject => false,
        _ => true,
    }
}

fn opencode_kind(kind: Kind) -> bool {
    kind == Kind::OpencodeUser || kind == Kind::OpencodeProject
}

/// opencodeMcp (468-481): unknown on a problem file; else names merged last-wins, live servers counted
pub fn opencode_mcp(files: &[McpFile], entries: &[McpEntry]) -> McpLine {
    let mut i: usize = 0;
    while i < files.len() {
        if opencode_kind(files[i].kind) && files[i].problem {
            return McpLine { verdict: McpVerdict::Unknown, servers: 0 };
        }
        i += 1;
    }
    let mut servers: usize = 0;
    let mut j: usize = 0;
    while j < entries.len() {
        let e = &entries[j];
        if opencode_kind(files[e.file].kind) && e.live {
            let mut k = j + 1;
            while k < entries.len() && !(opencode_kind(files[entries[k].file].kind) && entries[k].name == e.name) {
                k += 1;
            }
            if k == entries.len() {
                servers += 1;
            }
        }
        j += 1;
    }
    McpLine { verdict: if servers == 0 { McpVerdict::NoServers } else { McpVerdict::Used }, servers }
}

/// mcpOtherView lines (519-542): skip the Claude project file and empty clean files; project scope first, then user
pub fn mcp_other_order(files: &[McpFile]) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::with_capacity(files.len());
    let mut pass: usize = 0;
    while pass < 2 {
        let mut i: usize = 0;
        while i < files.len() {
            let f = &files[i];
            if f.kind != Kind::ClaudeProject && (f.count > 0 || f.problem) && user_scope(f.kind) == (pass == 1) {
                order.push(i);
            }
            i += 1;
        }
        pass += 1;
    }
    order
}

fn named_in(e: &Entry, name: &str) -> bool {
    has_text(&e.rels, name)
}

/// factsOf (589-620) pure picks: folder files, AGENTS.md entry, Codex first-file sizes above, OpenCode / Claude above
pub fn facts_of(entries: &[Entry], folder: &str, codex: bool, codex_dirs: &[String], opencode: bool, opencode_dirs: &[String]) -> Facts {
    let (mut agents, mut overrides, mut claude, mut claude_nested, mut claude_local, mut qwen) = (false, false, false, false, false, false);
    let mut agents_at: Option<usize> = None;
    let mut claude_above = false;
    let mut i: usize = 0;
    while i < entries.len() {
        let e = &entries[i];
        if e.folder.is_none() {
            if e.dir == folder {
                agents = agents || named_in(e, "AGENTS.md");
                overrides = overrides || named_in(e, "AGENTS.override.md");
                claude = claude || named_in(e, "CLAUDE.md");
                claude_nested = claude_nested || named_in(e, ".claude/CLAUDE.md");
                claude_local = claude_local || named_in(e, "CLAUDE.local.md");
                qwen = qwen || named_in(e, "QWEN.md");
                if agents_at.is_none() && named_in(e, "AGENTS.md") {
                    agents_at = Some(i);
                }
            } else if named_in(e, "CLAUDE.md") || named_in(e, ".claude/CLAUDE.md") || named_in(e, "CLAUDE.local.md") {
                claude_above = true;
            }
        }
        i += 1;
    }
    // ENGINE_RULE_FILES.codex.files order: AGENTS.override.md, AGENTS.md; first hit per folder above
    let mut codex_above: u64 = 0;
    if codex {
        let mut d: usize = 0;
        while d < codex_dirs.len() {
            let dir = &codex_dirs[d];
            if dir != folder {
                let mut hit = codex_hit(entries, dir, "AGENTS.override.md");
                if hit.is_none() {
                    hit = codex_hit(entries, dir, "AGENTS.md");
                }
                if let Some(k) = hit {
                    // sizes are file sizes (Number in Lair); the sum saturates instead of wrapping
                    let size = match entries[k].size { Some(s) => s, None => 0 };
                    codex_above = if size <= u64::MAX - codex_above { codex_above + size } else { u64::MAX };
                }
            }
            d += 1;
        }
    }
    let mut opencode_above: Option<Above> = None;
    if opencode {
        if above_of(entries, folder, opencode_dirs, "AGENTS.md") {
            opencode_above = Some(Above::Agents);
        } else if above_of(entries, folder, opencode_dirs, "CLAUDE.md") {
            opencode_above = Some(Above::Claude);
        }
    }
    Facts { agents, overrides, claude, claude_nested, claude_local, qwen, opencode_above, claude_above, codex_above, agents_at }
}

fn codex_hit(entries: &[Entry], dir: &str, name: &str) -> Option<usize> {
    let mut k: usize = 0;
    while k < entries.len() {
        let e = &entries[k];
        if e.dir == dir && e.folder.is_none() && e.problem != Some(Prob::Broken) && e.size != Some(0) && named_in(e, name) {
            return Some(k);
        }
        k += 1;
    }
    None
}

fn above_of(entries: &[Entry], folder: &str, dirs: &[String], name: &str) -> bool {
    let mut k: usize = 0;
    while k < entries.len() {
        let e = &entries[k];
        if e.dir != folder && e.folder.is_none() && has_text(dirs, &e.dir) && named_in(e, name) {
            return true;
        }
        k += 1;
    }
    false
}
