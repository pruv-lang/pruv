// LMAP-EL hand Rust: the decision half of src/backend/output-folder.ts at Lair 590e20c4 (the Pruv twin is root.pruv).
// The host does realpath / lstat / pathState / mkdir, keeps the PROBLEM / missingProblem texts and calls these
// between its fs steps; each staged fn returns one verdict code and the host stops on a non-GO code.
// Strings are UTF-8 &str read as bytes. An absent text ('' / undefined, which the TS treats alike with `x ?` or
// `x &&`) is ''.
use super::form;

// Verdict codes: GO (go on to the next stage), SKIP ({ skip: true }), PROBLEM ({ problem: PROBLEM }), MISSING
// ({ problem: missingProblem(outputRoot) }), PATH ({ path }), ASK (call isChatFolderRoot and then STAGE_CHAT_ROOT).
pub const GO: i64 = 0;
pub const SKIP: i64 = 1;
pub const PROBLEM: i64 = 2;
pub const MISSING: i64 = 3;
pub const PATH: i64 = 4;
pub const ASK: i64 = 5;
// prepare_verdict stages; any other stage (a thrown error) is PROBLEM.
pub const STAGE_CHAT_ROOT: i64 = 0;
pub const STAGE_BASE: i64 = 1;
pub const STAGE_PARENT: i64 = 2;
pub const STAGE_FOLDER: i64 = 3;
// Paths longer than this are outside every scope (withinPath cap; the copied join gives no length fact in Pruv).
const MAX_KEY: usize = 4000000;

// ------------------------------------------------------------------ copied from bench/l3/paths/hand/paths.rs (unchanged)
// lines 10-21 and 54-138: node:path posix join and resolve of an absolute path.
/// Path separator of one OS: '/' everywhere, '\' too on Windows.
pub fn is_sep(windows: bool, b: u8) -> bool {
    b == b'/' || (windows && b == b'\\')
}

/// End of the segment that starts at `i`: the next separator or the end.
pub fn seg_end(p: &[u8], windows: bool, i: usize) -> usize {
    let mut j = i;
    while j < p.len() && !is_sep(windows, p[j]) {
        j += 1;
    }
    j
}

fn is_dotdot(p: &[u8], a: usize, b: usize) -> bool {
    b - a == 2 && p[a] == b'.' && p[a + 1] == b'.'
}

/// normalizeString: the kept segments of `p` as [lo, hi) spans. '.' and empty segments drop; '..' pops the last kept
/// segment unless there is none or it is '..' itself, and then stays only when `above_root`.
fn norm_spans(p: &[u8], above_root: bool, lo: &mut Vec<usize>, hi: &mut Vec<usize>) {
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = lo.len();
            if k > 0 && !is_dotdot(p, lo[k - 1], hi[k - 1]) {
                lo.truncate(k - 1);
                hi.truncate(k - 1);
            } else if above_root {
                lo.push(i);
                hi.push(e);
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            lo.push(i);
            hi.push(e);
        }
        i = e + 1;
    }
}

fn push_spans(mut out: String, p: &str, lo: &[usize], hi: &[usize]) -> String {
    let mut k = 0;
    while k < lo.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[lo[k]..hi[k]]);
        k += 1;
    }
    out
}

/// posix.resolve of an absolute path: '/' and the normalized segments, no trailing '/'.
pub fn resolve_abs(p: &str) -> String {
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(p.as_bytes(), false, &mut lo, &mut hi);
    let out = String::from("/");
    push_spans(out, p, &lo, &hi)
}

/// posix.normalize.
pub fn normalize(p: &str) -> String {
    let b = p.as_bytes();
    if b.is_empty() {
        return String::from(".");
    }
    let abs = b[0] == b'/';
    let trailing = b[b.len() - 1] == b'/';
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    norm_spans(b, !abs, &mut lo, &mut hi);
    if lo.is_empty() {
        if abs {
            return String::from("/");
        }
        return String::from(if trailing { "./" } else { "." });
    }
    let out = if abs { String::from("/") } else { String::new() };
    let mut out = push_spans(out, p, &lo, &hi);
    if trailing {
        out.push('/');
    }
    out
}

/// posix.join(to, part) for a non-empty `part`.
pub fn join(to: &str, part: &str) -> String {
    if to.is_empty() {
        return normalize(part);
    }
    let mut joined = String::from(to);
    joined.push('/');
    joined.push_str(part);
    normalize(&joined)
}

// ------------------------------------------------------------------ constants (fixed tables as fns)
/// FOLDER_ENGINES (project-folders.ts:115) by code: 1 claude, 2 codex, 3 agy, 4 qwen, 5 opencode, 6 grok, 7 kiro;
/// the host maps any other engine string to 0.
pub fn folder_engine(code: i64) -> bool {
    code >= 1 && code <= 7
}

/// REQUEST_MODES (shared/contracts.ts:132) code of 'execute': 0 research, 1 plan, 2 execute.
pub fn mode_execute() -> i64 {
    2
}

// ------------------------------------------------------------------ path pieces
/// The byte end of the first `units` UTF-16 units of `s` (`s.slice(0, units)`). A 4-byte char is two units; one that
/// the cut would split (the TS keeps its lone high surrogate) is left out (KD-1).
pub fn utf16_cut(s: &str, units: usize) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let mut u = 0;
    while i < b.len() {
        let c = b[i];
        let (w, n) = if c < 0x80 { (1, 1) } else if c < 0xE0 { (2, 1) } else if c < 0xF0 { (3, 1) } else { (4, 2) };
        if u + n > units {
            return i;
        }
        i += w;
        u += n;
    }
    i
}

/// outputFolderPath (23): `join(root, 'Lair Outputs', `${createdAt.slice(0, 10)} ${sessionId.slice(0, 8)}`)`. One
/// builder for the last two parts, then the copied join (posix.join of three parts = join(root, 'b/c') since the
/// part is never empty).
pub fn output_folder_path(root: &str, session_id: &str, created_at: &str) -> String {
    let mut name = String::with_capacity(13 + 10 + 1 + 8 * 4);
    name.push_str("Lair Outputs/");
    name.push_str(&created_at[..utf16_cut(created_at, 10)]);
    name.push(' ');
    name.push_str(&session_id[..utf16_cut(session_id, 8)]);
    join(root, &name)
}

/// posix basename as a byte range: trailing '/' dropped, then the part after the last '/'. Returns the start; the end
/// is `base_end`.
fn base_end(p: &[u8]) -> usize {
    let mut e = p.len();
    while e > 1 && p[e - 1] == b'/' {
        e -= 1;
    }
    e
}

fn base_start(p: &[u8], e: usize) -> usize {
    let mut s = e;
    while s > 0 && p[s - 1] != b'/' {
        s -= 1;
    }
    s
}

/// `basename(a) === basename(b)`, compared in place.
fn same_base(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let (xe, ye) = (base_end(x), base_end(y));
    let (xs, ys) = (base_start(x, xe), base_start(y, ye));
    x[xs..xe] == y[ys..ye]
}

/// withinPath(root, path, true) with posix keys: resolve both (copied resolve_abs) and form::within_key. Only absolute
/// paths: a relative one would resolve against the cwd, the port says outside (KD-2).
pub fn within_path(root: &str, path: &str) -> bool {
    if root.is_empty() || root.as_bytes()[0] != b'/' || path.is_empty() || path.as_bytes()[0] != b'/' {
        return false;
    }
    if root.len() > MAX_KEY || path.len() > MAX_KEY {
        return false;
    }
    let a = resolve_abs(root);
    let b = resolve_abs(path);
    form::within_key(&a, &b, true, form::PathPlatform::Other)
}

/// overlaps (66): within either way, same allowed.
fn overlaps(left: &str, right: &str) -> bool {
    within_path(left, right) || within_path(right, left)
}

// ------------------------------------------------------------------ saveRootScope (16)
/// 0 none, 1 `join(outputRoot, 'Lair Outputs')`, 2 `join(worktreeRoot, '.lair-worktrees')` (worktrees.ts:24): the
/// first set scope that holds `path`.
pub fn save_root_scope(output_root: &str, worktree_root: &str, path: &str) -> i64 {
    if !output_root.is_empty() && within_path(&join(output_root, "Lair Outputs"), path) {
        return 1;
    }
    if !worktree_root.is_empty() && within_path(&join(worktree_root, ".lair-worktrees"), path) {
        return 2;
    }
    0
}

/// The scope path of a save_root_scope code ('' for 0).
pub fn scope_path(code: i64, output_root: &str, worktree_root: &str) -> String {
    if code == 1 {
        return join(output_root, "Lair Outputs");
    }
    if code == 2 {
        return join(worktree_root, ".lair-worktrees");
    }
    String::new()
}

// ------------------------------------------------------------------ prepareOutputFolder (91), staged
/// applies (76). `workspace` '' = null / undefined / ''.
pub fn applies(off: bool, workspace: &str, mode: i64, engine: i64, temporary: bool, terminal: bool, assistant: bool,
               participant: bool) -> bool {
    !off && !workspace.is_empty() && mode == mode_execute() && folder_engine(engine) && !temporary && !terminal
        && !assistant && !participant
}

/// inChatFolders (71): within `join(realRoot, 'Lair Chats')` or `join(realRoot, 'Lair 대화')` (chat-folder.ts:13/15).
fn in_chat_folders(real_root: &str, real_project: &str) -> bool {
    within_path(&join(real_root, "Lair Chats"), real_project) || within_path(&join(real_root, "Lair 대화"), real_project)
}

/// Lines 97-99 after the two realpaths: SKIP in chat folders; when the project is the root, ASK the host
/// (`chat_root` not 0 / 1) or SKIP / GO by its answer (1 / 0); else GO.
pub fn root_verdict(real_root: &str, real_project: &str, chat_root: i64) -> i64 {
    if in_chat_folders(real_root, real_project) {
        return SKIP;
    }
    if form::same_path(real_project, real_root, form::PathPlatform::Other) || real_project == real_root {
        if chat_root == 1 {
            return SKIP;
        }
        if chat_root == 0 {
            return GO;
        }
        return ASK;
    }
    GO
}

/// Line 104: keep the previous folder when it is set, has the expected basename and the host found it sound. The
/// host may call with `sound` true first and run its fs check only on a true answer (the TS runs it last).
pub fn keep_previous(previous: &str, expected: &str, sound: bool) -> bool {
    !previous.is_empty() && same_base(previous, expected) && sound
}

/// One flag stage. STAGE_CHAT_ROOT: the isChatFolderRoot answer (SKIP / GO). STAGE_BASE (106): without a kept
/// folder a base that is not sound is MISSING when outputRoot is set, else PROBLEM. STAGE_PARENT (117) / STAGE_FOLDER
/// (119): the made folder is sound -> GO / PATH, else PROBLEM. Any other stage (the catch, 121) is PROBLEM.
pub fn prepare_verdict(stage: i64, keep: bool, flag: bool, output_root: &str) -> i64 {
    if stage == STAGE_CHAT_ROOT {
        return if flag { SKIP } else { GO };
    }
    if stage == STAGE_BASE {
        if !keep && !flag {
            return if output_root.is_empty() { PROBLEM } else { MISSING };
        }
        return GO;
    }
    if stage == STAGE_PARENT {
        return if flag { GO } else { PROBLEM };
    }
    if stage == STAGE_FOLDER {
        return if flag { PATH } else { PROBLEM };
    }
    PROBLEM
}

/// Lines 108-113 on the real paths: PROBLEM when the expected folder overlaps the data folder; SKIP when it overlaps
/// the project, the origin ('' = none) or an extra folder, in that order; then PATH for a kept folder, else GO.
pub fn overlap_verdict(expected_real: &str, real_data: &str, real_project: &str, real_origin: &str,
                       real_extras: &Vec<String>, keep: bool) -> i64 {
    if overlaps(expected_real, real_data) {
        return PROBLEM;
    }
    if overlaps(expected_real, real_project) {
        return SKIP;
    }
    if !real_origin.is_empty() && overlaps(expected_real, real_origin) {
        return SKIP;
    }
    let mut k = 0;
    while k < real_extras.len() {
        if overlaps(expected_real, &real_extras[k]) {
            return SKIP;
        }
        k += 1;
    }
    if keep { PATH } else { GO }
}

// ------------------------------------------------------------------ runFoldersOf (135)
/// `list.length ? list : undefined` for a defined execution (LG-11 flag entry).
pub fn run_folders_some(folders: &Vec<String>, output: &str) -> bool {
    !folders.is_empty() || !output.is_empty()
}

/// A Vec<String> entry as a new String.
fn copy_text(s: &str) -> String {
    String::from(s)
}

/// The folders, then the output folder when set.
pub fn run_folders(folders: &Vec<String>, output: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.reserve(folders.len() + 1);
    let mut k = 0;
    while k < folders.len() {
        out.push(copy_text(&folders[k]));
        k += 1;
    }
    if !output.is_empty() {
        out.push(String::from(output));
    }
    out
}

// ------------------------------------------------------------------ delegationBase (145), previousOutputFolder (153)
/// The previous folder is the base when it is this session's own (basename of `outputFolderPath('', id, createdAt)`)
/// and holds the target; else the host uses the project path.
pub fn delegation_base_own(previous: &str, session_id: &str, created_at: &str, target: &str) -> bool {
    if previous.is_empty() {
        return false;
    }
    let own = output_folder_path("", session_id, created_at);
    same_base(previous, &own) && within_path(previous, target)
}

/// The index of the last turn whose outputFolder is set ('' = none), or -1.
pub fn previous_output_index(folders: &Vec<String>) -> i64 {
    let mut k = folders.len();
    while k > 0 {
        if !folders[k - 1].is_empty() {
            return (k - 1) as i64;
        }
        k -= 1;
    }
    -1
}
