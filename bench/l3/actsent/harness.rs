#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

/// The readSentFrom answer every lane is converted to (the Pruv `SentFlat` fields; `via` 0 ai, 1 local, 2 remote).
pub struct Flat {
    via: u8, session_id: String, turn_id: String, session_title: Option<String>, chain_id: String, chain_count: usize,
    root_via: u8, scheduled: bool, remote_run: bool, device_id: String, device_name: Option<String>, has_ai_mark: bool,
    ai_title: Option<String>,
}

/// A turn as read off the wire: enum indexes in the TS union order.
pub struct TurnIn {
    approvals: Vec<(usize, usize)>, steps: Vec<Option<usize>>, activity: Vec<usize>, has_delivery: bool, prompt: String,
    attachment_count: usize, steers: Vec<usize>,
}

// hand: `Option<SentFrom>` (enum) converted to `Flat` here, the one place the hand enum is flattened (README
// "Flattened"); rs/rust and rs/llvm: `Option<SentFlat>`. Turn: hand / rs/rust `&Turn` with `Vec`s; rs/llvm
// `pruv_elements::Turn` with `PruvOwned` / `PruvText` (built outside the timed loop).
#[cfg(not(lane_llvm))]
mod ty {
    use super::{Flat, TurnIn};
    use super::sol::{self, Activity, ActivityKind, Approval, ApprovalKind, ApprovalStatus, BrowserStep, LeanOut, NoImage, Steer};
    pub type Turn = sol::Turn;
    const AK: [ApprovalKind; 9] = [ApprovalKind::Command, ApprovalKind::FileChange, ApprovalKind::Question, ApprovalKind::Elicitation,
        ApprovalKind::BrowserOrigin, ApprovalKind::BrowserHandoff, ApprovalKind::BrowserAction, ApprovalKind::McpTool, ApprovalKind::AppAction];
    const AS: [ApprovalStatus; 4] = [ApprovalStatus::Pending, ApprovalStatus::Accepted, ApprovalStatus::Declined, ApprovalStatus::Expired];
    const NI: [NoImage; 8] = [NoImage::External, NoImage::UserTab, NoImage::Human, NoImage::Limit, NoImage::Dialog, NoImage::Closed,
        NoImage::Changed, NoImage::Failed];
    const AC: [ActivityKind; 10] = [ActivityKind::Note, ActivityKind::Reasoning, ActivityKind::Plan, ActivityKind::Command,
        ActivityKind::FileChange, ActivityKind::Tool, ActivityKind::WebSearch, ActivityKind::Image, ActivityKind::Agent, ActivityKind::Notice];
    pub fn turn(t: &TurnIn) -> Turn {
        sol::Turn {
            approvals: t.approvals.iter().map(|&(k, s)| Approval { kind: AK[k], status: AS[s] }).collect(),
            steps: t.steps.iter().map(|s| BrowserStep { no_image: s.map(|i| NI[i]) }).collect(),
            activity: t.activity.iter().map(|&k| Activity { kind: AC[k] }).collect(),
            has_delivery: t.has_delivery, prompt: t.prompt.clone(), attachment_count: t.attachment_count,
            steers: t.steers.iter().map(|&n| Steer { delivery_count: n }).collect(),
        }
    }
    pub fn saw_external(t: &Turn) -> bool { sol::saw_external(t) }
    pub fn unattended_screen(t: &Turn) -> bool { sol::unattended_screen(t) }

    #[cfg(lane_hand)]
    pub fn read_sent_from(text: &str) -> Option<Flat> {
        use sol::{Root, SentFrom};
        fn root(flat: &mut Flat, r: Root) {
            match r {
                Root::Local { scheduled, remote_run } => { flat.root_via = 1; flat.scheduled = scheduled; flat.remote_run = remote_run; }
                Root::Remote { device_id, device_name, ai } => {
                    flat.root_via = 2; flat.device_id = device_id; flat.device_name = device_name;
                    if let Some(ai) = ai { flat.has_ai_mark = true; flat.ai_title = ai.session_title; }
                }
            }
        }
        let mut flat = Flat { via: 0, session_id: String::new(), turn_id: String::new(), session_title: None, chain_id: String::new(),
            chain_count: 0, root_via: 0, scheduled: false, remote_run: false, device_id: String::new(), device_name: None,
            has_ai_mark: false, ai_title: None };
        match sol::read_sent_from(text)? {
            SentFrom::Ai { session_id, turn_id, session_title, chain_id, chain_count, root: r } => {
                flat.session_id = session_id; flat.turn_id = turn_id; flat.session_title = session_title;
                flat.chain_id = chain_id; flat.chain_count = chain_count;
                root(&mut flat, r);
            }
            SentFrom::Root(r) => { root(&mut flat, r); flat.via = flat.root_via; }
        }
        Some(flat)
    }
    #[cfg(lane_hand)]
    pub fn sent_size(text: &str) -> usize {
        match sol::read_sent_from(text) {
            Some(sol::SentFrom::Ai { session_id, session_title, root, .. }) => session_id.len() + session_title.map_or(0, |t| t.len())
                + match root { sol::Root::Remote { device_id, .. } => device_id.len(), sol::Root::Local { .. } => 1 },
            Some(sol::SentFrom::Root(_)) => 2,
            None => 0,
        }
    }
    #[cfg(not(lane_hand))]
    pub fn read_sent_from(text: &str) -> Option<Flat> { super::flat(sol::read_sent_from(text)?) }
    #[cfg(not(lane_hand))]
    pub fn sent_size(text: &str) -> usize {
        match sol::read_sent_from(text) {
            Some(f) => if f.via == sol::Via::Ai {
                f.session_id.len() + f.session_title.map_or(0, |t| t.len()) + if f.root_via == sol::Via::Remote { f.device_id.len() } else { 1 }
            } else { 2 },
            None => 0,
        }
    }

    pub fn lean(text: &str) -> Option<String> {
        match sol::lean_result_of(text) { LeanOut::Same => None, LeanOut::Lean(t) => Some(t) }
    }
    pub fn lean_size(text: &str) -> usize {
        match sol::lean_result_of(text) { LeanOut::Same => 0, LeanOut::Lean(t) => t.len() }
    }
    pub fn merge(value: &str, bytes: usize, extra: &str, guide: &str, attach: bool) -> String {
        sol::limited_with_merge_next_step(value, bytes, extra, guide, attach)
    }
    pub fn merge_size(value: &str, bytes: usize, extra: &str, guide: &str, attach: bool) -> usize {
        sol::limited_with_merge_next_step(value, bytes, extra, guide, attach).len()
    }
    pub fn outcome(text: &str) -> Option<String> { sol::outcome_detail_i18n(text) }
}

#[cfg(lane_llvm)]
mod ty {
    use super::{Flat, TurnIn};
    use super::sol::{self, Steer};
    use sol::pruv_elements::{self as e, PruvOption};
    use sol::pruv_owned::PruvOwned;
    pub type Turn = e::Turn;
    const AK: [e::ApprovalKind; 9] = [e::ApprovalKind::Command, e::ApprovalKind::FileChange, e::ApprovalKind::Question,
        e::ApprovalKind::Elicitation, e::ApprovalKind::BrowserOrigin, e::ApprovalKind::BrowserHandoff, e::ApprovalKind::BrowserAction,
        e::ApprovalKind::McpTool, e::ApprovalKind::AppAction];
    const AS: [e::ApprovalStatus; 4] = [e::ApprovalStatus::Pending, e::ApprovalStatus::Accepted, e::ApprovalStatus::Declined,
        e::ApprovalStatus::Expired];
    const NI: [e::NoImage; 8] = [e::NoImage::External, e::NoImage::UserTab, e::NoImage::Human, e::NoImage::Limit, e::NoImage::Dialog,
        e::NoImage::Closed, e::NoImage::Changed, e::NoImage::Failed];
    const AC: [e::ActivityKind; 10] = [e::ActivityKind::Note, e::ActivityKind::Reasoning, e::ActivityKind::Plan, e::ActivityKind::Command,
        e::ActivityKind::FileChange, e::ActivityKind::Tool, e::ActivityKind::WebSearch, e::ActivityKind::Image, e::ActivityKind::Agent,
        e::ActivityKind::Notice];
    pub fn turn(t: &TurnIn) -> Turn {
        let mut approvals = PruvOwned::with_capacity(t.approvals.len());
        for &(k, s) in &t.approvals { approvals.push(e::Approval { kind: AK[k], status: AS[s] }); }
        let mut steps = PruvOwned::with_capacity(t.steps.len());
        for s in &t.steps { steps.push(e::BrowserStep { no_image: match s { Some(i) => PruvOption::Some(NI[*i]), None => PruvOption::None } }); }
        let mut activity = PruvOwned::with_capacity(t.activity.len());
        for &k in &t.activity { activity.push(e::Activity { kind: AC[k] }); }
        let mut steers = PruvOwned::with_capacity(t.steers.len());
        for &n in &t.steers { steers.push(Steer { delivery_count: n }); }
        e::Turn { approvals, steps, activity, has_delivery: t.has_delivery, prompt: PruvOwned::from_str(&t.prompt),
            attachment_count: t.attachment_count, steers }
    }
    pub fn saw_external(t: &Turn) -> bool { sol::saw_external(t) }
    pub fn unattended_screen(t: &Turn) -> bool { sol::unattended_screen(t) }
    pub fn read_sent_from(text: &str) -> Option<Flat> { super::flat(sol::read_sent_from(text)?) }
    pub fn sent_size(text: &str) -> usize {
        match sol::read_sent_from(text) {
            Some(f) => if f.via == sol::Via::Ai {
                f.session_id.len() + f.session_title.map_or(0, |t| t.len()) + if f.root_via == sol::Via::Remote { f.device_id.len() } else { 1 }
            } else { 2 },
            None => 0,
        }
    }
    pub fn lean(text: &str) -> Option<String> {
        match sol::lean_result_of(text) { e::LeanOut::Same => None, e::LeanOut::Lean(t) => Some(t.as_str().to_string()) }
    }
    pub fn lean_size(text: &str) -> usize {
        match sol::lean_result_of(text) { e::LeanOut::Same => 0, e::LeanOut::Lean(t) => t.len() }
    }
    pub fn merge(value: &str, bytes: usize, extra: &str, guide: &str, attach: bool) -> String {
        sol::limited_with_merge_next_step(value, bytes, extra, guide, attach).as_str().to_string()
    }
    pub fn merge_size(value: &str, bytes: usize, extra: &str, guide: &str, attach: bool) -> usize {
        sol::limited_with_merge_next_step(value, bytes, extra, guide, attach).len()
    }
    pub fn outcome(text: &str) -> Option<String> { sol::outcome_detail_i18n(text) }
}

#[cfg(not(lane_hand))]
fn flat(f: sol::SentFlat) -> Option<Flat> {
    let via = |v: sol::Via| match v { sol::Via::Ai => 0, sol::Via::Local => 1, sol::Via::Remote => 2 };
    Some(Flat {
        via: via(f.via), session_id: f.session_id, turn_id: f.turn_id, session_title: f.session_title, chain_id: f.chain_id,
        chain_count: f.chain_count, root_via: via(f.root_via), scheduled: f.scheduled, remote_run: f.remote_run,
        device_id: f.device_id, device_name: f.device_name, has_ai_mark: f.has_ai_mark, ai_title: f.ai_title,
    })
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    // `s<hex>` (a text, `s` alone is empty).
    fn text(&mut self) -> String { let w = self.token(); assert!(w.starts_with('s')); unhex(&w[1..]) }
    fn num(&mut self) -> usize { self.token().parse().unwrap() }
}

fn unhex(word: &str) -> String {
    assert_eq!(word.len() % 2, 0);
    let bytes = (0..word.len()).step_by(2).map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn hex(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2 + 1);
    out.push('s');
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

// JSON.stringify of a string.
fn quoted(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
}

// JSON.stringify of the SentFrom value in readRoot / readSentFrom key order.
fn sent_json(f: &Flat) -> String {
    let mut root = String::new();
    if f.root_via == 1 {
        root.push_str("{\"via\":\"local\"");
        if f.scheduled { root.push_str(",\"scheduled\":true"); }
        if f.remote_run { root.push_str(",\"remoteRun\":true"); }
    } else {
        root.push_str("{\"via\":\"remote\",\"deviceId\":");
        quoted(&mut root, &f.device_id);
        if let Some(n) = &f.device_name { root.push_str(",\"deviceName\":"); quoted(&mut root, n); }
        if f.has_ai_mark {
            root.push_str(",\"ai\":{");
            if let Some(t) = &f.ai_title { root.push_str("\"sessionTitle\":"); quoted(&mut root, t); }
            root.push('}');
        }
    }
    root.push('}');
    if f.via != 0 { return root; }
    let mut out = String::from("{\"via\":\"ai\",\"sessionId\":");
    quoted(&mut out, &f.session_id);
    out.push_str(",\"turnId\":");
    quoted(&mut out, &f.turn_id);
    if let Some(t) = &f.session_title { out.push_str(",\"sessionTitle\":"); quoted(&mut out, t); }
    out.push_str(",\"chainId\":");
    quoted(&mut out, &f.chain_id);
    write!(out, ",\"chainCount\":{},\"root\":{root}}}", f.chain_count).unwrap();
    out
}

fn turn_of(t: &mut Tokens) -> TurnIn {
    let has_delivery = t.token() == "1";
    let attachment_count = t.num();
    let prompt = t.text();
    let n = t.num();
    let approvals = (0..n).map(|_| (t.num(), t.num())).collect();
    let n = t.num();
    let steps = (0..n).map(|_| match t.token() { "~" => None, w => Some(w.parse().unwrap()) }).collect();
    let n = t.num();
    let activity = (0..n).map(|_| t.num()).collect();
    let n = t.num();
    let steers = (0..n).map(|_| t.num()).collect();
    TurnIn { approvals, steps, activity, has_delivery, prompt, attachment_count, steers }
}

// Wire (texts as Tokens::text):
//   `S text`                         readSentFrom             -> `~` | JSON.stringify(sentFrom) (hex)
//   `L text`                         leanResultOf             -> `=` (same value) | the lean JSON text (hex)
//   `M bytes attach value extra guide` limitedWithMergeNextStep -> the JSON text (hex)
//   `T delivery attachments prompt nA (kind status)*nA nB (noImage|~)*nB nC kind*nC nD count*nD`
//                                    sawExternal, unattendedScreen -> two digits
//   `O text`                         outcomeDetailI18n        -> `~` | the WireText JSON text (hex)
fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "S" => { let text = t.text(); ty::read_sent_from(&text).map_or("~".to_string(), |f| hex(&sent_json(&f))) }
        "L" => { let text = t.text(); ty::lean(&text).map_or("=".to_string(), |s| hex(&s)) }
        "M" => {
            let bytes = t.num();
            let attach = t.token() == "1";
            let (value, extra, guide) = (t.text(), t.text(), t.text());
            hex(&ty::merge(&value, bytes, &extra, &guide, attach))
        }
        "T" => {
            let turn = ty::turn(&turn_of(&mut t));
            format!("{}{}", u8::from(ty::saw_external(&turn)), u8::from(ty::unattended_screen(&turn)))
        }
        "O" => { let text = t.text(); ty::outcome(&text).map_or("~".to_string(), |s| hex(&s)) }
        other => panic!("unknown operation {other}"),
    };
    assert!(t.0.next().is_none());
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

// An app-action result of about `bytes` bytes: an object of request records with text, numbers, nested objects.
fn result_text(bytes: usize, salt: usize, lean: bool) -> String {
    let mut out = String::with_capacity(bytes + 256);
    out.push('{');
    if lean { write!(out, "\"__leanSnapshot\":true,\"session\":{{\"id\":\"chat-{salt}\",\"title\":\"작업 \\\"{salt}\\\"\"}},").unwrap(); }
    out.push_str("\"requests\":[");
    let mut i = salt;
    let mut first = true;
    while out.len() < bytes {
        if !first { out.push(','); }
        first = false;
        write!(out, "{{\"id\":\"turn-{i}\",\"status\":\"{}\",\"prompt\":\"요청 {i}: 파일을 고쳐 줘\\n\\t\\\"quoted\\\" 😀\",\"tokens\":{},\"steps\":[{{\"kind\":\"command\",\"ok\":true}}]}}",
               ["completed", "running", "failed"][i % 3], 1000 + i * 7).unwrap();
        i += 1;
    }
    out.push_str("],\"total\":");
    write!(out, "{}", i - salt).unwrap();
    out.push_str(",\"nextCursor\":null}");
    out
}

fn sent_text(i: usize) -> String {
    format!("{{\"via\":\"ai\",\"sessionId\":\"chat-{:08x}\",\"turnId\":\"turn_{:06}\",\"sessionTitle\":\"리팩터링 작업 {} — \\\"search\\\" 고치기\",\"chainId\":\"chain-{}\",\"chainCount\":{},\"root\":{{\"via\":\"remote\",\"deviceId\":\"desk-{}\",\"deviceName\":\"Studio Mac {}\",\"ai\":{{\"sessionTitle\":\"원격 대화 {}\"}}}}}}",
            0x5ba5_eaca + i, i, i, i % 7, 1 + i % 9, i, i, i)
}

fn small_turn(i: usize) -> TurnIn {
    TurnIn {
        approvals: vec![], steps: vec![], activity: vec![], has_delivery: i % 4 != 3,
        prompt: [" \n", "", "\u{3000}\t", "고쳐 줘"][i % 4].to_string(), attachment_count: 0,
        steers: (0..i % 3).map(|k| (k + i) % 2 + 1).collect(),
    }
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    // read_sent_from S: 1e6 reads of 4 AI senders with a remote root (device name, AI title).
    let senders: Vec<String> = (0..4).map(sent_text).collect();
    cell("read_sent_from S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += black_box(ty::sent_size(black_box(&senders[i % 4]))); }
        sum
    });
    // lean_result_of M: 1e4 reads of 2 lean snapshots of 64 KiB.
    let leans: Vec<String> = (0..2).map(|s| result_text(64 * 1024, s, true)).collect();
    cell("lean_result_of M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize { sum += black_box(ty::lean_size(black_box(&leans[i % 2]))); }
        sum
    });
    // limited_with_merge_next_step M: 1e4 merges of 2 results of 64 KiB cut to 4096 bytes, guide attached.
    let guide = "합치기 절차: 1) 하위 대화의 결과를 읽는다 2) \"merge\" 동작을 부른다\n3) 충돌은 사용자에게 묻는다".repeat(4);
    let extra = "\"outcome\":{\"status\":\"done\",\"count\":3}";
    let values: Vec<String> = (0..2).map(|s| result_text(64 * 1024, s, false)).collect();
    cell("limited_with_merge_next_step M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize { sum += black_box(ty::merge_size(black_box(&values[i % 2]), 4096, extra, &guide, true)); }
        sum
    });
    // limited_with_merge_next_step L: 50 merges of 2 results of 4 MiB under an 8 MiB cap (the whole text is kept).
    let large: Vec<String> = (0..2).map(|s| result_text(4 * 1024 * 1024, s, false)).collect();
    cell("limited_with_merge_next_step L", rounds, || {
        let mut sum = 0usize;
        for i in 0..50usize { sum += black_box(ty::merge_size(black_box(&large[i % 2]), 8 * 1024 * 1024, extra, &guide, true)); }
        sum
    });
    // saw_external M: 1e4 checks of 2 turns of 200 approvals / 200 steps / 2000 activities, none external.
    let busy: Vec<ty::Turn> = (0..2).map(|s| ty::turn(&TurnIn {
        approvals: (0..200).map(|k| ((k + s) % 9, if (k + s) % 9 == 4 { 2 } else { (k * 7) % 4 })).collect(),
        steps: (0..200).map(|k| if k % 5 == 0 { None } else { Some(1 + (k + s) % 7) }).collect(),
        activity: (0..2000).map(|k| { let a = (k + s) % 10; if a == 6 { 5 } else { a } }).collect(),
        has_delivery: true, prompt: String::new(), attachment_count: 0, steers: vec![1, 2],
    })).collect();
    cell("saw_external M", rounds, || {
        let mut sum = 0usize;
        for i in 0..10_000usize { sum += usize::from(black_box(ty::saw_external(black_box(&busy[i % 2])))); }
        sum + 1
    });
    // unattended_screen S: 1e6 checks of 4 small turns (blank / JS-space prompts, 0-2 steers).
    let small: Vec<ty::Turn> = (0..4).map(|i| ty::turn(&small_turn(i))).collect();
    cell("unattended_screen S", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += usize::from(black_box(ty::unattended_screen(black_box(&small[i % 4])))); }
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
