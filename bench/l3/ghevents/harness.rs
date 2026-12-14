#![allow(dead_code, unused_imports)]
// Fixture transport only. Both implementations receive the original date strings.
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
    out_back(&sol::match_events(&rp, &i.repo, mk_state(i), &po, i.now, i.since, &pm))
}

fn sol_merge(current: &[SeenEntry], keys: &[String], now: i64) -> MergedSeen {
    merged_back(&sol::merge_seen(&sn_l(current), &keys.to_vec(), now))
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
        Event { kind, repo, key, number, title, url, actor, at, base_branch: self.text(), head_branch: self.text(),
            head_oid: self.text(), ready: self.flag(), label: self.text() }
    }
    fn events(&mut self) -> Vec<Event> { let n = self.int(); (0..n).map(|_| self.event()).collect() }
    fn pr(&mut self) -> PolledPr {
        let (number, title, url, is_draft) = (self.int(), self.text(), self.text(), self.flag());
        let created_at = self.text();
        let updated_at = self.text();
        PolledPr { number, title, url, is_draft, created_at, updated_at, author: self.text(), base_ref: self.text(),
            head_ref: self.text(), head_oid: self.text(), rollup: self.text(), rollup_oid: self.text() }
    }
    fn prs(&mut self) -> Vec<PolledPr> { let n = self.int(); (0..n).map(|_| self.pr()).collect() }
    fn label(&mut self) -> PolledLabel {
        let id = self.text();
        let created_at = self.text();
        PolledLabel { id, created_at, label: self.text(), actor: self.text(), number: self.int(), title: self.text(), url: self.text() }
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
        let armed = self.text();
        let primed = self.flag();
        let state = State { seen_keys, pending, latest, partial, armed, primed };
        let (opened, updated, labels) = (self.prs(), self.prs(), self.labels());
        let issue_count = self.int();
        let issue_last_updated = self.text();
        let n = self.int();
        let label_window_full = (0..n).map(|_| self.text()).collect();
        let poll = PollResult { opened, updated, labels, issue_count, issue_last_updated, label_window_full };
        let now=self.int();
        let since = self.ms();
        let n = self.int();
        let perms = (0..n).map(|_| Perm { login: self.text(), verdict: verdict_of_code(self.int()) }).collect();
        MatchInput { repeat, repo, state, poll, now, since, perms }
    }
    fn seen_entries(&mut self) -> Vec<SeenEntry> {
        let n = self.int();
        (0..n).map(|_| { let key = self.text(); let at = self.text(); SeenEntry { key, at } }).collect()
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
            let now=t.int();
            let h = hand::merge_seen(&cur, &keys, now);
            let s = sol_merge(&cur, &keys, now);
            (show_seen(&h.seen, h.overflow), show_seen(&s.seen, s.overflow))
        }
        p => panic!("bad case {p}"),
    }
}

// ---------------------------------------------------------------- perf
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

// Only the exact-shape permission predicate is timed.
fn cells(lane_sol: bool, n: usize) -> Vec<Cell> {
    let values = ["read", "write", "maintain", "admin", "ADMIN", "none"];
    if lane_sol {
        vec![cell("writes", move || (0..n).map(|k| sol::writes_allowed(black_box(values[k%6])) as u64).sum())]
    } else {
        vec![cell("writes", move || (0..n).map(|k| hand::writes_allowed(black_box(values[k%6])) as u64).sum())]
    }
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
