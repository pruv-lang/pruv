// Hand Rust for the viewer tab / editor row decisions in Lair dc75b4738,
// src/renderer/panels/viewer.ts (ranges 462-519 and 533-546).
#[derive(Clone, Copy, PartialEq)]
pub enum TabKind { File, Tool, Source, Preview }
#[derive(Clone, Copy, PartialEq)]
pub enum Label { Tool, ProjectRel, Path, Name }
#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Preview, Code, Canvas }
#[derive(Clone, Copy, PartialEq)]
pub enum ModesFrom { Doc, View, Guess }
#[derive(Clone, Copy, PartialEq)]
pub enum AbsFrom { TabPath, Joined }
#[derive(Clone, Copy, PartialEq)]
pub enum FileSource { Files, Path }
#[derive(Clone, Copy, PartialEq)]
pub enum TargetFrom { Tab, Workspace }

#[derive(Clone, Copy)]
pub struct TabFacts {
    pub temp: bool,
    pub tool: bool,
    pub source: bool,
    pub project: bool,
    pub tab_target: bool,
    pub outside_more: bool,
    pub path_nonempty: bool,
    pub can_jump: bool,
}

#[derive(Clone, Copy)]
pub struct ViewFacts {
    pub preview_target: bool,
    pub has_editor: bool,
    pub editor_is_tab: bool,
    pub editor_writable: bool,
    pub editor_dirty: bool,
    pub save_blocked: bool,
    pub backend_unavailable: bool,
    pub restarting: bool,
}

#[derive(Clone, Copy)]
pub struct SaveInfo {
    pub busy: bool,
}

#[derive(Clone, Copy)]
pub struct FileInfo {
    pub source: FileSource,
    pub target: Option<TargetFrom>,
    pub attach_busy: bool,
}

#[derive(Clone, Copy)]
pub struct ViewerInfo {
    pub active: bool,
    pub count: usize,
    pub temp: bool,
    pub named: bool,
    pub jump: bool,
    pub editor_save: bool,
    pub save: Option<SaveInfo>,
    pub file: Option<FileInfo>,
}

#[derive(Clone, Copy)]
pub struct RowFacts {
    pub tool: bool,
    pub source: bool,
    pub project: bool,
    pub has_path: bool,
    pub dirty: bool,
    pub temp: bool,
}

#[derive(Clone, Copy)]
pub struct TabRow {
    pub kind: TabKind,
    pub label: Label,
    pub active: bool,
    pub dirty: bool,
    pub temp: bool,
}

#[derive(Clone, Copy)]
pub struct EditorFacts {
    pub active: bool,
    pub doc_mode: Option<Mode>,
    pub view_mode: Option<Mode>,
    pub project: bool,
    pub opens_as_text: bool,
    pub guess_markdown: bool,
    pub guess_html: bool,
    pub tab_mode: Option<Mode>,
    pub guess_mode: Mode,
    pub tool: bool,
    pub source: bool,
    pub has_path: bool,
    pub temp: bool,
    pub dirty: bool,
    pub locked: bool,
    pub has_editor: bool,
    pub editor_is_tab: bool,
}

#[derive(Clone, Copy)]
pub struct EditorRow {
    pub kind: TabKind,
    pub label: Label,
    pub project: bool,
    pub abs: Option<AbsFrom>,
    pub mode: Mode,
    pub modes_from: Option<ModesFrom>,
    pub temp: bool,
    pub dirty: bool,
    pub active: bool,
    pub locked: bool,
    pub editor: bool,
}

pub fn save_info(show: bool, busy: bool) -> Option<SaveInfo> {
    if !show { return None; }
    return Some(SaveInfo { busy });
}

pub fn file_info(tab: TabFacts, view: ViewFacts) -> Option<FileInfo> {
    if tab.project {
        let target = if tab.tab_target { TargetFrom::Tab } else { TargetFrom::Workspace };
        return Some(FileInfo { source: FileSource::Files, target: Some(target), attach_busy: view.backend_unavailable || view.restarting });
    }
    if tab.outside_more && tab.path_nonempty {
        let target = if tab.tab_target { Some(TargetFrom::Tab) } else { None };
        return Some(FileInfo { source: FileSource::Path, target, attach_busy: false });
    }
    return None;
}

fn viewer_info_of(active: bool, count: usize, tab: TabFacts, view: ViewFacts) -> ViewerInfo {
    if tab.tool || tab.source {
        return ViewerInfo { active, count, temp: tab.temp, named: false, jump: false, editor_save: false, save: None, file: None };
    }
    return ViewerInfo {
        active, count, temp: tab.temp, named: true, jump: tab.can_jump,
        editor_save: active && view.has_editor && view.editor_is_tab && view.editor_writable && view.editor_dirty,
        save: save_info(active && view.preview_target && !tab.project, view.save_blocked),
        file: file_info(tab, view),
    };
}

pub fn viewer_tab_info(panel_is_file: bool, index: usize, active: Option<usize>, count: usize, tab: TabFacts, view: ViewFacts) -> Option<ViewerInfo> {
    if !(panel_is_file && index < count) { return None; }
    let is_active = match active {
        Some(a) => a == index,
        None => false,
    };
    return Some(viewer_info_of(is_active, count, tab, view));
}

pub fn shown_viewer_info(panel_is_file: bool, active: Option<usize>, count: usize, tab: TabFacts, view: ViewFacts) -> Option<ViewerInfo> {
    match active {
        Some(a) => { return viewer_tab_info(panel_is_file, a, active, count, tab, view); }
        None => { return None; }
    }
}

pub fn info_line(is_front: bool, editor_line: Option<i64>, project_line: Option<i64>) -> Option<i64> {
    if is_front {
        match editor_line {
            Some(l) => { return Some(l); }
            None => {}
        }
    }
    return project_line;
}

pub fn kind_of_tab(tool: bool, source: bool, project: bool) -> TabKind {
    if tool { return TabKind::Tool; }
    if source { return TabKind::Source; }
    if project { return TabKind::File; }
    return TabKind::Preview;
}

pub fn label_choice(tool: bool, project: bool, has_path: bool) -> Label {
    if tool { return Label::Tool; }
    if project { return Label::ProjectRel; }
    if has_path { return Label::Path; }
    return Label::Name;
}

pub fn viewer_tab_rows(tabs: &[RowFacts], active: Option<usize>) -> Vec<TabRow> {
    let mut rows = Vec::with_capacity(tabs.len());
    let mut index: usize = 0;
    while index < tabs.len() {
        let tab = tabs[index];
        let is_active = match active {
            Some(a) => a == index,
            None => false,
        };
        rows.push(TabRow {
            kind: kind_of_tab(tab.tool, tab.source, tab.project),
            label: label_choice(tab.tool, tab.project, tab.has_path),
            active: is_active,
            dirty: tab.dirty,
            temp: tab.temp,
        });
        index += 1;
    }
    return rows;
}

pub fn abs_from(project: bool, has_path: bool) -> Option<AbsFrom> {
    if !project { return None; }
    if has_path { return Some(AbsFrom::TabPath); }
    return Some(AbsFrom::Joined);
}

pub fn modes_source(f: EditorFacts) -> Option<ModesFrom> {
    if f.active {
        match f.doc_mode {
            Some(_) => { return Some(ModesFrom::Doc); }
            None => { return None; }
        }
    }
    match f.view_mode {
        Some(_) => { return Some(ModesFrom::View); }
        None => {}
    }
    if f.project && f.opens_as_text { return Some(ModesFrom::Guess); }
    return None;
}

pub fn editor_mode(f: EditorFacts, from: Option<ModesFrom>) -> Mode {
    match from {
        Some(s) => {
            match s {
                ModesFrom::Doc => {
                    match f.doc_mode {
                        Some(m) => { return m; }
                        None => { return Mode::Code; }
                    }
                }
                ModesFrom::View => {
                    match f.view_mode {
                        Some(m) => { return m; }
                        None => { return Mode::Code; }
                    }
                }
                ModesFrom::Guess => {
                    if f.guess_markdown || f.guess_html {
                        match f.tab_mode {
                            Some(m) => { return m; }
                            None => {}
                        }
                    }
                    return f.guess_mode;
                }
            }
        }
        None => { return Mode::Code; }
    }
}

pub fn editor_row_of(f: EditorFacts) -> EditorRow {
    let from = modes_source(f);
    return EditorRow {
        kind: kind_of_tab(f.tool, f.source, f.project),
        label: label_choice(f.tool, f.project, f.has_path),
        project: f.project,
        abs: abs_from(f.project, f.has_path),
        mode: editor_mode(f, from),
        modes_from: from,
        temp: f.temp,
        dirty: f.dirty,
        active: f.active,
        locked: f.locked,
        editor: f.active && f.has_editor && f.editor_is_tab,
    };
}
