pub fn last_segment(path: &str) -> &str {
    let bytes = path.as_bytes();
    let mut end = bytes.len();
    while end > 0 {
        let byte = bytes[end - 1];
        if byte != b'/' && byte != b'\\' {
            break;
        }
        end -= 1;
    }
    let mut start = end;
    while start > 0 {
        let byte = bytes[start - 1];
        if byte == b'/' || byte == b'\\' {
            break;
        }
        start -= 1;
    }
    &path[start..end]
}

pub fn other_worktree_hidden(key: &str, dir: &str) -> bool {
    key == "wireRequests.service.branchInOtherWorktree" && !dir.is_empty()
}
