#![allow(dead_code, unused_imports)]
#[path = "@SOL@"] mod sol;
#[path = "@HAND@"] mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static METER: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(ptr, layout);
    }
}

fn bb<T: ?Sized>(x: &T) -> &T { black_box(x) }

fn measure<T>(n: usize, mut f: impl FnMut() -> T) -> (T, u128, usize, usize) {
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let before = ALLOCS.load(Relaxed);
    let start = Instant::now();
    for _ in 1..n { black_box(f()); }
    let answer = black_box(f());
    (answer, start.elapsed().as_nanos(), ALLOCS.load(Relaxed) - before, PEAK.load(Relaxed) - baseline)
}

type Words<'a> = std::str::SplitWhitespace<'a>;
fn word<'a>(p: &mut Words<'a>) -> &'a str { p.next().unwrap() }
fn num(p: &mut Words) -> usize { word(p).parse().unwrap() }
fn flag(p: &mut Words) -> bool { num(p) == 1 }
fn unhex(s: &str) -> String {
    String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()).unwrap()
}
fn s(p: &mut Words) -> String { unhex(&word(p)[1..]) }
fn opt(p: &mut Words) -> Option<String> {
    let token = word(p);
    token.strip_prefix('x').map(unhex)
}
fn rows<T>(p: &mut Words, mut read: impl FnMut(&mut Words) -> T) -> Vec<T> {
    (0..num(p)).map(|_| read(p)).collect()
}
fn hex(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::from("x");
    for b in s.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}
fn optu(p: &mut Words) -> Option<usize> {
    let token = word(p);
    if token == "-" { None } else { Some(token.parse().unwrap()) }
}
fn lst(v: Vec<String>) -> String { if v.is_empty() { "_".into() } else { v.join(",") } }
fn hexlist(v: &[String]) -> String { lst(v.iter().map(|t| hex(t)).collect()) }

mod native {
    pub fn text(s: String) -> String { s }
    pub fn option<T>(s: Option<T>) -> Option<T> { s }
    pub fn vec<T>(s: Vec<T>) -> Vec<T> { s }
}
#[cfg(llvm)]
mod abi {
    use crate::sol::{pruv_elements::PruvOption, pruv_owned::{PruvOwned, PruvElement}};
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_str(&s) }
    pub fn option<T>(s: Option<T>) -> PruvOption<T> {
        match s { None => PruvOption::None, Some(v) => PruvOption::Some(v) }
    }
    pub fn vec<T: PruvElement>(s: Vec<T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(s.len());
        for row in s { out.push(row); }
        out
    }
}
#[cfg(not(llvm))]
use native as abi;


trait Txt { fn txt(&self) -> String; }
impl Txt for String { fn txt(&self) -> String { self.clone() } }
#[cfg(llvm)]
impl Txt for crate::sol::pruv_owned::PruvOwned<u8> {
    fn txt(&self) -> String { String::from_utf8_lossy(self.as_slice()).into_owned() }
}
trait OptTxt { fn opt_txt(&self) -> Option<String>; }
impl OptTxt for Option<String> { fn opt_txt(&self) -> Option<String> { self.clone() } }
#[cfg(llvm)]
impl OptTxt for crate::sol::pruv_elements::PruvOption<crate::sol::pruv_owned::PruvOwned<u8>> {
    fn opt_txt(&self) -> Option<String> {
        match self { crate::sol::pruv_elements::PruvOption::None => None, crate::sol::pruv_elements::PruvOption::Some(v) => Some(v.txt()) }
    }
}
fn texts<T: Txt>(v: &[T]) -> Vec<String> { v.iter().map(|t| t.txt()).collect() }

// rs/llvm element enums are #[repr(i64)] without Copy: read the discriminant in place
macro_rules! disc_native { ($x:expr) => { $x as usize }; }
#[cfg(llvm)]
macro_rules! disc_abi { ($x:expr) => { unsafe { *(&$x as *const _ as *const i64) as usize } }; }
#[cfg(not(llvm))]
macro_rules! disc_abi { ($x:expr) => { $x as usize }; }


trait OptU { fn ou(&self) -> Option<usize>; }
impl OptU for Option<usize> { fn ou(&self) -> Option<usize> { *self } }
#[cfg(llvm)]
impl OptU for crate::sol::pruv_elements::PruvOption<usize> {
    fn ou(&self) -> Option<usize> {
        match self { crate::sol::pruv_elements::PruvOption::None => None, crate::sol::pruv_elements::PruvOption::Some(v) => Some(*v) }
    }
}
// Option<enum> field -> Option<discriminant>
macro_rules! optd_native { ($x:expr) => { $x.map(|e| e as usize) }; }
#[cfg(llvm)]
macro_rules! optd_abi { ($x:expr) => { match &$x {
    crate::sol::pruv_elements::PruvOption::None => None,
    crate::sol::pruv_elements::PruvOption::Some(v) => Some(unsafe { *(v as *const _ as *const i64) } as usize) } }; }
#[cfg(not(llvm))]
macro_rules! optd_abi { ($x:expr) => { $x.map(|e| e as usize) }; }

fn pj_hand(o: &Option<String>) -> Option<&str> { o.as_deref() }
fn pj_sol(o: &Option<String>) -> &Option<String> { o }

const EXCL: [&str; 2] = ["running", "empty"];
const PSTATE: [&str; 3] = ["new", "received", "received-changed"];
const CHOICE: [&str; 4] = ["create", "append", "copy", "skip"];

struct HAtt { id: String, copy: bool, name: String, sent: String, plain: bool, disk: bool }
struct HTurn { id: String, status: String, atts: Vec<HAtt> }
struct HDel { id: String, turn_id: String, status: String }
struct HText { id: String, r: bool, p: bool, t: bool }
struct HSess { id: String, parent: Option<String>, temp: bool, busy: bool, turns: Vec<HTurn>, dels: Vec<HDel>, texts: Vec<HText> }

fn hstr(p: &mut Words) -> String { s(p) }
fn read_sessions(p: &mut Words) -> Vec<HSess> {
    rows(p, |p| {
        let id = s(p);
        let parent = opt(p);
        let temp = flag(p);
        let busy = flag(p);
        let turns = rows(p, |p| HTurn { id: s(p), status: word(p).to_string(), atts: rows(p, |p| HAtt {
            id: s(p), copy: flag(p), name: s(p), sent: s(p), plain: flag(p), disk: flag(p) }) });
        let dels = rows(p, |p| HDel { id: s(p), turn_id: s(p), status: word(p).to_string() });
        let texts = rows(p, |p| HText { id: s(p), r: flag(p), p: flag(p), t: flag(p) });
        HSess { id, parent, temp, busy, turns, dels, texts }
    })
}
// new Map(rows.map(s => [s.id, s])): first position of an id, last row
fn dedupe_sessions(v: Vec<HSess>) -> Vec<HSess> {
    let mut out: Vec<HSess> = Vec::new();
    for x in v {
        match out.iter().position(|y| y.id == x.id) { Some(i) => out[i] = x, None => out.push(x) }
    }
    out
}
fn utf16(s: &str) -> usize { s.encode_utf16().count() }
fn join_hex(v: Vec<String>) -> String { lst(v.iter().map(|t| hex(t)).collect()) }

struct HPane { kind: char, sid: Option<String> }
fn read_panes(p: &mut Words) -> Vec<HPane> {
    rows(p, |p| { let kind = word(p).chars().next().unwrap(); HPane { kind, sid: opt(p) } })
}

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $conv:ident, $disc:ident, $optd:ident, $src:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            let mut p = line.split_whitespace();
            let tstatus = |st: &str| match st {
                "completed" => rec::TStatus::Completed, "failed" => rec::TStatus::Failed, "interrupted" => rec::TStatus::Interrupted,
                "unknown" => rec::TStatus::Unknown, "running" => rec::TStatus::Running, "waiting-approval" => rec::TStatus::WaitingApproval,
                _ => rec::TStatus::Stopping,
            };
            let pkind = |k: char| match k { 'n' => rec::PaneKind::NotObject, 't' => rec::PaneKind::Terminal, _ => rec::PaneKind::Plain };
            let panes = |v: &[HPane], known: &dyn Fn(&str) -> bool| -> Vec<rec::Pane> {
                v.iter().map(|q| rec::Pane { kind: pkind(q.kind), session_id: $conv::option(q.sid.clone().map(|x| $conv::text(x))),
                    known: q.sid.as_deref().map_or(false, |x| known(x)) }).collect()
            };
            match word(&mut p) {
                "C" => {
                    let with_children = flag(&mut p);
                    let sessions = dedupe_sessions(read_sessions(&mut p));
                    let picks = rows(&mut p, |p| s(p));
                    let out = (|| -> String {
                        let at: std::collections::HashMap<&str, usize> = sessions.iter().enumerate().map(|(i, x)| (x.id.as_str(), i)).collect();
                        let mut picked: Vec<usize> = Vec::new();
                        for id in &picks {
                            match at.get(id.as_str()) { Some(&i) if $api::safe_id(id) => picked.push(i), _ => return "ERR".to_string() }
                        }
                        let srows = $conv::vec(sessions.iter().map(|x| rec::SRow {
                            parent: $conv::option(x.parent.as_ref().and_then(|pid| at.get(pid.as_str()).copied())), temporary: x.temp }).collect());
                        let picked = $conv::vec(picked);
                        let order = $api::collect_order(bb(&srows), bb(&picked), with_children);
                        if $optd!(order.missing).is_some() { return "ERR".to_string(); }
                        let placed = order.rows.as_slice();
                        if placed.iter().any(|q| !$api::safe_id(&sessions[q.row].id)) { return "ERR".to_string(); }
                        let mut out: Vec<String> = Vec::new();
                        let mut blobs: Vec<String> = Vec::new();
                        for (k, q) in placed.iter().enumerate() {
                            let x = &sessions[q.row];
                            let parent = match (&x.parent, q.parent_at.ou()) { (Some(_), Some(a)) => hex(&sessions[placed[a].row].id), _ => "-".to_string() };
                            let turns = $conv::vec(x.turns.iter().map(|t| rec::TurnS { id: $conv::text(t.id.clone()), status: tstatus(&t.status) }).collect());
                            let dels = $conv::vec(x.dels.iter().map(|d| rec::DelS { turn_id: $conv::text(d.turn_id.clone()), running: d.status == "running" }).collect());
                            let kept = $api::session_content(x.busy, bb(&turns), bb(&dels));
                            if x.busy {
                                out.push([hex(&x.id), parent, EXCL[$optd!(kept.excluded).unwrap()].into(), "_".into(), "_".into(), "_".into(), "_".into(), "_".into()].join("^"));
                                continue;
                            }
                            let kt: Vec<usize> = kept.turns.as_slice().to_vec();
                            let kd: Vec<usize> = kept.delegations.as_slice().to_vec();
                            let excluded = $optd!(kept.excluded).map_or("-", |e| EXCL[e]);
                            let dtexts = $conv::vec(kd.iter().map(|&i| {
                                let t = x.texts.iter().find(|t| t.id == x.dels[i].id);
                                rec::DText { has_result: t.map_or(false, |t| t.r), has_partial: t.map_or(false, |t| t.p), has_task: t.map_or(false, |t| t.t) }
                            }).collect());
                            let tr = $api::text_rows(bb(&dtexts));
                            let atts_src: Vec<(&HTurn, &HAtt)> = kt.iter().flat_map(|&i| x.turns[i].atts.iter().map(move |a| (&x.turns[i], a))).collect();
                            let atts = $conv::vec(atts_src.iter().map(|(_, a)| rec::Att { id: $conv::text(a.id.clone()), name: $conv::text(a.name.clone()),
                                name_units: utf16(&a.name), sent: $conv::text(a.sent.clone()), sent_plain: a.plain, copy: a.copy, on_disk: a.disk }).collect());
                            let verdicts = $api::attachments(&x.id, bb(&atts));
                            let mut listed: Vec<String> = Vec::new();
                            let mut modes = String::new();
                            for ((t, a), v) in atts_src.iter().zip(verdicts.as_slice().iter()) {
                                let kind = $disc!(v.kind);
                                if kind == 2 {
                                    let blob = format!("{}/{}/{}", x.id, a.id, a.sent);
                                    listed.push(format!("{}:{}:{}", hex(&t.id), hex(&a.id), hex(&blob)));
                                    if v.new_file { blobs.push(hex(&blob)); }
                                    modes.push('c');
                                } else { modes.push('r'); }
                            }
                            out.push([hex(&x.id), parent, excluded.to_string(), lst(kt.iter().map(|&i| hex(&x.turns[i].id)).collect()),
                                lst(kd.iter().map(|&i| hex(&x.dels[i].id)).collect()),
                                lst(tr.as_slice().iter().map(|&i| hex(&x.dels[kd[i]].id)).collect()), lst(listed), if modes.is_empty() { "_".into() } else { modes }].join("^"));
                        }
                        format!("{};#{}", out.join(";"), lst(blobs))
                    })();
                    (out, 0, 0, 0)
                }
                "V" => {
                    let blobs = rows(&mut p, |p| (s(p), num(p)));
                    let projects = rows(&mut p, |p| (s(p), s(p)));
                    let locals = rows(&mut p, |p| (s(p), flag(p), rows(p, |p| s(p))));
                    struct Src { id: String, parent: Option<String>, updated: usize, project: Option<String>, excluded: Option<String>, turns: Vec<String>,
                        files: Vec<String>, json: usize, origins: Vec<(String, usize)>, received: Vec<String> }
                    let sources = rows(&mut p, |p| Src { id: s(p), parent: opt(p), updated: num(p), project: opt(p),
                        excluded: { let w = word(p); if w == "-" { None } else { Some(w.to_string()) } }, turns: rows(p, |p| s(p)), files: rows(p, |p| s(p)),
                        json: num(p), origins: rows(p, |p| (s(p), num(p))), received: rows(p, |p| s(p)) });
                    let projn = $conv::vec(projects.iter().map(|(_, name)| rec::ProjN { name: $conv::text(name.clone()) }).collect());
                    let out = (|| -> String {
                        let mut items: Vec<String> = Vec::new();
                        for src in &sources {
                            let mut uniq: Vec<&String> = Vec::new();
                            for f in &src.files { if !uniq.contains(&f) { uniq.push(f); } }
                            let bytes: usize = uniq.iter().map(|f| blobs.iter().rev().find(|b| &b.0 == *f).map_or(0, |b| b.1)).sum::<usize>() + src.json;
                            let key = format!("session:{}", hex(&src.id));
                            let parent_key = src.parent.as_ref().map_or("-".to_string(), |x| hex(&format!("session:{x}")));
                            let head = format!("{}|{}|{}|{}|{}", key, bytes, src.turns.len(), parent_key, src.updated);
                            let local_rows = $conv::vec(src.origins.iter().map(|(lid, _)| {
                                let l = locals.iter().find(|l| &l.0 == lid);
                                rec::LocalRow { live: l.is_some(), temporary: l.map_or(false, |l| l.1) }
                            }).collect());
                            let found = if src.turns.is_empty() { None } else { $api::local_of(bb(&local_rows)).ou() };
                            let local = found.map(|i| &src.origins[i]);
                            let local_sess = local.and_then(|o| locals.iter().find(|l| l.0 == o.0));
                            let new_turns = match local_sess {
                                Some(l) => {
                                    let derived: Vec<String> = src.turns.iter().map(|t| format!("D|{}|turn|{}", l.0, t)).collect();
                                    $api::unreceived(bb(&src.received), bb(&l.2), bb(&derived), bb(&src.turns)).as_slice().len()
                                }
                                None => 0,
                            };
                            let pick = $api::preview_pick(src.turns.len(), local.is_some(), local.map_or(false, |o| o.1 == src.updated), new_turns);
                            let mut choices: Vec<&str> = Vec::new();
                            if pick.can_create { choices.push("create"); }
                            if pick.can_append { choices.push("append"); }
                            if pick.can_copy { choices.push("copy"); }
                            choices.push("skip");
                            items.push(format!("{}|{}|{}|{}|{}|{}|{}", head, if src.turns.is_empty() { src.excluded.clone().unwrap_or("-".into()) } else { "-".into() },
                                PSTATE[$disc!(pick.state)], CHOICE[$disc!(pick.default_choice)], choices.join("+"),
                                if local.is_some() { new_turns.to_string() } else { "-".to_string() }, local.map_or("-".to_string(), |o| hex(&o.0))));
                        }
                        let first = sources.first().and_then(|x| x.project.clone());
                        let target = $api::project_target($src(&first), bb(&projn)).ou();
                        format!("{};T:{}", items.join(";"), target.map_or("none".to_string(), |i| hex(&projects[i].0)))
                    })();
                    (out, 0, 0, 0)
                }
                "P" => {
                    let sets = rows(&mut p, |p| (s(p), read_panes(p)));
                    let sel = rows(&mut p, |p| s(p));
                    let known_ids = rows(&mut p, |p| (s(p), flag(p)));
                    let out = (|| -> String {
                        let mut picked: Vec<&(String, Vec<HPane>)> = Vec::new();
                        for id in &sel {
                            if !$api::safe_id(id) { return "ERR".to_string(); }
                            match sets.iter().rev().find(|x| &x.0 == id) { Some(x) => { if !picked.iter().any(|y| y.0 == x.0) { picked.push(x); } } None => return "ERR".to_string() }
                        }
                        let flat: Vec<&HPane> = picked.iter().flat_map(|x| x.1.iter()).collect();
                        let known = |id: &str| known_ids.iter().rev().find(|k| k.0 == id).map_or(false, |k| !k.1);
                        let v: Vec<rec::Pane> = flat.iter().map(|q| rec::Pane { kind: pkind(q.kind), session_id: $conv::option(q.sid.clone().map(|x| $conv::text(x))),
                            known: q.sid.as_deref().map_or(false, |x| known(x)) }).collect();
                        let v = $conv::vec(v);
                        let hit = $api::pane_sessions(bb(&v));
                        format!("ids={}", lst(hit.as_slice().iter().map(|&i| hex(flat[i].sid.as_deref().unwrap())).collect()))
                    })();
                    (out, 0, 0, 0)
                }
                "W" => {
                    let current = num(&mut p);
                    let sets = rows(&mut p, |p| read_panes(p));
                    let carried = rows(&mut p, |p| s(p));
                    let none = |_: &str| true;
                    let packed = $conv::vec(sets.iter().map(|v| rec::SetPanes { panes: $conv::vec(panes(v, &none)) }).collect());
                    run!(n, $api::set_items(black_box(current), bb(&packed), bb(&carried)),
                        |v| v.as_slice().iter().map(|i| format!("{},{},{}", i.pane_count, i.session_panes, i.over_limit as u8)).collect::<Vec<_>>().join(";") + ";")
                }
                "O" => {
                    let with_children = flag(&mut p);
                    let sess = rows(&mut p, |p| (optu(p), flag(p)));
                    let picks = rows(&mut p, |p| num(p));
                    let srows = $conv::vec(sess.iter().map(|&(parent, temporary)| rec::SRow { parent: $conv::option(parent), temporary }).collect());
                    let picked = $conv::vec(picks);
                    run!(n, $api::collect_order(bb(&srows), bb(&picked), with_children), |v| {
                        let sum: usize = v.rows.as_slice().iter().map(|r| r.row * 3 + r.parent_at.ou().map_or(0, |a| a + 1)).sum();
                        format!("{} {} {}", v.rows.as_slice().len(), $optd!(v.missing).is_some(), sum)
                    })
                }
                "K" => {
                    let busy = flag(&mut p);
                    let turns = $conv::vec(rows(&mut p, |p| rec::TurnS { id: $conv::text(s(p)), status: tstatus(word(p)) }));
                    let dels = $conv::vec(rows(&mut p, |p| rec::DelS { turn_id: $conv::text(s(p)), running: flag(p) }));
                    run!(n, $api::session_content(black_box(busy), bb(&turns), bb(&dels)), |v| {
                        format!("{} {} {:?}", v.turns.as_slice().len(), v.delegations.as_slice().len(), $optd!(v.excluded))
                    })
                }
                "A" => {
                    let sid = s(&mut p);
                    let atts = $conv::vec(rows(&mut p, |p| { let (id, name, sent) = (s(p), s(p), s(p)); let units = utf16(&name);
                        rec::Att { id: $conv::text(id), name: $conv::text(name), name_units: units, sent: $conv::text(sent), sent_plain: flag(p), copy: flag(p), on_disk: flag(p) } }));
                    run!(n, $api::attachments(bb(&sid), bb(&atts)), |v| {
                        let mut k = [0usize; 3];
                        for o in v.as_slice() { k[$disc!(o.kind)] += 1; }
                        format!("{} {} {} {}", k[0], k[1], k[2], v.as_slice().iter().filter(|o| o.new_file).count())
                    })
                }
                "Q" => {
                    let received = rows(&mut p, |p| s(p));
                    let present = rows(&mut p, |p| s(p));
                    let turn_ids = rows(&mut p, |p| s(p));
                    let derived = rows(&mut p, |p| s(p));
                    run!(n, $api::unreceived(bb(&received), bb(&present), bb(&derived), bb(&turn_ids)),
                        |v| format!("{} {}", v.as_slice().len(), v.as_slice().iter().sum::<usize>()))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, native, disc_native, optd_native, pj_hand);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, abi, disc_abi, optd_abi, pj_sol);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, abi, disc_abi, optd_abi, pj_sol);

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(1);
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let f = if args[1] == "hand" { hand_case } else { sol_case };
        let (answer, time, allocs, peak) = f(&line, n);
        println!("{answer}\t{time}\t{allocs}\t{peak}");
    }
}
