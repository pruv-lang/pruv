#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{CardFacts, Effect, Grade, Lang, Mode, Outcome};

// rs/rust and hand use the crate-level records; rs/llvm records (Detail, DupArgs) are pruv_elements types with owned ABI text.
#[cfg(lane_llvm)]
mod ty {
    pub use super::sol::pruv_elements::{Detail, DupArgs, PruvOption};
    pub use super::sol::pruv_owned::PruvText;
    pub type Text = PruvText;
    pub type OptText = PruvOption<PruvText>;
    pub fn ot(o: &Option<String>) -> OptText { match o { Some(s) => PruvOption::Some(PruvText::from(s.as_str())), None => PruvOption::None } }
}
#[cfg(not(lane_llvm))]
mod ty {
    pub use super::sol::{Detail, DupArgs};
    pub type Text = String;
    pub type OptText = Option<String>;
    pub fn ot(o: &Option<String>) -> OptText { o.clone() }
}
use ty::*;

#[cfg(lane_llvm)]
fn owned_text(p: PruvText) -> String { p.as_str().to_string() }
#[cfg(not(lane_llvm))]
fn owned_text(p: String) -> String { p }
// Length of a result text without copying it (the timed runs must not add a copy in one lane only).
#[cfg(lane_llvm)]
fn text_len(p: &PruvText) -> usize { p.as_str().len() }
#[cfg(not(lane_llvm))]
fn text_len(p: &String) -> usize { p.len() }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.token() { "0" => false, "1" => true, other => panic!("invalid flag {other}") }
    }
    fn text(&mut self) -> String {
        let word = self.token();
        if word == "-" { return String::new(); }
        assert_eq!(word.len() % 2, 0);
        let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }
    fn opt(&mut self) -> Option<String> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.text()) }
    }
    fn integer(&mut self) -> i64 { self.token().parse().unwrap() }
    fn unsigned(&mut self) -> u64 { self.token().parse().unwrap() }
    fn opt_int(&mut self) -> Option<i64> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.integer()) }
    }
    fn opt_unsigned(&mut self) -> Option<u64> {
        if self.0.clone().next() == Some("~") { self.token(); None } else { Some(self.unsigned()) }
    }
    fn strings(&mut self) -> Vec<String> {
        let n = self.number();
        (0..n).map(|_| self.text()).collect()
    }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn opt_hex(text: Option<&str>) -> String { match text { Some(s) => hex(s), None => "~".to_string() } }


fn outcome_of(n: usize) -> Outcome {
    match n { 0 => Outcome::Done, 1 => Outcome::Accepted, 2 => Outcome::Blocked, 3 => Outcome::Conflict, 4 => Outcome::Partial, 5 => Outcome::Failed, _ => Outcome::Unknown }
}
fn lang_of(n: usize) -> Lang { if n == 0 { Lang::Ko } else { Lang::En } }
fn grade_of(n: usize) -> Option<Grade> {
    match n { 0 => None, 1 => Some(Grade::View), 2 => Some(Grade::Setting), 3 => Some(Grade::Read), 4 => Some(Grade::Change), _ => Some(Grade::Closed) }
}
fn effect_of_n(n: usize) -> Effect { match n { 0 => Effect::Read, 1 => Effect::Low, 2 => Effect::Change, _ => Effect::Closed } }
fn mode_of(n: usize) -> Mode { match n { 0 => Mode::Ask, 1 => Mode::Workspace, _ => Mode::Full } }
fn effect_name(e: Effect) -> &'static str { match e { Effect::Read => "read", Effect::Low => "low", Effect::Change => "change", Effect::Closed => "closed" } }

fn mk_detail(message: &Option<String>, error: &Option<String>, reason: &Option<String>, conflicts: usize) -> Detail {
    Detail { message: ot(message), error: ot(error), reason: ot(reason), conflicts }
}
fn mk_dup(f: [Option<String>; 8]) -> DupArgs {
    DupArgs { text: ot(&f[0]), item_id: ot(&f[1]), turn_id: ot(&f[2]), plan_turn_id: ot(&f[3]), at_turn_id: ot(&f[4]), input_text: ot(&f[5]),
        send_text: ot(&f[6]), send_extra: ot(&f[7]) }
}

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let out = match op.as_str() {
        "N" => {
            let catalog = t_.strings();
            let raw = t_.text();
            let max = t_.number();
            let found = sol::near_action_names(&catalog, &raw, max);
            if found.is_empty() { "-".to_string() } else { found.iter().map(|n| hex(n)).collect::<Vec<_>>().join(",") }
        }
        "I" => {
            let name = t_.text();
            let kind = t_.text();
            let pair = t_.flag();
            sol::is_irreversible(&name, &kind, pair).to_string()
        }
        "C" => {
            let value = t_.text();
            let max = t_.number();
            hex(&owned_text(sol::clip(&value, max)))
        }
        "B" => {
            let text = t_.text();
            let bytes = t_.number();
            hex(&owned_text(sol::clip_bytes(&text, bytes)))
        }
        "D" => {
            let name = t_.text();
            let f = [t_.opt(), t_.opt(), t_.opt(), t_.opt(), t_.opt(), t_.opt(), t_.opt(), t_.opt()];
            opt_hex(sol::dup_material(&name, &mk_dup(f)).as_deref())
        }
        "L" => {
            let outcome = outcome_of(t_.number());
            let lang = lang_of(t_.number());
            hex(&owned_text(sol::outcome_label(outcome, lang)))
        }
        "O" => {
            let outcome = outcome_of(t_.number());
            let lang = lang_of(t_.number());
            let detail = mk_detail(&t_.opt(), &t_.opt(), &t_.opt(), t_.number());
            let line = owned_text(sol::outcome_line(outcome, &detail, lang));
            format!("{}|{}", hex(&line), opt_hex(sol::outcome_detail(&detail, lang).as_deref()))
        }
        "E" => {
            let grade = grade_of(t_.number());
            let table = effect_of_n(t_.number());
            effect_name(sol::effect_of(grade, table)).to_string()
        }
        "K" => {
            let facts = CardFacts { approve_plan: t_.flag(), question: t_.flag(), auto_approve: t_.flag(), effect: effect_of_n(t_.number()),
                grade: grade_of(t_.number()), cardless: t_.flag(), remote_computer: t_.flag() };
            sol::needs_card(&facts, mode_of(t_.number())).to_string()
        }
        other => panic!("unknown operation {other}"),
    };
    assert!(t_.0.next().is_none());
    out
}

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn add_bytes(bytes: usize) {
    let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() { ALLOCS.fetch_add(1, Relaxed); add_bytes(layout.size()); }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        let ptr = System.realloc(ptr, old, size);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            if size >= old.size() { add_bytes(size - old.size()); } else { LIVE.fetch_sub(old.size() - size, Relaxed); }
        }
        ptr
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn cell(name: &str, rounds: usize, mut run: impl FnMut() -> usize) {
    let expected = run();
    let mut samples = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let base = LIVE.load(Relaxed);
        let allocations = ALLOCS.load(Relaxed);
        PEAK.store(base, Relaxed);
        let start = Instant::now();
        let check = run();
        let ns = start.elapsed().as_nanos();
        assert_eq!(check, expected);
        assert_eq!(LIVE.load(Relaxed), base, "{name}: outstanding Rust allocator bytes");
        samples.push((ns, ALLOCS.load(Relaxed) - allocations, PEAK.load(Relaxed) - base));
    }
    samples.sort_unstable();
    let (ns, allocs, heap) = samples[rounds / 2];
    println!("{{\"cell\":\"{name}\",\"ns\":{ns},\"allocs\":{allocs},\"heap\":{heap},\"check\":{expected}}}");
}


// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // near_action_names M: a catalog of 400 names against 20000 unknown names.
    let catalog: Vec<String> = (0..400usize).map(|i| {
        let area = ["request", "notes", "boards", "app", "changes", "screen", "comments", "history"][i % 8];
        format!("{area}.{}-{}-{}", ["send", "queue", "delete", "list", "open", "merge", "resume", "approve"][i % 7], ["card", "item", "turn", "plan"][i % 4], i)
    }).collect();
    let raws: Vec<String> = (0..20_000usize).map(|i| {
        let area = ["request", "notes", "boards", "app", "changes", "screen", "comments", "history"][i % 8];
        format!("{area}.{}-{}", ["snd", "queue", "delet", "lists", "opened", "merging", "resumes", "approval"][i % 8], ["cards", "items", "turns", "plans"][i % 4])
    }).collect();
    cell("near_action_names M", rounds, || {
        let mut sum = 0usize;
        for raw in &raws { sum += black_box(sol::near_action_names(black_box(&catalog), black_box(raw), 3)).iter().map(|n| n.len()).sum::<usize>(); }
        sum
    });
    // clip_bytes M: 200000 texts of 1 KB cut at 700 bytes; L: 200 texts of 1 MB cut at 700000 bytes.
    let small: Vec<String> = (0..200_000usize).map(|i| format!("{}{}", "plain text é 中 ".repeat(60 + i % 3), "😀").chars().take(400).collect::<String>().repeat(3)).collect();
    cell("clip_bytes M", rounds, || {
        let mut sum = 0usize;
        for text in &small { sum += text_len(&black_box(sol::clip_bytes(black_box(text), 700))); }
        sum
    });
    let big: Vec<String> = (0..200usize).map(|i| format!("{}{}", "line of output with é and 中文 and 😀 text\n".repeat(25_000), i)).collect();
    cell("clip_bytes L", rounds, || {
        let mut sum = 0usize;
        for text in &big { sum += text_len(&black_box(sol::clip_bytes(black_box(text), 700_001))); }
        sum
    });
    // outcome_line M: 200000 results with messages of mixed length and conflict counts.
    let details: Vec<Detail> = (0..200_000usize).map(|i| {
        let message = if i % 5 == 0 { None } else { Some(format!("  message {i}   with\n spaces é{}  ", "x".repeat(i % 220))) };
        mk_detail(&message, &if i % 7 == 0 { Some("error text".to_string()) } else { None }, &None, i % 4)
    }).collect();
    cell("outcome_line M", rounds, || {
        let mut sum = 0usize;
        for (i, d) in details.iter().enumerate() {
            sum += text_len(&black_box(sol::outcome_line(outcome_of(i % 7), black_box(d), lang_of(i % 2))));
        }
        sum
    });
    // dup_material M: 200000 argument sets across the six action names.
    let dups: Vec<(&str, DupArgs)> = (0..200_000usize).map(|i| {
        let name = ["request.send", "request.prepare-send", "request.queue-edit", "request.repeat-turn", "request.branch-create", "request.approve-plan"][i % 6];
        let f = [Some(format!("  send this text {i} ")), Some(format!("item-{i}")), Some(format!(" turn-{i} ")), Some(format!("plan-{i}")),
            Some(format!("at-{i}")), Some(format!("input {i}")), if i % 2 == 0 { Some("send text".to_string()) } else { None }, None];
        (name, mk_dup(f))
    }).collect();
    cell("dup_material M", rounds, || {
        let mut sum = 0usize;
        for (name, args) in &dups { sum += black_box(sol::dup_material(black_box(name), black_box(args))).map_or(0, |s| s.len()); }
        sum
    });
    // needs_card M: 1000000 facts.
    let facts: Vec<CardFacts> = (0..1_000_000usize).map(|i| CardFacts { approve_plan: i % 97 == 0, question: i % 89 == 0, auto_approve: i % 5 == 0,
        effect: effect_of_n(i % 4), grade: grade_of(i % 6), cardless: i % 11 == 0, remote_computer: i % 13 == 0 }).collect();
    cell("needs_card M", rounds, || facts.iter().enumerate().filter(|(i, f)| black_box(sol::needs_card(black_box(f), mode_of(i % 3)))).count());
    // tiny cells.
    cell("is_irreversible tiny", rounds, || {
        let mut sum = 0usize;
        for i in 0..64 {
            sum += black_box(sol::is_irreversible("boards.board-delete-cards", ["undo-delete", "list-all", "x-merge-y", "get"][i % 4], i % 5 == 0)) as usize;
        }
        sum
    });
    cell("clip tiny", rounds, || {
        let value = "message with é and 😀 ".repeat(20);
        let mut sum = 0usize;
        for i in 0..64 { sum += text_len(&black_box(sol::clip(black_box(&value), 100 + i))); }
        sum
    });
    cell("outcome_label tiny", rounds, || {
        let mut sum = 0usize;
        for i in 0..64 { sum += text_len(&black_box(sol::outcome_label(outcome_of(i % 7), lang_of(i % 2)))); }
        sum
    });
    cell("effect_of tiny", rounds, || {
        let mut sum = 0usize;
        for i in 0..64 { sum += black_box(sol::effect_of(grade_of(i % 6), effect_of_n(i % 4))) as usize; }
        sum
    });
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("cases") => {
            for line in io::stdin().lock().lines() { println!("{}", case(&line.unwrap())); }
        }
        Some("smoke") => smoke(std::env::args().nth(2).unwrap().parse().unwrap()),
        _ => panic!("usage: runner cases | smoke ROUNDS"),
    }
}
