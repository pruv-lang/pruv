// LMAP-EL hand Rust: the decision half of src/backend/output-folder.ts at Lair dc75b4738 (the Pruv twin is root.pruv).
// The host does realpath / lstat / pathState / mkdir, keeps the PROBLEM / missingProblem texts and calls these
// between its fs steps; each staged fn returns a Verdict and the host stops on anything but Go.
// An optional text of the TS is an Option; '' acts as absent too, as `x ?` / `x &&` do there (KD-5).
use super::form;

// ENGINE_IDS, in its order (as bench/l3/threadslot)
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
// REQUEST_MODES, in its order
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RequestMode { Research, Plan, Execute }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RootScope { Output, Worktree }
// Go: go on to the next stage. Skip: { skip: true }. Problem: { problem: PROBLEM }. Missing: { problem:
// missingProblem(outputRoot) }. Path: { path }. Ask: call isChatFolderRoot, then Stage::ChatRoot.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Verdict { Go, Skip, Problem, Missing, Path, Ask }
// The staged steps of prepareOutputFolder; Caught is its catch.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage { ChatRoot, Base, Parent, Folder, Caught }
// Paths longer than this are outside every scope (withinPath cap; the copied join gives no length fact in Pruv).
const MAX_KEY: usize = 4000000;

// ------------------------------------------------------------------ copied from bench/l3/paths/hand/paths.rs at main
// f07ff331 (unchanged), lines 10-22 and 55-140: node:path posix join and resolve of an absolute path.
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

/// A kept path segment `[lo, hi)`.
#[derive(Clone, Copy)]
pub struct Span {
    pub lo: usize,
    pub hi: usize,
}

/// normalizeString: the kept segments of `p`. '.' and empty segments drop; '..' pops the last kept segment unless
/// there is none or it is '..' itself, and then stays only when `above_root`.
fn norm_spans(p: &[u8], above_root: bool) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut i = 0;
    while i <= p.len() {
        let e = seg_end(p, false, i);
        if is_dotdot(p, i, e) {
            let k = spans.len();
            if k > 0 && !is_dotdot(p, spans[k - 1].lo, spans[k - 1].hi) {
                spans.truncate(k - 1);
            } else if above_root {
                spans.push(Span { lo: i, hi: e });
            }
        } else if e > i && !(e - i == 1 && p[i] == b'.') {
            spans.push(Span { lo: i, hi: e });
        }
        i = e + 1;
    }
    spans
}

/// The spans joined by '/', appended to out.
fn push_spans(mut out: String, p: &str, spans: &[Span]) -> String {
    let mut k = 0;
    while k < spans.len() {
        if k > 0 {
            out.push('/');
        }
        out.push_str(&p[spans[k].lo..spans[k].hi]);
        k += 1;
    }
    out
}

/// posix.resolve of an absolute path: '/' and the normalized segments, no trailing '/'.
pub fn resolve_abs(p: &str) -> String {
    let spans = norm_spans(p.as_bytes(), false);
    let out = String::from("/");
    push_spans(out, p, &spans)
}

/// posix.normalize.
pub fn normalize(p: &str) -> String {
    let b = p.as_bytes();
    if b.is_empty() {
        return String::from(".");
    }
    let abs = b[0] == b'/';
    let trailing = b[b.len() - 1] == b'/';
    let spans = norm_spans(b, !abs);
    if spans.is_empty() {
        if abs {
            return String::from("/");
        }
        return String::from(if trailing { "./" } else { "." });
    }
    let out = if abs { String::from("/") } else { String::new() };
    let mut out = push_spans(out, p, &spans);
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
/// FOLDER_ENGINES (project-folders.ts:115); the host passes None for an engine string it does not know.
pub fn folder_engine(engine: Option<Engine>) -> bool {
    match engine {
        None => false,
        Some(e) => e != Engine::Gemini && e != Engine::Copilot && e != Engine::Cursor,
    }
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
/// The first set scope that holds `path`: `join(outputRoot, 'Lair Outputs')`, then `join(worktreeRoot,
/// '.lair-worktrees')`.
pub fn save_root_scope(output_root: Option<&str>, worktree_root: Option<&str>, path: &str) -> Option<RootScope> {
    if let Some(root) = output_root {
        if !root.is_empty() && within_path(&join(root, "Lair Outputs"), path) {
            return Some(RootScope::Output);
        }
    }
    if let Some(tree) = worktree_root {
        if !tree.is_empty() && within_path(&join(tree, ".lair-worktrees"), path) {
            return Some(RootScope::Worktree);
        }
    }
    None
}

/// The path of a scope under its own root.
pub fn scope_path(scope: RootScope, root: &str) -> String {
    match scope {
        RootScope::Output => join(root, "Lair Outputs"),
        RootScope::Worktree => join(root, ".lair-worktrees"),
    }
}

// ------------------------------------------------------------------ prepareOutputFolder (91), staged
/// applies (76).
pub fn applies(off: bool, workspace: Option<&str>, mode: RequestMode, engine: Option<Engine>, temporary: bool,
               terminal: bool, assistant: bool, participant: bool) -> bool {
    let has_workspace = match workspace {
        Some(path) => !path.is_empty(),
        None => false,
    };
    !off && has_workspace && mode == RequestMode::Execute && folder_engine(engine) && !temporary && !terminal
        && !assistant && !participant
}

/// inChatFolders (71): within `join(realRoot, 'Lair Chats')` or `join(realRoot, 'Lair 대화')` (chat-folder.ts:13/15).
fn in_chat_folders(real_root: &str, real_project: &str) -> bool {
    within_path(&join(real_root, "Lair Chats"), real_project) || within_path(&join(real_root, "Lair 대화"), real_project)
}

/// Lines 97-99 after the two realpaths: Skip in chat folders; when the project is the root, Ask the host
/// (`chat_root` None) or Skip / Go by its answer; else Go.
pub fn root_verdict(real_root: &str, real_project: &str, chat_root: Option<bool>) -> Verdict {
    if in_chat_folders(real_root, real_project) {
        return Verdict::Skip;
    }
    if form::same_path(real_project, real_root, form::PathPlatform::Other) || real_project == real_root {
        return match chat_root {
            Some(true) => Verdict::Skip,
            Some(false) => Verdict::Go,
            None => Verdict::Ask,
        };
    }
    Verdict::Go
}

/// Line 104: keep the previous folder when it is set, has the expected basename and the host found it sound. The
/// host may call with `sound` true first and run its fs check only on a true answer (the TS runs it last).
pub fn keep_previous(previous: Option<&str>, expected: &str, sound: bool) -> bool {
    match previous {
        Some(folder) => !folder.is_empty() && same_base(folder, expected) && sound,
        None => false,
    }
}

/// One flag stage. ChatRoot: the isChatFolderRoot answer (Skip / Go). Base (106): without a kept folder a base that
/// is not sound is Missing when outputRoot is set, else Problem. Parent (117) / Folder (119): the made folder is
/// sound -> Go / Path, else Problem. Caught (121) is Problem.
pub fn prepare_verdict(stage: Stage, keep: bool, flag: bool, output_root: Option<&str>) -> Verdict {
    match stage {
        Stage::ChatRoot => {
            if flag { Verdict::Skip } else { Verdict::Go }
        }
        Stage::Base => {
            if !keep && !flag {
                if let Some(root) = output_root {
                    if !root.is_empty() {
                        return Verdict::Missing;
                    }
                }
                return Verdict::Problem;
            }
            Verdict::Go
        }
        Stage::Parent => {
            if flag { Verdict::Go } else { Verdict::Problem }
        }
        Stage::Folder => {
            if flag { Verdict::Path } else { Verdict::Problem }
        }
        Stage::Caught => Verdict::Problem,
    }
}

/// Lines 108-113 on the real paths: Problem when the expected folder overlaps the data folder; Skip when it overlaps
/// the project, the origin or an extra folder, in that order; then Path for a kept folder, else Go.
pub fn overlap_verdict(expected_real: &str, real_data: &str, real_project: &str, real_origin: Option<&str>,
                       real_extras: &[String], keep: bool) -> Verdict {
    if overlaps(expected_real, real_data) {
        return Verdict::Problem;
    }
    if overlaps(expected_real, real_project) {
        return Verdict::Skip;
    }
    if let Some(origin) = real_origin {
        if !origin.is_empty() && overlaps(expected_real, origin) {
            return Verdict::Skip;
        }
    }
    let mut k = 0;
    while k < real_extras.len() {
        if overlaps(expected_real, &real_extras[k]) {
            return Verdict::Skip;
        }
        k += 1;
    }
    if keep { Verdict::Path } else { Verdict::Go }
}

// ------------------------------------------------------------------ runFoldersOf (135)
/// A Vec<String> entry as a new String.
fn copy_text(s: &str) -> String {
    String::from(s)
}

/// The folders, then the output folder when set; None when both are empty (`list.length ? list : undefined`).
pub fn run_folders(folders: &[String], output: Option<&str>) -> Option<Vec<String>> {
    let has_output = match output {
        Some(folder) => !folder.is_empty(),
        None => false,
    };
    if folders.is_empty() && !has_output {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    out.reserve(folders.len() + 1);
    let mut k = 0;
    while k < folders.len() {
        out.push(copy_text(&folders[k]));
        k += 1;
    }
    if let Some(folder) = output {
        if !folder.is_empty() {
            out.push(String::from(folder));
        }
    }
    Some(out)
}

// ------------------------------------------------------------------ delegationBase (145), previousOutputFolder (153)
/// The previous folder is the base when it is this session's own (basename of `outputFolderPath('', id, createdAt)`)
/// and holds the target; else the host uses the project path.
pub fn delegation_base_own(previous: Option<&str>, session_id: &str, created_at: &str, target: &str) -> bool {
    match previous {
        Some(folder) => {
            if folder.is_empty() {
                return false;
            }
            let own = output_folder_path("", session_id, created_at);
            same_base(folder, &own) && within_path(folder, target)
        }
        None => false,
    }
}

/// The index of the last turn whose outputFolder is set ('' = none).
pub fn previous_output_index(folders: &[String]) -> Option<usize> {
    let mut k = folders.len();
    while k > 0 {
        if !folders[k - 1].is_empty() {
            return Some(k - 1);
        }
        k -= 1;
    }
    None
}
