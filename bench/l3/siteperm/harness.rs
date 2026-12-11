#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-ACU harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes;
// `mem <n> <lane>` runs one lane once and prints its allocations and peak heap (run.py adds the max RSS).
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Texts are `x` + UTF-8 hex, `-` is "not a string"
// (README.md "Entries").
//   K perm media...                -> kinds_of_request
//   H perm media|-                 -> kind_of_check
//   L v1 arr item...               -> load_ok / row_value over items `partition,origin,kind,value`; the rows map stays here
//   O key part origin kind         -> once_key_drop
//   D gen kind,stored,once ...     -> decide
//   W op ...                       -> the broker host below (one per lane): op = k,tab,doc,part,origin,perm,media,cur,id,
//                                     answer,kind; media items joined by '.', '-' for none
// The host keeps the store rows, once marks, generations, queues (in Map order), prompt ids and callbacks, and asks
// the module for every decision (decide, settle_plan, dismiss_plan, invalidate_plan, request_step, answer_check,
// answer_of, once_key_drop). Packets (codes, text) live only here.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
fn grow(n: usize) { let now = LIVE.fetch_add(n as u64, Ordering::Relaxed) + n as u64; PEAK.fetch_max(now, Ordering::Relaxed); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); grow(l.size()); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); LIVE.fetch_sub(l.size() as u64, Ordering::Relaxed); grow(n); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

const KINDS: [&str; 6] = ["camera", "microphone", "geolocation", "notifications", "clipboard-read", "midi"];

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn opt(w: &str) -> Option<String> { if w == "-" { None } else { Some(unhex(w)) } }
fn hx(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o += &format!("{b:02x}"); } o }
fn list(w: &str) -> Vec<String> { if w == "-" { Vec::new() } else { w.split('.').map(unhex).collect() } }
fn names(k: &[usize]) -> String { k.iter().map(|&x| KINDS[x]).collect::<Vec<_>>().join(",") }

// kind <-> table position, per lane
macro_rules! code {
    ($m:ident, $k:expr) => {
        match $k {
            $m::PermKind::Camera => 0usize,
            $m::PermKind::Microphone => 1,
            $m::PermKind::Geolocation => 2,
            $m::PermKind::Notifications => 3,
            $m::PermKind::ClipboardRead => 4,
            $m::PermKind::Midi => 5,
        }
    };
}
macro_rules! kind {
    ($m:ident, $i:expr) => {
        [$m::PermKind::Camera, $m::PermKind::Microphone, $m::PermKind::Geolocation, $m::PermKind::Notifications,
         $m::PermKind::ClipboardRead, $m::PermKind::Midi][$i]
    };
}
// The one shape difference: the hand returns `Decision`, the Pruv entry `decide_entry` returns `Decided { verdict, ask }`.
// `decide` -> (0 allow / 1 block / 2 ask, the asked kinds)
macro_rules! lane {
    (hand, decide, $k:expr, $at:expr) => {
        match hand::decide($k, $at) {
            hand::Decision::Allow => (0u8, Vec::new()),
            hand::Decision::Block => (1u8, Vec::new()),
            hand::Decision::Ask(a) => (2u8, a),
        }
    };
    (sol, decide, $k:expr, $at:expr) => {{
        let d = sol::decide_entry($k, $at);
        let v = match d.verdict { sol::Verdict::Allow => 0u8, sol::Verdict::Block => 1, sol::Verdict::Ask => 2 };
        (v, d.ask)
    }};
    (hand, request, $k:expr, $at:expr, $w:expr) => {
        hand::request_step(&hand::decide($k, $at), $w)
    };
    (sol, request, $k:expr, $at:expr, $w:expr) => {
        sol::request_step(sol::decide_entry($k, $at).verdict, $w)
    };
}

struct Op { k: u8, tab: String, doc: i64, part: String, origin: String, perm: String, media: Vec<String>, cur: bool,
            id: String, answer: String, kind: String }

fn parse_op(w: &str) -> Op {
    let f: Vec<&str> = w.split(',').collect();
    Op { k: f[0].as_bytes()[0], tab: unhex(f[1]), doc: f[2].parse().unwrap(), part: unhex(f[3]), origin: unhex(f[4]),
         perm: unhex(f[5]), media: list(f[6]), cur: f[7] == "1", id: unhex(f[8]), answer: unhex(f[9]), kind: unhex(f[10]) }
}

#[derive(Clone)]
struct Wait { rid: usize, doc: i64, part: String, origin: String, kinds: Vec<usize>, gen: usize }
#[derive(Clone)]
struct Ask { id: String, gen: usize, part: String, doc: i64, origin: String, kinds: Vec<usize> }
struct Queue { waiters: Vec<Wait>, prompt: Option<Ask> }

macro_rules! host {
    ($m:ident, $xs:expr) => {{
        let xs: &[Op] = $xs;
        let mut log: Vec<String> = Vec::new();
        let mut store: HashMap<(String, String, usize), $m::StoredValue> = HashMap::new();
        let mut gens: HashMap<String, usize> = HashMap::new();
        let mut once: HashMap<String, HashMap<String, usize>> = HashMap::new();
        let mut queues: Vec<(String, Queue)> = Vec::new();
        let mut uuid = 0;
        macro_rules! gen_of { ($p:expr) => { *gens.get($p).unwrap_or(&0) } }
        macro_rules! once_key { ($p:expr, $d:expr, $o:expr, $k:expr) => { format!("{}\n{}\n{}\n{}", $p, $d, $o, KINDS[$k]) } }
        // the kinds of one request with their stored values and once marks
        macro_rules! lookups { ($tab:expr, $doc:expr, $part:expr, $origin:expr, $kinds:expr) => {
            $kinds.iter().map(|&k| $m::KindState {
                kind: kind!($m, k),
                stored: store.get(&($part.clone(), $origin.clone(), k)).copied(),
                once: once.get($tab).and_then(|m| m.get(&once_key!($part, $doc, $origin, k))).copied(),
            }).collect::<Vec<$m::KindState>>()
        } }
        macro_rules! waiters { ($tab:expr, $ws:expr) => {
            $ws.iter().map(|w| $m::Waiter {
                partition: w.part.clone(), origin: w.origin.clone(), at: w.gen, part_gen: gen_of!(&w.part),
                kinds: lookups!($tab, w.doc, w.part, w.origin, w.kinds),
            }).collect::<Vec<$m::Waiter>>()
        } }
        macro_rules! prompt_of { ($p:expr) => {
            $m::Prompt { id: $p.id.clone(), at: $p.gen, partition: $p.part.clone(), origin: $p.origin.clone(),
                         kinds: $p.kinds.iter().map(|&k| kind!($m, k)).collect() }
        } }
        macro_rules! qidx { ($tab:expr) => { queues.iter().position(|(t, _)| t == $tab) } }
        macro_rules! settle { ($tab:expr) => {{
            let tab: &String = $tab;
            if let Some(qi) = qidx!(tab) {
                let q = &queues[qi].1;
                let ws = waiters!(tab, q.waiters);
                let prompt = q.prompt.as_ref().map(|p| prompt_of!(p));
                let plan = $m::settle_plan(&ws, &prompt);
                let mut calls: Vec<String> = Vec::new();
                let mut remaining: Vec<usize> = Vec::new();
                for (w, waiter) in q.waiters.iter().enumerate() {
                    match plan.steps[w] {
                        $m::WaiterStep::Wait => remaining.push(w),
                        $m::WaiterStep::Allow => calls.push(format!("R{}:1", waiter.rid)),
                        $m::WaiterStep::Stale | $m::WaiterStep::Block => calls.push(format!("R{}:0", waiter.rid)),
                    }
                }
                let head: Option<Ask> = match plan.prompt {
                    $m::PromptStep::New => {
                        let h = &q.waiters[remaining[0]];
                        let ask = lane!($m, decide, &ws[remaining[0]].kinds, h.gen).1;
                        uuid += 1;
                        Some(Ask { id: format!("u{uuid}"), gen: h.gen, part: h.part.clone(), doc: h.doc,
                                   origin: h.origin.clone(), kinds: ask.iter().map(|&k| code!($m, k)).collect() })
                    }
                    _ => None,
                };
                let q = &mut queues[qi].1;
                q.waiters = remaining.iter().map(|&w| q.waiters[w].clone()).collect();
                let before = q.prompt.as_ref().map(|p| p.id.clone());
                match plan.prompt {
                    $m::PromptStep::Clear => q.prompt = None,
                    $m::PromptStep::Keep => {}
                    $m::PromptStep::New => q.prompt = head,
                }
                let after = q.prompt.as_ref().map(|p| p.id.clone());
                if q.prompt.is_none() {
                    queues.remove(qi);
                }
                log.extend(calls);
                if before != after {
                    log.push(format!("G{tab}"));
                }
            }
        }} }
        macro_rules! answer { ($x:expr) => {{
            let x: &Op = $x;
            let qi = qidx!(&x.tab);
            let prompt = qi.and_then(|i| queues[i].1.prompt.clone());
            let id = if x.cur { prompt.as_ref().map(|p| p.id.clone()).unwrap_or_default() } else { x.id.clone() };
            let target = prompt.as_ref().map(|p| prompt_of!(p));
            let part_gen = prompt.as_ref().map(|p| gen_of!(&p.part)).unwrap_or(0);
            match $m::answer_check(&target, &id, part_gen) {
                Err($m::AnswerError::Stale) => log.push("Nstale".into()),
                Ok(()) => {
                    let p = prompt.unwrap();
                    match $m::answer_of(&x.answer) {
                        a @ ($m::Answer::Allow | $m::Answer::Block) => {
                            let v = if a == $m::Answer::Allow { $m::StoredValue::Allow } else { $m::StoredValue::Block };
                            for &k in &p.kinds {
                                store.insert((p.part.clone(), p.origin.clone(), k), v);
                            }
                        }
                        $m::Answer::Once => {
                            let marks = once.entry(x.tab.clone()).or_default();
                            for &k in &p.kinds {
                                marks.insert(once_key!(p.part, p.doc, p.origin, k), p.gen);
                            }
                        }
                        $m::Answer::Dismiss => {
                            let qi = qi.unwrap();
                            let ws = waiters!(&x.tab, queues[qi].1.waiters);
                            let plan = $m::dismiss_plan(&ws, target.as_ref().unwrap());
                            let old = std::mem::take(&mut queues[qi].1.waiters);
                            let mut refused = Vec::new();
                            for (w, waiter) in old.into_iter().enumerate() {
                                if plan.contains(&w) { refused.push(waiter) } else { queues[qi].1.waiters.push(waiter) }
                            }
                            for w in refused {
                                log.push(format!("R{}:0", w.rid));
                            }
                        }
                    }
                    settle!(&x.tab);
                    log.push("N1".into());
                }
            }
        }} }
        for (n, x) in xs.iter().enumerate() {
            match x.k {
                b'q' => {
                    let kinds: Vec<usize> = $m::kinds_of_request(&x.perm, &x.media).iter().map(|&k| code!($m, k)).collect();
                    if kinds.is_empty() {
                        log.push("Q-".into());
                        continue;
                    }
                    let gen = gen_of!(&x.part);
                    let states = lookups!(&x.tab, x.doc, x.part, x.origin, kinds);
                    let waiting = qidx!(&x.tab).map(|i| queues[i].1.waiters.len()).unwrap_or(0);
                    match lane!($m, request, &states, gen, waiting) {
                        $m::RequestStep::Denied | $m::RequestStep::Refused => log.push(format!("R{n}:0")),
                        $m::RequestStep::Granted => log.push(format!("R{n}:1")),
                        $m::RequestStep::Enqueue => {
                            let w = Wait { rid: n, doc: x.doc, part: x.part.clone(), origin: x.origin.clone(), kinds, gen };
                            match qidx!(&x.tab) {
                                Some(i) => queues[i].1.waiters.push(w),
                                None => queues.push((x.tab.clone(), Queue { waiters: vec![w], prompt: None })),
                            }
                            settle!(&x.tab);
                        }
                    }
                }
                b'c' => {
                    let k = match $m::kind_of_check(&x.perm, &x.media.first().cloned()) {
                        Some(k) => code!($m, k),
                        None => {
                            log.push("H-".into());
                            continue;
                        }
                    };
                    let states = lookups!(&x.tab, x.doc, x.part, x.origin, [k]);
                    log.push(format!("A{}", (lane!($m, decide, &states, gen_of!(&x.part)).0 == 0) as i64));
                }
                b'a' => answer!(x),
                b'r' => {
                    once.remove(&x.tab);
                    if let Some(i) = qidx!(&x.tab) {
                        let (_, q) = queues.remove(i);
                        for w in &q.waiters {
                            log.push(format!("R{}:0", w.rid));
                        }
                        if q.prompt.is_some() {
                            log.push(format!("G{}", x.tab));
                        }
                    }
                }
                // `I` is `i` with an answer made from inside the store clear (after the generation rose)
                b'i' | b'I' => {
                    let g = gen_of!(&x.part);
                    gens.insert(x.part.clone(), g + 1);
                    store.retain(|(p, _, _), _| *p != x.part);
                    if x.k == b'I' {
                        answer!(x);
                    }
                    let tabs: Vec<String> = queues.iter().map(|(t, _)| t.clone()).collect();
                    for tab in &tabs {
                        let qi = match qidx!(tab) { Some(i) => i, None => continue };
                        let q = &queues[qi].1;
                        let parts: Vec<String> = q.waiters.iter().map(|w| w.part.clone()).collect();
                        let pp: Option<String> = q.prompt.as_ref().map(|p| p.part.clone());
                        let plan = $m::invalidate_plan(&parts, &x.part, &pp);
                        if plan.prompt == $m::PromptFate::Untouched {
                            continue;
                        }
                        let q = &mut queues[qi].1;
                        let ws = std::mem::take(&mut q.waiters);
                        let mut refused = Vec::new();
                        for (w, waiter) in ws.into_iter().enumerate() {
                            if plan.refused.contains(&w) { refused.push(waiter) } else { q.waiters.push(waiter) }
                        }
                        if plan.prompt == $m::PromptFate::Dropped {
                            q.prompt = None;
                        }
                        for w in refused {
                            log.push(format!("R{}:0", w.rid));
                        }
                        settle!(tab);
                        log.push(format!("G{tab}"));
                    }
                }
                b'x' => {
                    for marks in once.values_mut() {
                        marks.retain(|key, _| !$m::once_key_drop(key, &x.part, &x.origin, &x.kind));
                    }
                    let k = KINDS.iter().position(|&s| s == x.kind).unwrap();
                    let had = store.remove(&(x.part.clone(), x.origin.clone(), k)).is_some();
                    log.push(format!("X{}", had as i64));
                }
                b'p' => {
                    match qidx!(&x.tab).and_then(|i| queues[i].1.prompt.as_ref()) {
                        Some(p) => log.push(format!("P{}:{}:{}", p.id, hx(&p.origin), names(&p.kinds))),
                        None => log.push("P_".into()),
                    }
                }
                _ => panic!("op"),
            }
        }
        if log.is_empty() { "_".to_string() } else { log.join(" ") }
    }};
}

// the load: the rows map keyed `${partition}\n${origin}\n${kind}` (a later row replaces the value in place)
macro_rules! rows {
    ($m:ident, $w:expr) => {{
        let w: &[&str] = $w;
        let mut keys: Vec<String> = Vec::new();
        let mut rows: HashMap<String, [String; 4]> = HashMap::new();
        if $m::load_ok(w[0] == "1", w[1] == "1") {
            for item in &w[2..] {
                let f: Vec<Option<String>> = item.split(',').map(opt).collect();
                if let Some(v) = $m::row_value(&f[0], &f[1], &f[2], &f[3]) {
                    let (p, o, k) = (f[0].clone().unwrap(), f[1].clone().unwrap(), f[2].clone().unwrap());
                    let v = match v { $m::StoredValue::Allow => "allow", $m::StoredValue::Block => "block" };
                    let key = format!("{p}\n{o}\n{k}");
                    if !rows.contains_key(&key) {
                        keys.push(key.clone());
                    }
                    rows.insert(key, [p, o, k, v.to_string()]);
                }
            }
        }
        if keys.is_empty() { "_".to_string() }
        else { keys.iter().map(|k| rows[k].iter().map(|s| hx(s)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(" ") }
    }};
}

macro_rules! direct {
    ($m:ident, $w:expr) => {{
        let w: &[&str] = $w;
        match w[0] {
            "K" => {
                let media: Vec<String> = w[2..].iter().map(|s| unhex(s)).collect();
                let k: Vec<usize> = $m::kinds_of_request(&unhex(w[1]), &media).iter().map(|&k| code!($m, k)).collect();
                if k.is_empty() { "null".to_string() } else { names(&k) }
            }
            "H" => match $m::kind_of_check(&unhex(w[1]), &opt(w[2])) {
                Some(k) => KINDS[code!($m, k)].to_string(),
                None => "null".to_string(),
            },
            "L" => rows!($m, &w[1..]),
            "O" => ($m::once_key_drop(&unhex(w[1]), &unhex(w[2]), &unhex(w[3]), &unhex(w[4])) as i64).to_string(),
            "D" => {
                let gen: usize = w[1].parse().unwrap();
                let states: Vec<$m::KindState> = w[2..].iter().map(|t| {
                    let f: Vec<i64> = t.split(',').map(|s| s.parse().unwrap()).collect();
                    $m::KindState {
                        kind: kind!($m, f[0] as usize),
                        stored: [None, Some($m::StoredValue::Allow), Some($m::StoredValue::Block)][f[1] as usize],
                        once: usize::try_from(f[2]).ok(),
                    }
                }).collect();
                let (v, ask) = lane!($m, decide, &states, gen);
                match v {
                    0 => "allow".to_string(),
                    1 => "block".to_string(),
                    _ => format!("ask:{}", names(&ask.iter().map(|&k| code!($m, k)).collect::<Vec<_>>())),
                }
            }
            "W" => {
                let xs: Vec<Op> = w[1..].iter().map(|s| parse_op(s)).collect();
                host!($m, &xs)
            }
            _ => panic!("bad case"),
        }
    }};
}

fn case(line: &str) -> String {
    let w: Vec<&str> = line.split(' ').filter(|s| !s.is_empty()).collect();
    format!("{}\t{}", direct!(hand, &w), direct!(sol, &w))
}

// ---------------------------------------------------------------- perf (smoke)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn mix(a: u64, x: usize) -> u64 { a.wrapping_mul(31).wrapping_add(x as u64 + 1) }

const PERMS: [&str; 8] = ["media", "media", "midiSysex", "geolocation", "notifications", "clipboard-read", "pointerLock", "midi"];
const MEDIA: [&str; 3] = ["video", "audio", "screen"];

// plain inputs; each lane's records are built from them once, outside the timed loop
type State = (usize, u8, bool); // kind, stored (0 none, 1 allow, 2 block), once mark at generation 3
struct Row { part: String, origin: String, part_gen: usize, kinds: Vec<State> }
struct Inputs { reqs: Vec<(&'static str, Vec<String>)>, dec: Vec<Vec<State>>, tabs: Vec<Vec<Row>>, keys: Vec<String> }

fn inputs(n: usize) -> Inputs {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    // kinds_of_request: n permission requests, media lists of 1..3 types
    let reqs = (0..n).map(|_| {
        let p = PERMS[(xs(&mut s) % 8) as usize];
        let m = (0..1 + xs(&mut s) % 3).map(|_| MEDIA[(xs(&mut s) % 10).min(2) as usize].to_string()).collect();
        (p, m)
    }).collect();
    // decide: n requests of 1..6 kinds
    let dec = (0..n).map(|_| {
        let k = 1 + (xs(&mut s) % 6) as usize;
        let mut v: Vec<State> = (0..k).map(|i| {
            let stored = [0u8, 0, 0, 1, 1, 2][(xs(&mut s) % 6) as usize] * (xs(&mut s) % 40 != 0) as u8;
            (i, stored, xs(&mut s) % 4 == 0)
        }).collect();
        if !v[0].2 {
            for x in v.iter_mut() { if x.1 == 2 { x.1 = 0; } }
        }
        v
    }).collect();
    // settle_plan: n / 10 tabs of 20 waiters
    let tabs = (0..(n / 10).max(1)).map(|_| (0..20).map(|_| {
        let k = 1 + (xs(&mut s) % 2) as usize;
        let kinds = (0..k).map(|_| ((xs(&mut s) % 6) as usize, (xs(&mut s) % 10 == 0) as u8, false)).collect();
        let part_gen = (xs(&mut s) % 50 == 0) as usize;
        Row { part: format!("persist:tab-{}", xs(&mut s) % 3), origin: format!("https://site-{}.example", xs(&mut s) % 4),
              part_gen, kinds }
    }).collect()).collect();
    // once_key_drop: n keys of up to 200 bytes
    let keys = (0..n).map(|_| {
        let p = format!("persist:{}", "p".repeat((xs(&mut s) % 60) as usize));
        let o = format!("https://{}.example", "o".repeat((xs(&mut s) % 90) as usize));
        let tail = if xs(&mut s) % 2 == 0 { "camera" } else { "notifications" };
        format!("{p}\n{}\n{o}\n{tail}", xs(&mut s) % 100)
    }).collect();
    Inputs { reqs, dec, tabs, keys }
}

macro_rules! records {
    ($name:ident, $m:ident) => {
        fn $name(x: &Inputs, at: usize) -> (Vec<Vec<$m::KindState>>, Vec<(Vec<$m::Waiter>, Option<$m::Prompt>)>) {
            let state = |s: &State, at: usize| $m::KindState {
                kind: kind!($m, s.0),
                stored: [None, Some($m::StoredValue::Allow), Some($m::StoredValue::Block)][s.1 as usize],
                once: if s.2 { Some(at) } else { None },
            };
            let dec = x.dec.iter().map(|v| v.iter().map(|s| state(s, at)).collect()).collect();
            let tabs = x.tabs.iter().map(|rows| {
                let ws: Vec<$m::Waiter> = rows.iter().map(|r| $m::Waiter {
                    partition: r.part.clone(), origin: r.origin.clone(), at: 0, part_gen: r.part_gen,
                    kinds: r.kinds.iter().map(|s| state(s, 0)).collect(),
                }).collect();
                let prompt = Some($m::Prompt { id: "u1".to_string(), at: 0, partition: rows[0].part.clone(),
                                               origin: rows[0].origin.clone(), kinds: vec![$m::PermKind::Camera] });
                (ws, prompt)
            }).collect();
            (dec, tabs)
        }
    };
}
records!(records_hand, hand);
records!(records_sol, sol);

type Lane<'a> = (&'static str, Box<dyn Fn() -> u64 + 'a>);

macro_rules! kinds_lane { ($m:ident, $x:expr) => {{
    let x = $x;
    Box::new(move || {
        black_box(&x.reqs).iter().fold(0u64, |a, (p, m)| {
            $m::kinds_of_request(p, m).iter().fold(mix(a, 0), |a, &k| mix(a, code!($m, k)))
        })
    })
}} }
macro_rules! decide_lane { ($m:ident, $d:expr) => {{
    let d = $d;
    Box::new(move || {
        black_box(d).iter().fold(0u64, |a, v| {
            let (verdict, ask) = lane!($m, decide, v, 3);
            ask.iter().fold(mix(a, verdict as usize), |a, &k| mix(a, code!($m, k)))
        })
    })
}} }
macro_rules! settle_lane { ($m:ident, $t:expr) => {{
    let t = $t;
    Box::new(move || {
        black_box(t).iter().fold(0u64, |a, (ws, prompt)| {
            let plan = $m::settle_plan(ws, prompt);
            let a = plan.steps.iter().fold(a, |a, &s| mix(a, match s {
                $m::WaiterStep::Stale => 0, $m::WaiterStep::Allow => 1, $m::WaiterStep::Block => 2, $m::WaiterStep::Wait => 3,
            }));
            mix(a, match plan.prompt { $m::PromptStep::Clear => 0, $m::PromptStep::Keep => 1, $m::PromptStep::New => 2 })
        })
    })
}} }
macro_rules! oncekey_lane { ($m:ident, $x:expr) => {{
    let x = $x;
    Box::new(move || {
        black_box(&x.keys).iter().map(|k| $m::once_key_drop(k, "persist:pppppppppp", "https://ooooo.example", "camera") as u64
            + $m::once_key_drop(k, "persist:", "https://.example", "notifications") as u64).sum()
    })
}} }

type HandRecords = (Vec<Vec<hand::KindState>>, Vec<(Vec<hand::Waiter>, Option<hand::Prompt>)>);
type SolRecords = (Vec<Vec<sol::KindState>>, Vec<(Vec<sol::Waiter>, Option<sol::Prompt>)>);

// hand / pruv pairs, hand first
fn lanes<'a>(x: &'a Inputs, h: &'a HandRecords, s: &'a SolRecords) -> Vec<Lane<'a>> {
    vec![
        ("kinds_hand", kinds_lane!(hand, x)),
        ("kinds_pruv", kinds_lane!(sol, x)),
        ("decide_hand", decide_lane!(hand, &h.0)),
        ("decide_pruv", decide_lane!(sol, &s.0)),
        ("settle_hand", settle_lane!(hand, &h.1)),
        ("settle_pruv", settle_lane!(sol, &s.1)),
        ("oncekey_hand", oncekey_lane!(hand, x)),
        ("oncekey_pruv", oncekey_lane!(sol, x)),
    ]
}

fn perf(rounds: usize, n: usize) {
    let x = inputs(n);
    let (h, s) = (records_hand(&x, 3), records_sol(&x, 3));
    let lanes = lanes(&x, &h, &s);
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
            }
        }
        for j in 0..2 {
            println!("{{\"lane\":\"{}\",\"n\":{n},\"median_ns\":{},\"check\":{}}}", pair[j].0, median(times[j].clone()), sums[j]);
        }
    }
}

fn mem(n: usize, name: &str) {
    let x = inputs(n);
    let (h, s) = (records_hand(&x, 3), records_sol(&x, 3));
    let lanes = lanes(&x, &h, &s);
    let run = &lanes.iter().find(|l| l.0 == name).expect("lane").1;
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let a0 = ALLOCS.load(Ordering::Relaxed);
    black_box(run());
    println!("{{\"allocs\":{},\"peak_heap\":{}}}", ALLOCS.load(Ordering::Relaxed) - a0, PEAK.load(Ordering::Relaxed) - base);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        "mem" => mem(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <n> | mem <n> <lane>"),
    }
}
