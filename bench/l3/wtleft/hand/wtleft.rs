// LMAP-UQ hand Rust: Lair b5bfc4fc3 src/backend/worktrees.ts, the pure leftovers: worktreeDirName, the porcelain list parse,
// the branch name pre-checks, the branch list parse, the copy / start / notice texts and key picks, worktreeEnv, the setup log
// tail and the port group pick. Bytes are walked as `u8` with `usize` positions; UTF-16 `.length` / `.slice` counts are taken
// from UTF-8 (a cut that would split a pair drops the whole char: KD-1).

// Byte length of a JS white space / line terminator char starting at k, 0 if none (bench/l3/gatepaths, unchanged).
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

// Byte length of a JS white space / line terminator char ending at hi (lo < hi), 0 if none.
fn space_before(t: &[u8], lo: usize, hi: usize) -> usize {
    let c = t[hi - 1];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if hi - lo >= 2 && t[hi - 2] == 194 && c == 160 { return 2; }
    if hi - lo >= 3 {
        let (a, d) = (t[hi - 3], t[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226 && d == 128 && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        { return 3; }
    }
    0
}

// JS `trim()`
fn js_trimmed(text: &str) -> &str {
    let t = text.as_bytes();
    let mut lo = 0;
    while lo < t.len() {
        let w = space_at(t, lo);
        if w == 0 { break; }
        lo += w;
    }
    let mut hi = t.len();
    while hi > lo {
        let w = space_before(t, lo, hi);
        if w == 0 { break; }
        hi -= w;
    }
    &text[lo..hi]
}

// the first index in lo..hi that is not JS white space (hi when all of it is)
fn trim_start(t: &str, lo: usize, hi: usize) -> usize {
    let b = t.as_bytes();
    let mut a = lo;
    while a < hi {
        let w = space_at(b, a);
        if w == 0 { break; }
        if w > hi - a { break; }
        a += w;
    }
    a
}

// the end of lo..hi without trailing JS white space (not before lo)
fn trim_end(t: &str, lo: usize, hi: usize) -> usize {
    let b = t.as_bytes();
    let mut z = hi;
    while z > lo {
        let w = space_before(b, lo, z);
        if w == 0 { break; }
        z -= w;
    }
    z
}

fn push_range(out: &mut String, t: &str, lo: usize, hi: usize) {
    if lo < hi {
        out.push_str(&t[lo..hi]);
    }
}

fn own(text: &str) -> String {
    text.to_string()
}

// the whole text appended
fn add(out: &mut String, t: &str) {
    out.push_str(t);
}

// the decimal text of a count appended
fn add_num(out: &mut String, n: usize) {
    out.push_str(&n.to_string());
}

// `s.startsWith(lit)` at byte i
fn has_at(s: &str, i: usize, lit: &str) -> bool {
    let b = s.as_bytes();
    let l = lit.as_bytes();
    if l.len() > b.len() - i {
        return false;
    }
    let mut k = 0;
    while k < l.len() {
        if b[i + k] != l[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn same(a: &str, b: &str) -> bool {
    a == b
}

// the UTF-16 length (`.length`) of a UTF-8 text
fn units_of(s: &str) -> usize {
    let mut n = 0;
    for &b in s.as_bytes() {
        if b < 128 || b >= 192 {
            n += 1;
            if b >= 240 {
                n += 1;
            }
        }
    }
    n
}

// the end index of `s.slice(0, max)` of the text lo..hi in UTF-16 units; a cut that would split a surrogate pair drops the
// whole char (KD-1)
fn cut_units(t: &str, lo: usize, hi: usize, max: usize) -> usize {
    let b = t.as_bytes();
    let mut i = lo;
    let mut u = 0;
    while i < hi {
        let c = b[i];
        let mut w = 1;
        let mut l = 1;
        if c >= 240 {
            w = 2;
            l = 4;
        } else if c >= 224 {
            l = 3;
        } else if c >= 128 {
            l = 2;
        }
        if u + w > max {
            break;
        }
        if l > hi - i {
            l = hi - i;
        }
        u += w;
        i += l;
    }
    i
}

// `s.slice(0, max)`
fn clipped(t: &str, max: usize) -> String {
    let mut out = String::new();
    push_range(&mut out, t, 0, cut_units(t, 0, t.len(), max));
    out
}

// `s.slice(0, max)` of the text lo..hi
fn clipped_range(t: &str, lo: usize, hi: usize, max: usize) -> String {
    let mut out = String::new();
    push_range(&mut out, t, lo, cut_units(t, lo, hi, max));
    out
}

// the index of the next '\n' at or after `from`, or the text length
fn find_nl(t: &str, from: usize) -> usize {
    let b = t.as_bytes();
    let mut i = from;
    while i < b.len() && b[i] != 10 {
        i += 1;
    }
    i
}

// the end of the line that starts at `start` and stops at the '\n' at `nl` (split(/\r?\n/): one '\r' before the '\n' goes too)
fn line_stop(t: &str, start: usize, nl: usize) -> usize {
    if nl < t.len() && nl > start && t.as_bytes()[nl - 1] == 13 {
        return nl - 1;
    }
    nl
}

// the index of the first byte `b` in from..to, or `to`
fn seek_byte(t: &str, from: usize, to: usize, b: u8) -> usize {
    let bytes = t.as_bytes();
    let mut i = from;
    while i < to {
        if bytes[i] == b {
            return i;
        }
        i += 1;
    }
    to
}

// the bytes lo..hi of `t` are the text `b`
fn range_is(t: &str, lo: usize, hi: usize, b: &str) -> bool {
    &t.as_bytes()[lo..hi] == b.as_bytes()
}

// `ports` holds `x`
fn has_port(ports: &[usize], x: usize) -> bool {
    let mut i = 0;
    while i < ports.len() {
        if ports[i] == x {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- worktreeDirName (worktrees.ts:229)
// `realFolderName(basename).slice(0, 20)`: the first realFolderName pass and the second one stay with the host (wsfolder)
pub fn cut_name(name: &str) -> String {
    clipped(name, 20)
}

// `${name}-${id.replace(/-/g, '').slice(0, 8)}` with the name already through both passes
pub fn dir_name(name: &str, id: &str) -> String {
    let mut plain = String::with_capacity(id.len());
    for c in id.chars() {
        if c != '-' {
            plain.push(c);
        }
    }
    let mut out = String::with_capacity(name.len() + 9 + id.len());
    push_range(&mut out, name, 0, name.len());
    push_range(&mut out, "-", 0, 1);
    push_range(&mut out, &plain, 0, cut_units(&plain, 0, plain.len(), 8));
    out
}

// ---------------------------------------------------------------- listGitWorktrees (worktrees.ts:240)
pub struct Listed { pub path: String, pub head: Option<String>, pub branch: Option<String> }

pub fn parse_worktrees(out: &str) -> Vec<Listed> {
    let mut list: Vec<Listed> = Vec::new();
    let mut have = false;
    let mut path = String::new();
    let mut head: Option<String> = None;
    let mut branch: Option<String> = None;
    let mut start = 0;
    loop {
        let nl = find_nl(out, start);
        let stop = line_stop(out, start, nl);
        if has_at(out, start, "worktree ") && start + 9 <= stop {
            if have {
                list.push(Listed { path, head, branch });
            }
            have = true;
            path = own(&out[start + 9..stop]);
            head = None;
            branch = None;
        } else if have && start + 5 <= stop && has_at(out, start, "HEAD ") {
            head = Some(own(&out[start + 5..stop]));
        } else if have && start + 7 <= stop && has_at(out, start, "branch ") {
            let mut from = start + 7;
            if has_at(out, from, "refs/heads/") && from + 11 <= stop {
                from += 11;
            }
            branch = Some(own(&out[from..stop]));
        }
        if nl >= out.len() {
            break;
        }
        start = nl + 1;
    }
    if have {
        list.push(Listed { path, head, branch });
    }
    list
}

// ---------------------------------------------------------------- checkBranchName (worktrees.ts:1300)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NameErr { Empty, Bad, Dash, At }

pub fn branch_name_err(raw: &str) -> Option<NameErr> {
    let name = js_trimmed(raw);
    if name.is_empty() {
        return Some(NameErr::Empty);
    }
    if units_of(name) > 200 || name.as_bytes().contains(&0) {
        return Some(NameErr::Bad);
    }
    if name.as_bytes()[0] == 45 {
        return Some(NameErr::Dash);
    }
    let b = name.as_bytes();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == 64 && b[i + 1] == 123 {
            return Some(NameErr::At);
        }
        i += 1;
    }
    None
}

// `check.code !== 0 || check.out.trim() !== name` (code_ok = the host's `code === 0`)
pub fn check_rejects(code_ok: bool, out: &str, raw: &str) -> bool {
    !code_ok || js_trimmed(out) != js_trimmed(raw)
}

// `name.slice(0, 80)` of the trimmed name (the message argument)
pub fn name_arg(raw: &str) -> String {
    clipped(js_trimmed(raw), 80)
}

// ---------------------------------------------------------------- listBranches (worktrees.ts:1384)
pub struct Used { pub branch: String, pub dir: String }
pub struct Branch { pub name: String, pub current: bool, pub used_by: Option<String>, pub time: Option<String>, pub subject: Option<String> }

pub fn parse_branches(out: &str, head: &Option<String>, used: &[Used]) -> Vec<Branch> {
    let mut list: Vec<Branch> = Vec::new();
    let mut start = 0;
    loop {
        let nl = find_nl(out, start);
        let stop = line_stop(out, start, nl);
        if start + 11 <= stop && has_at(out, start, "refs/heads/") {
            let name_lo = start + 11;
            let t1 = seek_byte(out, name_lo, stop, 9);
            let after = if t1 < stop { t1 + 1 } else { t1 };
            let t2 = seek_byte(out, after, stop, 9);
            let mut time: Option<String> = None;
            let mut subject: Option<String> = None;
            if t1 < stop {
                if t1 + 1 < t2 {
                    let mut o = String::new();
                    push_range(&mut o, out, t1 + 1, t2);
                    time = Some(o);
                }
                if t2 < stop && t2 + 1 < stop {
                    subject = Some(clipped_range(out, t2 + 1, stop, 200));
                }
            }
            let mut dir: Option<String> = None;
            let mut k = 0;
            while k < used.len() {
                let u = &used[k];
                if range_is(out, name_lo, t1, &u.branch) {
                    dir = None;
                    if !u.dir.is_empty() {
                        dir = Some(own(&u.dir));
                    }
                }
                k += 1;
            }
            let mut current = false;
            if let Some(h) = head {
                current = range_is(out, name_lo, t1, h);
            }
            let mut name = String::new();
            push_range(&mut name, out, name_lo, t1);
            list.push(Branch { name, current, used_by: dir, time, subject });
        }
        if nl >= out.len() {
            break;
        }
        start = nl + 1;
    }
    list
}

// ---------------------------------------------------------------- copy / start / notice texts
// `n.toLocaleString('en-US')` of a whole number
pub fn group_digits(n: usize) -> String {
    let digits = n.to_string();
    let b = digits.as_bytes();
    let mut out = String::with_capacity(b.len() + b.len() / 3);
    let mut i = 0;
    while i < b.len() {
        if i > 0 && (b.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b[i] as char);
        i += 1;
    }
    out
}

#[derive(Clone, Copy)]
pub struct CopyCounts { pub included: i64, pub excluded: i64 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CopyWire { Started, StartedCounts }

// copyNoticeWire: the key (`copy` present or not)
pub fn copy_wire(copy: Option<CopyCounts>) -> CopyWire {
    match copy {
        Some(_) => CopyWire::StartedCounts,
        None => CopyWire::Started,
    }
}

// copyNotice (worktrees.ts:1074)
pub fn copy_notice(name: &str, copy: Option<CopyCounts>) -> String {
    let mut out = String::new();
    out.push_str("격리 복사본에서 시작했어 · ");
    out.push_str(name);
    if let Some(c) = copy {
        out.push_str("(파일 ");
        out.push_str(&group_digits(c.included.max(0) as usize));
        out.push_str("개 복사, ");
        out.push_str(&group_digits(c.excluded.max(0) as usize));
        out.push_str("개 뺌)");
    }
    out.push_str(". 복사본은 파일 작업을 나누는 것이지 보안 경계가 아니야. 원래 폴더에는 반영을 눌러야 들어가.");
    out
}

// startStateNote text (worktrees.ts:1123); the key is `startCompare` when `compare`, else `startRestored`
pub fn start_note(written: usize, deleted: usize, compare: bool) -> String {
    let mut out = String::new();
    if compare {
        out.push_str("그 요청 앞의 파일 상태(반영 ");
    } else {
        out.push_str("되돌린 파일 상태(반영 ");
    }
    out.push_str(&written.to_string());
    out.push_str("개 · 삭제 ");
    out.push_str(&deleted.to_string());
    if compare {
        out.push_str("개)를 이 작업트리에 만들었어. 비교는 이 상태를 기준으로 해.");
    } else {
        out.push_str("개)를 이 작업트리에 만들었어.");
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum IncludeKey { Copied, CopiedExisting, CopiedSkipped, CopiedDetail }

// the key pick of the `.worktreeinclude` copy note (worktrees.ts:1146)
pub fn include_key(existing: usize, skipped: usize) -> IncludeKey {
    if existing > 0 && skipped > 0 {
        IncludeKey::CopiedDetail
    } else if existing > 0 {
        IncludeKey::CopiedExisting
    } else if skipped > 0 {
        IncludeKey::CopiedSkipped
    } else {
        IncludeKey::Copied
    }
}

// the text of the `.worktreeinclude` copy note
pub fn include_note(copied: usize, existing: usize, skipped: usize) -> String {
    let mut out = String::new();
    out.push_str(".worktreeinclude 로 무시된 파일 ");
    out.push_str(&copied.to_string());
    out.push_str("개를 복사했어");
    if existing > 0 || skipped > 0 {
        out.push_str(" (");
        if existing > 0 {
            out.push_str("이미 있어 덮지 않은 ");
            out.push_str(&existing.to_string());
            out.push_str("개");
        }
        if existing > 0 && skipped > 0 {
            out.push_str(" · ");
        }
        if skipped > 0 {
            out.push_str("건너뛴 ");
            out.push_str(&skipped.to_string());
            out.push_str("개");
        }
        out.push(')');
    }
    out.push('.');
    out
}

// the text of the failed include copy note
pub fn failed_note(reason: &str) -> String {
    let mut out = String::new();
    out.push_str("무시된 파일을 복사하지 못했어. ");
    out.push_str(reason);
    out
}

// the setup command note: `started` = the host's `startSetup(..) === true`
pub fn setup_note(started: bool, reason: &str) -> String {
    let mut out = String::new();
    if started {
        out.push_str("준비 명령을 실행하고 있어. 끝나면 요청을 시작해.");
    } else {
        out.push_str("준비 명령을 시작하지 못했어. ");
        out.push_str(reason);
    }
    out
}

// firstLine (worktrees.ts:57): `text.trim().split(/\r?\n/).find(line => line.trim())?.trim() ?? ''`
pub fn first_line(text: &str) -> String {
    let t = js_trimmed(text);
    let n = t.len();
    let mut start = 0;
    while start <= n {
        let nl = find_nl(t, start);
        let stop = line_stop(t, start, nl);
        let lo = trim_start(t, start, stop);
        let hi = trim_end(t, lo, stop);
        if lo < hi {
            let mut o = String::new();
            push_range(&mut o, t, lo, hi);
            return o;
        }
        if nl >= n {
            break;
        }
        start = nl + 1;
    }
    String::new()
}

// `record.baseRef || record.baseOid.slice(0, 7)`
pub fn base_name(base_ref: &str, base_oid: &str) -> String {
    if !base_ref.is_empty() {
        return own(base_ref);
    }
    clipped(base_oid, 7)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NoticeKey { Started, StartedWithNotes, StartedAuto, StartedAutoWithNotes, StartedAutoUntitled, StartedAutoUntitledWithNotes }

// worktreeNoticeWire key pick (`extras` = number of tail notes)
pub fn notice_key(auto_title: &Option<String>, extras: usize) -> NoticeKey {
    match auto_title {
        None => if extras > 0 { NoticeKey::StartedWithNotes } else { NoticeKey::Started },
        Some(t) => {
            let titled = !first_line(t).is_empty();
            if extras > 0 {
                if titled { NoticeKey::StartedAutoWithNotes } else { NoticeKey::StartedAutoUntitledWithNotes }
            } else if titled {
                NoticeKey::StartedAuto
            } else {
                NoticeKey::StartedAutoUntitled
            }
        }
    }
}

// worktreeNotice (worktrees.ts:1169)
pub fn notice(branch: &str, base_ref: &str, base_oid: &str, auto_title: &Option<String>) -> String {
    let base = base_name(base_ref, base_oid);
    let mut head = String::new();
    head.push_str("새 작업트리에서 시작했어 · ");
    head.push_str(branch);
    head.push_str(" ← ");
    head.push_str(&base);
    head.push_str(". 작업트리는 파일 작업을 나누는 것이지 보안 경계가 아니야.");
    match auto_title {
        None => head,
        Some(t) => {
            let mut title = first_line(t);
            if title.is_empty() {
                title = own("제목 없는 대화");
            }
            let mut out = String::new();
            out.push_str("같은 저장소에 쓰는 대화(");
            out.push_str(&title);
            out.push_str(")가 있어 ");
            out.push_str(&head);
            out
        }
    }
}

// worktreeEnv (worktrees.ts:1185): the `LAIR_PORT` value
pub fn env_port(port: Option<usize>) -> Option<String> {
    port.map(|p| p.to_string())
}

// readSetupLog line tail (worktrees.ts:1290): `split(/\r?\n/).slice(-maxLines).join("\n")` (`slice(-0)` keeps every line)
pub fn tail_lines(text: &str, max: usize) -> String {
    let mut total = 1;
    let mut i = 0;
    let b = text.as_bytes();
    while i < b.len() {
        if b[i] == 10 {
            total += 1;
        }
        i += 1;
    }
    let skip = if max == 0 || max >= total { 0 } else { total - max };
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    let mut n = 0;
    loop {
        let nl = find_nl(text, start);
        if n >= skip {
            if n > skip {
                push_range(&mut out, "\n", 0, 1);
            }
            push_range(&mut out, text, start, line_stop(text, start, nl));
        }
        n += 1;
        if nl >= text.len() {
            break;
        }
        start = nl + 1;
    }
    out
}

// ---------------------------------------------------------------- allocatePort group pick (worktrees.ts:322)
// `claims` / `used`: first ports of claimed groups and of live records; `free[n]`: the host's probe answer for group n
// (all ten ports free); a group past the end of `free` counts as taken
pub fn port_pick(claims: &[usize], used: &[usize], free: &[bool]) -> Option<usize> {
    let mut n = 0;
    while n < 1000 {
        let first = 4100 + n * 10;
        if !has_port(claims, first) && !has_port(used, first) && n < free.len() && free[n] {
            return Some(first);
        }
        n += 1;
    }
    None
}
