// LMAP-EV hand Rust: Lair 5ee126a9 src/host/data-lock.ts (decision half), written as a Rust programmer would:
// per-field i64 code params (README "Entries"), one refusal code per wire key, the host does the fs / process reads,
// throws and writes. Same pub fns in the same order as root.pruv.

// JSON kind codes (host): absent 0, null 1, bool 2, number 3, string 4, array 5, object 6
const K_ABSENT: i64 = 0;
const K_BOOL: i64 = 2;
const K_NUM: i64 = 3;
const K_STR: i64 = 4;
const K_ARR: i64 = 5;
const K_OBJ: i64 = 6;
// errno codes (host): 0 none, 1 ENOENT / ESRCH, 2 other
const E_NONE: i64 = 0;
const E_GONE: i64 = 1;
// presence
const ABSENT: i64 = 0;
const ALIVE: i64 = 1;
const UNKNOWN: i64 = 2;
// verdicts (README "Codes")
const OK: i64 = 0;
const NULL: i64 = 1;
const META_READ_FAILED: i64 = 10;
const META_SYMLINK: i64 = 11;
const FILE_NOT_REGULAR: i64 = 12;
const FILE_LINKS: i64 = 13;
const FILE_MODE: i64 = 14;
const UNIX_USER: i64 = 15;
const FILE_OWNER: i64 = 16;
const META_FORMAT: i64 = 17;
const META_RELEASED_AT: i64 = 18;
const META_HELPER: i64 = 19;
const META_BACKEND: i64 = 20;
const META_CLEANUP: i64 = 21;
const META_CHILDREN: i64 = 22;
const META_CHILD: i64 = 23;
const PATH_EMPTY: i64 = 30;
const DIR_NOT_FOUND: i64 = 31;
const DIR_STAT_FAILED: i64 = 32;
const DIR_NOT_DIRECTORY: i64 = 33;
const PATH_SYMLINK: i64 = 34;
const INPUT_PATH_FAILED: i64 = 35;
const DIR_OWNER: i64 = 37;
const DIR_MODE: i64 = 38;
const NOT_LOCAL_FS: i64 = 39;
const FS_CHECK_FAILED: i64 = 40;
const START_TIME_UNKNOWN: i64 = 50;
const IN_USE: i64 = 51;
const OWNER_UNKNOWN: i64 = 52;
const CHILD_ALIVE: i64 = 53;
const CHILD_UNKNOWN: i64 = 54;
// poll codes
const POLL_NO_ENTRY: i64 = 0;
const POLL_FORGET: i64 = 1;
const POLL_REPORT: i64 = 2;
const POLL_WAIT: i64 = 3;

fn is_hex(b: u8) -> bool {
    b.is_ascii_digit() || (b'a'..=b'f').contains(&b) || (b'A'..=b'F').contains(&b)
}

// HOST_ID (l24): /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
pub fn host_id_ok(text: &str) -> bool {
    let t = text.as_bytes();
    if t.len() != 36 {
        return false;
    }
    let mut k = 0;
    while k < 36 {
        let b = t[k];
        if k == 8 || k == 13 || k == 18 || k == 23 {
            if b != b'-' {
                return false;
            }
        } else if !is_hex(b) {
            return false;
        }
        k += 1;
    }
    true
}

// assertRegularFile (l158)
pub fn regular_code(mode: i64, nlink: i64, want: i64, uid_known: bool, uid: i64, me: i64) -> i64 {
    if mode & 0o170000 != 0o100000 {
        return FILE_NOT_REGULAR;
    }
    if nlink != 1 {
        return FILE_LINKS;
    }
    if mode & 0o777 != want {
        return FILE_MODE;
    }
    if !uid_known {
        return UNIX_USER;
    }
    if uid != me {
        return FILE_OWNER;
    }
    OK
}

// assertLocalFilesystem (l167): the network set of l172
pub fn local_fs_ok(linux: bool, type_known: bool, fs_type: i64) -> bool {
    if !linux || !type_known {
        return true;
    }
    !(fs_type == 0x6969 || fs_type == 0xff534d42 || fs_type == 0x65735546 || fs_type == 0x6e667364)
}

fn space(b: u8) -> bool {
    b == b' ' || (9..=13).contains(&b)
}

// `!input.trim()` (l181), ASCII whitespace (KD-1)
fn blank(input: &str) -> bool {
    let t = input.as_bytes();
    let mut k = 0;
    while k < t.len() {
        if !space(t[k]) {
            return false;
        }
        k += 1;
    }
    true
}

// `path === input || path === input.replace(/\/+$/, '')` (l195)
fn path_same(path: &str, input: &str) -> bool {
    let p = path.as_bytes();
    let t = input.as_bytes();
    if p.len() == t.len() && p == t {
        return true;
    }
    let mut n = t.len();
    while n > 0 && t[n - 1] == b'/' {
        n -= 1;
    }
    if p.len() != n {
        return false;
    }
    let mut k = 0;
    while k < n {
        if p[k] != t[k] {
            return false;
        }
        k += 1;
    }
    true
}

// resolveDataDirectory (l180) with assertSameOwner (l149) and assertLocalFilesystem (l167)
pub fn resolve_code(input: &str, real_ok: bool, path: &str, stat_ok: bool, is_dir: bool, is_link: bool, input_stat_ok: bool,
    input_link: bool, uid_known: bool, uid: i64, me: i64, mode: i64, statfs_ok: bool, linux: bool, type_known: bool,
    fs_type: i64) -> i64 {
    if blank(input) {
        return PATH_EMPTY;
    }
    if !real_ok {
        return DIR_NOT_FOUND;
    }
    if !stat_ok {
        return DIR_STAT_FAILED;
    }
    if !is_dir || is_link {
        return DIR_NOT_DIRECTORY;
    }
    if !path_same(path, input) {
        if !input_stat_ok {
            return INPUT_PATH_FAILED;
        }
        if input_link {
            return PATH_SYMLINK;
        }
    }
    if !uid_known {
        return UNIX_USER;
    }
    if uid != me {
        return DIR_OWNER;
    }
    if mode & 0o777 != 0o700 {
        return DIR_MODE;
    }
    if !statfs_ok {
        return FS_CHECK_FAILED;
    }
    if !local_fs_ok(linux, type_known, fs_type) {
        return NOT_LOCAL_FS;
    }
    OK
}

// readMetadata l220-227: terminalHelper, status code 0..3 (starting, running, stopping, unconfirmed) or -1
pub fn helper_ok(kind: i64, id: i64, recorded: i64, pid: i64, start: i64, boot: i64, status: i64) -> bool {
    if kind == K_ABSENT {
        return true;
    }
    kind == K_OBJ && id == K_STR && recorded == K_STR && pid == K_NUM && start == K_STR && boot == K_STR
        && (0..=3).contains(&status)
}

// readMetadata l228-234: backendProcess
pub fn backend_ok(kind: i64, id: i64, recorded: i64, pid: i64, start: i64, boot: i64) -> bool {
    if kind == K_ABSENT {
        return true;
    }
    kind == K_OBJ && id == K_STR && recorded == K_STR && pid == K_NUM && start == K_STR && boot == K_STR
}

// readMetadata l235-240: lastCleanup
pub fn cleanup_ok(kind: i64, at: i64, confirmed: i64, remaining: i64, reasons: i64) -> bool {
    if kind == K_ABSENT {
        return true;
    }
    kind == K_OBJ && at == K_STR && confirmed == K_BOOL && remaining == K_ARR && reasons == K_ARR
}

// readMetadata l241-248: children
pub fn children_code(kind: i64, child: &[i64], pid: &[i64], start: &[i64]) -> i64 {
    if kind == K_ABSENT {
        return OK;
    }
    if kind != K_ARR {
        return META_CHILDREN;
    }
    let mut i = 0;
    while i < child.len() {
        if child[i] != K_OBJ || pid[i] != K_NUM || start[i] != K_STR {
            return META_CHILD;
        }
        i += 1;
    }
    OK
}

// readMetadata (l208): stat_err / read_err are errno codes, `regular` is regular_code, the block results are the
// *_ok / children_code results of the same record.
pub fn metadata_code(stat_err: i64, is_link: bool, regular: i64, read_err: i64, parsed_ok: bool, version_one: bool,
    pid: i64, start: i64, nonce_kind: i64, nonce: &str, acquired: i64, released: i64, helper: bool, backend: bool,
    cleanup: bool, children: i64) -> i64 {
    if stat_err != E_NONE {
        return if stat_err == E_GONE { NULL } else { META_READ_FAILED };
    }
    if is_link {
        return META_SYMLINK;
    }
    if regular != OK {
        return regular;
    }
    if read_err != E_NONE {
        return if read_err == E_GONE { NULL } else { META_READ_FAILED };
    }
    if !parsed_ok {
        return META_READ_FAILED;
    }
    if !version_one || pid != K_NUM || start != K_STR || nonce_kind != K_STR || acquired != K_STR || !host_id_ok(nonce) {
        return META_FORMAT;
    }
    if released != K_ABSENT && released != K_STR {
        return META_RELEASED_AT;
    }
    if !helper {
        return META_HELPER;
    }
    if !backend {
        return META_BACKEND;
    }
    if !cleanup {
        return META_CLEANUP;
    }
    children
}

// probeProcess (l269); `kill` is the errno code of process.kill(pid, 0)
pub fn probe_code(pid: i64, kill: i64, observed_known: bool, observed: &str, start: &str) -> i64 {
    if pid <= 0 {
        return ABSENT;
    }
    if kill != E_NONE {
        return if kill == E_GONE { ABSENT } else { UNKNOWN };
    }
    if !observed_known {
        return UNKNOWN;
    }
    if observed == start { ALIVE } else { ABSENT }
}

// processAlive (l287)
pub fn process_alive(pid: i64, kill: i64, observed_known: bool, observed: &str, start: &str) -> bool {
    probe_code(pid, kill, observed_known, observed, start) == ALIVE
}

// probeTerminalHelper (l296); `unknown` is UNKNOWN_ID
pub fn helper_code(pid: i64, now_boot: &str, entry_boot: &str, kill: i64, entry_start: &str, observed_known: bool,
    observed: &str, unknown: &str) -> i64 {
    if pid <= 0 {
        return ABSENT;
    }
    if now_boot != unknown && entry_boot != unknown && now_boot != entry_boot {
        return ABSENT;
    }
    if kill == E_GONE {
        return ABSENT;
    }
    let blocked = kill != E_NONE;
    if entry_start == unknown {
        return UNKNOWN;
    }
    if !observed_known {
        return UNKNOWN;
    }
    if observed != entry_start {
        return ABSENT;
    }
    if now_boot == unknown || entry_boot == unknown {
        return UNKNOWN;
    }
    if blocked { UNKNOWN } else { ALIVE }
}

// helperBlockMessage (l317): 1 still running, 2 not confirmed
pub fn block_code(presence: i64) -> i64 {
    if presence == ALIVE { 1 } else { 2 }
}

// the children loops of verifyPreviousOwner (l336), assertNoRegisteredChildrenSurvive (l540), release (l490)
pub fn children_survive(presence: &[i64]) -> i64 {
    let mut i = 0;
    while i < presence.len() {
        if presence[i] == ALIVE {
            return CHILD_ALIVE;
        }
        if presence[i] == UNKNOWN {
            return CHILD_UNKNOWN;
        }
        i += 1;
    }
    OK
}

// verifyPreviousOwner (l323); `owner` is probe_code of the record's pid / startId, `children` the children's
pub fn previous_code(has_meta: bool, self_known: bool, self_start: &str, meta_pid: i64, my_pid: i64, meta_start: &str,
    released_present: bool, released: &str, owner: i64, children: &[i64]) -> i64 {
    if !has_meta {
        return OK;
    }
    if !self_known || self_start.is_empty() {
        return START_TIME_UNKNOWN;
    }
    if meta_pid == my_pid && meta_start == self_start {
        return OK;
    }
    let presence = if released_present && !released.is_empty() { ABSENT } else { owner };
    if presence == ALIVE {
        return IN_USE;
    }
    if presence == UNKNOWN {
        return OWNER_UNKNOWN;
    }
    children_survive(children)
}

// buildMetadata (l405): 1 nonce kept, 2 children, 4 terminalHelper, 8 lastCleanup, 16 backendProcess; -50 startTimeUnknown
pub fn carry_mask(has_prev: bool, self_known: bool, self_start: &str, prev_pid: i64, my_pid: i64, prev_start: &str,
    children: bool, helper: bool, cleanup: bool, backend: bool) -> i64 {
    if !self_known || self_start.is_empty() {
        return -START_TIME_UNKNOWN;
    }
    let same = has_prev && prev_pid == my_pid && prev_start == self_start;
    let mut mask = 0;
    if same {
        mask += 1;
    }
    if same && children {
        mask += 2;
    }
    if has_prev && helper {
        mask += 4;
    }
    if has_prev && cleanup {
        mask += 8;
    }
    if has_prev && backend {
        mask += 16;
    }
    mask
}

// one poll of checkPreviousBackend (l519)
pub fn poll_code(has_entry: bool, presence: i64, now: i64, deadline: i64) -> i64 {
    if !has_entry {
        return POLL_NO_ENTRY;
    }
    if presence == ABSENT {
        return POLL_FORGET;
    }
    if now >= deadline {
        return POLL_REPORT;
    }
    POLL_WAIT
}

// forgetPreviousBackend (l535)
pub fn forget_ok(present: bool, current: &str, entry: &str) -> bool {
    present && current == entry
}
