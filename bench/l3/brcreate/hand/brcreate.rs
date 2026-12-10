// LMAP-EF hand Rust, re-pinned and re-shaped by LMAP-AAR: the decision half of Lair dc75b4738
// src/backend/branch-create.ts (createBranchRequest), src/backend/branch-copy.ts (branchStartRefusal, branchCopyEnd,
// branchFill, the decisions of copiedTurnOf and copiedCompactions) and src/backend/web-refusal.ts (webRefusalKind,
// createWebOf). The host keeps the async plumbing, the store, the git lookups, structuredClone, randomUUID and the wire
// texts (README.md "Pieces"). An absent value is None; the host maps Lair's strings to the enums.
#![allow(dead_code)]
use std::collections::{HashMap, HashSet};

// ENGINE_IDS, in its order (the enum of bench/l3/threadslot)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
// a request / source engine text: a known id, another non-empty text, or ''
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EngineName { Known(Engine), Unknown, Empty }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TurnStatus { Running, WaitingApproval, Stopping, Completed, Failed, Interrupted, Unknown }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BranchKind { Rewind, Edit, Regenerate, Compare }
// a request mode: 'execute' or another one
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AskedMode { Execute, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartRefusal { Copied, Running }
// the text that fills the input box
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FillSource { None, Input, AtPrompt }
// the status of a copied turn; UnknownNow: unknown, and unknownResolvedAt is stamped now
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopiedStatus { Completed, Failed, Interrupted, Unknown, UnknownNow }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WebRefusal { Acp, Engine }
// createWebOf: undefined, a copy of the request's policy, or a thrown refusal
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CreateWeb { Absent, Keep, Refused(WebRefusal) }
// the refusals of createBranchRequest before anything is made, in the TS order
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BranchRefusal {
    Copied, Running, RestoreOp, EngineUnknown, AskedMode, WebAcp, WebEngine, ReproMode, CompareRunUnavailable,
    CompareRunNotGit, CompareRunCommitGone, NoWorkspace,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeepEffort { Null, Request, Source }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop { Refused, Missing, Check }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompactionKeep { Drop, Keep, KeepCovers }

#[derive(Clone, Copy)]
pub struct Fill { pub source: FillSource, pub attachments: bool }
// SessionWebPolicy: `off` and `sites?.length`
#[derive(Clone, Copy)]
pub struct WebPolicy { pub off: bool, pub sites: usize }
// What the refusal chain reads of the request and the source. op_bad: the host's restore-op lookup failed.
// asked_mode: `atTurn.execution?.mode ?? source.mode`; asked_refused: deps.modeRefusal answered for it.
#[derive(Clone, Copy)]
pub struct BranchAsk {
    pub whole: bool,
    pub status: TurnStatus,
    pub copied: bool,
    pub op_bad: bool,
    pub kind: BranchKind,
    pub req_engine: Option<EngineName>,
    pub src_engine: Option<EngineName>,
    pub assistant: bool,
    pub asked_mode: Option<AskedMode>,
    pub asked_refused: bool,
    pub sites_cap: bool,
    pub web: WebPolicy,
    pub repro: bool,
}
// The compare-run lookups: the repro mode, whether deps.modeRefusal answered for it, and compareStart / gitScopeTop /
// hasGitCommit / workspacePath.
#[derive(Clone, Copy)]
pub struct CompareRun {
    pub repro_mode: Option<AskedMode>,
    pub repro_refused: bool,
    pub found: bool,
    pub top: bool,
    pub commit: bool,
    pub workspace: bool,
}

// ---------------------------------------------------------------- engines.ts isAcpEngine (copied from bench/l3/dqpreds)
pub fn is_acp_engine(engine: Engine) -> bool {
    engine == Engine::Opencode || engine == Engine::Kiro || engine == Engine::Qwen || engine == Engine::Gemini
        || engine == Engine::Copilot || engine == Engine::Cursor
}

// ---------------------------------------------------------------- records.ts copiedTurn (copied from bench/l3/threadslot)
// Boolean(turn.copiedFrom || turn.imported): the host passes the JS truthiness of each `unknown` field
pub fn copied_turn(has_copied_from: bool, has_imported: bool) -> bool {
    has_copied_from || has_imported
}

// ---------------------------------------------------------------- requests/common.ts RUNNING
pub fn running(status: TurnStatus) -> bool {
    status == TurnStatus::Running || status == TurnStatus::WaitingApproval || status == TurnStatus::Stopping
}

// ---------------------------------------------------------------- text
// Units a byte adds: 0 for a continuation byte, 2 for a 4-byte lead (a surrogate pair), else 1.
fn width(c: u8) -> usize {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

// `!s.trim()`: every byte is ASCII white space (9..13, 32). KD-1: Unicode white space is not blank here.
pub fn blank(s: &str) -> bool {
    let b = s.as_bytes();
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c != 32 && (c < 9 || c > 13) {
            return false;
        }
        k += 1;
    }
    true
}

// The byte end of `s.slice(0, max)` (UTF-16 units). KD-2: a cut inside a surrogate pair drops the whole character.
pub fn cut_end(s: &str, max: usize) -> usize {
    let b = s.as_bytes();
    let mut n = 0;
    let mut k = 0;
    while k < b.len() {
        let w = width(b[k]);
        if w > 0 && n + w > max {
            return k;
        }
        n += w;
        k += 1;
    }
    b.len()
}

// ---------------------------------------------------------------- branch-copy.ts
// branchStartRefusal
pub fn branch_start_refusal(whole: bool, status: TurnStatus, copied: bool) -> Option<StartRefusal> {
    if !whole {
        if copied {
            return Some(StartRefusal::Copied);
        }
        return None;
    }
    if running(status) {
        return Some(StartRefusal::Running);
    }
    None
}

// branchCopyEnd
pub fn branch_copy_end(whole: bool, at: usize) -> usize {
    if whole {
        return at + 1;
    }
    at
}

// branchFill. has_text / has_attachments: the input carries that field; attachments: its value.
pub fn branch_fill(whole: bool, sending: bool, kind: BranchKind, has_text: bool, has_attachments: bool, attachments: bool) -> Fill {
    if sending || whole {
        return Fill { source: FillSource::None, attachments: false };
    }
    let mut source = FillSource::None;
    if has_text {
        source = FillSource::Input;
    } else if kind == BranchKind::Rewind {
        source = FillSource::AtPrompt;
    }
    let mut fill = kind == BranchKind::Rewind;
    if has_attachments {
        fill = attachments;
    }
    Fill { source, attachments: fill }
}

// copiedTurnOf: the status of the copy
pub fn copied_status(status: TurnStatus, resolved: bool) -> CopiedStatus {
    if running(status) {
        return CopiedStatus::Interrupted;
    }
    if status == TurnStatus::Unknown {
        if resolved {
            return CopiedStatus::Unknown;
        }
        return CopiedStatus::UnknownNow;
    }
    if status == TurnStatus::Completed {
        return CopiedStatus::Completed;
    }
    if status == TurnStatus::Failed {
        return CopiedStatus::Failed;
    }
    CopiedStatus::Interrupted
}

// ---------------------------------------------------------------- web-refusal.ts
// webRefusalKind. sites_cap: capabilities.web is set and its sites is not 'none'.
pub fn web_refusal_kind(engine: Engine, sites_cap: bool, web: WebPolicy) -> Option<WebRefusal> {
    if web.sites == 0 || web.off {
        return None;
    }
    if sites_cap {
        return None;
    }
    if is_acp_engine(engine) {
        return Some(WebRefusal::Acp);
    }
    Some(WebRefusal::Engine)
}

// an unknown or empty engine text is not ACP, as codex is not
pub fn engine_for_web(name: EngineName) -> Engine {
    match name {
        EngineName::Known(engine) => engine,
        EngineName::Unknown => Engine::Codex,
        EngineName::Empty => Engine::Codex,
    }
}

// createWebOf: the policy is copied only when it is off or has sites, and refused when the engine cannot scope sites
pub fn create_web(web: Option<WebPolicy>, engine: Option<EngineName>, sites_cap: bool) -> CreateWeb {
    match web {
        None => CreateWeb::Absent,
        Some(w) => {
            if !w.off && w.sites == 0 {
                return CreateWeb::Absent;
            }
            match web_refusal_kind(engine_for_web(engine_or_codex(engine)), sites_cap, w) {
                Some(kind) => CreateWeb::Refused(kind),
                None => CreateWeb::Keep,
            }
        }
    }
}

// ---------------------------------------------------------------- branch-create.ts
// `engine ?? 'codex'`
pub fn engine_or_codex(engine: Option<EngineName>) -> EngineName {
    match engine {
        Some(e) => e,
        None => EngineName::Known(Engine::Codex),
    }
}

// `compare ? request.engine ?? source.engine : source.engine`
pub fn pick_engine(compare: bool, req_engine: Option<EngineName>, src_engine: Option<EngineName>) -> Option<EngineName> {
    if compare {
        match req_engine {
            Some(e) => return Some(e),
            None => return src_engine,
        }
    }
    src_engine
}

// `(engine ?? 'codex') === (source.engine ?? 'codex')`; two unknown texts count as equal
pub fn same_engine(engine: Option<EngineName>, src_engine: Option<EngineName>) -> bool {
    engine_or_codex(engine) == engine_or_codex(src_engine)
}

// The refusals in the TS order
pub fn branch_refusal(ask: BranchAsk, run: CompareRun) -> Option<BranchRefusal> {
    match branch_start_refusal(ask.whole, ask.status, ask.copied) {
        Some(StartRefusal::Copied) => return Some(BranchRefusal::Copied),
        Some(StartRefusal::Running) => return Some(BranchRefusal::Running),
        None => {}
    }
    if ask.op_bad {
        return Some(BranchRefusal::RestoreOp);
    }
    if ask.kind != BranchKind::Compare {
        return None;
    }
    let engine = engine_or_codex(pick_engine(true, ask.req_engine, ask.src_engine));
    if engine == EngineName::Unknown {
        return Some(BranchRefusal::EngineUnknown);
    }
    if !ask.assistant && ask.asked_mode == Some(AskedMode::Other) && ask.asked_refused {
        return Some(BranchRefusal::AskedMode);
    }
    match web_refusal_kind(engine_for_web(engine), ask.sites_cap, ask.web) {
        Some(WebRefusal::Acp) => return Some(BranchRefusal::WebAcp),
        Some(WebRefusal::Engine) => return Some(BranchRefusal::WebEngine),
        None => {}
    }
    if ask.repro && !ask.assistant {
        if run.repro_refused {
            return Some(BranchRefusal::ReproMode);
        }
        if run.repro_mode == Some(AskedMode::Execute) {
            if !run.found {
                return Some(BranchRefusal::CompareRunUnavailable);
            }
            if !run.top {
                return Some(BranchRefusal::CompareRunNotGit);
            }
            if !run.commit {
                return Some(BranchRefusal::CompareRunCommitGone);
            }
            if !run.workspace {
                return Some(BranchRefusal::NoWorkspace);
            }
        }
    }
    None
}

// the effort the branch keeps: in a compare the host passes it to deps.keepEffort; otherwise it is the effort
// (`source.effort ?? null`)
pub fn keep_effort(compare: bool, has_req_effort: bool, same: bool, has_req_model: bool, req_model: &str,
                   src_model: &str, has_src_effort: bool) -> KeepEffort {
    if !compare {
        if has_src_effort {
            return KeepEffort::Source;
        }
        return KeepEffort::Null;
    }
    if has_req_effort {
        return KeepEffort::Request;
    }
    if same && (!has_req_model || req_model == src_model) {
        return KeepEffort::Source;
    }
    KeepEffort::Null
}

// the wanted indexes whose copy failed and count as refused
pub fn attach_refused(held_back: usize, repro: bool, copied: &[bool]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < copied.len() {
        if !copied[i] && repro && i >= held_back {
            out.push(i);
        }
        i += 1;
    }
    out
}

// repro only: why the create stops before making anything (None: go on)
pub fn stop(refused: usize, missing: usize, allow_missing: bool, check: bool) -> Option<Stop> {
    if refused > 0 {
        return Some(Stop::Refused);
    }
    if missing > 0 && !allow_missing {
        return Some(Stop::Missing);
    }
    if check {
        return Some(Stop::Check);
    }
    None
}

// no input is left to send
pub fn branch_input_gone(text: &str, first_attachments: usize, has_delivery: bool) -> bool {
    blank(text) && first_attachments == 0 && !has_delivery
}

// the count `missing.slice(0, 20)` keeps
pub fn missing_kept(n: usize) -> usize {
    if n > 20 {
        return 20;
    }
    n
}

// ` · 갈래` (U+00B7, 갈 U+AC08, 래 U+B798)
fn suffix_byte(k: usize) -> u8 {
    let b: [u8; 10] = [32, 0xc2, 0xb7, 32, 0xea, 0xb0, 0x88, 0xeb, 0x9e, 0x98];
    b[k]
}

// title.replace(/ · 갈래$/, '') + ' · 갈래', cut to 120 units; a settings assistant keeps the title
pub fn branch_title(title: &str, assistant: bool) -> String {
    if assistant {
        return String::from(title);
    }
    let t = title.as_bytes();
    let mut base = t.len();
    if base >= 10 {
        let mut k = 0;
        while k < 10 && t[base - 10 + k] == suffix_byte(k) {
            k += 1;
        }
        if k == 10 {
            base -= 10;
        }
    }
    let mut s = String::with_capacity(base + 10);
    s.push_str(&title[..base]);
    s.push_str(" · 갈래");
    let end = cut_end(&s, 120);
    s.truncate(end);
    s
}

// the byte end of fillText.slice(0, 50_000); None when the text is blank (no draft)
pub fn draft_end(text: &str) -> Option<usize> {
    if blank(text) {
        return None;
    }
    Some(cut_end(text, 50000))
}

// String::from (Pruv: a Vec<String> element is passed straight to a str param)
fn own(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    o.push_str(s);
    o
}

// [...new Set([...record.sessionIds, id])] (insertion order)
pub fn merge_session_ids(ids: &[String], id: &str) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(ids.len() + 1);
    let mut i = 0;
    while i < ids.len() {
        let q = own(ids[i].as_str());
        if !seen.contains(&q) {
            out.push(own(ids[i].as_str()));
            seen.insert(q);
        }
        i += 1;
    }
    let q = String::from(id);
    if !seen.contains(&q) {
        out.push(String::from(id));
        seen.insert(q);
    }
    out
}

// ---------------------------------------------------------------- String maps
// `ids.get(x)` per cite in order, "" when the copy does not hold it (copied ids are UUIDs, never empty): the evidence
// cite filter and remap, web cite refs, planOf / reviseOf / plan.executionTurnId, and the evidence attachment id remap
// through attachmentIds
pub fn remap_cites(ids: &HashMap<String, String>, cites: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(cites.len());
    let mut i = 0;
    while i < cites.len() {
        match ids.get(cites[i].as_str()) {
            Some(v) => out.push(String::from(v.as_str())),
            None => out.push(String::new()),
        }
        i += 1;
    }
    out
}

// copiedCompactions. after / covers "" when absent. `covered` is the set of copied ids (the values of ids), so
// `covered.has(ids.get(covers) ?? '')` is `ids` holding covers.
pub fn compaction_keep(ids: &HashMap<String, String>, summary_kind: bool, restart: bool, completed: bool,
                       has_summary: bool, summary: &str, after: &str, covers: &str) -> CompactionKeep {
    if !(summary_kind && restart && completed && has_summary) || blank(summary) {
        return CompactionKeep::Drop;
    }
    if after.is_empty() || !ids.contains_key(after) {
        return CompactionKeep::Drop;
    }
    if !covers.is_empty() && ids.contains_key(covers) {
        return CompactionKeep::KeepCovers;
    }
    CompactionKeep::Keep
}
