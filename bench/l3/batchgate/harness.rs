#![allow(dead_code, unused_imports, unused_mut)]
// LMAP-NW harness: `cases <file>` prints `<hand>\t<pruv>` per case line (judge.mjs encoding); `perf <rounds>` times both lanes.
// The compiled Pruv module and the hand Rust are the two `#[path]` mods. `Vec<i64>` results are a `Vec` on rs/rust and a
// `PruvOwned<i64>` on rs/llvm (run.py fills OUTIMPL). The host glue (the Session / Turn / Delegation objects, timers, the
// microtask list and the callbacks) is the same code on both lanes: `lane!` expands it once per lane, only the entries differ.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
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

trait Ints { fn ints(&self) -> &[i64]; }
impl Ints for Vec<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn s(&mut self) -> String { self.next().to_string() }
    fn ids(&mut self) -> Vec<String> { let n = self.int(); (0..n).map(|_| self.s()).collect() }
}

// completedAt: absent / unparsable (NaN) / epoch ms
#[derive(Clone, Copy)]
enum Comp { None, Nan, Ms(i64) }
fn comp(t: &mut Toks) -> Comp { match t.next() { "n" => Comp::None, "x" => Comp::Nan, v => Comp::Ms(v.parse().unwrap()) } }
fn ms(c: Comp) -> i64 { match c { Comp::Ms(v) => v, _ => 0 } }

struct Tn { id: String, status: i64, comp: Comp, origin: Option<String> }
struct Dl { id: String, turn: String, status: i64, wait: bool, canceled: bool, comp: Comp }
struct Qi { id: String, state: i64, ids: Vec<String>, reason: String, origin: String }
enum Op { Settle(String), Ended(usize), Fire(String) }
struct W {
    turns: Vec<Tn>, dels: Vec<Dl>, queue: Vec<Qi>, recturn: Option<String>, budget: Vec<String>, now: i64, closing: bool,
    gone: bool, timers: BTreeMap<String, Option<i64>>, calls: Vec<String>, micro: Vec<String>, seq: usize,
}
fn parse_w(t: &mut Toks) -> (W, Op) {
    let k = t.s();
    let a = t.s();
    let now = t.int();
    let closing = t.int() != 0;
    let gone = t.int() != 0;
    let pre = t.s();
    let nt = t.int();
    let turns: Vec<Tn> = (0..nt).map(|_| { let id = t.s(); let status = t.int(); let comp = comp(t); let o = t.s();
        Tn { id, status, comp, origin: if o == "-" { None } else { Some(o) } } }).collect();
    let nd = t.int();
    let dels: Vec<Dl> = (0..nd).map(|_| Dl { id: t.s(), turn: t.s(), status: t.int(), wait: t.int() != 0, canceled: t.int() != 0, comp: comp(t) }).collect();
    let nq = t.int();
    let queue: Vec<Qi> = (0..nq).map(|_| { let id = t.s(); let state = t.int(); let ids = t.ids(); let reason = t.s();
        Qi { id, state, ids, reason, origin: "-".into() } }).collect();
    let rt = t.s();
    let budget = t.ids();
    let mut timers = BTreeMap::new();
    if pre != "-" { timers.insert(format!("s:{pre}"), None); }
    let op = match k.as_str() { "settle" => Op::Settle(a), "ended" => Op::Ended(a.parse().unwrap()), _ => Op::Fire(a) };
    (W { turns, dels, queue, recturn: if rt == "-" { None } else { Some(rt) }, budget, now, closing, gone, timers, calls: vec![], micro: vec![], seq: 0 }, op)
}

macro_rules! lane {
    ($lane:ident, $name:ident) => {
        mod $lane {
            use super::*;
            use super::$name as m;

            fn rel(w: &mut W, key: &str) { w.calls.push(format!("R:{key}")); w.timers.remove(key); }
            fn release_session(w: &mut W) {
                let keys: Vec<String> = w.timers.keys().filter(|k| k.starts_with("s:")).cloned().collect();
                for k in keys { rel(w, &k); }
            }
            fn waiting(w: &W, turn: Option<&str>) -> Vec<usize> {
                let wait: Vec<i64> = w.dels.iter().map(|d| d.wait as i64).collect();
                let canceled: Vec<i64> = w.dels.iter().map(|d| d.canceled as i64).collect();
                let running: Vec<i64> = w.dels.iter().map(|d| (d.status == 0) as i64).collect();
                let turn_ok: Vec<i64> = w.dels.iter().map(|d| turn.map_or(1, |t| (d.turn == t) as i64)).collect();
                let f = m::waiting_of(&wait, &canceled, &running, &turn_ok);
                f.ints().iter().enumerate().filter(|(_, &v)| v != 0).map(|(i, _)| i).collect()
            }
            fn queue_delivery(w: &mut W, ids: Vec<String>, state: i64, text: Option<String>, origin: Option<String>) {
                w.calls.push(format!("Q:{}:{}:{}:{}", ids.join(","), if state == 1 { "held" } else { "pending" },
                    text.clone().unwrap_or("-".into()), origin.clone().unwrap_or("-".into())));
                if w.queue.iter().any(|q| q.ids.iter().any(|x| ids.contains(x))) { return; }
                let id = format!("n{}", w.seq);
                w.seq += 1;
                w.queue.push(Qi { id, state, ids, reason: text.unwrap_or("-".into()), origin: origin.unwrap_or("-".into()) });
            }
            // queue(): true when the item went in held
            fn queue(w: &mut W, items: &[usize], how: i64) -> bool {
                let last = w.turns.last();
                let (has_last, lr, lc, lf, rm) = match last {
                    None => (0, 0, 0, 0, 0),
                    Some(l) => (1, (l.status == 0) as i64, (l.status == 1) as i64, (l.status == 2) as i64,
                        (w.recturn.as_deref() == Some(l.id.as_str())) as i64),
                };
                let ended = m::queue_ended(how, has_last, lr, lc, lf, rm);
                let budget_index = items.iter().position(|&i| w.budget.contains(&w.dels[i].id)).map_or(-1, |p| p as i64);
                let hold = m::queue_hold(ended, budget_index);
                let (held, source, origin) = (hold & 1, (hold >> 1) & 3, (hold >> 3) & 1);
                let (text, org) = {
                    let l = last;
                    let text = match source {
                        0 => None,
                        1 => Some("B".to_string()),
                        _ => Some(if ended == 2 { "W" } else { match l.unwrap().status { 3 => "I", 4 => "U", _ => "F" } }.to_string()),
                    };
                    let org = if origin != 0 { let l = l.unwrap(); Some(l.origin.clone().unwrap_or(l.id.clone())) } else { None };
                    (text, org)
                };
                let ids: Vec<String> = items.iter().map(|&i| w.dels[i].id.clone()).collect();
                for &i in items { w.dels[i].wait = false; }
                let before = w.queue.len() as i64;
                queue_delivery(w, ids, held, text, org);
                if m::announce_fresh(held, before, w.queue.len() as i64) != 0 { let id = w.queue.last().unwrap().id.clone(); w.micro.push(id); }
                held != 0
            }
            fn arm(w: &mut W, turn: Option<usize>, key: &str, marked: &[usize]) {
                if w.timers.contains_key(key) { return; }
                let turn_ms = turn.map_or(0, |t| ms(w.turns[t].comp));
                let marked_ms: Vec<i64> = marked.iter().map(|&i| ms(w.dels[i].comp)).collect();
                let delay = m::timer_delay(turn_ms, &marked_ms, w.now);
                w.timers.insert(key.to_string(), Some(delay));
            }
            fn queue_ready(w: &mut W, turn_id: &str) -> Option<bool> {
                let key = format!("s:{turn_id}");
                let marked = waiting(w, Some(turn_id));
                let statuses: Vec<i64> = marked.iter().map(|&i| w.dels[i].status).collect();
                let turn = w.turns.iter().position(|t| t.id == turn_id);
                let turn_state = match turn { None => -1, Some(t) => if w.turns[t].status == 0 { 0 } else { 1 } };
                let live: Vec<i64> = w.dels.iter().filter(|d| d.turn == turn_id).map(|d| (d.status == 0 && !d.canceled) as i64).collect();
                match m::ready_verdict(&statuses, turn_state, &live) {
                    0 => { rel(w, &key); None }
                    1 => None,
                    2 => { arm(w, turn, &key, &marked); None }
                    _ => { rel(w, &key); Some(queue(w, &marked, 0)) }
                }
            }
            fn after_queued(w: &mut W, held: bool, send: bool) {
                w.calls.push("S".into());
                w.calls.push("C".into());
                if m::drain_after(held as i64, send as i64) != 0 { w.calls.push("T".into()); w.calls.push("D".into()); }
            }
            pub fn scenario(t: &mut Toks) -> String {
                let (mut w, op) = parse_w(t);
                match op {
                    Op::Settle(id) => {
                        if let Some(i) = w.dels.iter().position(|d| d.id == id) {
                            w.dels[i].wait = true;
                            let tid = w.dels[i].turn.clone();
                            queue_ready(&mut w, &tid);
                        }
                    }
                    Op::Ended(ti) => {
                        let (tid, completed) = (w.turns[ti].id.clone(), (w.turns[ti].status == 1) as i64);
                        let count = waiting(&w, None).len() as i64;
                        let queued = match m::run_end_path(completed, count) {
                            0 => queue_ready(&mut w, &tid),
                            1 => { release_session(&mut w); None }
                            _ => { release_session(&mut w); let items = waiting(&w, None); Some(queue(&mut w, &items, 1)) }
                        };
                        if let Some(held) = queued { after_queued(&mut w, held, false); }
                    }
                    Op::Fire(tid) => {
                        w.timers.remove(&format!("s:{tid}"));
                        let marked = waiting(&w, Some(&tid));
                        let turn_state = match w.turns.iter().find(|t| t.id == tid) { None => -1, Some(t) => if t.status == 0 { 0 } else { 1 } };
                        if m::expire_verdict((!w.gone) as i64, w.closing as i64, marked.len() as i64, turn_state) == 0 {
                            let held = queue(&mut w, &marked, 0);
                            after_queued(&mut w, held, true);
                        }
                    }
                }
                for id in std::mem::take(&mut w.micro) {
                    if w.closing || w.gone { continue; }
                    if let Some(q) = w.queue.iter().find(|q| q.id == id && q.state == 1) {
                        let r = if q.reason == "-" { String::new() } else { q.reason.clone() };
                        w.calls.push(format!("H:{id}:{r}"));
                    }
                }
                let l = |v: Vec<String>, sep: &str| if v.is_empty() { "_".to_string() } else { v.join(sep) };
                let timers: Vec<String> = w.timers.iter().filter_map(|(k, v)| v.map(|d| format!("{k}={d}"))).collect();
                format!("{}|{}|{}|{}", l(w.calls.clone(), " "),
                    l(w.queue.iter().map(|q| format!("{}:{}:{}:{}:{}", q.id, if q.state == 1 { "held" } else { "pending" },
                        l(q.ids.clone(), ","), q.reason, q.origin)).collect(), " "),
                    l(w.dels.iter().map(|d| (d.wait as i64).to_string()).collect(), ""), l(timers, " "))
            }
            struct Item { id: String, sel: i64, has: i64, ids: Vec<String> }
            fn items(t: &mut Toks) -> Vec<Item> {
                let n = t.int();
                (0..n).map(|_| Item { id: t.s(), sel: t.int(), has: t.int(), ids: t.ids() }).collect()
            }
            fn shape(items: &[Item], out: &[i64], ends: &[i64]) -> String {
                let mut p = 0usize;
                let mut prev = 0usize;
                let mut res = Vec::new();
                for (i, it) in items.iter().enumerate() {
                    let end = ends[i] as usize;
                    let action = out[p];
                    p += 1;
                    let kept: Vec<String> = (prev..end).filter(|&j| { let f = out[p + j - prev] != 0; f }).map(|j| it.ids[j - prev].clone()).collect();
                    p += end - prev;
                    prev = end;
                    let l = |v: &[String]| if v.is_empty() { "_".to_string() } else { v.join(",") };
                    res.push(match action {
                        2 => "2".to_string(),
                        0 => if it.has == 0 { "0".to_string() } else { format!("1:{}", l(&it.ids)) },
                        _ => format!("1:{}", l(&kept)),
                    });
                }
                res.join(" ")
            }
            fn flat(items: &[Item]) -> (Vec<String>, Vec<i64>) {
                let mut ids = Vec::new();
                let mut ends = Vec::new();
                for it in items { ids.extend(it.ids.iter().cloned()); ends.push(ids.len() as i64); }
                (ids, ends)
            }
            fn listed(values: &[String], sep: &str) -> String {
                if values.is_empty() { "_".into() } else { values.join(sep) }
            }
            fn steer_case(t: &mut Toks) -> String {
                let [present, closing, blocked, preparing, target, aborted, halted] = std::array::from_fn(|_| t.int());
                let (engine, steers, bytes, cut, save_fail) = (t.int(), t.int(), t.int(), t.int(), t.int());
                let n = t.int();
                let rows: Vec<[i64; 5]> = (0..n).map(|_| std::array::from_fn(|_| t.int())).collect();
                let (ids, child, bad_budget, missing, undelivered, included) =
                    (t.ids(), t.ids(), t.ids(), t.ids(), t.ids(), t.ids());
                let pre = |count, engine| m::steer_pre(present, closing, blocked, preparing, target, aborted,
                    halted, count, engine, steers);
                // The service looks up the target before it can evaluate the queue or engine.
                let early = pre(1, 2);
                let gates = ["session", "closing", "storage", "preparing", "target", "aborted", "halted"];
                let mut calls: Vec<String> = gates[..if early == 0 { gates.len() } else { early as usize }]
                    .iter().map(|&s| s.into()).collect();
                let mut prev = 0;
                let mut items: Vec<Item> = rows.iter().enumerate().map(|(i, row)| {
                    let end = (row[4].max(0) as usize).clamp(prev, ids.len());
                    let item = Item { id: format!("q{i}"), sel: 0, has: row[1], ids: ids[prev..end].to_vec() };
                    prev = end;
                    item
                }).collect();
                let (flat_ids, ends) = flat(&items);
                let inc: Vec<i64> = flat_ids.iter().map(|id| included.contains(id) as i64).collect();
                let und: Vec<i64> = flat_ids.iter().map(|id| undelivered.contains(id) as i64).collect();
                let rewrite = |items: &[Item]| {
                    let selected: Vec<i64> = items.iter().map(|it| it.sel).collect();
                    m::queue_rewrite(&selected, &ends, &inc, &und)
                };
                let mut result = items.iter().map(|it| {
                    if it.has == 0 { "0".into() } else { format!("1:{}", listed(&it.ids, ",")) }
                }).collect::<Vec<_>>().join(" ");
                let mut steer_count = steers;
                if early == 0 {
                    let field = |i: usize| rows.iter().map(|row| row[i]).collect::<Vec<_>>();
                    let children: Vec<i64> = ids.iter().map(|id| child.contains(id) as i64).collect();
                    let budget_ok: Vec<i64> = ids.iter().map(|id| (missing.contains(id) || !bad_budget.contains(id)) as i64).collect();
                    // Produce the trace of the fake lookups as the host evaluates per-id inputs.
                    for (row, item) in rows.iter().zip(&items) {
                        if row[0] != 0 || row[1] == 0 || row[2] != 0 || row[3] != 0 { continue; }
                        if item.ids.iter().any(|id| {
                            calls.push(format!("child:{id}"));
                            child.contains(id)
                        }) { continue; }
                        for id in &item.ids {
                            if missing.contains(id) { continue; }
                            calls.push(format!("budget:{id}"));
                            if bad_budget.contains(id) { break; }
                        }
                    }
                    let qualifying = m::qualifying_items(&field(0), &field(1), &field(2), &field(3), &field(4),
                        &children, &budget_ok);
                    for (item, &flag) in items.iter_mut().zip(qualifying.ints()) { item.sel = flag; }
                    let count = items.iter().filter(|it| it.sel != 0).count() as i64;
                    let verdict = pre(count, engine);
                    if verdict != 8 { calls.push("engine".into()); }
                    if verdict == 0 {
                        let composed: Vec<String> = items.iter().filter(|it| it.sel != 0)
                            .flat_map(|it| it.ids.iter().cloned()).collect();
                        calls.push(format!("compose:{cut}:{}", listed(&composed, ",")));
                        let post = m::steer_post(engine, included.len() as i64, bytes);
                        if post != 10 { calls.push("text".into()); }
                        if post == 0 {
                            let rewritten = rewrite(&items);
                            for item in items.iter().filter(|it| it.sel != 0) {
                                for id in item.ids.iter().filter(|id| !included.contains(id)) {
                                    calls.push(format!("undelivered:{id}"));
                                }
                            }
                            let payload = listed(&included, ",");
                            calls.push(format!("save:new:sending:{cut}:{payload}"));
                            if save_fail != 0 {
                                calls.push("error".into());
                            } else {
                                result = shape(&items, rewritten.ints(), &ends);
                                steer_count += 1;
                                calls.push("changed".into());
                                calls.push(format!("send:new:{bytes}:{payload}"));
                            }
                        }
                    }
                }
                format!("{}|{result};{steer_count}", listed(&calls, " "))
            }
            fn release_case(t: &mut Toks) -> String {
                let (separate, save_fail, steps) = (t.int() != 0, t.int() != 0, t.ids());
                let read_steers = |t: &mut Toks| -> Vec<(String, i64)> {
                    (0..t.int()).map(|_| (t.s(), t.int())).collect()
                };
                let original = read_steers(t);
                let live = read_steers(t);
                let mut calls = Vec::new();
                let mut queue = Vec::new();
                if !steps.is_empty() {
                    calls.push("session".into());
                    let status: Vec<i64> = steps.iter().map(|step|
                        original.iter().find(|(id, _)| id == step).map_or(-1, |(_, status)| *status)).collect();
                    let picked = m::release_pick(&status);
                    for (step, &pick) in steps.iter().zip(picked.ints()) {
                        if pick != 0 {
                            calls.push(format!("restore:{step}:{step}"));
                            queue.push(step.clone());
                            calls.push(format!("claim:{step}"));
                        }
                    }
                }
                let keep = |steers: &[(String, i64)]| {
                    if steps.is_empty() {
                        let ids: Vec<_> = steers.iter().map(|(id, _)| id.clone()).collect();
                        return if ids.is_empty() { "_".into() } else { format!("{}:{}", ids.len(), ids.join(",")) };
                    }
                    let is_step: Vec<i64> = steers.iter().map(|(id, _)| steps.contains(id) as i64).collect();
                    let flags = m::steers_keep(&is_step);
                    let (count, kept) = flags.ints().split_last().unwrap();
                    let ids: Vec<_> = steers.iter().zip(kept).filter(|(_, &flag)| flag != 0)
                        .map(|((id, _), _)| id.clone()).collect();
                    if *count == 0 { "_".into() } else { format!("{count}:{}", ids.join(",")) }
                };
                let original_kept = keep(&original);
                let live_kept = if separate { keep(&live) } else { original_kept.clone() };
                if separate && !steps.is_empty() {
                    calls.push("save".into());
                    if save_fail { calls.extend(["storageFailed".into(), "error".into()]); }
                }
                let queue = listed(&queue, ",");
                format!("{}|{original_kept};{live_kept};{queue};{queue};0", listed(&calls, " "))
            }
            pub fn case(line: &str) -> String {
                let mut t = Toks { t: line.split(' ').collect(), k: 0 };
                match t.next() {
                    "P" => steer_case(&mut t),
                    "X" => release_case(&mut t),
                    "S" => scenario(&mut t),
                    "Q" => {
                        let its = items(&mut t);
                        let undeliv = t.ids();
                        let inc = t.ids();
                        let (ids, ends) = flat(&its);
                        let selected: Vec<i64> = its.iter().map(|i| i.sel).collect();
                        let included: Vec<i64> = ids.iter().map(|x| inc.contains(x) as i64).collect();
                        let und: Vec<i64> = ids.iter().map(|x| undeliv.contains(x) as i64).collect();
                        let out = m::queue_rewrite(&selected, &ends, &included, &und);
                        shape(&its, out.ints(), &ends)
                    }
                    "R" => {
                        let its = items(&mut t);
                        let steer = t.ids();
                        let (ids, ends) = flat(&its);
                        let has: Vec<i64> = its.iter().map(|i| i.has).collect();
                        let in_steer: Vec<i64> = ids.iter().map(|x| steer.contains(x) as i64).collect();
                        let out = m::accept_rewrite(&has, &ends, &in_steer);
                        shape(&its, out.ints(), &ends)
                    }
                    "H" => {
                        let n = t.int();
                        let (mut st, mut has) = (vec![], vec![]);
                        for _ in 0..n { t.next(); st.push(t.int()); has.push(t.int()); }
                        let out = m::hold_steers(&st, &has);
                        out.ints().iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" ")
                    }
                    p => panic!("bad case {p}"),
                }
            }
        }
    };
}
lane!(lane_hand, hand);
lane!(lane_sol, sol);

// ---------------------------------------------------------------- perf
struct Rng(u64);
impl Rng { fn next(&mut self, n: u64) -> i64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((self.0 >> 33) % n) as i64 } }
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

struct Flags { v: [Vec<i64>; 4] }
fn flags(n: usize, seed: u64) -> Flags {
    let mut r = Rng(seed);
    let mut v: [Vec<i64>; 4] = Default::default();
    for _ in 0..n { v[0].push((r.next(3) != 0) as i64); v[1].push((r.next(8) == 0) as i64); v[2].push((r.next(4) == 0) as i64); v[3].push((r.next(5) != 0) as i64); }
    Flags { v }
}
struct Queue { sel: Vec<i64>, ends: Vec<i64>, inc: Vec<i64>, und: Vec<i64>, has: Vec<i64>, st: Vec<i64>, hc: Vec<i64>, ch: Vec<i64>, ok: Vec<i64>, txt: Vec<i64> }
fn queue_in(n: usize, seed: u64) -> Queue {
    let mut r = Rng(seed);
    let (mut sel, mut ends, mut inc, mut und, mut has, mut st, mut ch, mut ok, mut txt, mut hc) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    let mut e = 0i64;
    for _ in 0..n {
        let k = r.next(4);
        for _ in 0..k { inc.push((r.next(3) == 0) as i64); und.push((r.next(4) != 0) as i64); ch.push((r.next(20) == 0) as i64); ok.push((r.next(20) != 0) as i64); e += 1; }
        ends.push(e); sel.push((r.next(4) != 0) as i64); has.push((r.next(8) != 0) as i64); st.push(r.next(2)); txt.push((r.next(10) == 0) as i64); hc.push((r.next(10) == 0) as i64);
    }
    Queue { sel, ends, inc, und, has, st, hc, ch, ok, txt }
}

macro_rules! lanes {
    ($m:ident, $tag:literal, $fm:expr, $fl:expr, $qm:expr, $ql:expr) => {{
        let fm: &'static Flags = $fm; let fl: &'static Flags = $fl; let qm: &'static Queue = $qm; let ql: &'static Queue = $ql;
        let wo = |x: &'static Flags, calls: usize| -> Box<dyn Fn() -> u64> { Box::new(move || {
            let mut s = 0u64;
            for _ in 0..calls { let g = $m::waiting_of(black_box(&x.v[0]), &x.v[1], &x.v[2], &x.v[3]); s += g.ints().iter().map(|&q| (q + 1) as u64).sum::<u64>(); }
            s }) };
        let rw = |x: &'static Queue, calls: usize| -> Box<dyn Fn() -> u64> { Box::new(move || {
            let mut s = 0u64;
            for _ in 0..calls { let g = $m::queue_rewrite(black_box(&x.sel), &x.ends, &x.inc, &x.und); s += g.ints().iter().map(|&q| (q + 1) as u64).sum::<u64>(); }
            s }) };
        let qu = |x: &'static Queue, calls: usize| -> Box<dyn Fn() -> u64> { Box::new(move || {
            let mut s = 0u64;
            for _ in 0..calls { let g = $m::qualifying_items(black_box(&x.st), &x.has, &x.txt, &x.hc, &x.ends, &x.ch, &x.ok); s += g.ints().iter().map(|&q| (q + 1) as u64).sum::<u64>(); }
            s }) };
        let td = |x: &'static Flags, calls: usize| -> Box<dyn Fn() -> u64> { Box::new(move || {
            let mut s = 0u64;
            for _ in 0..calls { s += $m::timer_delay(1_800_000_000_000, black_box(&x.v[0]), 1_800_000_100_000) as u64; }
            s }) };
        let rv = |x: &'static Flags, calls: usize| -> Box<dyn Fn() -> u64> { Box::new(move || {
            let mut s = 0u64;
            for _ in 0..calls { s += $m::ready_verdict(black_box(&x.v[0]), 1, &x.v[3]) as u64; }
            s }) };
        let v: Vec<(String, String, usize, Box<dyn Fn() -> u64>)> = vec![
            (format!("waiting_of_{}", $tag), "1000".into(), 1000, wo(fm, 1000)),
            (format!("waiting_of_{}", $tag), "100000".into(), 10, wo(fl, 10)),
            (format!("queue_rewrite_{}", $tag), "1000".into(), 1000, rw(qm, 1000)),
            (format!("queue_rewrite_{}", $tag), "100000".into(), 10, rw(ql, 10)),
            (format!("qualifying_items_{}", $tag), "1000".into(), 1000, qu(qm, 1000)),
            (format!("qualifying_items_{}", $tag), "100000".into(), 10, qu(ql, 10)),
            (format!("timer_delay_{}", $tag), "100000".into(), 10, td(fl, 10)),
            (format!("ready_verdict_{}", $tag), "100000".into(), 10, rv(fl, 10)),
        ];
        v
    }};
}

fn perf(rounds: usize) {
    let fm: &'static Flags = Box::leak(Box::new(flags(1000, 7)));
    let fl: &'static Flags = Box::leak(Box::new(flags(100000, 11)));
    let qm: &'static Queue = Box::leak(Box::new(queue_in(1000, 13)));
    let ql: &'static Queue = Box::leak(Box::new(queue_in(100000, 17)));
    let all: Vec<_> = lanes!(hand, "hand", fm, fl, qm, ql).into_iter().zip(lanes!(sol, "pruv", fm, fl, qm, ql))
        .flat_map(|(h, p)| [h, p]).collect();
    for (name, n, calls, f) in all.iter() {
        black_box(f());
        let mut times = Vec::new();
        let a0 = ALLOCS.load(Ordering::Relaxed);
        let mut sum = 0;
        for _ in 0..rounds { let t = Instant::now(); sum = black_box(f()); times.push(t.elapsed().as_nanos()); }
        let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
        let m = median(times);
        println!("{{\"lane\":\"{name}\",\"n\":\"{n}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
            m as f64 / *calls as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", lane_hand::case(line), lane_sol::case(line)); }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
