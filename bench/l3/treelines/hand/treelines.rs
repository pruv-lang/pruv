#[derive(Clone, Copy)]
pub struct FieldFacts {
    pub recorded: bool,
    pub protected: bool,
    pub one_time_code: bool,
    pub inspected: bool,
}

pub fn protected_nodes(nodes: &[FieldFacts]) -> Vec<bool> {
    nodes.iter().map(|n| n.recorded || n.protected || n.one_time_code || n.inspected).collect()
}

// Each parent of node i is None or Some(p) with p < i.
pub struct Topology {
    pub parent: Option<usize>,
}

pub fn contains_field(nodes: &[Topology], protected: &[bool]) -> Vec<bool> {
    assert_eq!(nodes.len(), protected.len());
    let mut marked = vec![false; nodes.len()];
    for (node, &is_field) in nodes.iter().zip(protected) {
        if is_field {
            let mut parent = node.parent;
            while let Some(index) = parent {
                if std::mem::replace(&mut marked[index], true) {
                    break;
                }
                parent = nodes[index].parent;
            }
        }
    }
    marked
}

pub fn under_protected(nodes: &[Topology], protected: &[bool], from: usize) -> bool {
    assert_eq!(nodes.len(), protected.len());
    let mut parent = nodes[from].parent;
    while let Some(index) = parent {
        if protected[index] {
            return true;
        }
        parent = nodes[index].parent;
    }
    false
}

#[derive(PartialEq, Eq, Hash)]
pub struct FrameKey<'a> {
    pub frame_id: &'a str,
    pub frame_doc: u64,
    pub session: &'a str,
    pub target_generation: u64,
}

#[derive(PartialEq, Eq, Hash)]
pub struct NodeKey<'a> {
    pub frame: Option<FrameKey<'a>>,
    pub backend_dom_id: u64,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum LineChoice { Skip, Show, Frame, Editor, Drag, Focus }

pub struct LineFacts {
    pub matching_frame: bool,
    pub ignored: bool,
    pub editor: bool,
    pub drag: bool,
    pub focus: bool,
    pub aux_available: bool,
}

pub struct NameFacts {
    pub hidden: bool,
    pub contains_field: bool,
    pub equals_value: bool,
    pub from_value: bool,
    pub from_contents: bool,
}

pub fn hide_name(role: &str, f: NameFacts) -> bool {
    f.hidden && (f.equals_value || role == button() || f.from_value)
        || f.from_contents && (f.hidden || f.contains_field)
}

pub fn clip_name(text: &str, hidden: bool) -> &str {
    if hidden {
        return "";
    }
    if text.len() <= 120 {
        return text;
    }
    let mut end = 0;
    let mut units = 0;
    let bytes = text.as_bytes();
    while end < bytes.len() && units < 120 {
        let first = bytes[end];
        let width = if first < 128 { 1 } else if first < 224 { 2 } else if first < 240 { 3 } else { 4 };
        let units_here = if width == 4 { 2 } else { 1 };
        if units + units_here > 120 {
            break;
        }
        units += units_here;
        end += width;
    }
    &text[..end]
}

fn iframe(role: &str) -> bool {
    let bytes = role.as_bytes();
    bytes.len() >= 6 && matches!(bytes[0], b'i' | b'I') && matches!(bytes[1], b'f' | b'F')
        && matches!(bytes[2], b'r' | b'R') && matches!(bytes[3], b'a' | b'A')
        && matches!(bytes[4], b'm' | b'M') && matches!(bytes[5], b'e' | b'E')
}

fn includes(text: &str, name: &str) -> bool {
    let text = text.as_bytes();
    let name = name.as_bytes();
    if name.len() > text.len() {
        return false;
    }
    for start in 0..=text.len() - name.len() {
        let mut offset = 0;
        while offset < name.len() && text[start + offset] == name[offset] {
            offset += 1;
        }
        if offset == name.len() {
            return true;
        }
    }
    false
}

pub fn line_choice(role: &str, name: &str, parent_name: &str, f: LineFacts) -> LineChoice {
    if !f.matching_frame || f.ignored || role.is_empty() {
        return LineChoice::Skip;
    }
    if iframe(role) {
        return LineChoice::Frame;
    }
    if role == static_text() && (name.is_empty() || includes(parent_name, name)) {
        return LineChoice::Skip;
    }
    if !skipped(role) {
        LineChoice::Show
    } else if f.editor {
        LineChoice::Editor
    } else if f.drag {
        LineChoice::Drag
    } else if f.focus && f.aux_available {
        LineChoice::Focus
    } else {
        LineChoice::Skip
    }
}

const fn role_date() -> &'static str { "Date" }
const fn date_time() -> &'static str { "DateTime" }
const fn input_time() -> &'static str { "InputTime" }
const fn button() -> &'static str { "button" }
const fn link() -> &'static str { "link" }
const fn textbox() -> &'static str { "textbox" }
const fn checkbox() -> &'static str { "checkbox" }
const fn radio() -> &'static str { "radio" }
const fn combobox() -> &'static str { "combobox" }
const fn menuitem() -> &'static str { "menuitem" }
const fn menuitemcheckbox() -> &'static str { "menuitemcheckbox" }
const fn menuitemradio() -> &'static str { "menuitemradio" }
const fn tab() -> &'static str { "tab" }
const fn searchbox() -> &'static str { "searchbox" }
const fn slider() -> &'static str { "slider" }
const fn spinbutton() -> &'static str { "spinbutton" }
const fn switch() -> &'static str { "switch" }
const fn option() -> &'static str { "option" }
const fn listbox() -> &'static str { "listbox" }
const fn treeitem() -> &'static str { "treeitem" }
const fn pop_up_button() -> &'static str { "PopUpButton" }
const fn disclosure_triangle() -> &'static str { "DisclosureTriangle" }
const fn list_box_option() -> &'static str { "ListBoxOption" }
const fn generic() -> &'static str { "generic" }
const fn none() -> &'static str { "none" }
const fn inline_text_box() -> &'static str { "InlineTextBox" }
const fn line_break() -> &'static str { "LineBreak" }
const fn root_web_area() -> &'static str { "RootWebArea" }
const fn static_text() -> &'static str { "StaticText" }

pub fn date(role: &str) -> bool {
    role == role_date()
        || role == date_time()
        || role == input_time()
}

pub fn interactive(role: &str) -> bool {
    role == button()
        || role == link()
        || role == textbox()
        || role == checkbox()
        || role == radio()
        || role == combobox()
        || role == menuitem()
        || role == menuitemcheckbox()
        || role == menuitemradio()
        || role == tab()
        || role == searchbox()
        || role == slider()
        || role == spinbutton()
        || role == switch()
        || role == option()
        || role == listbox()
        || role == treeitem()
        || role == pop_up_button()
        || role == disclosure_triangle()
        || role == list_box_option()
        || date(role)
}

pub fn skipped(role: &str) -> bool {
    role == generic()
        || role == none()
        || role == inline_text_box()
        || role == line_break()
        || role == root_web_area()
}

pub fn text_input(role: &str) -> bool {
    role == textbox()
        || role == searchbox()
        || role == spinbutton()
        || role == combobox()
}
