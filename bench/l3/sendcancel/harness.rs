#![allow(dead_code, unused_imports, unused_mut)]
// LMAP-FJ harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds> <cell>` times both lanes
// (prune_queue over 100,000 delivery ids with 1,000 canceled (L); previous_index 1,000 sessions x 200 turns (M);
// title_of on a 1 MiB text (L); since_cut over 100,000 rows (L)). The compiled Pruv module and hand Rust are the SOL /
// HAND path slots; OUTIMPL adds the rs/llvm result types (`PruvOwned<u8>`, `PruvOwned<i64>`). The host halves are here:
// reading the records into bools / codes / columns, the session rebuild from the answers (`next`), the deps calls and
// the rendering judge.mjs prints. Case encodings as judge.mjs.
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { ALLOCS.fetch_add(1, Ordering::Relaxed); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed); System.realloc(p, l, n)
    }
}
#[global_allocator]
static A: Counting = Counting;

/// A text result: `String` (hand, rs/rust) or `PruvOwned<u8>` (rs/llvm); an int list: `Vec<i64>` or `PruvOwned<i64>`.
trait Bytes { fn bytes(&self) -> &[u8]; }
impl Bytes for String { fn bytes(&self) -> &[u8] { self.as_bytes() } }
trait Codes { fn codes(&self) -> &[i64]; }
impl Codes for Vec<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }
@OUTIMPL@
/// Input lists per lane: hand borrows the Vec as a slice; the Pruv lane takes `Vec` (rs/rust) or `PruvOwned` (rs/llvm).
mod cvt {
    pub mod hand {
        pub fn i(v: &[i64]) -> Vec<i64> { v.to_vec() }
        pub fn b(v: &[bool]) -> Vec<bool> { v.to_vec() }
    }
    pub mod sol {
        @SOLGLUE@
    }
}

fn unhex(h: &str) -> String {
    let b: Vec<u8> = (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(b: &[u8]) -> String { if b.is_empty() { "-".to_string() } else { b.iter().map(|x| format!("{x:02x}")).collect() } }
fn text(w: &str) -> String { if w == "-" { String::new() } else { unhex(w) } }
fn st<B: Bytes>(b: B) -> String { String::from_utf8(b.bytes().to_vec()).unwrap() }
fn cv<C: Codes>(c: C) -> Vec<i64> { c.codes().to_vec() }
/// `U` undefined, `~` '', else the token
fn tok(w: &str) -> Option<String> { match w { "U" => None, "~" => Some(String::new()), _ => Some(w.to_string()) } }
fn eng(w: &str) -> Option<i64> { match w { "c" => Some(0), "l" => Some(1), "g" => Some(3), _ => None } }
fn bits(v: &[bool]) -> String { v.iter().map(|&b| if b { '1' } else { '0' }).collect() }

struct R<'a> { w: Vec<&'a str>, i: usize }
impl<'a> R<'a> {
    fn s(&mut self) -> &'a str { self.i += 1; self.w[self.i - 1] }
    fn n(&mut self) -> i64 { self.s().parse().unwrap() }
    fn b(&mut self) -> bool { self.s() == "1" }
    fn end(&self) { assert_eq!(self.i, self.w.len(), "bad case {:?}", self.w); }
}

/// A queue item for the render: id and (has delivery, delivery ids).
#[derive(Clone)]
struct Item { id: String, delivery: Option<Vec<String>> }

/// pruneDeliveryQueue over the prune_queue answer; `None` = no queue.
macro_rules! prune {
    ($m:ident, $queue:expr, $canceled:expr) => {{
        let (queue, canceled): (Option<Vec<Item>>, &Vec<String>) = ($queue, $canceled);
        match queue {
            None => None,
            Some(q) => {
                let mut ids = Vec::new();
                let mut starts = vec![0i64];
                let mut has = Vec::new();
                for it in &q {
                    has.push(it.delivery.is_some());
                    if let Some(d) = &it.delivery { ids.extend(d.iter().cloned()); }
                    starts.push(ids.len() as i64);
                }
                let code = cv($m::prune_queue(&ids, &cvt::$m::i(&starts), &cvt::$m::b(&has), canceled));
                if code[0] == 0 {
                    Some(q)
                } else {
                    let keep = &code[1 + q.len()..];
                    let mut out = Vec::new();
                    for (i, it) in q.into_iter().enumerate() {
                        match code[1 + i] {
                            0 => {}
                            1 => out.push(it),
                            _ => {
                                let (a, b) = (starts[i] as usize, starts[i + 1] as usize);
                                let left = (a..b).filter(|&j| keep[j] == 1).map(|j| ids[j].clone()).collect();
                                out.push(Item { id: it.id, delivery: Some(left) });
                            }
                        }
                    }
                    if out.is_empty() { None } else { Some(out) }
                }
            }
        }
    }};
}

fn queue_text(q: &Option<Vec<Item>>) -> String {
    match q {
        None => "U".into(),
        Some(q) => {
            let s: Vec<String> = q.iter().map(|it| match &it.delivery {
                Some(d) => format!("{}({})", it.id, d.join(",")),
                None => it.id.clone(),
            }).collect();
            if s.is_empty() { "-".into() } else { s.join(",") }
        }
    }
}

/// One engineThreads entry for the render: threadId, lastTurnId, rewind text, sentContext.
type Slot = (String, String, String, bool);
fn slots(t: &Option<Vec<(String, Slot)>>) -> String {
    match t {
        None => "U".into(),
        Some(v) => {
            let mut v: Vec<&(String, Slot)> = v.iter().collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v.iter().map(|(k, (th, last, rw, ctx))| format!("{k}={th}/{last}/{rw}/{}", *ctx as i64)).collect::<Vec<_>>().join(",")
        }
    }
}

macro_rules! withdraw {
    ($m:ident, $r:expr) => {{
        let r: &mut R = $r;
        let (live, closing, sf, interrupted, sent, last, pending) = (r.b(), r.b(), r.b(), r.b(), r.b(), r.b(), r.b());
        let n = r.n();
        let states: Vec<i64> = (0..n).map(|_| { let k = r.n(); if (1..=3).contains(&k) { k } else { 0 } }).collect();
        let (ok, saved, att, cleared, host, temp) = (r.b(), r.b(), r.n(), r.n(), r.b(), r.b());
        let mut ops: Vec<String> = Vec::new();
        if $m::withdraw_ok(live, closing, sf, interrupted, sent, last, pending, &cvt::$m::i(&states)) {
            let tomb = $m::tombstones(host, temp);
            let code = $m::withdraw_apply(ok, saved, att == 1, cleared == 1);
            if code == -1 {
                ops.push("E:wireWork.stop.withdrawTooLong".into());
            } else {
                ops.push(format!("W:{}", tomb as i64));
                if code > 0 {
                    for o in ["D", "C", "E:wireWork.stop.withdrawn", "G", "T0"] { ops.push(o.into()); }
                    if code & 2 != 0 { ops.push("P".into()); }
                    if code & 4 != 0 { ops.push("R".into()); }
                }
            }
        }
        if ops.is_empty() { "-".to_string() } else { ops.join(",") }
    }};
}

struct RTurn { eng: Option<i64>, acct: Option<String>, copied: bool, sent: bool, end: bool }

macro_rules! rewind {
    ($m:ident, $r:expr) => {{
        let r: &mut R = $r;
        let temp = r.b();
        let seng = eng(r.s());
        let n = r.n();
        let mut turns: Vec<RTurn> = (0..n).map(|_| {
            let (ew, a, c, s, end) = (r.s(), tok(r.s()), r.n(), r.b(), r.b());
            RTurn { eng: eng(ew), acct: if ew == "U" { None } else { a }, copied: $m::copied_turn(c == 1, c == 2), sent: s, end }
        }).collect();
        let idx = r.n();
        let (tw, tacct, tsent, tturn, tend) = (r.s(), tok(r.s()), r.b(), r.b(), r.b());
        let (teng, tacct) = (eng(tw), if tw == "U" { None } else { tacct });
        let (bind, rew, last, ctx, others) = (r.n(), r.b(), r.b(), r.b(), r.n());
        let cut = r.s();
        let cmsg = tok(r.s());
        let cap = r.n();
        let engine_of = |e: Option<i64>| e.or(seng).unwrap_or(0);
        let engine = engine_of(teng);
        let slot = st($m::thread_slot(engine, &tacct));
        let before = if idx >= 0 { idx } else { n };
        let engines: Vec<i64> = turns.iter().map(|t| engine_of(t.eng)).collect();
        let accounts: Vec<String> = turns.iter().map(|t| t.acct.clone().unwrap_or_default()).collect();
        let copied: Vec<bool> = turns.iter().map(|t| t.copied).collect();
        let sent: Vec<bool> = turns.iter().map(|t| t.sent).collect();
        let prev = $m::previous_index(&cvt::$m::i(&engines), &accounts, &cvt::$m::b(&copied), &cvt::$m::b(&sent), engine, &tacct.clone().unwrap_or_default(), before);
        let cut_kind = match cut { "U" => 0, "N" => 1, _ => 2 };
        let cut_message = matches!(&cmsg, Some(x) if !x.is_empty());
        let code = $m::rewind_plan(cut_kind, cap, tsent, temp, bind == 2, rew, prev >= 0,
                                   prev >= 0 && turns[prev as usize].end, tturn, tend, cut_message, before > 0);
        let mut threads: Vec<(String, Slot)> = (0..others).map(|k| (format!("zz{k}"), ("o".to_string(), "-".to_string(), "-".to_string(), false))).collect();
        if code == 0 {
            "same".to_string()
        } else if code < 4 {
            let t = if threads.is_empty() { None } else { Some(threads) };
            format!("{}|-|{}", code & 1, slots(&t))
        } else {
            let kept_last = if last { "old".to_string() } else { "-".to_string() };
            let (rw, lt, end) = match code {
                4 => (format!("m:e{prev}"), format!("t{prev}"), "-".to_string()),
                6 => ("b:g".to_string(), format!("t{prev}"), "-".to_string()),
                8 => ("m:te".to_string(), kept_last, "-".to_string()),
                _ => { let c = cmsg.clone().unwrap(); (format!("m:{c}"), kept_last, c) }
            };
            threads.push((slot, ("th".to_string(), lt, rw, false)));
            format!("0|{end}|{}", slots(&Some(threads)))
        }
    }};
}

macro_rules! steer_cut {
    ($m:ident, $msg:expr, $exec:expr, $cap:expr, $reply:expr) => {{
        let msg: &Option<String> = $msg;
        let kind = match msg { None => 0, Some(x) if x.is_empty() => 1, _ => 2 };
        let code = $m::steer_cut(kind, $exec, $cap, $reply);
        if code < 0 { "none".to_string() } else {
            format!("{}:{}", if code & 2 != 0 { "K" } else { "X" }, if code & 4 != 0 { msg.clone().unwrap() } else { "-".into() })
        }
    }};
}

fn cut_case(r: &mut R, pruv: bool) -> String {
    let msg = tok(r.s());
    let (exec, cap) = (r.b(), r.n());
    let spec = r.s();
    let (count, ch) = spec.split_once(':').unwrap();
    let reply = text(ch).repeat(count.parse().unwrap());
    if pruv { steer_cut!(sol, &msg, exec, cap, &reply) } else { steer_cut!(hand, &msg, exec, cap, &reply) }
}

macro_rules! cancelled {
    ($m:ident, $r:expr) => {{
        let r: &mut R = $r;
        let n = r.n();
        let mut rows: Vec<(String, bool, i64, bool)> = (0..n.max(0)).map(|_| (r.s().to_string(), r.b(), r.n(), r.b())).collect();
        let id = r.s();
        let ids: Vec<String> = rows.iter().map(|x| x.0.clone()).collect();
        let skip = vec![false; rows.len()];
        let k = $m::find_id(&ids, &cvt::$m::b(&skip), id);
        let res = if k >= 0 {
            let x = &rows[k as usize];
            $m::steer_cancel(true, x.1, x.2 == 1, x.3)
        } else { $m::steer_cancel(false, false, false, false) };
        if res { rows[k as usize].3 = true; }
        format!("{}:{}", res as i64, bits(&rows.iter().map(|x| x.3).collect::<Vec<_>>()))
    }};
}

macro_rules! way {
    ($m:ident, $r:expr) => {{
        let r: &mut R = $r;
        let sid = tok(r.s());
        let n = r.n();
        let steers: Vec<(String, bool, i64, i64)> = (0..n.max(0)).map(|_| (r.s().to_string(), r.b(), r.n(), r.n())).collect();
        let q = r.n();
        let queue: Vec<(String, bool)> = (0..q.max(0)).map(|_| (r.s().to_string(), r.b())).collect();
        let (cap, tend) = (r.n(), r.b());
        let sid_s = sid.clone().unwrap_or_default();
        let sids: Vec<String> = steers.iter().map(|x| x.0.clone()).collect();
        let k = $m::find_id(&sids, &cvt::$m::b(&vec![false; sids.len()]), &sid_s);
        let qids: Vec<String> = queue.iter().map(|x| x.0.clone()).collect();
        let qskip: Vec<bool> = queue.iter().map(|x| x.1).collect();
        let j = $m::find_id(&qids, &cvt::$m::b(&qskip), &sid_s);
        let (del, status, ck) = if k >= 0 { let x = &steers[k as usize]; (x.1, x.2, x.3) } else { (false, 0, 0) };
        match $m::cancel_way(sid.is_some(), k >= 0, del, status, ck >= 2, cap, tend, j >= 0) {
            -1 => "U".to_string(),
            0 => "turn".to_string(),
            1 => format!("queued:0:q{j}"),
            2 => format!("queued:1:s{k}"),
            3 => format!("cut:{}", steers[k as usize].0),
            _ => format!("unconfirmed:{}", steers[k as usize].0),
        }
    }};
}

fn items(r: &mut R, nq: i64) -> Option<Vec<Item>> {
    if nq < 0 { return None; }
    Some((0..nq).map(|_| {
        let id = r.s().to_string();
        let k = r.n();
        Item { id, delivery: if k >= 0 { Some((0..k).map(|_| r.s().to_string()).collect()) } else { None } }
    }).collect())
}

fn prune_case(r: &mut R, pruv: bool) -> String {
    let nq = r.n();
    let queue = items(r, nq);
    let nd = r.n();
    let dels: Vec<String> = (0..nd.max(0)).map(|_| r.s().to_string()).collect();
    let nc = r.n();
    let canceled: Vec<String> = (0..nc).map(|_| r.s().to_string()).collect();
    let (q, mask) = if pruv {
        (prune!(sol, queue, &canceled), cv(sol::id_mask(&dels, &canceled)))
    } else {
        (prune!(hand, queue, &canceled), cv(hand::id_mask(&dels, &canceled)))
    };
    format!("{}|{}", queue_text(&q), mask.iter().map(|x| x.to_string()).collect::<String>())
}

macro_rules! still {
    ($m:ident, $r:expr) => {{
        let r: &mut R = $r;
        let (nowp, nowturn, nowsteer) = (r.b(), r.s(), tok(r.s()));
        let ln = r.n();
        let last: Vec<String> = (0..ln.max(0)).map(|_| r.s().to_string()).collect();
        let q = r.n();
        let queue: Vec<(String, bool)> = (0..q.max(0)).map(|_| (r.s().to_string(), r.b())).collect();
        let (turn, steer) = (r.s(), tok(r.s()));
        let s = steer.clone().unwrap_or_default();
        let last_has = last.iter().any(|x| *x == s);
        let qids: Vec<String> = queue.iter().map(|x| x.0.clone()).collect();
        let qskip: Vec<bool> = queue.iter().map(|x| x.1).collect();
        let queue_has = $m::find_id(&qids, &cvt::$m::b(&qskip), &s) >= 0;
        let ok = $m::still_target(nowp, nowturn, nowsteer.is_some(), &nowsteer.clone().unwrap_or_default(), turn,
                                  steer.is_some(), &s, last_has, queue_has);
        (ok as i64).to_string()
    }};
}

fn time(d: i64) -> String { format!("2026-12-05T10:0{d}:00.000Z") }

macro_rules! cancel {
    ($m:ident, $r:expr) => {{
        let r: &mut R = $r;
        let v: Vec<bool> = (0..10).map(|_| r.b()).collect();
        let (live, sf, pend, tfound, tlast, still, ok, saved, host, temp) = (v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9]);
        let (active, status, closing, sent) = (r.n(), r.n(), r.b(), r.b());
        let prev = tok(r.s());
        let prompt = text(r.s());
        let ns = r.n();
        let steers: Vec<(String, bool, String)> = (0..ns).map(|k| { let d = r.b(); (format!("s{k}"), d, text(r.s())) }).collect();
        let (chk, files, changes) = (r.n(), r.n(), r.n());
        let np = r.n();
        let props: Vec<(bool, bool)> = (0..np.max(0)).map(|_| (r.b(), r.b())).collect();
        let nd = r.n();
        let dels: Vec<(bool, bool)> = (0..nd.max(0)).map(|_| (r.b(), r.b())).collect();
        let nq = r.n();
        let queue: Option<Vec<Item>> = if nq < 0 { None } else {
            Some((0..nq).map(|k| {
                let c = r.n();
                Item { id: format!("q{k}"), delivery: if c >= 0 { Some((0..c).map(|_| r.s().to_string()).collect()) } else { None } }
            }).collect())
        };
        let (bind, earlier, cap) = (r.n(), r.b(), r.n());
        let mut ops: Vec<String> = Vec::new();
        let target = if tfound { "t" } else { "zz" };
        let still_now = $m::still_target(true, if still { target } else { "other" }, false, "", target, false, "", false, false);
        let res: String = 'run: {
            match $m::cancel_gate(live, sf, pend, tfound, tlast, still_now) {
                1 => break 'run "throw:wireRequests.comments.sessionNotFound".to_string(),
                2 => break 'run "throw:wireWork.sendCancel.savePending".to_string(),
                3 => break 'run "throw:wireWork.sendCancel.notTarget".to_string(),
                _ => {}
            }
            if $m::plan_refusal(if ok { 0 } else { 1 }) == 4 { break 'run "throw:wireWork.sendCancel.tooLong".to_string(); }
            let act_turn = if active == 3 { "w" } else { "t" };
            match $m::cancel_active(active != 0, active == 2, act_turn, "t") {
                3 => break 'run "throw:wireWork.sendCancel.notTarget".to_string(),
                5 => { ops.push("stop".into()); ops.push("cs:t:-".into()); break 'run "ret:1".to_string(); }
                _ => {}
            }
            // completeSendCancel
            let st_code = match status { 1 => 1, 2 | 3 | 4 => 2, _ => 0 };
            let last_id = if tlast { "t" } else { "w" };
            match $m::complete_gate(live, closing, true, last_id, target, "t", st_code, sf, pend, still_now) {
                -1 => break 'run "ret:0".to_string(),
                3 => { ops.push("E:wireWork.sendCancel.notTarget".into()); break 'run "ret:0".to_string(); }
                6 => { ops.push("E:wireWork.stop.cancelUnknown".into()); break 'run "ret:0".to_string(); }
                2 => { ops.push("E:wireWork.sendCancel.savePending".into()); break 'run "ret:0".to_string(); }
                _ => {}
            }
            ops.push("fill".into());
            let user: Vec<&(String, bool, String)> = steers.iter().filter(|x| !x.1).collect();
            let mut receipt = vec!["t".to_string()];
            receipt.extend(user.iter().map(|x| x.0.clone()));
            ops.push(format!("refs:{}", receipt.join(",")));
            // planSentCancel, turn way
            let prev_some = matches!(&prev, Some(x) if !x.is_empty());
            let drops = $m::drop_turns(prev_some, 0, sent);
            let ne = if earlier { 1 } else { 0 };
            let p = $m::previous_index(&cvt::$m::i(&vec![0; ne]), &vec![String::new(); ne], &cvt::$m::b(&vec![false; ne]), &cvt::$m::b(&vec![false; ne]), 0, "", ne as i64);
            let rcode = $m::rewind_plan(0, cap, sent, temp, bind > 0, false, p >= 0, false, false, false, false, earlier);
            let th: Option<Vec<(String, Slot)>> = {
                let mut t: Vec<(String, Slot)> = Vec::new();
                if bind > 0 && rcode == 0 { t.push(("codex".into(), ("th".into(), "-".into(), "-".into(), false))); }
                if bind == 2 { t.push(("zz".into(), ("o".into(), "-".into(), "-".into(), false))); }
                if t.is_empty() { None } else { Some(t) }
            };
            let fresh = rcode > 0 && rcode & 1 != 0;
            let mut texts = vec![prompt.clone()];
            texts.extend(user.iter().map(|x| x.2.clone()));
            let f = $m::first_filled(&texts);
            let title = if f >= 0 { st($m::title_of(&texts[f as usize])) } else { String::new() };
            let nfiles = $m::turn_files(sent, chk == 2, if chk == 0 { 0 } else { files }, changes);
            let pids: Vec<String> = props.iter().map(|x| if x.0 { "t".to_string() } else { "x".to_string() }).collect();
            let papp: Vec<bool> = props.iter().map(|x| x.1).collect();
            let sp = if np < 0 { "U".to_string() } else {
                let keep = cv($m::proposal_keep(&pids, &cvt::$m::b(&papp), "t"));
                let kept: Vec<String> = (0..props.len()).filter(|&k| keep[k] == 1).map(|k| format!("p{k}")).collect();
                if kept.is_empty() { "U".to_string() } else { kept.join(",") }
            };
            let dturn: Vec<String> = dels.iter().map(|x| if x.0 { "t".to_string() } else { "x".to_string() }).collect();
            let dcreated: Vec<String> = (0..dels.len() as i64).map(time).collect();
            let canceled: Vec<String> = cv($m::delegations_since(&dturn, &dcreated, "t", false, "")).iter().map(|k| format!("d{k}")).collect();
            let q = prune!($m, queue, &canceled);
            let dids: Vec<String> = (0..dels.len()).map(|k| format!("d{k}")).collect();
            let mask = cv($m::id_mask(&dids, &canceled));
            let tomb = $m::tombstones(host, temp);
            ops.push(format!("save:t:{}", tomb as i64));
            ops.push(format!("lc:t:{}:{nfiles}:{}:{}", hex(title.as_bytes()), fresh as i64, (sent && chk != 0) as i64));
            ops.push(format!("th:{}", slots(&th)));
            ops.push(format!("sp:{sp}"));
            ops.push(format!("q:{}", queue_text(&q)));
            ops.push(format!("dc:{}", mask.iter().map(|x| x.to_string()).collect::<String>()));
            if $m::saved_code(saved) == 7 {
                ops.push("E:wireWork.sendCancel.draftChanged".into());
                break 'run "ret:0".to_string();
            }
            for id in &canceled {
                let k: usize = id[1..].parse().unwrap();
                if $m::delegation_step(true, dels[k].1) == 2 { ops.push(format!("stopd:{id}")); }
            }
            let mut dropped: Vec<String> = Vec::new();
            if drops & 1 != 0 { dropped.push(prev.clone().unwrap()); }
            if drops & 2 != 0 && !dropped.iter().any(|x| x == "t") { dropped.push("t".into()); }
            for d in dropped { ops.push(format!("drop:{d}")); }
            ops.push("changed".into());
            "ret:1".to_string()
        };
        let mut out = vec![res];
        out.extend(ops);
        out.join(" ")
    }};
}

const KEYS: [&str; 8] = ["turns", "pendingAttachments", "relocations", "queue", "engineThreads", "canceledUsage",
    "lastCanceled", "settingsProposals"];

macro_rules! adopt {
    ($m:ident, $lb:expr, $nb:expr) => {{
        let (lb, nb): (i64, i64) = ($lb, $nb);
        let mut live: Vec<char> = (0..8).map(|i| if lb & (1 << i) != 0 { 'L' } else { '-' }).collect();
        for k in 0..$m::adopt_key_count() {
            let name = st($m::adopt_key(k));
            let i = KEYS.iter().position(|x| *x == name).expect("adopt key");
            live[i] = if nb & (1 << i) != 0 { 'N' } else { '-' };
        }
        format!("{}sL", live.into_iter().collect::<String>())
    }};
}

macro_rules! after {
    ($m:ident, $found:expr, $closing:expr) => {{
        let x = if $found { "live" } else { "passed" };
        let mut ops = vec![format!("cm:{x}"), format!("hold:{x}")];
        if $m::after_report($closing) { ops.push("report:s".into()); }
        ops.push(format!("cb:{x}"));
        ops.join(",")
    }};
}

/// planSentCancel, the steer ways (P). The turn has no dispatch, so planEngineRewind leaves the threads (R covers it).
macro_rules! steer_plan {
    ($m:ident, $r:expr) => {{
        let r: &mut R = $r;
        let sid = tok(r.s());
        let ns = r.n();
        // (id, has delivery, status, cut time (0 none), cut message)
        let steers: Vec<(String, bool, i64, i64, String)> = (0..ns).map(|_| {
            let (id, d, stt, ck, cm) = (r.s().to_string(), r.b(), r.n(), r.n(), r.s().to_string());
            (id, d, stt, ck, cm)
        }).collect();
        let nq = r.n();
        let queue = items(r, nq);
        let na = r.n();
        let activity: Option<Vec<(bool, String)>> = if na < 0 { None } else { Some((0..na).map(|_| { let f = r.b(); (f, time(r.n())) }).collect()) };
        let nap = r.n();
        let approvals: Option<Vec<String>> = if nap < 0 { None } else { Some((0..nap).map(|_| time(r.n())).collect()) };
        let nqs = r.n();
        let questions: Option<Vec<String>> = if nqs < 0 { None } else { Some((0..nqs).map(|_| time(r.n())).collect()) };
        let nd = r.n();
        let dels: Vec<(bool, String)> = (0..nd.max(0)).map(|_| { let t = r.b(); (t, time(r.n())) }).collect();
        let (prev, ok, cap, tend) = (tok(r.s()), r.b(), r.n(), r.b());
        let sid_s = sid.clone().unwrap_or_default();
        let sids: Vec<String> = steers.iter().map(|x| x.0.clone()).collect();
        let k = if sid.is_some() { $m::find_id(&sids, &cvt::$m::b(&vec![false; sids.len()]), &sid_s) } else { -1 };
        let qv = queue.clone().unwrap_or_default();
        let qids: Vec<String> = qv.iter().map(|x| x.id.clone()).collect();
        let qskip: Vec<bool> = qv.iter().map(|x| x.delivery.is_some()).collect();
        let queue_found = sid.is_some() && $m::find_id(&qids, &cvt::$m::b(&qskip), &sid_s) >= 0;
        let sk = if k >= 0 { Some(&steers[k as usize]) } else { None };
        let way = $m::cancel_way(sid.is_some(), k >= 0, sk.map_or(false, |x| x.1), sk.map_or(0, |x| x.2),
                                 sk.map_or(false, |x| x.3 != 0), cap, tend, queue_found);
        'run: {
            if way < 0 { break 'run "gone".to_string(); }
            if $m::plan_refusal(if ok { 0 } else { 1 }) == 4 { break 'run "too-long".to_string(); }
            if way == 0 { break 'run "turn".to_string(); }
            let drops = $m::drop_turns(matches!(&prev, Some(x) if !x.is_empty()), way, true);
            let dt = if drops & 1 != 0 { prev.clone().unwrap() } else { "-".to_string() };
            let filter = |ids: &Vec<String>| -> Vec<usize> { cv($m::keep_not(ids, &sid_s)).iter().enumerate().filter(|x| *x.1 == 1).map(|x| x.0).collect() };
            let mut st_out: Vec<String> = sids.clone();
            let mut q_out = queue.clone();
            let (mut reply, mut rep) = ("full", 1);
            let (mut act, mut apr, mut qs) = (activity.as_ref().map(|v| v.len()), approvals.as_ref().map(|v| v.len()), questions.as_ref().map(|v| v.len()));
            let mut files = 0;
            let mut canceled: Vec<String> = Vec::new();
            let title_src: String;
            if way == 1 || way == 2 {
                if way == 2 { st_out = filter(&sids).into_iter().map(|i| sids[i].clone()).collect(); }
                if let Some(q) = &queue {
                    let keep = filter(&qids);
                    let left: Vec<Item> = keep.into_iter().map(|i| q[i].clone()).collect();
                    q_out = if left.is_empty() { None } else { Some(left) };
                }
                title_src = if way == 2 { let k = k as usize; format!("s{k}") } else {
                    let j = $m::find_id(&qids, &cvt::$m::b(&qskip), &sid_s) as usize; format!("q{j}") };
            } else if way == 3 {
                let (_, _, _, ck, _) = &steers[k as usize];
                let cut_at = time(*ck);
                st_out.truncate($m::cut_keep(k) as usize);
                reply = "cut";
                rep = 0;
                if let Some(a) = &activity {
                    let at: Vec<String> = a.iter().map(|x| x.1.clone()).collect();
                    let isf: Vec<bool> = a.iter().map(|x| x.0).collect();
                    let since = cv($m::since_cut(&at, &cut_at));
                    files = $m::count_files(&cvt::$m::b(&isf), &cvt::$m::i(&since));
                    act = Some(since.iter().filter(|x| **x == 0).count()).filter(|n| *n > 0);
                }
                for (v, out) in [(&approvals, &mut apr), (&questions, &mut qs)] {
                    if let Some(v) = v { *out = Some(cv($m::since_cut(v, &cut_at)).iter().filter(|x| **x == 0).count()).filter(|n| *n > 0); }
                }
                let tids: Vec<String> = dels.iter().map(|x| if x.0 { "t".to_string() } else { "x".to_string() }).collect();
                let created: Vec<String> = dels.iter().map(|x| x.1.clone()).collect();
                canceled = cv($m::delegations_since(&tids, &created, "t", true, &cut_at)).iter().map(|i| format!("d{i}")).collect();
                q_out = prune!($m, queue.clone(), &canceled);
                title_src = format!("s{}", k);
            } else {
                st_out = filter(&sids).into_iter().map(|i| sids[i].clone()).collect();
                title_src = format!("s{}", k);
            }
            let did: Vec<String> = (0..dels.len()).map(|i| format!("d{i}")).collect();
            let dc: String = cv($m::id_mask(&did, &canceled)).iter().map(|x| x.to_string()).collect();
            let cnt = |x: Option<usize>| x.map_or("U".to_string(), |n| n.to_string());
            let title = hex(st($m::title_of(&title_src)).as_bytes());
            [format!("st:{}", if st_out.is_empty() { "U".to_string() } else { st_out.join(",") }), format!("rp:{reply}"), format!("rep:{rep}"),
             format!("ac:{}", cnt(act)), format!("ap:{}", cnt(apr)), format!("aq:{}", cnt(qs)),
             format!("cd:{}", if canceled.is_empty() { "-".to_string() } else { canceled.join(",") }),
             format!("q:{}", queue_text(&q_out)), format!("dc:{dc}"), format!("ri:{sid_s}"), format!("dt:{dt}"),
             format!("lc:{sid_s}:{title}:{files}:1"), "rm:-".to_string()].join(" ")
        }
    }};
}

fn lane(line: &str, pruv: bool) -> String {
    let w: Vec<&str> = line.split(' ').collect();
    let mut r = R { w, i: 1 };
    let out = match (r.w[0], pruv) {
        ("W", false) => withdraw!(hand, &mut r),
        ("W", true) => withdraw!(sol, &mut r),
        ("R", false) => rewind!(hand, &mut r),
        ("R", true) => rewind!(sol, &mut r),
        ("M", p) => cut_case(&mut r, p),
        ("X", false) => cancelled!(hand, &mut r),
        ("X", true) => cancelled!(sol, &mut r),
        ("Y", false) => way!(hand, &mut r),
        ("Y", true) => way!(sol, &mut r),
        ("T", p) => { let t = text(r.s()); hex(if p { st(sol::title_of(&t)) } else { st(hand::title_of(&t)) }.as_bytes()) }
        ("Q", p) => prune_case(&mut r, p),
        ("S", false) => still!(hand, &mut r),
        ("S", true) => still!(sol, &mut r),
        ("C", false) => cancel!(hand, &mut r),
        ("C", true) => cancel!(sol, &mut r),
        ("A", p) => { let (f, c) = (r.b(), r.b()); if p { after!(sol, f, c) } else { after!(hand, f, c) } }
        ("P", false) => steer_plan!(hand, &mut r),
        ("P", true) => steer_plan!(sol, &mut r),
        ("K", p) => { let (lb, nb) = (r.n(), r.n()); if p { adopt!(sol, lb, nb) } else { adopt!(hand, lb, nb) } }
        _ => panic!("bad case {line}"),
    };
    r.end();
    out
}

// ---------------------------------------------------------------- perf
fn xs(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

fn perf(rounds: usize, cell: &str) {
    let mut s = 0x9E3779B97F4A7C15u64;
    type F = Box<dyn Fn() -> u64>;
    let lanes: Vec<(&str, F)> = if cell == "M" {
        // previous_index: 1,000 sessions of 200 turns, the target the last one (M)
        let sessions: &'static [(Vec<i64>, Vec<String>, Vec<bool>, Vec<bool>)] = Box::leak((0..1000).map(|_| {
            let e: Vec<i64> = (0..200).map(|_| (xs(&mut s) % 3) as i64).collect();
            let a: Vec<String> = (0..200).map(|_| ["", "a", "b"][(xs(&mut s) % 3) as usize].to_string()).collect();
            let c: Vec<bool> = (0..200).map(|_| xs(&mut s) % 8 == 0).collect();
            let t: Vec<bool> = (0..200).map(|_| xs(&mut s) % 9 != 0).collect();
            (e, a, c, t)
        }).collect::<Vec<_>>().into_boxed_slice());
        let sol_in: &'static [_] = Box::leak(sessions.iter().map(|(e, a, c, t)| (cvt::sol::i(e), a.clone(), cvt::sol::b(c), cvt::sol::b(t)))
            .collect::<Vec<_>>().into_boxed_slice());
        let prev = |pruv: bool| -> F {
            Box::new(move || if pruv {
                sol_in.iter().map(|x| { let x = black_box(x); sol::previous_index(&x.0, &x.1, &x.2, &x.3, 2, "zz", 200) as u64 }).sum()
            } else {
                sessions.iter().map(|x| { let x = black_box(x); hand::previous_index(&x.0, &x.1, &x.2, &x.3, 2, "zz", 200) as u64 }).sum()
            })
        };
        vec![("previous_hand", prev(false)), ("previous_pruv", prev(true))]
    } else {
        // prune_queue: 25,000 items of 4 delivery ids (100,000), 1,000 canceled ids (L)
        let ids: &'static Vec<String> = Box::leak(Box::new((0..100_000).map(|_| format!("d{}", xs(&mut s) % 50_000)).collect()));
        let starts: &'static Vec<i64> = Box::leak(Box::new((0..=25_000).map(|i| i * 4).collect()));
        let has: &'static Vec<bool> = Box::leak(Box::new((0..25_000).map(|i| i % 7 != 0).collect()));
        let canceled: &'static Vec<String> = Box::leak(Box::new((0..1000).map(|_| format!("d{}", xs(&mut s) % 50_000)).collect()));
        let (starts_s, has_s) = (Box::leak(Box::new(cvt::sol::i(starts))), Box::leak(Box::new(cvt::sol::b(has))));
        let (starts_s, has_s) = (&*starts_s, &*has_s);
        // title_of: a 1 MiB text whose first filled line is the last one (L)
        let mut t = String::new();
        while t.len() < (1 << 20) - 200 { t.push_str(["  \t", "\u{3000} ", "\n", " \u{a0}"][(xs(&mut s) % 4) as usize]); }
        t.push_str("\n 장면 취소 제목 ");
        t.push_str(&"가😀b".repeat(30));
        let title: &'static String = Box::leak(Box::new(t));
        // since_cut: 100,000 ISO times against one cut (L)
        let at: &'static Vec<String> = Box::leak(Box::new((0..100_000).map(|_| {
            let x = xs(&mut s);
            format!("2026-12-05T{:02}:{:02}:{:02}.{:03}Z", x % 24, (x >> 8) % 60, (x >> 16) % 60, (x >> 24) % 1000)
        }).collect()));
        let prune = |pruv: bool| -> F {
            Box::new(move || { let (a, b, c, d) = black_box((ids, starts, has, canceled));
                (if pruv { sol::prune_queue(a, black_box(starts_s), black_box(has_s), d).codes().iter().sum::<i64>() } else { hand::prune_queue(a, b, c, d).iter().sum::<i64>() }) as u64 })
        };
        let title_l = |pruv: bool| -> F {
            Box::new(move || { let t = black_box(title);
                (if pruv { sol::title_of(t).bytes().len() } else { hand::title_of(t).len() }) as u64 })
        };
        let since = |pruv: bool| -> F {
            Box::new(move || { let a = black_box(at);
                (if pruv { sol::since_cut(a, "2026-12-05T12:00:00.000Z").codes().iter().sum::<i64>() } else { hand::since_cut(a, "2026-12-05T12:00:00.000Z").iter().sum::<i64>() }) as u64 })
        };
        vec![("prune_hand", prune(false)), ("prune_pruv", prune(true)), ("title_hand", title_l(false)), ("title_pruv", title_l(true)),
             ("since_hand", since(false)), ("since_pruv", since(true))]
    };
    // each hand / pruv pair is timed round by round in alternation (which one goes first alternates too)
    for pair in lanes.chunks(2) {
        let mut times = [Vec::new(), Vec::new()];
        let mut allocs = [0u64, 0u64];
        let mut sums = [0u64, 0u64];
        for j in 0..2 { black_box((pair[j].1)()); }
        for r in 0..rounds {
            for o in 0..2 {
                let j = (r + o) % 2;
                let a0 = ALLOCS.load(Ordering::Relaxed);
                let t = Instant::now();
                sums[j] = black_box((pair[j].1)());
                times[j].push(t.elapsed().as_nanos());
                allocs[j] += ALLOCS.load(Ordering::Relaxed) - a0;
            }
        }
        for j in 0..2 {
            let (name, md, al, sum) = (pair[j].0, median(times[j].clone()), allocs[j] / rounds as u64, sums[j]);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{md},\"allocs_per_round\":{al},\"check\":{sum}}}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() { println!("{}\t{}", lane(line, false), lane(line, true)); }
        }
        "perf" => perf(args[2].parse().unwrap(), &args[3]),
        _ => panic!("usage: cases <file> | perf <rounds> <M|L>"),
    }
}
