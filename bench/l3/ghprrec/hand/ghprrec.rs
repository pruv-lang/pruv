// LMAP-VN hand Rust: prRecord (:477-500), the readPrs own-head filter and order (:513-514), isPending (:531) and
// jobIds (:532) of Lair b62841135 src/backend/github.ts. The callees interpretCheck (split into interpret_kind /
// action_ids / check_bucket) and summarizeChecks are copied unchanged from bench/l3/ghparse/hand/ghparse.rs
// (LMAP-QM); is_pending is copied unchanged from bench/l3/ghwatch/hand/ghwatch.rs (LMAP-VB ported :531 already).
use std::cmp::Ordering;
use std::collections::HashSet;

// ---- copied from bench/l3/ghparse/hand/ghparse.rs (unchanged) ----
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CheckKind { CheckRun, StatusContext }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bucket { Pass, Fail, Pending, Cancel, Skip, Unknown }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SummaryKind { Unknown, NoChecks, Fail, Pending, Cancel, Pass, SkipOnly }

pub struct Span {
    pub start: usize,
    pub end: usize,
}

pub struct ActionIds {
    pub run: Span,
    pub job: Option<Span>,
}

pub struct Summary {
    pub kind: SummaryKind,
    pub pass: i64,
    pub fail: i64,
    pub pending: i64,
    pub cancel: i64,
    pub skip: i64,
    pub unknown: i64,
}

fn at(t: &str, p: usize, word: &str, ci: bool) -> bool {
    if p > t.len() || word.len() > t.len() - p {
        return false;
    }
    let bytes = &t.as_bytes()[p..p + word.len()];
    if ci {
        bytes.eq_ignore_ascii_case(word.as_bytes())
    } else {
        bytes == word.as_bytes()
    }
}

fn eq(t: &str, word: &str) -> bool {
    t.eq_ignore_ascii_case(word)
}

fn digit(b: u8) -> bool { b.is_ascii_digit() }

fn digits(t: &str, p: usize) -> usize {
    let mut e: usize = p;
    while e < t.len() && digit(t.as_bytes()[e]) {
        e += 1;
    }
    return e;
}

pub fn interpret_kind(object: bool, type_name: &str) -> Option<CheckKind> {
    if !object { return None; }
    match type_name {
        "CheckRun" => Some(CheckKind::CheckRun),
        "StatusContext" => Some(CheckKind::StatusContext),
        _ => None,
    }
}

pub fn action_ids(url: &str) -> Option<ActionIds> {
    let n: usize = url.len();
    if !at(url, 0, "https://", false) { return None; }
    let mut p: usize = 8;
    for _ in 0..3 {
        let start: usize = p;
        while p < n && url.as_bytes()[p] != 47 { p += 1; }
        if p == start || p == n { return None; }
        p += 1;
    }
    if !at(url, p, "actions/runs/", false) { return None; }
    let run: usize = p + 13;
    let end: usize = digits(url, run);
    if run == end { return None; }
    let job = if at(url, end, "/job/", false) {
        let start = end + 5;
        let end = digits(url, start);
        (start != end).then_some(Span { start, end })
    } else {
        None
    };
    Some(ActionIds { run: Span { start: run, end }, job })
}

pub fn check_bucket(kind: CheckKind, status: &str, conclusion: &str, state: &str) -> Bucket {
    if kind == CheckKind::CheckRun {
        if !eq(status, "completed") { return Bucket::Pending; }
        if eq(conclusion, "success") { return Bucket::Pass; }
        if eq(conclusion, "failure") || eq(conclusion, "timed_out") ||
            eq(conclusion, "startup_failure") || eq(conclusion, "action_required") { return Bucket::Fail; }
        if eq(conclusion, "cancelled") { return Bucket::Cancel; }
        if eq(conclusion, "skipped") || eq(conclusion, "neutral") { return Bucket::Skip; }
    } else {
        if eq(state, "success") { return Bucket::Pass; }
        if eq(state, "failure") || eq(state, "error") { return Bucket::Fail; }
        if eq(state, "pending") || eq(state, "expected") { return Bucket::Pending; }
    }
    Bucket::Unknown
}

pub fn summarize_checks(buckets: Option<&[Bucket]>) -> Summary {
    let mut summary = Summary {
        kind: SummaryKind::Unknown,
        pass: 0,
        fail: 0,
        pending: 0,
        cancel: 0,
        skip: 0,
        unknown: 0,
    };
    let Some(buckets) = buckets else {
        return summary;
    };
    for bucket in buckets {
        match bucket {
            Bucket::Pass => summary.pass += 1,
            Bucket::Fail => summary.fail += 1,
            Bucket::Pending => summary.pending += 1,
            Bucket::Cancel => summary.cancel += 1,
            Bucket::Skip => summary.skip += 1,
            Bucket::Unknown => summary.unknown += 1,
        }
    }
    summary.kind = if buckets.is_empty() {
        SummaryKind::NoChecks
    } else if summary.fail > 0 {
        SummaryKind::Fail
    } else if summary.pending > 0 {
        SummaryKind::Pending
    } else if summary.cancel > 0 {
        SummaryKind::Cancel
    } else if summary.unknown > 0 {
        SummaryKind::Unknown
    } else if summary.pass > 0 {
        SummaryKind::Pass
    } else {
        SummaryKind::SkipOnly
    };
    summary
}
// ---- end of the ghparse copy ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Open, Closed, Merged }

/// `required(name)`: `names.has(name)` when the host knows the required names, else 'unknown'.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Required { Yes, No, Unknown }

/// One statusCheckRollup item as the host read it: `object` is `raw !== null && typeof raw === 'object'`, the texts are
/// `text(item.x)` (a non-string is '').
pub struct RawCheck {
    pub object: bool,
    pub type_name: String,
    pub name: String,
    pub context: String,
    pub details_url: String,
    pub target_url: String,
    pub status: String,
    pub conclusion: String,
    pub state: String,
}

/// One gh PR JSON object. `number` is Some when `typeof pr.number === 'number'` (integers: gh PR numbers), `state` and
/// the plain texts are `text(..)`, `merged_at` / `closed_at` are the raw string or None (null / missing), `is_draft` is
/// `pr.isDraft === true`, `checks` is the rollup when `has_rollup` (`Array.isArray`).
pub struct RawPr {
    pub number: Option<i64>,
    pub state: String,
    pub url: String,
    pub title: String,
    pub is_draft: bool,
    pub base_branch: String,
    pub head_oid: String,
    pub review_decision: String,
    pub mergeable: String,
    pub merge_state_status: String,
    pub merged_at: Option<String>,
    pub closed_at: Option<String>,
    pub updated_at: String,
    pub has_rollup: bool,
    pub checks: Vec<RawCheck>,
}

/// The decided part of a GithubCheck. `item` points at the rollup item; the host copies its pass-through texts
/// (workflowName, status, conclusion, state, startedAt, completedAt) and the url the kind picks, and adds headOid.
pub struct Check {
    pub item: usize,
    pub kind: CheckKind,
    pub name: String,
    pub run_id: Option<String>,
    pub job_id: Option<String>,
    pub required: Required,
    pub bucket: Bucket,
}

/// The decided part of a GithubPrRecord. The host adds host / baseRepo / headRepo / headBranch and lastCheckedAt
/// (`ctx.now.toISOString()`) from its own context.
pub struct PrRecord {
    pub number: i64,
    pub state: State,
    pub url: String,
    pub title: String,
    pub is_draft: bool,
    pub base_branch: String,
    pub head_oid: String,
    pub review_decision: String,
    pub mergeable: String,
    pub merge_state_status: String,
    pub merged_at: Option<String>,
    pub closed_at: Option<String>,
    pub updated_at: String,
    pub checks: Vec<Check>,
    pub summary: Summary,
    pub folder: Option<String>,
}

fn state_of(text: &str) -> Option<State> {
    match text {
        "OPEN" => Some(State::Open),
        "CLOSED" => Some(State::Closed),
        "MERGED" => Some(State::Merged),
        _ => None,
    }
}

fn truthy(value: &Option<String>) -> Option<String> {
    match value {
        Some(text) if !text.is_empty() => Some(text.clone()),
        _ => None,
    }
}

/// prRecord: None when the number is missing or the state is not OPEN / CLOSED / MERGED.
pub fn pr_record(pr: &RawPr, names: Option<&[String]>, folder: &str) -> Option<PrRecord> {
    let number = pr.number?;
    let state = state_of(&pr.state)?;
    let set: Option<HashSet<&str>> = names.map(|names| {
        let mut set = HashSet::with_capacity(names.len());
        for name in names { set.insert(name.as_str()); }
        set
    });
    let mut checks: Vec<Check> = Vec::new();
    let mut buckets: Vec<Bucket> = Vec::new();
    if pr.has_rollup {
        checks.reserve(pr.checks.len());
        buckets.reserve(pr.checks.len());
        for (item, raw) in pr.checks.iter().enumerate() {
            let Some(kind) = interpret_kind(raw.object, &raw.type_name) else { continue };
            let (name, url) = if kind == CheckKind::CheckRun { (&raw.name, &raw.details_url) } else { (&raw.context, &raw.target_url) };
            let (run_id, job_id) = match action_ids(url) {
                Some(ids) => (Some(url[ids.run.start..ids.run.end].to_string()), ids.job.map(|job| url[job.start..job.end].to_string())),
                None => (None, None),
            };
            let required = match &set {
                Some(set) => if set.contains(name.as_str()) { Required::Yes } else { Required::No },
                None => Required::Unknown,
            };
            let bucket = check_bucket(kind, &raw.status, &raw.conclusion, &raw.state);
            checks.push(Check { item, kind, name: name.clone(), run_id, job_id, required, bucket });
            buckets.push(bucket);
        }
    }
    let summary = summarize_checks(if pr.has_rollup { Some(&buckets) } else { None });
    Some(PrRecord {
        number,
        state,
        url: pr.url.clone(),
        title: pr.title.clone(),
        is_draft: pr.is_draft,
        base_branch: pr.base_branch.clone(),
        head_oid: pr.head_oid.clone(),
        review_decision: pr.review_decision.clone(),
        mergeable: pr.mergeable.clone(),
        merge_state_status: pr.merge_state_status.clone(),
        merged_at: truthy(&pr.merged_at),
        closed_at: truthy(&pr.closed_at),
        updated_at: pr.updated_at.clone(),
        checks,
        summary,
        folder: if folder.is_empty() { None } else { Some(folder.to_string()) },
    })
}

/// The fields readPrs filters and orders by: `headRepositoryOwner?.login ?? ''`, `headRepository?.name ?? ''`,
/// `headRefName` (None when it is not a string), `text(state)` and `text(updatedAt)`.
pub struct RawHead {
    pub owner: String,
    pub repo: String,
    pub head_ref: Option<String>,
    pub state: String,
    pub updated_at: String,
}

/// `owner + "/" + repo` equals `head_repo`, ASCII case folded (KD: JS `toLowerCase` folds all of Unicode).
fn same_repo(head: &RawHead, head_repo: &str) -> bool {
    let (owner, repo, want) = (head.owner.as_bytes(), head.repo.as_bytes(), head_repo.as_bytes());
    want.len() == owner.len() + 1 + repo.len()
        && want[..owner.len()].eq_ignore_ascii_case(owner)
        && want[owner.len()] == b'/'
        && want[owner.len() + 1..].eq_ignore_ascii_case(repo)
}

/// readPrs `mine`: indexes of own-head PRs, open first, then `updatedAt` descending (byte order: ISO 8601 UTC), stable.
pub fn mine_order(prs: &[RawHead], head_repo: &str, head_branch: &str) -> Vec<usize> {
    let mut mine: Vec<usize> = Vec::with_capacity(prs.len());
    for (i, pr) in prs.iter().enumerate() {
        if same_repo(pr, head_repo) && pr.head_ref.as_deref() == Some(head_branch) { mine.push(i); }
    }
    mine.sort_by(|&a, &b| {
        let (a, b) = (&prs[a], &prs[b]);
        let rank = |pr: &RawHead| if pr.state == "OPEN" { 0 } else { 1 };
        match rank(a).cmp(&rank(b)) {
            Ordering::Equal => b.updated_at.as_bytes().cmp(a.updated_at.as_bytes()),
            order => order,
        }
    });
    mine
}

// ---- copied from bench/l3/ghwatch/hand/ghwatch.rs is_pending (unchanged body; this bundle's Check) ----
pub fn is_pending(checks: &[Check]) -> bool {
    for c in checks {
        if c.bucket == Bucket::Pending { return true; }
    }
    false
}

/// jobIds: the distinct non-empty job ids in first-seen order (`new Set(..)` iteration order).
pub fn job_ids(checks: &[Check]) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::with_capacity(checks.len());
    let mut out: Vec<String> = Vec::new();
    for check in checks {
        if let Some(job) = &check.job_id {
            if !job.is_empty() && seen.insert(job.as_str()) { out.push(job.clone()); }
        }
    }
    out
}
