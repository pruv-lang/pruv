// LMAP-WX hand Rust: Lair dc75b4738 src/backend/app-actions.ts prepareMergeStep (2698-2751) and recheckStep (2753-2786), pure parts.
// Host (not ported): the async reads, `redact`, the map lookups, writing the results back into `step`, the `{ key }` wire object build.
// Copied read-only from bench/l3/actshape (LMAP-WI): space_width, space_before, trim_start, trim_end, units_over, units_prefix, push_clipped, clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang { Ko, En }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeAct { Merge, SyncBase, Clean, Recheck }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodArg { Absent, Squash, Merge, Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method { Squash, Merge }
#[derive(Clone, Debug)]
pub struct Preview {
    pub error: Option<String>, pub base: String, pub head: String, pub files: usize, pub dropped: usize, pub dirty: usize, pub behind: usize, pub ahead: usize,
    pub source_branch: Option<String>, pub message: String,
}
#[derive(Clone, Debug)]
pub struct Basis {
    pub dir: Option<String>, pub source_root: Option<String>, pub branch: Option<String>, pub preview: Option<Preview>, pub fingerprint: Option<String>,
    pub problem: Option<String>,
}
#[derive(Clone, Debug)]
pub struct StepIn { pub action: MergeAct, pub prior_problem: Option<String>, pub method: MethodArg, pub message: Option<String>, pub discard: bool, pub delete_branch: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem { CheckFailed, MethodInvalid, CommitTooLong, FromBasis, FromPreview }
#[derive(Clone, Debug)]
pub struct MergeArgs {
    pub method: Method, pub message: Option<String>, pub expect_head: Option<String>, pub expect_fingerprint: Option<String>, pub problem: Option<Problem>,
    pub target: Option<String>, pub discard: bool, pub delete_branch: bool,
}
#[derive(Clone, Debug)]
pub struct LinesIn {
    pub action: MergeAct, pub method: Method, pub dir: String, pub source_root: Option<String>, pub preview: Option<Preview>, pub red_message: String, pub red_head: String,
    pub discard: bool, pub delete_branch: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why { PathChanged, NoWorktree, NoHead, HeadMoved, DirtyChanged }
#[derive(Clone, Debug)]
pub enum Now { Path(String, bool), Error }
#[derive(Clone, Debug)]
pub struct Live { pub dir: Option<String>, pub head: Option<String>, pub fingerprint: Option<String> }
#[derive(Clone, Debug)]
pub enum Recheck { Go, Skip, GoExpect(String), Stop(Why) }

// ---- JS String.prototype.trim set and UTF-16 unit counts (copied from bench/l3/actshape). `wide` is false everywhere in this piece.
fn space_width(text: &str, i: usize, wide: bool) -> usize {
    let b: &[u8] = text.as_bytes();
    let a: u8 = b[i];
    if wide {
        if a < 32 || a == 127 { return 1; }
        if a == 194 && b.len() - i >= 2 && 128 <= b[i + 1] && b[i + 1] <= 159 { return 2; }
    }
    if (9 <= a && a <= 13) || a == 32 { return 1; }
    if b.len() - i >= 2 && a == 194 && b[i + 1] == 160 { return 2; }
    if b.len() - i >= 3 {
        let middle: u8 = b[i + 1];
        let c: u8 = b[i + 2];
        if (a == 225 && middle == 154 && c == 128)
            || (a == 226 && middle == 128 && ((128 <= c && c <= 138) || c == 168 || c == 169 || c == 175))
            || (a == 226 && middle == 129 && c == 159)
            || (a == 227 && middle == 128 && c == 128)
            || (a == 239 && middle == 187 && c == 191) { return 3; }
    }
    0
}

fn space_before(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    if space_width(text, hi - 1, wide) == 1 { return 1; }
    if hi - lo >= 2 && space_width(text, hi - 2, wide) == 2 { return 2; }
    if hi - lo >= 3 && space_width(text, hi - 3, wide) == 3 { return 3; }
    0
}

fn trim_start(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut start: usize = lo;
    while start < hi {
        let width: usize = space_width(text, start, wide);
        if width == 0 || width > hi - start { break; }
        start += width;
    }
    start
}

fn trim_end(text: &str, lo: usize, hi: usize, wide: bool) -> usize {
    let mut end: usize = hi;
    while end > lo {
        let width: usize = space_before(text, lo, end, wide);
        if width == 0 { break; }
        end -= width;
    }
    end
}

// UTF-16 length of text[lo..hi] from UTF-8 bytes (4-byte sequences are two units), stopping once past `cap`.
fn units_over(text: &str, lo: usize, hi: usize, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    for &c in &b[lo..hi] {
        if c < 128 || c >= 192 {
            units += if c >= 240 { 2 } else { 1 };
            if units > cap { return true; }
        }
    }
    false
}

// UTF-16 prefix cut. KD: when `cap` falls inside an astral pair JS keeps the lone high surrogate, this drops the char.
fn units_prefix(text: &str, cap: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            let w: usize = if c >= 240 { 2 } else { 1 };
            if units + w > cap { return cut; }
            units += w;
        }
        i += 1;
    }
    n
}

fn push_clipped(mut out: String, value: &str, max: usize) -> String {
    let n: usize = value.len();
    if units_over(value, 0, n, max) {
        let cut: usize = if max > 0 { max - 1 } else { 0 };
        let p: usize = units_prefix(value, cut);
        out.push_str(&value[..p]);
        out.push('\u{2026}');
        return out;
    }
    out.push_str(value);
    out
}

// ---- prepareMergeStep, phase 2
// `preview.files.length + preview.dropped`; counts past 2^62 are out of the judged range and count as 0.
fn files_total(p: &Preview) -> usize {
    if p.files > 4611686018427387903 || p.dropped > 4611686018427387903 { return 0; }
    p.files + p.dropped
}

// ---- constant texts
pub fn problem_text(p: Problem, lang: Lang) -> Option<String> {
    match p {
        Problem::CheckFailed => Some(match lang {
            Lang::Ko => "작업트리를 확인하지 못했습니다.".to_string(),
            Lang::En => "The worktree could not be checked.".to_string(),
        }),
        Problem::MethodInvalid => Some(match lang {
            Lang::Ko => "method 는 squash 나 merge 여야 합니다.".to_string(),
            Lang::En => "method must be squash or merge.".to_string(),
        }),
        Problem::CommitTooLong => Some(match lang {
            Lang::Ko => "커밋 글은 4000자 이하여야 합니다.".to_string(),
            Lang::En => "The commit message must be 4000 characters or fewer.".to_string(),
        }),
        Problem::FromBasis => None,
        Problem::FromPreview => None,
    }
}

pub fn problem_key(p: Problem) -> Option<String> {
    match p {
        Problem::CheckFailed => Some("wireWork.appAction.worktreeCheckFailed".to_string()),
        Problem::MethodInvalid => Some("wireWork.appAction.mergeMethodInvalid".to_string()),
        Problem::CommitTooLong => Some("wireWork.appAction.commitMessageTooLong".to_string()),
        Problem::FromBasis => None,
        Problem::FromPreview => None,
    }
}

pub fn why_text(why: Why, lang: Lang) -> String {
    let (ko, en) = match why {
        Why::PathChanged => ("폴더 경로가 카드와 달라져 멈췄습니다.", "The folder path changed since the card; stopped."),
        Why::NoWorktree => ("작업트리를 찾지 못해 멈췄습니다.", "The worktree was not found; stopped."),
        Why::NoHead => ("작업트리의 HEAD 를 읽지 못해 멈췄습니다.", "The worktree HEAD could not be read; stopped."),
        Why::HeadMoved => ("작업트리의 HEAD 가 카드에 보인 것과 달라져 멈췄습니다. 새로 요청하세요.", "The worktree HEAD differs from what the card showed; stopped. Request again."),
        Why::DirtyChanged => ("커밋 안 한 변경이 카드를 만든 뒤 바뀌어 멈췄습니다. 새로 요청하세요.", "Uncommitted changes changed after the card was made; stopped. Request again."),
    };
    match lang { Lang::Ko => ko.to_string(), Lang::En => en.to_string() }
}

pub fn registered_meantime(lang: Lang) -> String {
    match lang {
        Lang::Ko => "그 사이 이미 등록돼 건너뜁니다".to_string(),
        Lang::En => "Registered in the meantime; skipped".to_string(),
    }
}

// ---- prepareMergeStep, phase 1
fn preview_ok(p: &Preview) -> bool {
    match &p.error { Some(e) => e.is_empty(), None => true }
}

fn preview_err(p: &Preview) -> bool {
    match &p.error { Some(e) => !e.is_empty(), None => false }
}

fn target_of(branch: &Option<String>, dir: &Option<String>) -> Option<String> {
    let mut bl: usize = 0;
    let mut dl: usize = 0;
    if let Some(s) = branch { bl = s.len(); }
    if let Some(s) = dir { dl = s.len(); }
    if bl == 0 && dl == 0 { return None; }
    let mut o = String::with_capacity(bl + dl + 3);
    if let Some(s) = branch { o.push_str(s); }
    if bl > 0 && dl > 0 { o.push_str(" \u{b7} "); }
    if let Some(s) = dir { o.push_str(s); }
    Some(o)
}

// JS `message.trim()`.
fn trimmed(m: &str) -> &str {
    let n: usize = m.len();
    let lo: usize = trim_start(m, 0, n, false);
    let hi: usize = trim_end(m, lo, n, false);
    &m[lo..hi]
}

fn has_nul(t: &str) -> bool {
    for &c in t.as_bytes() { if c == 0 { return true; } }
    false
}

fn too_long(given: &str) -> bool {
    if given.is_empty() { return false; }
    if units_over(given, 0, given.len(), 4000) { return true; }
    has_nul(given)
}

// `typeof message === 'string' ? message.trim() : ''`, asked per use.
fn given_too_long(message: &Option<String>) -> bool {
    if let Some(m) = message { return too_long(trimmed(m)); }
    false
}

// `given || preview.message`.
fn chosen_message(message: &Option<String>, preview_message: &str) -> String {
    if let Some(m) = message {
        if !trimmed(m).is_empty() { return trimmed(m).to_string(); }
    }
    preview_message.to_string()
}

pub fn merge_args(step: &StepIn, basis: &Option<Basis>) -> MergeArgs {
    if let Some(b) = basis {
        let mut method: Method = Method::Squash;
        let mut message: Option<String> = None;
        let mut expect_head: Option<String> = None;
        let mut expect_fingerprint: Option<String> = None;
        let mut problem: Option<Problem> = None;
        let mut discard: bool = false;
        let mut delete_branch: bool = false;
        // `falsy` is `!step.problem`, `undef` is `step.problem === undefined`.
        let mut undef: bool = true;
        let mut falsy: bool = true;
        if let Some(p) = &step.prior_problem { undef = false; falsy = p.is_empty(); }
        if let Some(p) = &b.problem {
            if !p.is_empty() { problem = Some(Problem::FromBasis); undef = false; falsy = false; }
        }
        let target: Option<String> = target_of(&b.branch, &b.dir);
        match step.action {
            MergeAct::Merge => {
                match step.method {
                    MethodArg::Merge => { method = Method::Merge; }
                    MethodArg::Squash => {}
                    MethodArg::Absent => {}
                    MethodArg::Other => {
                        if falsy { problem = Some(Problem::MethodInvalid); undef = false; falsy = false; }
                    }
                }
                if given_too_long(&step.message) && falsy { problem = Some(Problem::CommitTooLong); undef = false; }
                if let Some(p) = &b.preview {
                    if preview_ok(p) {
                        message = Some(chosen_message(&step.message, &p.message));
                        expect_head = Some(p.head.clone());
                        if let Some(f) = &b.fingerprint { expect_fingerprint = Some(f.clone()); }
                    } else if undef {
                        problem = Some(Problem::FromPreview);
                    }
                }
            }
            MergeAct::SyncBase => {
                if let Some(p) = &b.preview {
                    if preview_err(p) && undef { problem = Some(Problem::FromPreview); }
                }
            }
            MergeAct::Clean => {
                discard = step.discard;
                delete_branch = step.delete_branch;
            }
            MergeAct::Recheck => {}
        }
        return MergeArgs { method, message, expect_head, expect_fingerprint, problem, target, discard, delete_branch };
    }
    MergeArgs { method: Method::Squash, message: None, expect_head: None, expect_fingerprint: None, problem: Some(Problem::CheckFailed),
        target: None, discard: false, delete_branch: false }
}

fn int_text(mut out: String, n: usize) -> String {
    out.push_str(&n.to_string());
    out
}

fn line_base(p: &Preview, lang: Lang) -> String {
    let src: &str = match &p.source_branch { Some(s) => s.as_str(), None => "" };
    let mut o = String::with_capacity(64 + p.base.len() + src.len());
    match lang {
        Lang::Ko => { o.push_str("기준 "); o.push_str(&p.base); if !src.is_empty() { o.push_str(" \u{b7} 원본 브랜치 "); o.push_str(src); } }
        Lang::En => { o.push_str("Base "); o.push_str(&p.base); if !src.is_empty() { o.push_str(" \u{b7} source branch "); o.push_str(src); } }
    }
    o
}

fn line_counts(p: &Preview, lang: Lang) -> String {
    let mut o = String::with_capacity(160);
    match lang {
        Lang::Ko => {
            o.push_str("커밋된 변경 중 바뀔 파일 "); o = int_text(o, files_total(p));
            o.push_str("개(커밋 안 한 변경 제외) \u{b7} 작업트리 앞섬 "); o = int_text(o, p.ahead);
            o.push_str("개 \u{b7} 기준에 뒤처짐 "); o = int_text(o, p.behind); o.push_str("개");
        }
        Lang::En => {
            o = int_text(o, files_total(p));
            o.push_str(" file(s) changed by commits (uncommitted changes excluded) \u{b7} "); o = int_text(o, p.ahead);
            o.push_str(" ahead \u{b7} "); o = int_text(o, p.behind); o.push_str(" behind");
        }
    }
    o
}

fn line_dirty(p: &Preview, lang: Lang) -> String {
    let mut o = String::with_capacity(128);
    match lang {
        Lang::Ko => { o.push_str("커밋 안 한 변경 "); o = int_text(o, p.dirty); o.push_str("개는 합치기 전에 같은 글로 작업트리에 자동 커밋합니다"); }
        Lang::En => { o = int_text(o, p.dirty); o.push_str(" uncommitted change(s) are auto-committed in the worktree first with the same message"); }
    }
    o
}

fn line_method(method: Method, red_message: &str, lang: Lang) -> String {
    let mut o = String::with_capacity(160);
    match lang {
        Lang::Ko => {
            o.push_str("방식 ");
            o.push_str(match method { Method::Merge => "병합 커밋(merge)", Method::Squash => "하나로 합치기(squash)" });
            o.push_str(" \u{b7} 커밋 글 ");
        }
        Lang::En => {
            o.push_str("Method ");
            o.push_str(match method { Method::Merge => "merge commit", Method::Squash => "squash" });
            o.push_str(" \u{b7} message ");
        }
    }
    push_clipped(o, red_message, 120)
}

fn line_worktree(dir: &str, source_root: &Option<String>, lang: Lang) -> String {
    let src: &str = match source_root { Some(s) => s.as_str(), None => "" };
    let mut o = String::with_capacity(32 + dir.len() + src.len());
    match lang {
        Lang::Ko => { o.push_str("작업트리 "); o.push_str(dir); o.push_str(" \u{2192} 원본 "); o.push_str(src); }
        Lang::En => { o.push_str("Worktree "); o.push_str(dir); o.push_str(" \u{2192} source "); o.push_str(src); }
    }
    o
}

fn line_sync_pull(p: &Preview, lang: Lang) -> String {
    let mut o = String::with_capacity(96 + p.base.len());
    match lang {
        Lang::Ko => {
            o.push_str("기준 "); o.push_str(&p.base); o.push_str(" 에서 뒤처진 커밋 "); o = int_text(o, p.behind);
            o.push_str("개를 작업트리로 받습니다 \u{b7} 작업트리 앞섬 "); o = int_text(o, p.ahead); o.push_str("개");
        }
        Lang::En => {
            o.push_str("Pulls "); o = int_text(o, p.behind); o.push_str(" commit(s) from "); o.push_str(&p.base);
            o.push_str(" into the worktree \u{b7} "); o = int_text(o, p.ahead); o.push_str(" ahead");
        }
    }
    o
}

fn line_sync_head(red_head: &str, lang: Lang) -> String {
    let p: usize = units_prefix(red_head, 12);
    let mut o = String::with_capacity(48);
    match lang {
        Lang::Ko => o.push_str("기대하는 작업트리 HEAD "),
        Lang::En => o.push_str("Expected worktree HEAD "),
    }
    o.push_str(&red_head[..p]);
    o
}

fn line_clean(discard: bool, delete_branch: bool, lang: Lang) -> String {
    let mut o = String::with_capacity(96);
    match lang {
        Lang::Ko => {
            o.push_str("작업트리를 정리합니다");
            if discard { o.push_str(" \u{b7} 합치지 않은 변경은 버립니다"); }
            if delete_branch { o.push_str(" \u{b7} 브랜치도 지웁니다"); }
        }
        Lang::En => {
            o.push_str("Cleans up the worktree");
            if discard { o.push_str(" \u{b7} discards unmerged changes"); }
            if delete_branch { o.push_str(" \u{b7} deletes the branch"); }
        }
    }
    o
}

fn fixed_line(which: usize, lang: Lang) -> String {
    let (ko, en) = match which {
        0 => ("충돌 여부는 실행해 봐야 알 수 있습니다. 충돌하면 원본은 합치기 전 상태로 돌려 놓고 멈춥니다.", "Conflicts are only known when it runs. On conflict the source is restored and the plan stops."),
        1 => ("앞 단계가 합친 작업트리의 HEAD 를 기대값으로 기준을 받습니다.", "Pulls the base, expecting the HEAD left by the earlier merge step."),
        2 => ("충돌하면 그 작업트리에 충돌이 남고 계획이 멈춥니다.", "On conflict the conflict stays in that worktree and the plan stops."),
        _ => ("중단된 합치기의 상태를 다시 확인합니다.", "Rechecks the state of an interrupted merge."),
    };
    match lang { Lang::Ko => ko.to_string(), Lang::En => en.to_string() }
}

pub fn merge_lines(i: &LinesIn, text_lang: Lang) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    match i.action {
        MergeAct::Merge => {
            if let Some(p) = &i.preview {
                if preview_ok(p) {
                    out.push(line_base(p, text_lang));
                    out.push(line_counts(p, text_lang));
                    if p.dirty > 0 { out.push(line_dirty(p, text_lang)); }
                    out.push(line_method(i.method, &i.red_message, text_lang));
                    out.push(line_worktree(&i.dir, &i.source_root, text_lang));
                    out.push(fixed_line(0, text_lang));
                }
            }
        }
        MergeAct::SyncBase => {
            match &i.preview {
                Some(p) => {
                    if preview_ok(p) {
                        out.push(line_sync_pull(p, text_lang));
                        out.push(line_sync_head(&i.red_head, text_lang));
                    }
                }
                None => out.push(fixed_line(1, text_lang)),
            }
            out.push(fixed_line(2, text_lang));
        }
        MergeAct::Clean => out.push(line_clean(i.discard, i.delete_branch, text_lang)),
        MergeAct::Recheck => out.push(fixed_line(3, text_lang)),
    }
    out
}

// ---- recheckStep
pub fn recheck_project(evidence: &str, now: &Now) -> Recheck {
    match now {
        Now::Error => Recheck::Stop(Why::PathChanged),
        Now::Path(path, registered) => {
            if path.as_str() != evidence { return Recheck::Stop(Why::PathChanged); }
            if *registered { Recheck::Skip } else { Recheck::Go }
        }
    }
}

fn some_text(v: &Option<String>) -> bool {
    match v { Some(s) => !s.is_empty(), None => false }
}

pub fn recheck_worktree(action: MergeAct, live: &Live, expect_head: &Option<String>, expect_fp: &Option<String>) -> Recheck {
    if !some_text(&live.dir) { return Recheck::Stop(Why::NoWorktree); }
    let needs_head: bool = match action { MergeAct::Merge => true, MergeAct::SyncBase => true, MergeAct::Clean => false, MergeAct::Recheck => false };
    if needs_head && !some_text(&live.head) { return Recheck::Stop(Why::NoHead); }
    if let Some(e) = expect_head {
        if !e.is_empty() {
            let same: bool = match &live.head { Some(h) => h == e, None => false };
            if !same { return Recheck::Stop(Why::HeadMoved); }
        }
    }
    if let MergeAct::Merge = action {
        if let Some(fp) = expect_fp {
            let same: bool = match &live.fingerprint { Some(f) => f == fp, None => false };
            if !same { return Recheck::Stop(Why::DirtyChanged); }
        }
        if let Some(e) = expect_head { return Recheck::GoExpect(e.clone()); }
        if let Some(h) = &live.head { return Recheck::GoExpect(h.clone()); }
    }
    Recheck::Go
}
