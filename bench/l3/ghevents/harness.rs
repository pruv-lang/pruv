#![allow(dead_code, unused_imports)]
// LMAP-QL harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n> <hand|pruv>` times one lane.
// The cases lane reads the same parsed hand structs (the host's job: JSON and Date.parse stay outside). The Pruv lane gets
// them through the glue run.py pastes below (record vectors on both Pruv back ends)
// and its output is turned back into the hand types, so one `show_*` prints both lanes.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use hand::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static CUR: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        let c = CUR.fetch_add(l.size() as u64, Ordering::Relaxed) + l.size() as u64;
        PEAK.fetch_max(c, Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { CUR.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        if n >= l.size() {
            let c = CUR.fetch_add((n - l.size()) as u64, Ordering::Relaxed) + (n - l.size()) as u64;
            PEAK.fetch_max(c, Ordering::Relaxed);
        } else {
            CUR.fetch_sub((l.size() - n) as u64, Ordering::Relaxed);
        }
        System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

extern "C" { fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32; }
/// ru_maxrss as the OS reports it (KiB on Linux, bytes on macOS)
fn max_rss_raw() -> i64 { let mut u = [0i64; 18]; unsafe { getrusage(0, &mut u); } u[4] }

fn hx(b: &[u8]) -> String { if b.is_empty() { return "-".to_string(); } b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}

fn kind_of(c: i64) -> EventKind { match c { 0 => EventKind::PrOpened, 1 => EventKind::ChecksFailed, _ => EventKind::IssueLabeled } }
fn kind_code(k: EventKind) -> i64 { match k { EventKind::PrOpened => 0, EventKind::ChecksFailed => 1, EventKind::IssueLabeled => 2 } }
fn verdict_of_code(c: i64) -> Verdict { match c { 0 => Verdict::Allow, 1 => Verdict::Deny, _ => Verdict::Retry } }
fn verdict_code(v: Verdict) -> i64 { match v { Verdict::Allow => 0, Verdict::Deny => 1, Verdict::Retry => 2 } }
fn skip_of(c: i64) -> Skip { match c { 0 => Skip::TooOld, 1 => Skip::NoPermission, 2 => Skip::TooMany, _ => Skip::Partial } }
fn skip_code(s: Skip) -> i64 { match s { Skip::TooOld => 0, Skip::NoPermission => 1, Skip::TooMany => 2, Skip::Partial => 3 } }
fn has(o: Option<i64>) -> bool { o.is_some() }
fn val(o: Option<i64>) -> i64 { o.unwrap_or(0) }
fn opt(h: bool, v: i64) -> Option<i64> { if h { Some(v) } else { None } }

// ---------------------------------------------------------------- printing (judge.mjs prints the same shapes)
fn bit(b: bool) -> &'static str { if b { "1" } else { "0" } }
fn show_event(e: &Event) -> String {
    format!("{}.{}.{}.{}.{}.{}.{}.{}.{}.{}.{}.{}.{}", kind_code(e.kind), hx(e.repo.as_bytes()), hx(e.key.as_bytes()), e.number,
        hx(e.title.as_bytes()), hx(e.url.as_bytes()), hx(e.actor.as_bytes()), hx(e.at.as_bytes()), hx(e.base_branch.as_bytes()),
        hx(e.head_branch.as_bytes()), hx(e.head_oid.as_bytes()), bit(e.ready), hx(e.label.as_bytes()))
}
fn show_events(l: &[Event]) -> String { format!("L{}", l.iter().map(show_event).collect::<Vec<_>>().join(";")) }
fn show_texts(l: &[String]) -> String { format!("L{}", l.iter().map(|k| hx(k.as_bytes())).collect::<Vec<_>>().join(";")) }
fn show_skips(l: &[SkipLine]) -> String {
    let n = ["too-old", "no-permission", "too-many", "partial"];
    format!("L{}", l.iter().map(|s| format!("{}.{}.{}", n[skip_code(s.skip) as usize],
        if s.skip == Skip::TooMany { s.count.to_string() } else { "-".to_string() },
        s.event.as_ref().map(show_event).unwrap_or("-".to_string()))).collect::<Vec<_>>().join(";"))
}
fn show_output(o: &MatchOutput) -> String {
    format!("{}|{}|{}|{}|{}|{}|{}", show_events(&o.add), show_events(&o.pending), show_texts(&o.seen), show_skips(&o.skipped),
        bit(o.partial), o.latest.as_ref().map(show_event).unwrap_or("-".to_string()), show_texts(&o.need_permission))
}
fn show_seen(l: &[SeenEntry], overflow: i64) -> String {
    format!("L{}|{}", l.iter().map(|e| format!("{}.{}", hx(e.key.as_bytes()), hx(e.at.as_bytes()))).collect::<Vec<_>>().join(";"), overflow)
}
fn nd(n: sol::Needs) -> Needs { Needs { opened: n.opened, updated: n.updated, labels: n.labels } }
fn sn(n: &Needs) -> sol::Needs { sol::Needs { opened: n.opened, updated: n.updated, labels: n.labels } }
fn show_needs(n: Needs) -> String { format!("{}{}{}", bit(n.opened), bit(n.updated), bit(n.labels)) }

// ---------------------------------------------------------------- the Pruv lane's glue (run.py pastes it)
@SOLGLUE@

// One entry per hand function: match_events returns MatchOutput, merge_seen returns MergedSeen. State goes in by value.
fn sol_match(i: &MatchInput) -> MatchOutput {
    let (rp, po, pm) = (mk_repeat(i), mk_poll(i), pm_l(&i.perms));
    out_back(&sol::match_events(&rp, &i.repo, mk_state(i), &po, i.now, &i.now_iso, i.since, &pm))
}

fn sol_merge(current: &[SeenEntry], keys: &[String], now: i64, stamp: &str) -> MergedSeen {
    merged_back(&sol::merge_seen(&sn_l(current), &keys.to_vec(), now, stamp))
}

// ---------------------------------------------------------------- parsing one case line
struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.next() == "1" }
    fn ms(&mut self) -> Option<i64> { let h = self.flag(); let v = self.int(); opt(h, v) }
    fn texts(&mut self) -> Vec<String> { let n = self.int(); (0..n).map(|_| self.text()).collect() }
    fn event(&mut self) -> Event {
        let kind = kind_of(self.int());
        let (repo, key, number, title, url, actor, at) = (self.text(), self.text(), self.int(), self.text(), self.text(), self.text(), self.text());
        let at_ms = self.ms();
        Event { kind, repo, key, number, title, url, actor, at, at_ms, base_branch: self.text(), head_branch: self.text(),
            head_oid: self.text(), ready: self.flag(), label: self.text() }
    }
    fn events(&mut self) -> Vec<Event> { let n = self.int(); (0..n).map(|_| self.event()).collect() }
    fn pr(&mut self) -> PolledPr {
        let (number, title, url, is_draft) = (self.int(), self.text(), self.text(), self.flag());
        let created_at = self.text();
        let created_ms = self.ms();
        let updated_ms = self.ms();
        PolledPr { number, title, url, is_draft, created_at, created_ms, updated_ms, author: self.text(), base_ref: self.text(),
            head_ref: self.text(), head_oid: self.text(), rollup: self.text(), rollup_oid: self.text() }
    }
    fn prs(&mut self) -> Vec<PolledPr> { let n = self.int(); (0..n).map(|_| self.pr()).collect() }
    fn label(&mut self) -> PolledLabel {
        let id = self.text();
        let created_at = self.text();
        let created_ms = self.ms();
        PolledLabel { id, created_at, created_ms, label: self.text(), actor: self.text(), number: self.int(), title: self.text(), url: self.text() }
    }
    fn labels(&mut self) -> Vec<PolledLabel> { let n = self.int(); (0..n).map(|_| self.label()).collect() }
    fn input(&mut self) -> MatchInput {
        let repeat = Repeat { event: kind_of(self.int()), drafts: self.flag(), anyone: self.flag(), branch: self.text(),
            authors: self.texts(), labels: self.texts() };
        let repo = self.text();
        let seen_keys = self.texts();
        let pending = self.events();
        let latest = if self.flag() { Some(self.event()) } else { None };
        let partial = self.flag();
        let armed = self.int();
        let primed = self.flag();
        let state = State { seen_keys, pending, latest, partial, armed, primed };
        let (opened, updated, labels) = (self.prs(), self.prs(), self.labels());
        let issue_count = self.int();
        let issue_last_updated_ms = self.ms();
        let n = self.int();
        let label_window_full_ms = (0..n).map(|_| self.int()).collect();
        let poll = PollResult { opened, updated, labels, issue_count, issue_last_updated_ms, label_window_full_ms };
        let (now, now_iso) = (self.int(), self.text());
        let since = self.ms();
        let n = self.int();
        let perms = (0..n).map(|_| Perm { login: self.text(), verdict: verdict_of_code(self.int()) }).collect();
        MatchInput { repeat, repo, state, poll, now, now_iso, since, perms }
    }
    fn seen_entries(&mut self) -> Vec<SeenEntry> {
        let n = self.int();
        (0..n).map(|_| { let key = self.text(); let at = self.text(); SeenEntry { key, at, at_ms: self.ms() } }).collect()
    }
}

fn needs_bits(t: &mut Toks) -> Needs { Needs { opened: t.flag(), updated: t.flag(), labels: t.flag() } }

fn parts_text(p: Option<RepoParts>) -> String {
    match p { None => "-".to_string(), Some(p) => format!("{}.{}.{}", hx(p.host.as_bytes()), hx(p.owner.as_bytes()), hx(p.name.as_bytes())) }
}

fn run_case(line: &str) -> (String, String) {
    let mut t = Toks { t: line.split(' ').collect(), k: 0 };
    match t.next() {
        "N" => {
            let (e, d) = (kind_of(t.int()), t.flag());
            (show_needs(hand::needs_of(e, d)), show_needs(sol_needs_of(e, d)))
        }
        "M" => {
            let n = t.int();
            let l: Vec<Needs> = (0..n).map(|_| needs_bits(&mut t)).collect();
            (show_needs(hand::merge_needs(&l)), show_needs(sol_merge_needs(&l)))
        }
        "Q" => {
            let n = needs_bits(&mut t);
            (hx(hand::poll_query(n).as_bytes()), hx(sol_poll_query(n).as_bytes()))
        }
        "P" => {
            let r = t.text();
            (parts_text(hand::repo_parts(&r)), parts_text(sol_repo_parts(&r)))
        }
        "W" => { let p = t.text(); (hand::writes_allowed(&p).to_string(), sol::writes_allowed(&p).to_string()) }
        "D" => {
            let (r, n) = (t.text(), t.int());
            (hx(hand::draft_key(&r, n).as_bytes()), hx(sol_draft_key(&r, n).as_bytes()))
        }
        "E" => { let i = t.input(); (show_output(&hand::match_events(&i)), show_output(&sol_match(&i))) }
        "S" => {
            let cur = t.seen_entries();
            let keys = t.texts();
            let (now, stamp) = (t.int(), t.text());
            let h = hand::merge_seen(&cur, &keys, now, &stamp);
            let s = sol_merge(&cur, &keys, now, &stamp);
            (show_seen(&h.seen, h.overflow), show_seen(&s.seen, s.overflow))
        }
        p => panic!("bad case {p}"),
    }
}

// ---------------------------------------------------------------- perf
const BASE0: i64 = 1793491200000; // 2026-11-01T00:00:00Z
const NOW: i64 = BASE0 + 20 * 86_400_000;
/// ISO time of an epoch ms inside November 2026 (the perf times stay there)
fn iso(ms: i64) -> String {
    let d = (ms - BASE0) / 86_400_000;
    let r = (ms - BASE0) % 86_400_000;
    format!("2026-11-{:02}T{:02}:{:02}:{:02}.{:03}Z", 1 + d, (r / 3_600_000) % 24, (r / 60_000) % 60, (r / 1000) % 60, r % 1000)
}

fn perf_pr(k: usize, base: i64) -> PolledPr {
    let created = base - (k as i64) * 61_000;
    PolledPr { number: 1000 + k as i64, title: format!("fix: handle case {k} in the scheduler"),
        url: format!("https://github.com/acme/widgets/pull/{}", 1000 + k), is_draft: k % 11 == 0, created_at: iso(created),
        created_ms: Some(created), updated_ms: Some(created + 5000), author: ["alice", "Bob", "carol-bot", "dave"][k % 4].to_string(),
        base_ref: if k % 5 == 0 { "release" } else { "main" }.to_string(), head_ref: format!("feature/{k}"),
        head_oid: format!("{:040x}", k * 7919), rollup: ["SUCCESS", "FAILURE", "PENDING", "ERROR"][k % 4].to_string(),
        rollup_oid: format!("{:040x}", if k % 3 == 0 { k * 7919 } else { k }) }
}

/// a poll with `n` PRs in each list, a third of them already known, 20 pending, 8 permissions
fn perf_input(n: usize, event: EventKind) -> MatchInput {
    let now = NOW;
    let base = now - 3_600_000;
    let opened: Vec<PolledPr> = (0..n).map(|k| perf_pr(k, base)).collect();
    let updated: Vec<PolledPr> = (n / 2..n + n / 2).map(|k| perf_pr(k, base)).collect();
    let mut seen_keys: Vec<String> = (0..n / 3).map(|k| format!("pr:github.com/acme/widgets#{}", 1000 + 3 * k)).collect();
    seen_keys.extend((0..n / 3).map(|k| format!("draft:github.com/acme/widgets#{}", 1000 + 11 * k)));
    seen_keys.extend((0..n / 5).map(|k| format!("checks:github.com/acme/widgets#{}@{:040x}", 1000 + 4 * k, (4 * k) * 7919)));
    let pending: Vec<Event> = (0..20).map(|k| Event { kind: EventKind::PrOpened, repo: "github.com/acme/widgets".into(),
        key: format!("pr:github.com/acme/widgets#{}", 50 + k), number: 50 + k as i64, title: "pending".into(), url: "u".into(),
        actor: "alice".into(), at: iso(base - 1_000_000 + k as i64), at_ms: Some(base - 1_000_000 + k as i64), base_branch: "main".into(),
        head_branch: "h".into(), head_oid: "o".into(), ready: false, label: String::new() }).collect();
    let labels: Vec<PolledLabel> = (0..n).map(|k| PolledLabel { id: format!("L{k}"), created_at: iso(base - (k as i64) * 7000),
        created_ms: Some(base - (k as i64) * 7000), label: ["bug", "Needs-Review", "wontfix"][k % 3].to_string(),
        actor: ["alice", "bob"][k % 2].to_string(), number: 5000 + k as i64, title: format!("issue {k}"), url: format!("u{k}") }).collect();
    MatchInput {
        repeat: Repeat { event, drafts: false, anyone: false, branch: "main".into(), authors: vec![], labels: vec!["bug".into(), "needs-review".into()] },
        repo: "github.com/acme/widgets".into(),
        state: State { seen_keys, pending, latest: None, partial: false, armed: now - 30 * 86_400_000, primed: true },
        poll: PollResult { opened, updated, labels, issue_count: n as i64, issue_last_updated_ms: Some(base), label_window_full_ms: vec![base] },
        now, now_iso: iso(now),
        since: Some(base - 600_000),
        perms: ["alice", "Bob", "carol-bot", "dave"].iter().enumerate().map(|(k, l)| Perm { login: l.to_string(),
            verdict: [Verdict::Allow, Verdict::Deny, Verdict::Allow, Verdict::Retry][k] }).collect(),
    }
}

fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

struct Sample { ns: u128, allocs: u64, peak: u64, check: u64 }
struct Cell { name: &'static str, run: Box<dyn Fn() -> Sample> }

fn measure(run: impl FnOnce() -> u64) -> Sample {
    let base = CUR.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    let t = Instant::now();
    let check = black_box(run());
    Sample { ns: t.elapsed().as_nanos(), allocs: ALLOCS.load(Ordering::Relaxed) - a0,
             peak: PEAK.load(Ordering::Relaxed) - base, check }
}

fn cell(name: &'static str, run: impl Fn() -> u64 + 'static) -> Cell {
    Cell { name, run: Box::new(move || measure(&run)) }
}

// Cases keep the full round trip. Perf starts from native inputs and observes the
// native result in both lanes. The generated entry and its drops stay timed.
fn match_cell(name: &'static str, input: MatchInput, lane_sol: bool) -> Cell {
    macro_rules! check {
        ($o:expr) => {{
            let o = $o;
            let size = match name {
                "match_pr" => o.add.len() + o.pending.len() + o.seen.len() + o.skipped.len(),
                "match_checks" => o.add.len() + o.pending.len() + o.seen.len() + o.need_permission.len(),
                "match_labels" => o.add.len() + o.pending.len() + o.skipped.len(),
                "match_small" => o.add.len() + o.seen.len(),
                _ => unreachable!(),
            };
            size as u64
        }};
    }
    let count = if name == "match_small" { 200 } else { 1 };
    if !lane_sol {
        return cell(name, move || (0..count).map(|_| check!(hand::match_events(black_box(&input)))).sum());
    }
    let rp = mk_repeat(&input);
    let po = mk_poll(&input);
    let pm = pm_l(&input.perms);
    let state = mk_state(&input);
    let MatchInput { repo, now, now_iso, since, .. } = input;
    let run = move |st| {
        let (r, repo, st, poll, now, iso, since, perms) =
            black_box((&rp, &repo, st, &po, now, &now_iso, since, &pm));
        check!(sol::match_events(r, repo, st, poll, now, iso, since, perms))
    };
    Cell { name, run: Box::new(move || {
        // State is consumed. Provide a fresh input before starting each sample.
        if count == 1 {
            let st = state.clone();
            measure(|| run(st))
        } else {
            let mut states = (0..count).map(|_| state.clone()).collect::<Vec<_>>();
            measure(|| states.drain(..).map(&run).sum())
        }
    }) }
}

fn cells(lane_sol: bool, n: usize) -> Vec<Cell> {
    let mut v = vec![
        match_cell("match_pr", perf_input(n, EventKind::PrOpened), lane_sol),
        match_cell("match_checks", perf_input(n, EventKind::ChecksFailed), lane_sol),
        match_cell("match_labels", perf_input(n, EventKind::IssueLabeled), lane_sol),
        match_cell("match_small", perf_input(40, EventKind::PrOpened), lane_sol),
    ];
    let cur: Vec<_> = (0..n).map(|k| SeenEntry { key: format!("pr:github.com/acme/widgets#{k}"),
        at: iso(NOW - (k as i64) * 3_000_000), at_ms: Some(NOW - (k as i64) * 3_000_000) }).collect();
    let keys: Vec<_> = (0..n).map(|k| format!("pr:github.com/acme/widgets#{}", k + n / 2)).collect();
    let stamp = iso(NOW);
    if lane_sol {
        let current = sn_l(&cur);
        v.push(cell("merge_seen", move || {
            let r = sol::merge_seen(black_box(&current), &keys, NOW, &stamp);
            (r.seen.len() as i64 + r.overflow) as u64
        }));
    } else {
        v.push(cell("merge_seen", move || {
            let r = hand::merge_seen(black_box(&cur), &keys, NOW, &stamp);
            (r.seen.len() as i64 + r.overflow) as u64
        }));
    }
    let repos: &'static Vec<String> = Box::leak(Box::new((0..n).map(|k| if k % 7 == 0 { format!("github.com/org-{k}/repo.name_{k}/x") }
        else { format!("github.com/org-{k}/repo.name_{k}") }).collect()));
    let list: &'static Vec<Needs> = Box::leak(Box::new((0..n).map(|k| Needs { opened: k % 3 == 0, updated: k % 5 == 0, labels: k % 7 == 6 }).collect()));
    let sol_list: &'static SolNeedsList = Box::leak(Box::new(sol_needs_list(list)));
    if lane_sol {
        v.push(cell("poll_query", move || (0..n).map(|k| sol_poll_query(black_box(Needs { opened: k % 2 == 0, updated: k % 3 == 0, labels: k % 5 != 0 })).len() as u64).sum()));
        v.push(cell("repo_parts", move || (0..n).map(|k| sol_repo_parts(black_box(&repos[k])).map(|p| p.name.len() as u64 + 1).unwrap_or(0)).sum()));
        v.push(cell("needs_merge", move || (0..n).map(|k| { let a = sol_needs_k(k, k % 2 == 0).clone(); a.opened as u64 + a.updated as u64 + a.labels as u64 }).sum::<u64>() + sol_merge_list(black_box(sol_list)).opened as u64));
        v.push(cell("draft_key", move || (0..n).map(|k| sol_draft_key(black_box(&repos[k]), k as i64).len() as u64).sum()));
    } else {
        v.push(cell("poll_query", move || (0..n).map(|k| hand::poll_query(black_box(Needs { opened: k % 2 == 0, updated: k % 3 == 0, labels: k % 5 != 0 })).len() as u64).sum()));
        v.push(cell("repo_parts", move || (0..n).map(|k| hand::repo_parts(black_box(&repos[k])).map(|p| p.name.len() as u64 + 1).unwrap_or(0)).sum()));
        v.push(cell("needs_merge", move || (0..n).map(|k| { let a = hand::needs_of(kind_of((k % 3) as i64), k % 2 == 0); a.opened as u64 + a.updated as u64 + a.labels as u64 }).sum::<u64>() + hand::merge_needs(black_box(list)).opened as u64));
        v.push(cell("draft_key", move || (0..n).map(|k| hand::draft_key(black_box(&repos[k]), k as i64).len() as u64).sum()));
    }
    v
}

fn perf(rounds: usize, n: usize, lane: &str) {
    let sol_lane = lane == "pruv";
    let all = cells(sol_lane, n);
    for c in all.iter() {
        black_box((c.run)());
        let mut times = Vec::new();
        let mut allocs = 0;
        let mut peak = 0;
        let mut sum = 0;
        for _ in 0..rounds {
            let sample = (c.run)();
            times.push(sample.ns);
            peak = peak.max(sample.peak);
            allocs += sample.allocs;
            sum = sample.check;
        }
        let allocs = allocs / rounds as u64;
        // The M poll alone used to clone 24 strings per row. The merge adapter
        // copied 3 input strings per row plus both fields of each returned entry.
        if sol_lane && n == 2000 {
            match c.name {
                "match_checks" => assert!(allocs < 24 * n as u64, "poll copies in timed sample: {allocs}"),
                "merge_seen" => assert!(allocs < 7 * n as u64, "seen copies in timed sample: {allocs}"),
                _ => {}
            }
        }
        println!("{{\"lane\":\"{lane}\",\"cell\":\"{}\",\"n\":{n},\"median_ns\":{},\"allocs_per_round\":{allocs},\"peak_heap_bytes\":{peak},\"check\":{sum}}}",
            c.name, median(times));
    }
    println!("{{\"lane\":\"{lane}\",\"cell\":\"_rss\",\"n\":{n},\"max_rss_raw\":{}}}", max_rss_raw());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                let (h, s) = run_case(line);
                println!("{h}\t{s}");
            }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> <hand|pruv>"),
    }
}
