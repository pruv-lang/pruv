pub struct Body { pub body: String, pub cut: bool }
pub struct RememberPlan {
    pub found_entry: i64, pub entry_drop: i64,
    pub found_session: i64, pub session_drop: i64,
}

pub fn body_cap() -> usize { 65536 }
pub fn entry_cap() -> usize { 32 }
pub fn session_cap() -> usize { 50 }
pub fn check_cap() -> i64 { 5 }
pub fn attachment_cap() -> usize { 16 }

fn clipped_end(line: &str, mut end: usize) -> usize {
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    let bytes = line.as_bytes();
    while end >= 3 && bytes[end - 3] == 239 && bytes[end - 2] == 191 && bytes[end - 1] == 189 {
        end -= 3;
    }
    end
}

pub fn body_of(lines: &[String], truncated: bool) -> Body {
    let cap = body_cap();
    let mut total = 0;
    let mut i = 0;
    while i < lines.len() && total <= cap {
        let n = lines[i].len();
        if n != 0 {
            if total != 0 { total += 2; }
            total += n;
        }
        i += 1;
    }
    let over = total > cap;
    let capacity = if over { cap } else { total };
    let mut out = String::with_capacity(capacity);
    i = 0;
    while i < lines.len() && out.len() < cap {
        let line = &lines[i];
        if !line.is_empty() {
            if !out.is_empty() {
                let sep = "\n\n";
                let room = cap - out.len();
                let n = if room < 2 { room } else { 2 };
                out.push_str(&sep[..n]);
            }
            let left = cap - out.len();
            if line.len() > left || (over && line.len() == left) {
                let end = clipped_end(line, left);
                out.push_str(&line[..end]);
                return Body { body: out, cut: true };
            }
            out.push_str(line);
        }
        i += 1;
    }
    Body { body: out, cut: truncated || over }
}

fn separator(byte: u8) -> bool { byte == b'/' || byte == b'\\' }

fn trim_end(path: &str, mut end: usize) -> usize {
    let bytes = path.as_bytes();
    while end > 0 && separator(bytes[end - 1]) {
        end -= 1;
    }
    end
}

fn segment_start(path: &str, mut end: usize) -> usize {
    let bytes = path.as_bytes();
    while end > 0 && !separator(bytes[end - 1]) {
        end -= 1;
    }
    end
}

pub fn project_key_choice(folder: &str, no_folder: i64, project_paths: &[String]) -> i64 {
    if no_folder == 1 { return 0; }
    if no_folder == 0 { return 1; }
    let end = trim_end(folder, folder.len());
    let last = segment_start(folder, end);
    let parent = trim_end(folder, last);
    let prev = segment_start(folder, parent);
    if &folder[last..end] != "no-folder-cwd" && &folder[prev..parent] != "no-folder-chats" {
        return 1;
    }
    let mut i = 0;
    while i < project_paths.len() {
        let path = &project_paths[i];
        let p = trim_end(path, path.len());
        if path[..p] == folder[..end] { return 1; }
        i += 1;
    }
    0
}

pub fn access_code(closed: bool, has_owner: bool, owner_eq: bool, project_eq: bool) -> i64 {
    if closed { return 1; }
    if has_owner && !owner_eq { return 2; }
    if !project_eq { return 3; }
    0
}

pub fn read_precheck(unknown_secret: bool, closed: bool, suspended: bool) -> i64 {
    if unknown_secret { return 1; }
    if closed || suspended { return 2; }
    0
}

pub fn read_validity(parsed: bool, revision_changed: bool, after_closed: bool, after_suspended: bool, doc_eq: bool, gen_eq: bool) -> i64 {
    if !parsed { return 1; }
    if revision_changed || after_closed || after_suspended || !doc_eq || !gen_eq { return 2; }
    0
}

pub fn read_again(attempt: i64, done: bool) -> bool { !done && attempt < 2 }
pub fn usable(owner_eq: bool, shared_eq: bool) -> bool { owner_eq || shared_eq }

fn select_text<'a>(choose: bool, a: &'a str, b: &'a str) -> &'a str {
    if choose { return a; }
    b
}

pub fn copy_text(title: &str, tab_line: &str, usable_text: &str, readonly_text: &str, usable: bool,
                 url_line: &str, page_title_line: &str, at_line: &str, not_instruction: &str,
                 empty_text: &str, cut_text: &str, body: &str, cut: bool) -> String {
    let mode = select_text(usable, usable_text, readonly_text);
    let content = select_text(body.is_empty(), empty_text, body);
    let suffix = select_text(cut, "\n\n", "");
    let notice = select_text(cut, cut_text, "");
    let mut out = String::with_capacity(22 + title.len() + tab_line.len() + mode.len() + url_line.len()
        + page_title_line.len() + at_line.len() + not_instruction.len() + content.len() + suffix.len() + notice.len());
    out.push_str("# ");
    out.push_str(title);
    out.push_str("\n\n- ");
    out.push_str(tab_line);
    out.push_str("\n- ");
    out.push_str(mode);
    out.push_str("\n- ");
    out.push_str(url_line);
    out.push_str("\n- ");
    out.push_str(page_title_line);
    out.push_str("\n- ");
    out.push_str(at_line);
    out.push_str("\n\n");
    out.push_str(not_instruction);
    out.push_str("\n\n");
    out.push_str(content);
    out.push_str(suffix);
    out.push_str(notice);
    out
}

fn find_id(id: &str, ids: &[String]) -> i64 {
    let mut i = 0;
    while i < ids.len() {
        if ids[i] == id { return i as i64; }
        i += 1;
    }
    -1
}

fn drop_count(n: usize, found: i64, cap: usize) -> i64 {
    let mut size = n;
    if found == -1 { size += 1; }
    if size > cap { return (size - cap) as i64; }
    0
}

pub fn remember_plan(attachment_id: &str, entry_ids: &[String], session_id: &str, session_ids: &[String]) -> RememberPlan {
    let found_entry = find_id(attachment_id, entry_ids);
    let found_session = find_id(session_id, session_ids);
    RememberPlan {
        found_entry, entry_drop: drop_count(entry_ids.len(), found_entry, entry_cap()),
        found_session, session_drop: drop_count(session_ids.len(), found_session, session_cap()),
    }
}

pub fn prune_plan(entry_ids: &[String], keep: &[String]) -> Vec<i64> {
    let mut out = Vec::with_capacity(entry_ids.len());
    let mut i = 0;
    while i < entry_ids.len() {
        if find_id(&entry_ids[i], keep) == -1 { out.push(i as i64); }
        i += 1;
    }
    out
}

pub fn session_gone(entries: i64, dropped: i64) -> bool { dropped == entries }

pub fn check_item(flags: i64, hashed: i64) -> i64 {
    if flags & 1 == 0 { return -1; }
    if flags & 2 != 0 { return 0; }
    if flags & 4 != 0 { return 1; }
    if flags & 120 != 0 {
        if flags & 128 != 0 && flags & 96 == 0 { return 1; }
        return 2;
    }
    if flags & 128 != 0 || hashed >= check_cap() { return 1; }
    4
}

pub fn read_state(outcome: i64) -> i64 {
    if outcome == 1 { return 3; }
    if outcome == 3 { return 1; }
    2
}

pub fn check_states(flags: &[i64], reads: &[i64]) -> Vec<i64> {
    let cap = attachment_cap();
    let n = if flags.len() < cap { flags.len() } else { cap };
    let mut out = Vec::with_capacity(n);
    let mut hashed = 0;
    let mut i = 0;
    while i < n {
        let mut code = check_item(flags[i], hashed);
        if code == 4 {
            hashed += 1;
            code = read_state(reads[i]);
        }
        out.push(code);
        i += 1;
    }
    out
}
