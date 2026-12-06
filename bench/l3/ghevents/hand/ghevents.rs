// Hand Rust for the pure parts of Lair src/backend/github-events.ts (Lair commit 5f14b25b), written the way a Rust
// programmer would write it: enums, structs, Vec/HashSet, stable sort_by. The host (pollRepo, permission, timers,
// Date.now, logging, JSON reads) only does I/O; it parses Date.parse values (Option<i64> ms) and passes them in.
use std::collections::HashSet;

pub const EVENT_OLD_MS: i64 = 7 * 24 * 60 * 60_000;
pub const EVENT_FORGET_MS: i64 = 90 * 24 * 60 * 60_000;
pub const SEEN_MAX: usize = 2000;
pub const PENDING_MAX: usize = 20;
pub const POLL_EVERY_MS: i64 = 2 * 60_000;
pub const PR_WINDOW_CREATED: i64 = 30;
pub const PR_WINDOW_UPDATED: i64 = 50;
pub const ISSUE_WINDOW: i64 = 30;
pub const LABEL_WINDOW: i64 = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventKind { PrOpened, ChecksFailed, IssueLabeled }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict { Allow, Deny, Retry }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skip { TooOld, NoPermission, TooMany, Partial }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Needs { pub opened: bool, pub updated: bool, pub labels: bool }

pub fn needs_of(event: EventKind, drafts: bool) -> Needs {
    match event {
        EventKind::PrOpened => Needs { opened: true, updated: !drafts, labels: false },
        EventKind::ChecksFailed => Needs { opened: false, updated: true, labels: false },
        EventKind::IssueLabeled => Needs { opened: false, updated: false, labels: true },
    }
}

pub fn merge_needs(list: &[Needs]) -> Needs {
    Needs {
        opened: list.iter().any(|n| n.opened),
        updated: list.iter().any(|n| n.updated),
        labels: list.iter().any(|n| n.labels),
    }
}

const PR_FIELDS: &str = "number title url isDraft createdAt updatedAt author{login} baseRefName headRefName headRefOid commits(last:1){nodes{commit{oid statusCheckRollup{state}}}}";

pub fn poll_query(needs: Needs) -> String {
    let mut parts: Vec<String> = Vec::new();
    if needs.opened {
        parts.push(format!("opened:pullRequests(states:OPEN,first:{},orderBy:{{field:CREATED_AT,direction:DESC}}){{nodes{{{}}}}}", PR_WINDOW_CREATED, PR_FIELDS));
    }
    if needs.updated {
        parts.push(format!("updated:pullRequests(states:OPEN,first:{},orderBy:{{field:UPDATED_AT,direction:DESC}}){{nodes{{{}}}}}", PR_WINDOW_UPDATED, PR_FIELDS));
    }
    if needs.labels {
        parts.push(format!("issues(first:{},orderBy:{{field:UPDATED_AT,direction:DESC}}){{nodes{{number title url updatedAt timelineItems(last:{},itemTypes:[LABELED_EVENT]){{nodes{{... on LabeledEvent{{id createdAt label{{name}} actor{{login}}}}}}}}}}}}", ISSUE_WINDOW, LABEL_WINDOW));
    }
    format!("query($owner:String!,$name:String!){{rateLimit{{cost remaining resetAt}} repository(owner:$owner,name:$name){{{}}}}}", parts.join(" "))
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RepoParts { pub host: String, pub owner: String, pub name: String }

fn all_in(s: &str, max: usize, underscore: bool) -> bool {
    !s.is_empty() && s.len() <= max
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-' || (underscore && c == b'_'))
}

/// 'github.com/owner/repo' split; None when the shape is wrong.
pub fn repo_parts(repo: &str) -> Option<RepoParts> {
    let mut it = repo.split('/');
    let (host, owner, name) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || !all_in(host, 253, false) || !all_in(owner, 100, true) || !all_in(name, 100, true) {
        return None;
    }
    Some(RepoParts { host: host.to_string(), owner: owner.to_string(), name: name.to_string() })
}

pub fn writes_allowed(permission: &str) -> bool { matches!(permission, "write" | "maintain" | "admin") }

pub fn draft_key(repo: &str, number: i64) -> String { format!("draft:{}#{}", repo, number) }

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PolledPr {
    pub number: i64, pub title: String, pub url: String, pub is_draft: bool,
    pub created_at: String, pub created_ms: Option<i64>, pub updated_ms: Option<i64>,
    pub author: String, pub base_ref: String, pub head_ref: String, pub head_oid: String,
    pub rollup: String, pub rollup_oid: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PolledLabel {
    pub id: String, pub created_at: String, pub created_ms: Option<i64>, pub label: String, pub actor: String,
    pub number: i64, pub title: String, pub url: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PollResult {
    pub opened: Vec<PolledPr>,
    pub updated: Vec<PolledPr>,
    pub labels: Vec<PolledLabel>,
    pub issue_count: i64,
    pub issue_last_updated_ms: Option<i64>,
    /// Date.parse of each full label window's oldest event time (unparsable ones left out by the host)
    pub label_window_full_ms: Vec<i64>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Event {
    pub kind: EventKind, pub repo: String, pub key: String, pub number: i64, pub title: String, pub url: String,
    pub actor: String, pub at: String, pub at_ms: Option<i64>, pub base_branch: String, pub head_branch: String,
    pub head_oid: String, pub ready: bool, pub label: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SkipLine { pub skip: Skip, pub count: i64, pub event: Option<Event> }

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Perm { pub login: String, pub verdict: Verdict }

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Repeat {
    pub event: EventKind, pub drafts: bool, pub anyone: bool, pub branch: String,
    pub authors: Vec<String>, pub labels: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct State {
    pub seen_keys: Vec<String>, pub pending: Vec<Event>, pub latest: Option<Event>, pub partial: bool,
    pub armed: i64, pub primed: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MatchInput {
    pub repeat: Repeat, pub repo: String, pub state: State, pub poll: PollResult,
    pub now: i64, pub now_iso: String, pub since: Option<i64>, pub perms: Vec<Perm>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MatchOutput {
    pub add: Vec<Event>, pub pending: Vec<Event>, pub seen: Vec<String>, pub skipped: Vec<SkipLine>,
    pub partial: bool, pub latest: Option<Event>, pub need_permission: Vec<String>,
}

fn pr_event(pr: &PolledPr, kind: EventKind, repo: &str, key: String, at: &str, at_ms: Option<i64>) -> Event {
    Event { kind, repo: repo.to_string(), key, number: pr.number, title: pr.title.clone(), url: pr.url.clone(),
        actor: pr.author.clone(), at: at.to_string(), at_ms, base_branch: pr.base_ref.clone(),
        head_branch: pr.head_ref.clone(), head_oid: pr.head_oid.clone(), ready: false, label: String::new() }
}

fn by_time(a: &Event, b: &Event) -> std::cmp::Ordering {
    if let (Some(x), Some(y)) = (a.at_ms, b.at_ms) {
        if x != y { return x.cmp(&y); }
    }
    a.number.cmp(&b.number).then_with(|| a.key.cmp(&b.key))
}

fn verdict_of(perms: &[Perm], login: &str) -> Option<Verdict> {
    perms.iter().find(|p| p.login == login).map(|p| p.verdict)
}

pub fn match_events(input: &MatchInput) -> MatchOutput {
    let (repeat, repo, state, poll, now) = (&input.repeat, &input.repo, &input.state, &input.poll, input.now);
    let armed = state.armed;
    let primed = state.primed;
    let known: HashSet<&str> = state.seen_keys.iter().map(|k| k.as_str()).chain(state.pending.iter().map(|p| p.key.as_str())).collect();
    let authors: Vec<String> = repeat.authors.iter().map(|a| a.to_lowercase()).collect();
    let labels: Vec<String> = repeat.labels.iter().map(|a| a.to_lowercase()).collect();
    let mut seen: Vec<String> = Vec::new();
    let mut skipped: Vec<SkipLine> = Vec::new();
    let mut need_permission: Vec<String> = Vec::new();
    let mut old: Vec<Event> = Vec::new();
    let mut fresh: Vec<Event> = Vec::new();

    if repeat.event == EventKind::PrOpened || repeat.event == EventKind::ChecksFailed {
        let mut prs: Vec<&PolledPr> = poll.opened.iter().chain(poll.updated.iter()).collect();
        prs.sort_by_key(|p| p.number);
        let mut at = 0;
        while at < prs.len() {
            let pr = prs[at];
            at += 1;
            if at < prs.len() && prs[at].number == pr.number { continue; }
            if !repeat.branch.is_empty() && pr.base_ref != repeat.branch { continue; }
            if !authors.is_empty() && !authors.contains(&pr.author.to_lowercase()) { continue; }
            if repeat.event == EventKind::PrOpened {
                if pr.is_draft && !repeat.drafts {
                    let dk = draft_key(repo, pr.number);
                    if !known.contains(dk.as_str()) { seen.push(dk); }
                    continue;
                }
                let key = format!("pr:{}#{}", repo, pr.number);
                if known.contains(key.as_str()) {
                    old.push(pr_event(pr, EventKind::PrOpened, repo, key, &pr.created_at, pr.created_ms));
                    continue;
                }
                if !repeat.drafts && known.contains(draft_key(repo, pr.number).as_str()) {
                    if !primed && matches!(pr.created_ms, Some(c) if c <= armed) { seen.push(key); continue; }
                    let mut e = pr_event(pr, EventKind::PrOpened, repo, key, &input.now_iso, Some(now));
                    e.ready = true;
                    fresh.push(e);
                    continue;
                }
                if matches!(pr.created_ms, Some(c) if c > armed) {
                    fresh.push(pr_event(pr, EventKind::PrOpened, repo, key, &pr.created_at, pr.created_ms));
                } else if !primed {
                    seen.push(key);
                }
            } else {
                if pr.is_draft { continue; }
                if !(pr.rollup == "FAILURE" || pr.rollup == "ERROR") || pr.head_oid.is_empty() || pr.rollup_oid != pr.head_oid { continue; }
                let key = format!("checks:{}#{}@{}", repo, pr.number, pr.head_oid);
                if known.contains(key.as_str()) {
                    old.push(pr_event(pr, EventKind::ChecksFailed, repo, key, &input.now_iso, Some(now)));
                } else if !primed {
                    seen.push(key);
                } else {
                    fresh.push(pr_event(pr, EventKind::ChecksFailed, repo, key, &input.now_iso, Some(now)));
                }
            }
        }
    } else {
        for item in &poll.labels {
            if !labels.contains(&item.label.to_lowercase()) { continue; }
            if !authors.is_empty() && !authors.contains(&item.actor.to_lowercase()) { continue; }
            let key = format!("label:{}", item.id);
            let info = Event { kind: EventKind::IssueLabeled, repo: repo.clone(), key: key.clone(), number: item.number,
                title: item.title.clone(), url: item.url.clone(), actor: item.actor.clone(), at: item.created_at.clone(),
                at_ms: item.created_ms, base_branch: String::new(), head_branch: String::new(), head_oid: String::new(),
                ready: false, label: item.label.clone() };
            if known.contains(key.as_str()) { old.push(info); continue; }
            match item.created_ms { Some(at) if at > armed => fresh.push(info), _ => continue }
        }
    }

    // age of timed events (G6); ready and checks events carry the time noticed, so they are not timed
    let mut aged: Vec<Event> = Vec::new();
    for info in fresh {
        let timed = info.kind != EventKind::ChecksFailed && !info.ready;
        if timed {
            if let Some(at) = info.at_ms {
                if now - at > EVENT_FORGET_MS { continue; }
                if now - at > EVENT_OLD_MS {
                    seen.push(info.key.clone());
                    skipped.push(SkipLine { skip: Skip::TooOld, count: 0, event: Some(info) });
                    continue;
                }
            }
        }
        aged.push(info);
    }

    let open = repeat.anyone || !authors.is_empty();
    let check = |info: &Event, need: &mut Vec<String>| -> Option<Verdict> {
        if open { return Some(Verdict::Allow); }
        if info.actor.is_empty() { return Some(Verdict::Deny); }
        let v = verdict_of(&input.perms, &info.actor);
        if v.is_none() && !need.contains(&info.actor) { need.push(info.actor.clone()); }
        v
    };
    let mut add: Vec<Event> = Vec::new();
    for info in aged {
        match check(&info, &mut need_permission) {
            Some(Verdict::Allow) => add.push(info),
            Some(Verdict::Deny) => {
                seen.push(info.key.clone());
                skipped.push(SkipLine { skip: Skip::NoPermission, count: 0, event: Some(info) });
            }
            _ => {}
        }
    }

    add.sort_by(by_time);
    let mut pending: Vec<Event> = state.pending.iter().cloned().chain(add.iter().cloned()).collect();
    pending.sort_by(by_time);
    if pending.len() > PENDING_MAX {
        let dropped: Vec<Event> = pending.drain(..pending.len() - PENDING_MAX).collect();
        skipped.push(SkipLine { skip: Skip::TooMany, count: dropped.len() as i64, event: None });
        for item in &dropped { seen.push(item.key.clone()); }
    }

    let mut candidates: Vec<&Event> = old.iter().chain(add.iter()).collect();
    candidates.sort_by(|a, b| by_time(b, a));
    if let Some(top) = candidates.first() {
        if !top.actor.is_empty() && !open && verdict_of(&input.perms, &top.actor).is_none() && !need_permission.contains(&top.actor) {
            need_permission.push(top.actor.clone());
        }
    }
    let best = candidates.iter().find(|info| open || (!info.actor.is_empty() && verdict_of(&input.perms, &info.actor) == Some(Verdict::Allow)));
    let latest = match best {
        Some(b) => match &state.latest { Some(l) if l.key == b.key => Some(l.clone()), _ => Some((*b).clone()) },
        None => state.latest.clone(),
    };

    let mut partial = false;
    if let Some(since) = input.since {
        let after = |v: Option<i64>| matches!(v, Some(t) if t > since);
        if poll.opened.len() as i64 >= PR_WINDOW_CREATED && after(poll.opened.last().and_then(|p| p.created_ms)) { partial = true; }
        if poll.updated.len() as i64 >= PR_WINDOW_UPDATED && after(poll.updated.last().and_then(|p| p.updated_ms)) { partial = true; }
        if poll.issue_count >= ISSUE_WINDOW && after(poll.issue_last_updated_ms) { partial = true; }
        if poll.label_window_full_ms.iter().any(|t| *t > since) { partial = true; }
    }
    if partial && !state.partial { skipped.push(SkipLine { skip: Skip::Partial, count: 0, event: None }); }

    MatchOutput { add, pending, seen, skipped, partial, latest, need_permission }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SeenEntry { pub key: String, pub at: String, pub at_ms: Option<i64> }

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MergedSeen { pub seen: Vec<SeenEntry>, pub overflow: i64 }

/// 90-day forgetting, new keys stamped `stamp`, cap SEEN_MAX (oldest dropped first).
pub fn merge_seen(current: &[SeenEntry], keys: &[String], now: i64, stamp: &str) -> MergedSeen {
    let mut have: HashSet<&str> = current.iter().map(|e| e.key.as_str()).collect();
    let mut fresh: Vec<SeenEntry> = current.iter().filter(|e| match e.at_ms { None => true, Some(t) => now - t <= EVENT_FORGET_MS }).cloned().collect();
    for key in keys {
        if have.insert(key.as_str()) {
            fresh.push(SeenEntry { key: key.clone(), at: stamp.to_string(), at_ms: Some(now) });
        }
    }
    let overflow = fresh.len().saturating_sub(SEEN_MAX);
    MergedSeen { seen: fresh.split_off(overflow), overflow: overflow as i64 }
}
