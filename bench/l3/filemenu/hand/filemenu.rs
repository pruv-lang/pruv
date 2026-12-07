#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKey { OpenDefault, Reveal, CopyPath, CopyRelative, Rename, Trash }

#[derive(Clone, Copy)]
pub struct Mods { pub meta: bool, pub ctrl: bool, pub alt: bool, pub shift: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKey { Ignore, Eat, Run(FileKey) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group { Open, Copy, Edit }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item { Preview, OpenDefault, OpenWith, Reveal, Terminal, Attach, CopyPath, CopyRelative, CopyName, Jump, Rename, Trash }

pub struct Spec { pub has_preview: bool, pub preview_blocked: bool, pub has_open: bool, pub dir: bool, pub has_abs: bool, pub has_rel: bool, pub has_attach: bool, pub attach_blocked: bool, pub jump: bool, pub has_rename: bool, pub rename_blocked: bool, pub has_trash: bool, pub trash_blocked: bool, pub keys: bool }

pub struct MenuRow { pub group: Group, pub item: Item, pub enter_label: bool, pub shortcut: Option<FileKey>, pub disabled: bool }

pub struct Editor { pub id: String, pub name: String, pub line: bool }

struct Rank { index: usize, last: bool }

fn key_at(index: usize) -> FileKey {
    return match index {
        0 => FileKey::OpenDefault,
        1 => FileKey::Reveal,
        2 => FileKey::CopyPath,
        3 => FileKey::CopyRelative,
        4 => FileKey::Rename,
        _ => FileKey::Trash,
    };
}

fn key_off(id: FileKey, web: bool) -> bool {
    return web && id == FileKey::Reveal;
}

fn key_matches(id: FileKey, code: &str, mods: Mods, mac: bool) -> bool {
    return match id {
        FileKey::OpenDefault => code == "Enter" && (if mac { mods.meta && !mods.ctrl && !mods.alt && !mods.shift } else { !mods.meta && mods.ctrl && !mods.alt && !mods.shift }),
        FileKey::Reveal => code == "KeyR" && (if mac { mods.meta && !mods.ctrl && mods.alt && !mods.shift } else { !mods.meta && !mods.ctrl && mods.alt && mods.shift }),
        FileKey::CopyPath => code == "KeyC" && (if mac { mods.meta && !mods.ctrl && mods.alt && !mods.shift } else { !mods.meta && !mods.ctrl && mods.alt && mods.shift }),
        FileKey::CopyRelative => code == "KeyC" && (if mac { mods.meta && !mods.ctrl && mods.alt && mods.shift } else { !mods.meta && mods.ctrl && mods.alt && mods.shift }),
        FileKey::Rename => code == "F2" && !mods.meta && !mods.ctrl && !mods.alt && !mods.shift,
        FileKey::Trash => if mac { code == "Backspace" && mods.meta && !mods.ctrl && !mods.alt && !mods.shift } else { code == "Delete" && !mods.meta && !mods.ctrl && !mods.alt && !mods.shift },
    };
}

pub fn key_id_of(code: &str, mods: Mods, mac: bool, web: bool) -> Option<FileKey>
{
    for index in 0..6 {
        let id = key_at(index);
        if !key_off(id, web) && key_matches(id, code, mods, mac) { return Some(id); }
    }
    return None;
}

pub fn key_label(id: FileKey, mac: bool, web: bool) -> Option<String>
{
    if key_off(id, web) { return None; }
    return Some(match id {
        FileKey::OpenDefault => if mac { "⌘↩".to_owned() } else { "Ctrl+Enter".to_owned() },
        FileKey::Reveal => if mac { "⌥⌘R".to_owned() } else { "Shift+Alt+R".to_owned() },
        FileKey::CopyPath => if mac { "⌥⌘C".to_owned() } else { "Shift+Alt+C".to_owned() },
        FileKey::CopyRelative => if mac { "⌥⇧⌘C".to_owned() } else { "Ctrl+Shift+Alt+C".to_owned() },
        FileKey::Rename => "F2".to_owned(),
        FileKey::Trash => if mac { "⌘⌫".to_owned() } else { "Delete".to_owned() },
    });
}

pub fn row_key(composing: bool, on_row: bool, id: Option<FileKey>, can_rename: bool, can_trash: bool, has_open: bool, has_abs: bool, has_rel: bool) -> RowKey
{
    if composing || !on_row { return RowKey::Ignore; }
    let key = match id { Some(key) => key, None => return RowKey::Ignore };
    let has_action = match key {
        FileKey::OpenDefault => has_open,
        FileKey::Reveal => has_open,
        FileKey::CopyPath => has_abs,
        FileKey::CopyRelative => has_rel,
        FileKey::Rename => can_rename,
        FileKey::Trash => can_trash,
    };
    if has_action { return RowKey::Run(key); }
    if key == FileKey::Rename { return RowKey::Eat; }
    return RowKey::Ignore;
}

fn terminal_end(has_abs: bool, abs: &str, dir: bool) -> Option<usize>
{
    let n = abs.len();
    if !has_abs || n == 0 { return None; }
    if dir { return Some(n); }
    let mut cut: usize = n;
    while cut > 0
    {
        cut = cut - 1;
        let byte: u8 = abs.as_bytes()[cut];
        if byte == 47 || byte == 92 {
            if cut == 0 || abs.as_bytes()[cut - 1] == 58 { return Some(cut + 1); }
            return Some(cut);
        }
    }
    return None;
}

pub fn terminal_folder(has_abs: bool, abs: &str, dir: bool) -> Option<String>
{
    return match terminal_end(has_abs, abs, dir) {
        Some(end) => Some(abs[..end].to_owned()),
        None => None,
    };
}

fn menu_row(group: Group, item: Item, keys: bool, web: bool, disabled: bool) -> MenuRow {
    let id: Option<FileKey> = match item {
        Item::OpenDefault => Some(FileKey::OpenDefault),
        Item::Reveal => Some(FileKey::Reveal),
        Item::CopyPath => Some(FileKey::CopyPath),
        Item::CopyRelative => Some(FileKey::CopyRelative),
        Item::Rename => Some(FileKey::Rename),
        Item::Trash => Some(FileKey::Trash),
        _ => None,
    };
    let shortcut = match id {
        Some(key) => if keys && !key_off(key, web) { Some(key) } else { None },
        None => None,
    };
    return MenuRow {
        group: group, item: item, enter_label: keys && item == Item::Preview, disabled: disabled,
        shortcut: shortcut,
    };
}

pub fn file_menu_rows(spec: Spec, abs: &str, name: &str, _mac: bool, web: bool, editor_blocked: bool) -> Vec<MenuRow>
{
    let mut rows: Vec<MenuRow> = Vec::new();
    if spec.has_preview {
        rows.push(menu_row(Group::Open, Item::Preview, spec.keys, web, spec.preview_blocked));
    }
    if spec.has_open {
        rows.push(menu_row(Group::Open, Item::OpenDefault, spec.keys, web, editor_blocked));
        rows.push(menu_row(Group::Open, Item::OpenWith, spec.keys, web, editor_blocked));
        rows.push(menu_row(Group::Open, Item::Reveal, spec.keys, web, false));
    }
    if terminal_end(spec.has_abs, abs, spec.dir).is_some() {
        rows.push(menu_row(Group::Open, Item::Terminal, spec.keys, web, false));
    }
    if spec.has_attach {
        rows.push(menu_row(Group::Copy, Item::Attach, spec.keys, web, spec.attach_blocked));
    }
    if spec.has_abs && abs.len() != 0 {
        rows.push(menu_row(Group::Copy, Item::CopyPath, spec.keys, web, false));
    }
    if spec.has_rel {
        rows.push(menu_row(Group::Copy, Item::CopyRelative, spec.keys, web, false));
    }
    if name.len() != 0 {
        rows.push(menu_row(Group::Copy, Item::CopyName, spec.keys, web, false));
    }
    if spec.jump {
        rows.push(menu_row(Group::Copy, Item::Jump, spec.keys, web, false));
    }
    if spec.has_rename {
        rows.push(menu_row(Group::Edit, Item::Rename, spec.keys, web, spec.rename_blocked));
    }
    if spec.has_trash {
        rows.push(menu_row(Group::Edit, Item::Trash, spec.keys, web, spec.trash_blocked));
    }
    return rows;
}

fn by_last(a: &Rank, b: &Rank) -> std::cmp::Ordering {
    if a.last && !b.last { return std::cmp::Ordering::Less; }
    if b.last && !a.last { return std::cmp::Ordering::Greater; }
    return std::cmp::Ordering::Equal;
}

pub fn memo_editors(list: Vec<Editor>, has_last: bool, last: &str) -> Vec<Editor>
{
    let mut ranked: Vec<Rank> = Vec::new();
    for index in 0..list.len()
    {
        let editor = &list[index];
        if !(editor.id == "default") && !(editor.id == "reveal") {
            ranked.push(Rank { index: index, last: has_last && editor.id == last });
        }
    }
    ranked.sort_by(by_last);
    let mut out: Vec<Editor> = Vec::new();
    out.reserve(ranked.len());
    for i in 0..ranked.len()
    {
        let index = ranked[i].index;
        let editor = &list[index];
        out.push(Editor { id: editor.id.to_owned(), name: editor.name.to_owned(), line: editor.line });
    }
    return out;
}
