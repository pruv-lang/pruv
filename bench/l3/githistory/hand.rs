#[path = "../githist/hand/githist.rs"]
mod githist;
use githist::{is_oid, track_counts, CommitFile, HistoryRef, Track};
use std::collections::{HashMap, HashSet};
pub struct Commit {
    oid: String,
    short: String,
    parents: Vec<String>,
    author: String,
    at: i64,
    subject: String,
    refs: Vec<HistoryRef>,
}
pub struct Page {
    commits: Vec<Commit>,
    more: bool,
}
pub struct Detail {
    oid: String,
    short: String,
    parents: Vec<String>,
    parent: String,
    author: String,
    author_at: i64,
    committer: String,
    committer_at: i64,
    subject: String,
    body: String,
    truncated: bool,
    files: Vec<CommitFile>,
    incomplete: Notice,
    error: String,
}
pub struct Item {
    oid: String,
    short: String,
    author: String,
    at: i64,
    subject: String,
    path: String,
    old_path: String,
    kind: String,
}
pub struct History {
    path: String,
    items: Vec<Item>,
    more: bool,
}
pub struct Side {
    missing: bool,
    text: String,
    reason: String,
    key: String,
}
pub struct View {
    path: String,
    old_path: String,
    kind: String,
    before: String,
    after: String,
    viewable: bool,
    reason: String,
    key: String,
}
pub struct RevSet {
    oids: Vec<String>,
    count: i64,
    cut: bool,
}
pub struct Tip {
    name: String,
    oid: String,
}
pub struct Remote {
    name: String,
    oid: String,
    kind: String,
    sym: String,
}
pub struct Refs {
    remotes: Vec<Remote>,
    upstream: String,
    tracking: String,
    push: String,
    push_track: String,
}
pub struct Sync {
    upstream: String,
    upstream_remote: String,
    upstream_oid: String,
    remote: String,
    branch: String,
    source: String,
    oid: String,
    ahead: Option<i64>,
    behind: Option<i64>,
    unpushed: Option<i64>,
    truncated: bool,
}

fn parts(s: &str, sep: char) -> Vec<&str> {
    s.split(sep).collect()
}
fn owned(v: &[&str], i: usize) -> String {
    v.get(i).copied().unwrap_or("").into()
}
fn number(s: &str) -> i64 {
    s.trim().parse().unwrap_or(0)
}
fn numeric(v: &[&str], i: usize) -> i64 {
    v.get(i).map(|s| number(s)).unwrap_or(0)
}
fn short_id(s: &str) -> String {
    s.get(..7).unwrap_or("").into()
}
fn words(s: &str) -> Vec<String> {
    s.split(' ')
        .filter(|v| !v.is_empty())
        .map(String::from)
        .collect()
}
fn commit(oid: &str, v: &[&str]) -> Commit {
    Commit {
        oid: oid.into(),
        short: short_id(oid),
        parents: words(v.get(1).copied().unwrap_or("")),
        author: owned(v, 2),
        at: numeric(v, 3),
        subject: owned(v, 4),
        refs: githist::parse_refs(v.get(5).copied().unwrap_or("")),
    }
}
fn page(out: &str, cut: bool) -> Page {
    let mut commits = vec![];
    let mut more = cut;
    let records = parts(out, '\x1e');
    for piece in &records[..records.len() - 1] {
        let v = parts(piece, '\x1f');
        let oid = v[0].trim_start_matches('\n');
        if !is_oid(oid) {
            continue;
        }
        if commits.len() >= 100 {
            more = true;
            break;
        }
        commits.push(commit(oid, &v));
    }
    Page { commits, more }
}
fn list(bytes: &[u8], cut: bool) -> Page {
    page(&String::from_utf8_lossy(bytes).into_owned(), cut)
}
fn body_text(meta: &str) -> &str {
    let mut fields = 0;
    for (i, c) in meta.char_indices() {
        if c == '\x1f' {
            fields += 1;
            if fields == 5 {
                return &meta[i + 1..];
            }
        }
    }
    ""
}
fn body_end(s: &str) -> usize {
    let mut left = 20000;
    for (i, c) in s.char_indices() {
        if c.len_utf16() > left {
            return i;
        }
        left -= c.len_utf16()
    }
    s.len()
}
fn pick(parents: &[String], wanted: &str) -> String {
    if wanted.is_empty() {
        return parents.first().cloned().unwrap_or_default();
    }
    if !is_oid(wanted) {
        return "parentIdInvalid".into();
    }
    if parents.iter().any(|x| x == wanted) {
        wanted.into()
    } else {
        "notParent".into()
    }
}
fn details(
    oid: &str,
    line: &str,
    wanted: &str,
    meta: &str,
    changed: &str,
    meta_cut: bool,
    diff_cut: bool,
) -> Detail {
    let mut parents = words(line.trim());
    let mut error = if !is_oid(oid) {
        "commitIdInvalid".into()
    } else if parents.first().map(String::as_str) != Some(oid) {
        "commitMissing".into()
    } else {
        String::new()
    };
    if !parents.is_empty() {
        parents.drain(..1);
    }
    let parent = pick(&parents, wanted);
    if error.is_empty() && matches!(parent.as_str(), "notParent" | "parentIdInvalid") {
        error = parent.clone()
    }
    let v = parts(meta, '\x1f');
    let full = body_text(meta).trim();
    let end = body_end(full);
    let mut files = githist::parse_name_status(changed, diff_cut);
    let incomplete = if diff_cut {
        notice(
            "출력이 한도(4 MB)를 넘어 다 읽지 못했어.",
            "wireWork.git.history.outputLimit",
        )
    } else if meta_cut {
        notice(
            "출력이 한도(1 MB)를 넘어 다 읽지 못했어.",
            "wireWork.git.history.outputLimit",
        )
    } else if files.len() > 2000 {
        notice(
            "파일이 2000개를 넘어 앞의 2000개만 보여.",
            "wireWork.git.history.filesLimit",
        )
    } else {
        notice("", "")
    };
    files.truncate(2000);
    Detail {
        oid: oid.into(),
        short: short_id(oid),
        parents,
        parent,
        author: owned(&v, 0),
        author_at: numeric(&v, 1),
        committer: owned(&v, 2),
        committer_at: numeric(&v, 3),
        subject: owned(&v, 4),
        body: full[..end].into(),
        truncated: meta_cut || end < full.len(),
        files,
        incomplete,
        error,
    }
}
fn detail(
    oid: &str,
    line: &[u8],
    wanted: &str,
    meta: &[u8],
    changed: &[u8],
    meta_cut: bool,
    diff_cut: bool,
) -> Detail {
    details(
        oid,
        &text_of(line),
        wanted,
        &text_of(meta),
        &text_of(changed),
        meta_cut,
        diff_cut,
    )
}
fn status(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 2 || !b"AMDRTC".contains(&b[0]) {
        return false;
    }
    for &c in &b[1..] {
        if c == 9 {
            return true;
        }
        if !c.is_ascii_digit() {
            return false;
        }
    }
    false
}
fn unquote(s: &str) -> String {
    githist::unquote(s).unwrap()
}
fn text_of(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}
fn item(oid: &str, v: &[&str], lines: &[&str], tracking: &str) -> Item {
    let mut path = String::new();
    let mut old_path = String::new();
    let mut kind = String::from("modified");
    let mut changed = false;
    for line in &lines[1..] {
        if !status(line) {
            continue;
        }
        let cols = parts(line, '\t');
        if line.starts_with('R') && cols.len() >= 3 {
            old_path = unquote(cols[1]);
            path = unquote(cols[2]);
            kind = "renamed".into();
            changed = true
        } else if cols.len() >= 2 {
            path = unquote(cols[1]);
            if line.starts_with('A') {
                kind = "added".into()
            }
            if line.starts_with('D') {
                kind = "deleted".into()
            }
            changed = true
        }
        break;
    }
    if !changed {
        path = tracking.into()
    }
    Item {
        oid: oid.into(),
        short: short_id(oid),
        author: owned(v, 1),
        at: numeric(v, 2),
        subject: owned(v, 3),
        path,
        old_path,
        kind,
    }
}
fn follow(out: &str, path: &str, cut: bool) -> History {
    let pieces = parts(out, '\x1e');
    let mut items = vec![];
    let mut tracking = path.to_string();
    for (i, piece) in pieces.iter().enumerate() {
        if i == 0 || (cut && i + 1 == pieces.len()) {
            continue;
        }
        let lines = parts(piece, '\n');
        let v = parts(lines[0], '\x1f');
        if !is_oid(v[0]) {
            continue;
        }
        let row = item(v[0], &v, &lines, &tracking);
        if row.kind == "renamed" {
            tracking = row.old_path.clone()
        }
        items.push(row)
    }
    let more = cut || items.len() >= 200;
    History {
        path: path.into(),
        items,
        more,
    }
}
fn file_history(bytes: &[u8], prefix: &str, rel: &str, cut: bool) -> History {
    follow(&text_of(bytes), &plus(prefix, rel), cut)
}
fn failure(reason: &str) -> Side {
    Side {
        missing: reason.is_empty(),
        text: String::new(),
        reason: reason.into(),
        key: String::new(),
    }
}
fn valid(s: &str, mode: i64) -> bool {
    !s.is_empty()
        && s.bytes().all(|c| {
            c.is_ascii_digit()
                || mode == 1 && (97..=102).contains(&c)
                || mode == 2 && (c.is_ascii_alphabetic() || c == 95)
        })
}
fn content(s: &str) -> String {
    let mut start = 0;
    for (i, c) in s.char_indices() {
        if i >= 6 || c != '\u{feff}' {
            break;
        }
        start = i + c.len_utf8()
    }
    s[start..].into()
}
fn side_issue(error: Notice) -> Side {
    Side {
        missing: false,
        text: String::new(),
        reason: error.text,
        key: error.key,
    }
}
fn side(info: &str, b: &[u8], check: &Status, blob: &Status) -> Side {
    if check.timeout || check.overflow {
        return side_issue(incomplete(check, 10, 0));
    }
    let line = info.trim();
    if missing(line) {
        return failure("");
    }
    let v = parts(line, ' ');
    if v.len() != 3 || !valid(v[0], 1) || !valid(v[1], 2) || !valid(v[2], 0) {
        return failure("파일 정보를 읽지 못했어.");
    }
    if v[1] == "commit" {
        return failure("하위 모듈이라 비교를 보일 수 없어.");
    }
    if v[1] != "blob" {
        return failure("파일이 아니라 비교를 보일 수 없어.");
    }
    if v[2].parse::<i64>().unwrap_or(i64::MAX) > 2097152 {
        return failure("파일이 2 MiB 를 넘어 비교를 보일 수 없어.");
    }
    if blob.code != 0 || blob.timeout || blob.overflow {
        return side_issue(read_issue(blob, "blob"));
    }
    if b[..b.len().min(8000)].contains(&0) {
        return failure("이진 파일이라 비교를 보일 수 없어.");
    }
    match std::str::from_utf8(b) {
        Ok(s) => Side {
            missing: false,
            text: content(s),
            reason: String::new(),
            key: String::new(),
        },
        Err(_) => failure("UTF-8 글이 아니라 비교를 보일 수 없어."),
    }
}
fn commit_file(
    path: &str,
    old_path: &str,
    left: &[u8],
    before: &[u8],
    right: &[u8],
    after: &[u8],
    parents: &[u8],
    left_info: &Status,
    left_blob: &Status,
    right_info: &Status,
    right_blob: &Status,
) -> View {
    let l = text_of(left);
    let r = text_of(right);
    let raw = text_of(parents);
    let ids = words(raw.trim());
    let a = if ids.len() < 2 {
        failure("")
    } else {
        side(&l, before, left_info, left_blob)
    };
    let b = side(&r, after, right_info, right_blob);
    let kind = if a.missing {
        "added"
    } else if b.missing {
        "deleted"
    } else {
        "modified"
    };
    let reason = if !a.reason.is_empty() {
        a.reason.clone()
    } else {
        b.reason.clone()
    };
    View {
        path: path.into(),
        old_path: if old_path == path {
            String::new()
        } else {
            old_path.into()
        },
        kind: kind.into(),
        before: a.text,
        after: b.text,
        viewable: reason.is_empty(),
        reason,
        key: if !a.reason.is_empty() {
            a.key.clone()
        } else {
            b.key.clone()
        },
    }
}

fn rev_set(bytes: &[u8], total: &[u8], success: bool) -> RevSet {
    let text = text_of(bytes);
    let mut oids = vec![];
    let mut count = 0;
    for line in text.split('\n') {
        if is_oid(line) {
            count += 1;
            if oids.len() < 2000 {
                oids.push(line.into())
            }
        }
    }
    let cut = count > 2000;
    if cut && success {
        let s = text_of(total);
        if s.trim().is_empty() {
            count = 0
        } else if let Ok(n) = s.trim().parse() {
            count = n
        }
    }
    RevSet { oids, count, cut }
}
fn trim_ref(s: &str) -> String {
    for p in ["refs/heads/", "refs/remotes/", "refs/tags/"] {
        if let Some(rest) = s.strip_prefix(p) {
            return rest.into();
        }
    }
    s.into()
}
fn tips(bytes: &[u8], head: &str) -> Vec<Tip> {
    let text = text_of(bytes);
    let mut seen = HashSet::new();
    seen.insert(head);
    let mut out = vec![Tip {
        name: "HEAD".into(),
        oid: head.into(),
    }];
    for line in text.split('\n') {
        if out.len() >= 2000 {
            break;
        }
        let v = parts(line, ' ');
        if v.len() < 5 {
            continue;
        }
        let name = v[4];
        if name.is_empty() || name.starts_with("refs/remotes/") && name.ends_with("/HEAD") {
            continue;
        }
        let oid = if v[1] == "commit" {
            v[0]
        } else if v[1] == "tag" && v[3] == "commit" {
            v[2]
        } else {
            continue;
        };
        if is_oid(oid) && seen.insert(oid) {
            out.push(Tip {
                name: trim_ref(name),
                oid: oid.into(),
            })
        }
    }
    out
}
fn resolve(mut current: String, indexes: &HashMap<&str, usize>, rows: &[Remote]) -> String {
    for _ in 0..4 {
        let Some(&j) = indexes.get(current.as_str()) else {
            break;
        };
        if rows[j].sym.is_empty() {
            break;
        }
        current = rows[j].sym.clone()
    }
    current
}
fn read_refs(bytes: &[u8], branch: &str) -> Refs {
    let text = text_of(bytes);
    let full = plus("refs/heads/", branch);
    let (mut upstream, mut tracking, mut push, mut push_track) = Default::default();
    let mut rows = vec![];
    let mut indexes = HashMap::new();
    for line in text.split('\n') {
        let v = parts(line, '\0');
        let name = v[0];
        if !branch.is_empty() && name == full {
            upstream = owned(&v, 4);
            tracking = owned(&v, 5);
            push = owned(&v, 6);
            push_track = owned(&v, 7)
        } else if v.len() >= 2 && name.starts_with("refs/remotes/") && is_oid(v[1]) {
            indexes.insert(name, rows.len());
            rows.push(Remote {
                name: name.into(),
                oid: owned(&v, 1),
                kind: owned(&v, 2),
                sym: owned(&v, 3),
            })
        }
    }
    upstream = resolve(upstream, &indexes, &rows);
    push = resolve(push, &indexes, &rows);
    Refs {
        remotes: rows,
        upstream,
        tracking,
        push,
        push_track,
    }
}
fn key(s: &str) -> String {
    if let (Some(a), Some(b)) = (s.find('.'), s.rfind('.')) {
        if a < b {
            let mut out = s[..a].to_lowercase();
            let suffix = s[b + 1..].to_lowercase();
            out.push_str(&s[a..b]);
            out.push('.');
            out.push_str(&suffix);
            return out;
        }
    }
    s.to_lowercase()
}
fn config(s: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for entry in s.split('\0') {
        if entry.is_empty() {
            continue;
        }
        let (k, v) = entry.split_once('\n').unwrap_or((entry, ""));
        map.insert(key(k), v.into());
    }
    map
}
fn cfg(map: &HashMap<String, String>, k: &str) -> String {
    map.get(k).map(|v| v.trim().into()).unwrap_or_default()
}
fn plus(a: &str, b: &str) -> String {
    let mut s = a.to_owned();
    s.push_str(b);
    s
}
fn after_prefix(s: &str, prefix: &str) -> String {
    s.strip_prefix(prefix).unwrap_or(s).into()
}
fn track(s: &str) -> Track {
    track_counts(s)
}
fn lookup(rows: &[Remote], name: &str, cached: bool, resolved: &[u8]) -> String {
    if name.is_empty() {
        return String::new();
    }
    if cached && name.starts_with("refs/remotes/") {
        let lower = name.to_lowercase();
        let mut possible = false;
        for r in rows.iter().rev() {
            if r.name == name {
                if r.kind == "commit" {
                    return r.oid.clone();
                }
                possible = true;
                break;
            }
            if !possible {
                possible = r.name.to_lowercase() == lower
            }
        }
        if !possible {
            return String::new();
        }
    }
    let raw = text_of(resolved);
    let value = raw.trim();
    if is_oid(value) {
        value.into()
    } else {
        String::new()
    }
}
fn summary(
    refs: &Refs,
    branch: &str,
    settings: &[u8],
    names: &[u8],
    count: &[u8],
    cached: bool,
    up_id: &[u8],
    push_id: &[u8],
) -> Sync {
    let raw = text_of(settings);
    let map = config(&raw);
    let list_names = text_of(names);
    let stem = plus("branch.", branch);
    let push_remote = cfg(&map, &plus(&stem, ".pushremote"));
    let default_remote = cfg(&map, "remote.pushdefault");
    let remote = cfg(&map, &plus(&stem, ".remote"));
    let merge = cfg(&map, &plus(&stem, ".merge"));
    let mode = cfg(&map, "push.default");
    let mut source = String::from("none");
    let mut dest = String::new();
    let mut target = if mode == "upstream" && !merge.is_empty() {
        after_prefix(&merge, "refs/heads/")
    } else {
        branch.into()
    };
    if !push_remote.is_empty() {
        dest = push_remote.clone();
        source = "branch.pushRemote".into()
    } else if !default_remote.is_empty() {
        dest = default_remote.clone();
        source = "remote.pushDefault".into()
    } else if !remote.is_empty() && remote != "." {
        dest = remote.clone();
        source = "upstream".into()
    }
    let mut single = String::new();
    let mut origin = false;
    let mut n = 0;
    let mut owner = String::new();
    let short = after_prefix(&refs.push, "refs/remotes/");
    for line in list_names.split('\n') {
        let r = line.trim();
        if r.is_empty() {
            continue;
        }
        n += 1;
        if n == 1 {
            single = r.into()
        }
        if r == "origin" {
            origin = true
        }
        let prefix = plus(r, "/");
        if refs.push_track != "gone"
            && refs.push.starts_with("refs/remotes/")
            && r.len() > owner.len()
            && short.starts_with(&prefix)
        {
            owner = r.into()
        }
    }
    if dest.is_empty() {
        if n == 1 {
            dest = single;
            source = "single-remote".into()
        } else if origin {
            dest = "origin".into();
            source = "origin".into()
        }
    }
    if !owner.is_empty() {
        if source == "none" {
            source = "upstream".into()
        }
        dest = owner;
        target = after_prefix(&short, &plus(&dest, "/"))
    }
    let (mut up, mut up_remote, mut up_oid) = (String::new(), String::new(), String::new());
    let (mut ahead, mut behind, mut unpushed) = (None, None, None);
    let mut truncated = false;
    if !remote.is_empty() && !merge.is_empty() {
        up_remote = remote.clone();
        if refs.tracking != "gone" && refs.upstream.starts_with("refs/remotes/") {
            up = after_prefix(&refs.upstream, "refs/remotes/");
        } else {
            up = plus(&plus(&remote, "/"), &after_prefix(&merge, "refs/heads/"))
        }
        if refs.tracking != "gone" {
            up_oid = lookup(&refs.remotes, &refs.upstream, cached, up_id)
        }
        if !up_oid.is_empty() {
            let t = track(&refs.tracking);
            ahead = Some(t.ahead as i64);
            behind = Some(t.behind as i64);
            truncated = t.behind > 2000
        }
    }
    let mut oid = String::new();
    if !dest.is_empty() {
        let full = plus(&plus("refs/remotes/", &dest), &plus("/", &target));
        oid = lookup(&refs.remotes, &full, cached, push_id);
        if cached && !oid.is_empty() && refs.push == full && refs.push_track != "gone" {
            unpushed = Some(track(&refs.push_track).ahead as i64)
        } else {
            let total = text_of(count);
            unpushed = if total.trim().is_empty() {
                Some(0)
            } else {
                total.trim().parse().ok()
            }
        }
        truncated |= unpushed.is_some_and(|n| n > 2000)
    }
    Sync {
        upstream: up,
        upstream_remote: up_remote,
        upstream_oid: up_oid,
        remote: dest,
        branch: target,
        source,
        oid,
        ahead,
        behind,
        unpushed,
        truncated,
    }
}

fn missing(line: &str) -> bool {
    if line.is_empty() || line == "missing" {
        return true;
    }
    if line.len() < 8 || !line.ends_with("missing") {
        return false;
    }
    let c = line.as_bytes()[line.len() - 8];
    !(c == b'_' || c.is_ascii_alphanumeric())
}
pub struct Notice {
    text: String,
    key: String,
}
fn notice(text: &str, key: &str) -> Notice {
    Notice {
        text: text.into(),
        key: key.into(),
    }
}
pub struct Status {
    code: i64,
    err: String,
    overflow: bool,
    timeout: bool,
}
fn incomplete(status: &Status, seconds: i64, mb: i64) -> Notice {
    if status.timeout {
        return Notice {
            text: format!("{seconds}초 안에 다 읽지 못했어."),
            key: "wireWork.git.history.timeout".into(),
        };
    }
    if status.overflow {
        return Notice {
            text: format!("출력이 한도({mb} MB)를 넘어 다 읽지 못했어."),
            key: "wireWork.git.history.outputLimit".into(),
        };
    }
    notice("", "")
}
fn first_line(text: &str) -> String {
    for piece in text.split('\n') {
        let line = piece.trim();
        if line.is_empty() {
            continue;
        }
        let mut left = 300;
        for (i, c) in line.char_indices() {
            if c.len_utf16() > left {
                return line[..i].into();
            }
            left -= c.len_utf16();
        }
        return line.into();
    }
    String::new()
}
fn read_issue(status: &Status, action: &str) -> Notice {
    if status.timeout || status.overflow {
        return incomplete(
            status,
            20,
            match action {
                "meta" => 1,
                "blob" => 2,
                _ => 4,
            },
        );
    }
    if status.code == 0 {
        return notice("", "");
    }
    let detail = first_line(&status.err);
    if action == "blob" {
        return Notice {
            text: plus("파일을 읽지 못했어. Git: ", &detail),
            key: String::new(),
        };
    }
    let (prefix, key) = match action {
        "follow" => (
            "파일 기록을 읽지 못했어. Git: ",
            "wireWork.git.history.fileReadFailed",
        ),
        "meta" => (
            "커밋을 읽지 못했어. Git: ",
            "wireWork.git.history.commitReadFailed",
        ),
        "diff" => (
            "바뀐 파일 목록을 읽지 못했어. Git: ",
            "wireWork.git.history.changedFilesFailed",
        ),
        "parents" => (
            "그 커밋을 찾지 못했어. Git: ",
            "wireWork.git.history.commitMissing",
        ),
        _ => (
            "기록을 읽지 못했어. Git: ",
            "wireWork.git.history.readFailed",
        ),
    };
    if detail.is_empty() {
        return Notice {
            text: format!("{prefix}종료 코드 {}", status.code),
            key: plus(key, "Code"),
        };
    }
    Notice {
        text: plus(prefix, &detail),
        key: if action == "parents" {
            plus(key, "Git")
        } else {
            key.into()
        },
    }
}
pub struct Repo {
    git: String,
    prefix: String,
    note: Notice,
}
fn no_repo(git: &str, text: &str, key: &str) -> Repo {
    Repo {
        git: git.into(),
        prefix: String::new(),
        note: notice(text, key),
    }
}
fn repo_state(bytes: &[u8], status: &Status, absent: bool) -> Repo {
    if absent {
        return no_repo(
            "missing",
            "Git 을 찾을 수 없어. Git 을 설치한 뒤 다시 해 줘.",
            "wireWork.git.missing",
        );
    }
    let text = text_of(bytes);
    let lines = parts(&text, '\n');
    if status.code == 0 && lines[0] == "true" {
        return Repo {
            git: "ok".into(),
            prefix: owned(&lines, 1),
            note: notice("", ""),
        };
    }
    if status.err.to_lowercase().contains("dubious ownership") {
        return no_repo(
            "none",
            "다른 사용자 소유 저장소라 Git 이 거절했어(safe.directory 설정이 필요해).",
            "wireWork.git.dubiousOwner",
        );
    }
    no_repo("none", "Git 저장소가 아닌 폴더야.", "wireWork.git.notRepo")
}
fn git_line(bytes: &[u8], status: &Status, oid: bool, head: bool) -> String {
    if status.code != 0 || (!head && (status.timeout || status.overflow)) {
        return String::new();
    }
    let raw = text_of(bytes);
    let s = raw.trim();
    if oid && !is_oid(s) {
        return String::new();
    }
    s.into()
}
fn checked_path(s: &str) -> bool {
    githist::checked_path(s)
}

pub struct Header {
    git: String,
    head: String,
    start: String,
    newer: i64,
    note: Notice,
    issue: Notice,
    error: String,
    moved: Option<bool>,
}
fn header_error(err: &str) -> Header {
    Header {
        git: String::new(),
        head: String::new(),
        start: String::new(),
        newer: 0,
        note: notice("", ""),
        issue: notice("", ""),
        error: err.into(),
        moved: None,
    }
}
fn refs_moved(previous: &[String], current: &[Tip]) -> bool {
    let seen: HashSet<&str> = previous.iter().map(String::as_str).collect();
    seen.len() != current.len() || current.iter().any(|t| !seen.contains(t.oid.as_str()))
}
fn header(
    repo: &Repo,
    head: &str,
    start: &str,
    prior: &[String],
    has_tips: bool,
    scope: bool,
    current: &[Tip],
    skip: i64,
    kind: &[u8],
    exists: bool,
    total: &[u8],
    success: bool,
) -> Header {
    if !(0..=10000000).contains(&skip) {
        return header_error("wireWork.git.history.positionInvalid");
    }
    let mut row = header_error("");
    row.git = repo.git.clone();
    if repo.git != "ok" {
        row.note = notice(&repo.note.text, &repo.note.key);
        return row;
    }
    if head.is_empty() {
        row.git = "empty".into();
        row.note = notice("아직 커밋이 없어.", "wireWork.git.history.empty");
        return row;
    }
    row.head = head.into();
    let mut first = head.to_owned();
    if has_tips {
        if prior.iter().any(|s| !is_oid(s)) {
            return header_error("wireWork.git.history.startIdInvalid");
        }
        if prior.is_empty() || prior.len() > 2000 {
            return header_error("wireWork.git.history.startInvalid");
        }
        first = prior[0].clone();
    } else if !start.is_empty() {
        if !is_oid(start) {
            return header_error("wireWork.git.history.startIdInvalid");
        }
        first = start.into();
    }
    row.start = first.clone();
    let ty = text_of(kind);
    if !exists || ty.trim() != "commit" {
        row.note = notice(
            "시작 커밋을 찾지 못했어. 다시 열어 줘.",
            "wireWork.git.history.startMissingReopen",
        );
        row.issue = notice(
            "시작 커밋을 찾지 못했어.",
            "wireWork.git.history.startMissing",
        );
        return row;
    }
    if head != first && success {
        let data = text_of(total);
        let count = data.trim();
        if valid(count, 0) {
            row.newer = number(count)
        }
    }
    if has_tips && scope {
        row.moved = Some(refs_moved(prior, current))
    }
    row
}

struct Counts {
    ahead: Option<i64>,
    behind: Option<i64>,
}
fn left_right(bytes: &[u8]) -> Counts {
    let raw = text_of(bytes);
    let s = raw.trim();
    if let Some((a, rest)) = s.split_once(char::is_whitespace) {
        let b = rest.trim();
        if valid(a, 0) && valid(b, 0) {
            return Counts {
                ahead: a.parse().ok(),
                behind: b.parse().ok(),
            };
        }
    }
    Counts {
        ahead: None,
        behind: None,
    }
}
fn badge(remote: &str, total: &[u8], ok: bool, cut: bool) -> Option<i64> {
    if remote.is_empty() || !ok || cut {
        return None;
    }
    let raw = text_of(total);
    let s = raw.trim();
    if s.is_empty() {
        return Some(0);
    }
    s.parse().ok()
}
fn fallback_refs(upstream: &[u8], push: &[u8]) -> Refs {
    let a = text_of(upstream);
    let b = text_of(push);
    Refs {
        remotes: vec![],
        upstream: a.trim().into(),
        tracking: String::new(),
        push: b.trim().into(),
        push_track: String::new(),
    }
}
struct Sets {
    sync: Sync,
    unpushed: Vec<String>,
    incoming: Vec<String>,
    truncated: bool,
}
fn sync_sets(
    mut row: Sync,
    refs: &Refs,
    cached: bool,
    counts: &[u8],
    in_bytes: &[u8],
    out_bytes: &[u8],
    in_total: &[u8],
    out_total: &[u8],
    in_ok: bool,
    out_ok: bool,
) -> Sets {
    row.truncated = false;
    let mut incoming = vec![];
    let mut unpushed = vec![];
    let mut cut = false;
    if !row.upstream_oid.is_empty() {
        if !cached {
            let pair = left_right(counts);
            row.ahead = pair.ahead;
            row.behind = pair.behind
        }
        if (!cached || row.behind != Some(0)) && in_ok {
            let inside = rev_set(in_bytes, in_total, true);
            cut = inside.cut;
            incoming = inside.oids;
        }
    }
    if !row.remote.is_empty() {
        let full = plus(&plus("refs/remotes/", &row.remote), &plus("/", &row.branch));
        let settled = cached
            && !row.oid.is_empty()
            && refs.push == full
            && refs.push_track != "gone"
            && track(&refs.push_track).ahead == 0;
        row.unpushed = None;
        if settled {
            row.unpushed = Some(0)
        } else if out_ok {
            let outside = rev_set(out_bytes, out_total, true);
            cut |= outside.cut;
            row.unpushed = Some(outside.count);
            unpushed = outside.oids
        }
    }
    Sets {
        sync: row,
        unpushed,
        incoming,
        truncated: cut,
    }
}
fn related(head: &str, row: &Sync, base: &str, shown: &[u8]) -> Vec<Tip> {
    let mut out = vec![Tip {
        name: "HEAD".into(),
        oid: head.into(),
    }];
    if !row.upstream_oid.is_empty() && row.upstream_oid != head {
        out.push(Tip {
            name: row.upstream.clone(),
            oid: row.upstream_oid.clone(),
        })
    }
    if !row.oid.is_empty() && row.oid != head && row.oid != row.upstream_oid {
        out.push(Tip {
            name: plus(&plus(&row.remote, "/"), &row.branch),
            oid: row.oid.clone(),
        })
    }
    if !base.is_empty() {
        let raw = text_of(shown);
        let id = raw.trim();
        if is_oid(id) && id != head && id != row.oid && id != row.upstream_oid {
            out.push(Tip {
                name: base.into(),
                oid: id.into(),
            })
        }
    }
    out
}
