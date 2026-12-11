pub struct PathParts {
    pub sep: char,
    pub parts: Vec<String>,
    pub absolute: bool,
}

pub fn split_path(path: &str) -> PathParts {
    let absolute = path.as_bytes().first() == Some(&b'/');
    let sep = if !absolute && path.contains('\\') {
        '\\'
    } else {
        '/'
    };
    let mut parts = Vec::new();
    for part in path.split(['/', '\\']) {
        if !part.is_empty() {
            parts.push(part.to_owned());
        }
    }
    PathParts { sep, parts, absolute }
}

pub fn join_prefix(info: &PathParts, count: i64) -> String {
    let len = info.parts.len() as i64;
    let end = if count < 0 {
        let shifted = len + count;
        if shifted < 0 { 0 } else { shifted }
    } else if count > len {
        len
    } else {
        count
    } as usize;
    let sep = if info.sep == '/' { "/" } else { "\\" };
    let mut body = info.parts[..end].join(sep);
    if info.absolute {
        body.insert(0, info.sep);
    }
    body
}

pub fn folder_of_path(path: &str) -> String {
    let info = split_path(path);
    if info.parts.len() < 2 && !info.absolute {
        return String::new();
    }
    join_prefix(&info, info.parts.len() as i64 - 1)
}
