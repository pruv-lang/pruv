#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub key: String,
    pub name: String,
    pub text: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveEd {
    pub abs: String,
    pub name: String,
    pub dirty: bool,
}

fn separator(byte: u8) -> bool {
    matches!(byte, b'/' | b'\\')
}

fn trim_end(path: &str) -> usize {
    let bytes = path.as_bytes();
    let mut end = bytes.len();
    while end > 0 && separator(bytes[end - 1]) {
        end -= 1;
    }
    end
}

fn fold(byte: u8, linux: bool) -> u8 {
    if separator(byte) {
        b'/'
    } else if linux {
        byte
    } else {
        byte.to_ascii_lowercase()
    }
}

pub fn path_within(candidate: &str, target: &str, dir: bool, linux: bool) -> bool {
    let one = &candidate.as_bytes()[..trim_end(candidate)];
    let two = &target.as_bytes()[..trim_end(target)];
    (one.len() == two.len() || (dir && one.get(two.len()).is_some_and(|&b| separator(b))))
        && one.iter().zip(two).all(|(&a, &b)| fold(a, linux) == fold(b, linux))
}

pub fn move_drafts(mut drafts: Vec<Draft>, from: &str, to: &str, dir: bool, linux: bool) -> Vec<Draft> {
    let base = &from[..trim_end(from)];
    let target = &to[..trim_end(to)];
    for mut draft in drafts.clone() {
        if !path_within(&draft.key, base, dir, linux) {
            continue;
        }
        let mut next = target.to_owned();
        next.push_str(&draft.key[base.len()..]);
        let name_start = next.bytes().rposition(separator).map_or(0, |i| i + 1);
        if let Some(i) = drafts.iter().position(|row| row.key == draft.key) {
            drafts.remove(i);
        }
        draft.name = next[name_start..].to_owned();
        draft.key = next;
        if let Some(row) = drafts.iter_mut().find(|row| row.key == draft.key) {
            *row = draft;
        } else {
            drafts.push(draft);
        }
    }
    drafts
}

pub fn unsaved_paths(mut drafts: Vec<String>, lives: Vec<LiveEd>) -> Vec<String> {
    let draft_count = drafts.len();
    for live in lives {
        if live.dirty && !drafts[..draft_count].contains(&live.abs) {
            drafts.push(live.abs);
        }
    }
    drafts
}

pub fn unsaved_files(drafts: Vec<Draft>, lives: Vec<LiveEd>) -> Vec<String> {
    let mut names: Vec<_> = drafts.iter().map(|draft| draft.name.clone()).collect();
    for live in lives {
        if live.dirty && !drafts.iter().any(|draft| draft.key == live.abs) {
            names.push(live.name);
        }
    }
    names
}

pub fn live_editor_on(lives: Vec<String>, abs: &str, linux: bool) -> bool {
    lives.iter().any(|live| path_within(live, abs, false, linux))
}
