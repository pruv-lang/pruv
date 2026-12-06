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
pub struct ViewerInfo {
    pub active: bool,
    pub count: i64,
    pub temp: bool,
    pub named: bool,
    pub jump: bool,
    pub editor_save: bool,
    pub save: i64,
    pub file: i64,
    pub target: i64,
    pub attach_busy: bool,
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
    pub kind: i64,
    pub label: i64,
    pub active: bool,
    pub dirty: bool,
    pub temp: bool,
}

#[derive(Clone, Copy)]
pub struct EditorFacts {
    pub active: bool,
    pub has_doc: bool,
    pub has_doc_view: bool,
    pub project: bool,
    pub opens_as_text: bool,
    pub guess_markdown: bool,
    pub guess_html: bool,
    pub has_tab_mode: bool,
    pub tool: bool,
    pub source: bool,
    pub has_path: bool,
    pub temp: bool,
    pub dirty: bool,
    pub locked: bool,
    pub has_editor: bool,
    pub editor_is_tab: bool,
    pub doc_mode: i64,
    pub view_mode: i64,
    pub guess_mode: i64,
    pub tab_mode: i64,
}

#[derive(Clone, Copy)]
pub struct EditorRow {
    pub kind: i64,
    pub label: i64,
    pub project: bool,
    pub abs: i64,
    pub mode: i64,
    pub modes_from: i64,
    pub temp: bool,
    pub dirty: bool,
    pub active: bool,
    pub locked: bool,
    pub editor: bool,
}

pub fn save_code(show: bool, busy: bool) -> i64 {
    if !show { return 0; }
    if busy { return 2; }
    return 1;
}

pub fn file_code(project: bool, outside_path: bool) -> i64 {
    if project { return 1; }
    if outside_path { return 2; }
    return 0;
}

pub fn target_code(file: i64, tab_target: bool) -> i64 {
    if file != 0 && tab_target { return 1; }
    if file == 1 { return 2; }
    return 0;
}

fn viewer_info_of(present: bool, active: bool, count: i64, tab: TabFacts, view: ViewFacts) -> Option<ViewerInfo> {
    if !present { return None; }
    if tab.tool || tab.source {
        return Some(ViewerInfo {
            active, count, temp: tab.temp, named: false, jump: false,
            editor_save: false, save: 0, file: 0, target: 0, attach_busy: false,
        });
    }
    let file = file_code(tab.project, tab.outside_more && tab.path_nonempty);
    return Some(ViewerInfo {
        active, count, temp: tab.temp, named: true, jump: tab.can_jump,
        editor_save: active && view.has_editor && view.editor_is_tab && view.editor_writable && view.editor_dirty,
        save: save_code(active && view.preview_target && !tab.project, view.save_blocked),
        file, target: target_code(file, tab.tab_target),
        attach_busy: tab.project && (view.backend_unavailable || view.restarting),
    });
}

pub fn viewer_tab_info(panel_is_file: bool, index: i64, active_index: i64, count: i64, tab: TabFacts, view: ViewFacts) -> Option<ViewerInfo> {
    let present = 0 <= index && index < count;
    return viewer_info_of(panel_is_file && present, index == active_index, count, tab, view);
}

pub fn shown_viewer_info(panel_is_file: bool, active_index: i64, count: i64, tab: TabFacts, view: ViewFacts) -> Option<ViewerInfo> {
    return viewer_tab_info(panel_is_file, active_index, active_index, count, tab, view);
}

pub fn info_line(is_front: bool, has_editor_line: bool, editor_line: i64, has_project_line: bool, project_line: i64) -> Option<i64> {
    if is_front && has_editor_line { return Some(editor_line); }
    if has_project_line { return Some(project_line); }
    return None;
}

pub fn kind_of_tab(tool: bool, source: bool, project: bool) -> i64 {
    if tool { return 1; }
    if source { return 2; }
    if project { return 0; }
    return 3;
}

pub fn label_choice(tool: bool, project: bool, has_path: bool) -> i64 {
    if tool { return 0; }
    if project { return 1; }
    if has_path { return 2; }
    return 3;
}

pub fn viewer_tab_rows(tabs: &[RowFacts], active_index: i64) -> Vec<TabRow> {
    let mut rows = Vec::with_capacity(tabs.len());
    let mut index: usize = 0;
    while index < tabs.len() {
        let tab = tabs[index];
        rows.push(TabRow {
            kind: kind_of_tab(tab.tool, tab.source, tab.project),
            label: label_choice(tab.tool, tab.project, tab.has_path),
            active: index as i64 == active_index,
            dirty: tab.dirty,
            temp: tab.temp,
        });
        index += 1;
    }
    return rows;
}

pub fn abs_code(project: bool, has_path: bool) -> i64 {
    if !project { return 0; }
    if has_path { return 1; }
    return 2;
}

pub fn modes_source(f: EditorFacts) -> i64 {
    if f.active && f.has_doc { return 1; }
    if !f.active && f.has_doc_view { return 2; }
    if !f.active && !f.has_doc_view && f.project && f.opens_as_text { return 3; }
    return 0;
}

pub fn editor_mode(f: EditorFacts, modes_from: i64) -> i64 {
    if modes_from == 1 { return f.doc_mode; }
    if modes_from == 2 { return f.view_mode; }
    if modes_from == 3 {
        if (f.guess_markdown || f.guess_html) && f.has_tab_mode { return f.tab_mode; }
        return f.guess_mode;
    }
    return 1;
}

pub fn editor_row_of(f: EditorFacts) -> EditorRow {
    let modes_from = modes_source(f);
    return EditorRow {
        kind: kind_of_tab(f.tool, f.source, f.project),
        label: label_choice(f.tool, f.project, f.has_path),
        project: f.project,
        abs: abs_code(f.project, f.has_path),
        mode: editor_mode(f, modes_from),
        modes_from,
        temp: f.temp,
        dirty: f.dirty,
        active: f.active,
        locked: f.locked,
        editor: f.active && f.has_editor && f.editor_is_tab,
    };
}
