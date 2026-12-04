#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EM harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <n>` times both lanes.
// The compiled Pruv module is @SOL@, the hand Rust is @HAND@. Texts are `x` + UTF-8 hex (README.md "Entries").
//   K perm has media...            -> kinds_of_request
//   H perm has media               -> kind_of_check
//   L v1 arr item...               -> load_ok / row_ok over items `ps,os,p,o,k,v`; the rows map stays here
//   O key part origin kind         -> once_key_drop
//   D gen kind,stored,once ...     -> decide
//   W op ...                       -> the broker host below (one per lane): op = k,tab,doc,part,origin,perm,has,media,
//                                     cur,id,answer,kind; media items joined by '.', '-' for none
// The host keeps the store rows, once marks, generations, queues (in Map order), prompt ids and callbacks, and asks
// the module for every decision (settle_plan, dismiss_plan, invalidate_plan, request_code, answer_code, once_key_drop).
// Vec results are Vec<i64> on rs/rust and PruvOwned<i64> on rs/llvm; both read via as_slice().
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
}
#[global_allocator]
static A: Counting = Counting;

const KINDS: [&str; 6] = ["camera", "microphone", "geolocation", "notifications", "clipboard-read", "midi"];

fn unhex(h: &str) -> String {
    let h = &h[1..];
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hx(s: &str) -> String { let mut o = String::from("x"); for b in s.bytes() { o += &format!("{b:02x}"); } o }
fn list(w: &str) -> Vec<String> { if w == "-" { Vec::new() } else { w.split('.').map(unhex).collect() } }
fn names(k: &[i64]) -> String { k.iter().map(|&x| KINDS[x as usize]).collect::<Vec<_>>().join(",") }
fn undecided(kinds: &[i64], mask: i64) -> Vec<i64> {
    (0..kinds.len()).filter(|&i| mask & (1 << i) != 0).map(|i| kinds[i]).collect()
}

struct Op { k: u8, tab: String, doc: i64, part: String, origin: String, perm: String, has: bool, media: Vec<String>,
            cur: bool, id: String, answer: String, kind: String }

fn parse_op(w: &str) -> Op {
    let f: Vec<&str> = w.split(',').collect();
    Op { k: f[0].as_bytes()[0], tab: unhex(f[1]), doc: f[2].parse().unwrap(), part: unhex(f[3]), origin: unhex(f[4]),
         perm: unhex(f[5]), has: f[6] == "1", media: list(f[7]), cur: f[8] == "1", id: unhex(f[9]), answer: unhex(f[10]),
         kind: unhex(f[11]) }
}

#[derive(Clone)]
struct Waiter { rid: usize, doc: i64, part: String, origin: String, kinds: Vec<i64>, gen: i64 }
#[derive(Clone)]
struct Prompt { id: String, gen: i64, part: String, doc: i64, origin: String, kinds: Vec<i64> }
struct Queue { waiters: Vec<Waiter>, prompt: Option<Prompt> }

macro_rules! host {
    ($m:ident, $xs:expr) => {{
        let xs: &[Op] = $xs;
        let mut log: Vec<String> = Vec::new();
        let mut store: HashMap<(String, String, i64), i64> = HashMap::new();
        let mut gens: HashMap<String, i64> = HashMap::new();
        let mut once: HashMap<String, HashMap<String, i64>> = HashMap::new();
        let mut queues: Vec<(String, Queue)> = Vec::new();
        let mut uuid = 0;
        macro_rules! gen_of { ($p:expr) => { *gens.get($p).unwrap_or(&0) } }
        macro_rules! once_key { ($p:expr, $d:expr, $o:expr, $k:expr) => { format!("{}\n{}\n{}\n{}", $p, $d, $o, KINDS[$k as usize]) } }
        // the stored values and once marks of one request
        macro_rules! lookups { ($tab:expr, $doc:expr, $part:expr, $origin:expr, $kinds:expr, $st:expr, $on:expr) => {
            for &k in $kinds.iter() {
                $st.push(*store.get(&($part.clone(), $origin.clone(), k)).unwrap_or(&0));
                $on.push(once.get($tab).and_then(|m| m.get(&once_key!($part, $doc, $origin, k))).copied().unwrap_or(-1));
            }
        } }
        macro_rules! qidx { ($tab:expr) => { queues.iter().position(|(t, _)| t == $tab) } }
        macro_rules! settle { ($tab:expr) => {{
            let tab: &String = $tab;
            if let Some(qi) = qidx!(tab) {
                let q = &queues[qi].1;
                let (mut kinds, mut starts, mut st, mut on, mut wg, mut pg) = (vec![], vec![0i64], vec![], vec![], vec![], vec![]);
                let (mut parts, mut origins): (Vec<String>, Vec<String>) = (vec![], vec![]);
                for w in &q.waiters {
                    kinds.extend_from_slice(&w.kinds);
                    starts.push(kinds.len() as i64);
                    lookups!(tab, w.doc, w.part, w.origin, w.kinds, st, on);
                    wg.push(w.gen);
                    pg.push(gen_of!(&w.part));
                    parts.push(w.part.clone());
                    origins.push(w.origin.clone());
                }
                let (hp, pp, po, pk) = match &q.prompt {
                    Some(p) => (true, p.part.clone(), p.origin.clone(), p.kinds.clone()),
                    None => (false, String::new(), String::new(), vec![]),
                };
                let plan = $m::settle_plan(&kinds, &starts, &st, &on, &wg, &pg, &parts, &origins, hp, &pp, &po, &pk);
                let plan = plan.as_slice();
                let n = q.waiters.len();
                let mut calls: Vec<String> = Vec::new();
                let mut remaining: Vec<(Waiter, Vec<i64>)> = Vec::new();
                for (w, waiter) in q.waiters.iter().enumerate() {
                    let d = plan[w];
                    if d > 0 {
                        let lo = starts[w] as usize;
                        remaining.push((waiter.clone(), undecided(&kinds[lo..starts[w + 1] as usize], d)));
                    } else {
                        calls.push(format!("R{}:{}", waiter.rid, (d == 0) as i64));
                    }
                }
                let q = &mut queues[qi].1;
                q.waiters = remaining.iter().map(|(w, _)| w.clone()).collect();
                let before = q.prompt.as_ref().map(|p| p.id.clone());
                match plan[n] {
                    0 => q.prompt = None,
                    1 => {}
                    _ => {
                        let (h, hk) = &remaining[0];
                        uuid += 1;
                        q.prompt = Some(Prompt { id: format!("u{uuid}"), gen: h.gen, part: h.part.clone(), doc: h.doc,
                                                 origin: h.origin.clone(), kinds: hk.clone() });
                    }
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
        for (n, x) in xs.iter().enumerate() {
            match x.k {
                b'q' => {
                    let kinds = $m::kinds_of_request(&x.perm, &x.media);
                    let kinds = kinds.as_slice().to_vec();
                    if kinds.is_empty() {
                        log.push("Q-".into());
                        continue;
                    }
                    let gen = gen_of!(&x.part);
                    let (mut st, mut on) = (vec![], vec![]);
                    lookups!(&x.tab, x.doc, x.part, x.origin, kinds, st, on);
                    let d = $m::decide(&st, &on, gen);
                    let waiting = qidx!(&x.tab).map(|i| queues[i].1.waiters.len() as i64).unwrap_or(0);
                    match $m::request_code(d, waiting) {
                        0 | 2 => log.push(format!("R{n}:0")),
                        1 => log.push(format!("R{n}:1")),
                        _ => {
                            let w = Waiter { rid: n, doc: x.doc, part: x.part.clone(), origin: x.origin.clone(), kinds, gen };
                            match qidx!(&x.tab) {
                                Some(i) => queues[i].1.waiters.push(w),
                                None => queues.push((x.tab.clone(), Queue { waiters: vec![w], prompt: None })),
                            }
                            settle!(&x.tab);
                        }
                    }
                }
                b'c' => {
                    let (m0, has) = if x.has && !x.media.is_empty() { (x.media[0].as_str(), true) } else { ("", false) };
                    let k = $m::kind_of_check(&x.perm, m0, has);
                    if k < 0 {
                        log.push("H-".into());
                        continue;
                    }
                    let (mut st, mut on) = (vec![], vec![]);
                    lookups!(&x.tab, x.doc, x.part, x.origin, [k], st, on);
                    log.push(format!("A{}", ($m::decide(&st, &on, gen_of!(&x.part)) == 0) as i64));
                }
                b'a' => {
                    let qi = qidx!(&x.tab);
                    let prompt = qi.and_then(|i| queues[i].1.prompt.clone());
                    let id = if x.cur { prompt.as_ref().map(|p| p.id.clone()).unwrap_or_default() } else { x.id.clone() };
                    let code = match &prompt {
                        Some(p) => $m::answer_code(true, &p.id, &id, p.gen, gen_of!(&p.part), &x.answer),
                        None => $m::answer_code(false, "", &id, 0, 0, &x.answer),
                    };
                    if code == 0 {
                        log.push("N0".into());
                        continue;
                    }
                    let p = prompt.unwrap();
                    if code == 1 || code == 2 {
                        for &k in &p.kinds {
                            store.insert((p.part.clone(), p.origin.clone(), k), code);
                        }
                    } else if code == 3 {
                        let marks = once.entry(x.tab.clone()).or_default();
                        for &k in &p.kinds {
                            marks.insert(once_key!(p.part, p.doc, p.origin, k), p.gen);
                        }
                    } else {
                        let qi = qi.unwrap();
                        let ws = queues[qi].1.waiters.clone();
                        let (mut kinds, mut starts, mut st, mut on, mut wg) = (vec![], vec![0i64], vec![], vec![], vec![]);
                        let (mut parts, mut origins): (Vec<String>, Vec<String>) = (vec![], vec![]);
                        for w in &ws {
                            kinds.extend_from_slice(&w.kinds);
                            starts.push(kinds.len() as i64);
                            lookups!(&x.tab, w.doc, w.part, w.origin, w.kinds, st, on);
                            wg.push(w.gen);
                            parts.push(w.part.clone());
                            origins.push(w.origin.clone());
                        }
                        let plan = $m::dismiss_plan(&kinds, &starts, &st, &on, &wg, &parts, &origins, &p.part, &p.origin, &p.kinds);
                        let plan = plan.as_slice();
                        let mut keep = Vec::new();
                        let mut refused = Vec::new();
                        for (w, waiter) in ws.into_iter().enumerate() {
                            if plan[w] == 1 { refused.push(waiter) } else { keep.push(waiter) }
                        }
                        queues[qi].1.waiters = keep;
                        for w in refused {
                            log.push(format!("R{}:0", w.rid));
                        }
                    }
                    settle!(&x.tab);
                    log.push("N1".into());
                }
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
                b'i' => {
                    let g = gen_of!(&x.part);
                    gens.insert(x.part.clone(), g + 1);
                    store.retain(|(p, _, _), _| *p != x.part);
                    let tabs: Vec<String> = queues.iter().map(|(t, _)| t.clone()).collect();
                    for tab in &tabs {
                        let qi = match qidx!(tab) { Some(i) => i, None => continue };
                        let q = &queues[qi].1;
                        let parts: Vec<String> = q.waiters.iter().map(|w| w.part.clone()).collect();
                        let (hp, pp) = match &q.prompt { Some(p) => (true, p.part.clone()), None => (false, String::new()) };
                        let plan = $m::invalidate_plan(&parts, &x.part, hp, &pp);
                        let plan = plan.as_slice();
                        if plan[parts.len()] == -1 {
                            continue;
                        }
                        let q = &mut queues[qi].1;
                        let ws = std::mem::take(&mut q.waiters);
                        let mut refused = Vec::new();
                        for (w, waiter) in ws.into_iter().enumerate() {
                            if plan[w] == 1 { refused.push(waiter) } else { q.waiters.push(waiter) }
                        }
                        if plan[parts.len()] == 1 {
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
                    let k = KINDS.iter().position(|&s| s == x.kind).unwrap() as i64;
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
                let f: Vec<&str> = item.split(',').collect();
                let (p, o, k, v) = (unhex(f[2]), unhex(f[3]), unhex(f[4]), unhex(f[5]));
                if $m::row_ok(f[0] == "1", f[1] == "1", &k, &v) != 0 {
                    let key = format!("{p}\n{o}\n{k}");
                    if !rows.contains_key(&key) {
                        keys.push(key.clone());
                    }
                    rows.insert(key, [p, o, k, v]);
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
                let media: Vec<String> = if w[2] == "1" { w[3..].iter().map(|s| unhex(s)).collect() } else { vec![] };
                let k = $m::kinds_of_request(&unhex(w[1]), &media);
                if k.as_slice().is_empty() { "null".to_string() } else { names(k.as_slice()) }
            }
            "H" => {
                let k = $m::kind_of_check(&unhex(w[1]), &unhex(w[3]), w[2] == "1");
                if k < 0 { "null".to_string() } else { KINDS[k as usize].to_string() }
            }
            "L" => rows!($m, &w[1..]),
            "O" => ($m::once_key_drop(&unhex(w[1]), &unhex(w[2]), &unhex(w[3]), &unhex(w[4])) as i64).to_string(),
            "D" => {
                let gen: i64 = w[1].parse().unwrap();
                let (mut kinds, mut st, mut on) = (vec![], vec![], vec![]);
                for t in &w[2..] {
                    let f: Vec<i64> = t.split(',').map(|s| s.parse().unwrap()).collect();
                    kinds.push(f[0]);
                    st.push(f[1]);
                    on.push(f[2]);
                }
                let d = $m::decide(&st, &on, gen);
                if d == 0 { "allow".into() } else if d < 0 { "block".into() } else { format!("ask:{}", names(&undecided(&kinds, d))) }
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

// ---------------------------------------------------------------- perf (smoke, loaded)
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }
fn sum(v: &[i64]) -> u64 { v.iter().fold(0u64, |a, &x| a.wrapping_mul(31).wrapping_add(x as u64)) }

const PERMS: [&str; 8] = ["media", "media", "midiSysex", "geolocation", "notifications", "clipboard-read", "pointerLock", "midi"];
const MEDIA: [&str; 3] = ["video", "audio", "screen"];

struct Tab { kinds: Vec<i64>, starts: Vec<i64>, st: Vec<i64>, on: Vec<i64>, wg: Vec<i64>, pg: Vec<i64>, parts: Vec<String>,
             origins: Vec<String> }

fn perf(rounds: usize, n: usize) {
    let mut s: u64 = 0x2545F4914F6CDD1D;
    // kinds_of_request: n permission requests, media lists of 1..3 types
    let reqs: Vec<(&str, Vec<String>)> = (0..n).map(|_| {
        let p = PERMS[(xs(&mut s) % 8) as usize];
        let m = (0..1 + xs(&mut s) % 3).map(|_| MEDIA[(xs(&mut s) % 10).min(2) as usize].to_string()).collect();
        (p, m)
    }).collect();
    // decide: n requests of 1..6 kinds
    let dec: Vec<(Vec<i64>, Vec<i64>)> = (0..n).map(|_| {
        let k = 1 + (xs(&mut s) % 6) as usize;
        ((0..k).map(|_| [0, 0, 0, 1, 1, 2][(xs(&mut s) % 6) as usize] * (xs(&mut s) % 40 != 0) as i64).collect(),
         (0..k).map(|_| if xs(&mut s) % 4 == 0 { 3 } else { -1 }).collect())
    }).collect();
    let dec: Vec<(Vec<i64>, Vec<i64>)> = dec.into_iter().map(|(st, on)| (st.iter().map(|&v| if v == 2 && on[0] != 3 { 0 } else { v }).collect(), on)).collect();
    // settle_plan: n / 10 tabs of 20 waiters
    let tabs: Vec<Tab> = (0..(n / 10).max(1)).map(|_| {
        let mut t = Tab { kinds: vec![], starts: vec![0], st: vec![], on: vec![], wg: vec![], pg: vec![], parts: vec![], origins: vec![] };
        for _ in 0..20 {
            let k = 1 + (xs(&mut s) % 2) as usize;
            for _ in 0..k {
                t.kinds.push((xs(&mut s) % 6) as i64);
                t.st.push(if xs(&mut s) % 10 == 0 { 1 } else { 0 });
                t.on.push(-1);
            }
            t.starts.push(t.kinds.len() as i64);
            t.wg.push(0);
            t.pg.push((xs(&mut s) % 50 == 0) as i64);
            t.parts.push(format!("persist:tab-{}", xs(&mut s) % 3));
            t.origins.push(format!("https://site-{}.example", xs(&mut s) % 4));
        }
        t
    }).collect();
    // once_key_drop: n keys of up to 200 bytes
    let keys: Vec<String> = (0..n).map(|_| {
        let p = format!("persist:{}", "p".repeat((xs(&mut s) % 60) as usize));
        let o = format!("https://{}.example", "o".repeat((xs(&mut s) % 90) as usize));
        let tail = if xs(&mut s) % 2 == 0 { "camera" } else { "notifications" };
        format!("{p}\n{}\n{o}\n{tail}", xs(&mut s) % 100)
    }).collect();
    let (pp, po) = ("persist:pppppppppp".to_string(), "https://ooooo.example".to_string());
    let (r, d, t, k) = (&reqs, &dec, &tabs, &keys);
    let (pp, po) = (&pp, &po);
    let pk: Vec<i64> = vec![0];
    let pk = &pk;
    macro_rules! settle_lane { ($m:ident) => { Box::new(move || {
        let mut a = 0u64;
        for x in black_box(t).iter() {
            a = a.wrapping_add(sum($m::settle_plan(&x.kinds, &x.starts, &x.st, &x.on, &x.wg, &x.pg, &x.parts, &x.origins, true,
                                                    &x.parts[0], &x.origins[0], pk).as_slice()));
        }
        a
    }) } }
    let lanes: Vec<(&str, usize, Box<dyn Fn() -> u64>)> = vec![
        ("kinds_hand", n, Box::new(move || black_box(r).iter().map(|(p, m)| sum(hand::kinds_of_request(p, m).as_slice())).sum())),
        ("kinds_pruv", n, Box::new(move || black_box(r).iter().map(|(p, m)| sum(sol::kinds_of_request(p, m).as_slice())).sum())),
        ("decide_hand", n, Box::new(move || black_box(d).iter().map(|(a, b)| hand::decide(a, b, 3) as u64).sum())),
        ("decide_pruv", n, Box::new(move || black_box(d).iter().map(|(a, b)| sol::decide(a, b, 3) as u64).sum())),
        ("settle_hand", t.len(), settle_lane!(hand)),
        ("settle_pruv", t.len(), settle_lane!(sol)),
        ("oncekey_hand", n, Box::new(move || black_box(k).iter().map(|x| hand::once_key_drop(x, pp, po, "camera") as u64
            + hand::once_key_drop(x, "persist:", "https://.example", "notifications") as u64).sum())),
        ("oncekey_pruv", n, Box::new(move || black_box(k).iter().map(|x| sol::once_key_drop(x, pp, po, "camera") as u64
            + sol::once_key_drop(x, "persist:", "https://.example", "notifications") as u64).sum())),
    ];
    // rounds interleave the lanes (one timed call of each per round) so no lane gets a fixed position
    for (_, _, f) in lanes.iter() {
        black_box(f());
    }
    let mut times: Vec<Vec<u128>> = vec![Vec::new(); lanes.len()];
    let mut allocs = vec![0u64; lanes.len()];
    let mut checks = vec![0u64; lanes.len()];
    for r in 0..rounds {
        for j in 0..lanes.len() {
            let x = (j + r) % lanes.len();
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let t = Instant::now();
            checks[x] = black_box((lanes[x].2)());
            times[x].push(t.elapsed().as_nanos());
            allocs[x] += ALLOCS.load(Ordering::Relaxed) - a0;
        }
    }
    for (x, (name, n, _)) in lanes.iter().enumerate() {
        let m = median(times[x].clone());
        println!("{{\"lane\":\"{name}\",\"n\":{n},\"median_ns\":{m},\"per_call_ns\":{:.3},\"allocs_per_round\":{},\"check\":{}}}",
            m as f64 / *n as f64, allocs[x] / rounds as u64, checks[x]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}", case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <n>"),
    }
}
