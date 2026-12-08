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
    pub fn text(s: String) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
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



fn ints(p: &mut Words) -> Vec<usize> { rows(p, |p| num(p)) }
fn jstr(t: &str) -> String {
    let mut out = String::from("\"");
    for c in t.chars() {
        match c {
            '"' => out.push_str("\\\""), '\\' => out.push_str("\\\\"), '\n' => out.push_str("\\n"), '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"), '\u{8}' => out.push_str("\\b"), '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
fn derived(local: &str, kind: &str, id: &str) -> String { format!("D|{local}|{kind}|{id}") }
fn optx(o: &Option<String>) -> String { o.as_ref().map_or("-".to_string(), |x| hex(x)) }
const TAG_MAX: usize = 24;
const NAME_MAX: usize = 40;

struct HTurn { id: String, plan: Option<String>, revise: Option<String>, auto: Option<String>, deliv: Option<Vec<String>>, child: Option<Vec<String>> }
struct HDel { id: String, turn: String, delivered: Option<String>, corrected: Option<String>, retry: Option<String>, followup: Option<String> }
struct HText { id: String, result: Option<String>, partial: Option<String>, task: Option<String> }
struct AItem { key: String, def: String, sel: Option<String>, existing: Option<String> }
struct Outcome { err: Option<String>, rec: bool, id: String }
struct AIn { target: String, projects: Vec<String>, sources: Vec<(String, Option<String>)>, items: Vec<AItem>, outcomes: Vec<Outcome> }
struct ItemRes { key: String, choice: String, local: Option<String>, err: Option<&'static str> }
struct ApplyRes { items: Vec<ItemRes>, counts: [usize; 4], undo: bool, changed: Vec<String>, calls: Vec<String> }
struct HSet { source: String, name: String, flat: bool, panes: Vec<(char, Option<String>, String)> }

fn read_list_opt(p: &mut Words) -> Option<Vec<String>> {
    // `-` for an absent list, else `n x.. x..`
    let first = word(p);
    if first == "-" { return None; }
    let n: usize = first.parse().unwrap();
    Some((0..n).map(|_| s(p)).collect())
}
fn read_turns(p: &mut Words) -> Vec<HTurn> {
    rows(p, |p| HTurn { id: s(p), plan: opt(p), revise: opt(p), auto: opt(p), deliv: read_list_opt(p), child: read_list_opt(p) })
}
fn read_dels(p: &mut Words) -> Vec<HDel> {
    rows(p, |p| HDel { id: s(p), turn: s(p), delivered: opt(p), corrected: opt(p), retry: opt(p), followup: opt(p) })
}
fn read_texts(p: &mut Words) -> Vec<HText> { rows(p, |p| HText { id: s(p), result: opt(p), partial: opt(p), task: opt(p) }) }
fn read_apply(p: &mut Words) -> AIn {
    let target = s(p);
    let projects = rows(p, |p| s(p));
    let sources = rows(p, |p| (s(p), opt(p)));
    let items = rows(p, |p| AItem { key: s(p), def: s(p), sel: opt(p), existing: opt(p) });
    let outcomes = rows(p, |p| Outcome { err: opt(p), rec: flag(p), id: s(p) });
    AIn { target, projects, sources, items, outcomes }
}
fn read_set(p: &mut Words) -> HSet {
    let source = s(p);
    let name = s(p);
    let flat = flag(p);
    let panes = if flat { rows(p, |p| { let k = word(p).chars().next().unwrap(); (k, opt(p), s(p)) }) } else { Vec::new() };
    HSet { source, name, flat, panes }
}
const ERRS: [&str; 4] = ["hash-mismatch", "missing-file", "limit", "write-failed"];
fn show_apply(r: &ApplyRes) -> String {
    let items: Vec<String> = r.items.iter().map(|i| format!("{}|{}|{}|{}", hex(&i.key), i.choice, optx(&i.local), i.err.unwrap_or("-"))).collect();
    format!("{}|#{},{},{},{}|{}|{}|{}", items.join(";"), r.counts[0], r.counts[1], r.counts[2], r.counts[3], r.undo as u8,
        lst(r.changed.iter().map(|x| hex(x)).collect()), lst(r.calls.iter().map(|x| hex(x)).collect()))
}
// The cut as raw UTF-16 code units: a split pair keeps its high surrogate as the last unit (compared as units, not as text).
fn cut_units(name: &str, c_start: usize, c_end: usize, split: bool) -> Vec<u16> {
    let mut u: Vec<u16> = name[c_start..c_end].encode_utf16().collect();
    if split {
        let ch = name[c_end..].chars().next().unwrap();
        let mut b = [0u16; 2];
        ch.encode_utf16(&mut b);
        u.push(b[0]);
    }
    u
}
fn units_hex(u: &[u16]) -> String { format!("x{}", u.iter().map(|x| format!("{x:04x}")).collect::<String>()) }

macro_rules! run {
    ($n:expr, $call:expr, |$v:ident $(: $ty:ty)?| $format:expr) => {{
        let ($v, time, allocs, peak) = measure($n, || $call);
        ($format, time, allocs, peak)
    }};
}

macro_rules! lane {
    ($name:ident, $api:ident, $record:path, $top:path, $conv:ident, $disc:ident, $optd:ident) => {
        fn $name(line: &str, n: usize) -> (String, u128, usize, usize) {
            use $record as rec;
            use $top as top;
            let mut p = line.split_whitespace();
            let choice_of = |c: &str| match c { "skip" => top::Choice::Skip, "append" => top::Choice::Append, "create" => top::Choice::Create,
                "copy" => top::Choice::Copy, _ => top::Choice::Other };
            let pkind = |k: char| match k { 'n' => rec::PaneKind::NotObject, 't' => rec::PaneKind::Terminal, _ => rec::PaneKind::Plain };
            let dref = |d: &HDel| rec::DelRef { turn_id: $conv::text(d.turn.clone()), delivered: $conv::option(d.delivered.clone().map(|x| $conv::text(x))),
                corrected: $conv::option(d.corrected.clone().map(|x| $conv::text(x))), retry_of: $conv::option(d.retry.clone().map(|x| $conv::text(x))),
                followup_of: $conv::option(d.followup.clone().map(|x| $conv::text(x))) };
            let tref = |t: &HTurn| rec::TurnRef { plan_of: $conv::option(t.plan.clone().map(|x| $conv::text(x))), revise_of: $conv::option(t.revise.clone().map(|x| $conv::text(x))),
                auto_of: $conv::option(t.auto.clone().map(|x| $conv::text(x))) };
            // convert (sessions.ts l264-296) over the entries
            let convert = |local: &str, turns: &[HTurn], dels: &[HDel], pt: &[usize], pd: &[usize]| -> String {
                let ids: Vec<String> = turns.iter().map(|t| t.id.clone()).collect();
                let del_ids: Vec<String> = dels.iter().map(|d| d.id.clone()).collect();
                let refs = $conv::vec(turns.iter().map(|t| tref(t)).collect());
                let picked = $conv::vec(pt.to_vec());
                let maps = $api::turn_maps(bb(&ids), bb(&refs), bb(&picked));
                let look = |o: Option<usize>| o.map_or("-".to_string(), |i| hex(&derived(local, "turn", &ids[i])));
                // the index must be the FIRST source turn / delegation with that id (duplicates share one string, so the text alone cannot show it)
                let first_in = |all: &[String], o: Option<usize>, id: &Option<String>| match o { None => true, Some(i) => id.as_ref().map_or(false, |x| all.iter().position(|y| y == x) == Some(i)) };
                let mark = |s: String, ok: bool| if ok { s } else { format!("{s}!") };
                let mut out_t: Vec<String> = Vec::new();
                for (k, m) in maps.as_slice().iter().enumerate() {
                    let t = &turns[pt[k]];
                    let mut auto = mark(look(m.auto_of.ou()), first_in(&ids, m.auto_of.ou(), &t.auto));
                    if m.drop_auto != (t.auto.is_some() && m.auto_of.ou().is_none()) { auto.push('!'); }
                    let list = |l: &Option<Vec<String>>| match l {
                        None => "-".to_string(),
                        Some(v) => {
                            let vv: Vec<String> = v.clone();
                            let r = $api::id_refs(bb(&del_ids), bb(&vv));
                            lst(vv.iter().zip(r.as_slice().iter()).map(|(x, q)| hex(&if q.known { derived(local, "delegation", &del_ids[q.at]) } else { x.clone() })).collect())
                        }
                    };
                    out_t.push([hex(&derived(local, "turn", &t.id)), mark(look(m.plan_of.ou()), first_in(&ids, m.plan_of.ou(), &t.plan)), mark(look(m.revise_of.ou()), first_in(&ids, m.revise_of.ou(), &t.revise)), auto, list(&t.deliv), list(&t.child)].join("^"));
                }
                let drefs = $conv::vec(dels.iter().map(|d| dref(d)).collect());
                let picked_d = $conv::vec(pd.to_vec());
                let dm = $api::delegation_maps(bb(&ids), bb(&del_ids), bb(&drefs), bb(&picked_d));
                let mut out_d: Vec<String> = Vec::new();
                for m in dm.as_slice() {
                    let d = &dels[m.at];
                    let tl = |o: Option<usize>| o.map_or("-".to_string(), |i| hex(&derived(local, "turn", &ids[i])));
                    let dl = |o: Option<usize>| o.map_or("-".to_string(), |i| hex(&derived(local, "delegation", &del_ids[i])));
                    out_d.push([hex(&derived(local, "delegation", &d.id)), hex(&derived(local, "turn", &d.turn)), mark(tl(m.delivered.ou()), first_in(&ids, m.delivered.ou(), &d.delivered)),
                        mark(tl(m.corrected.ou()), first_in(&ids, m.corrected.ou(), &d.corrected)),
                        mark(dl(m.retry_of.ou()), first_in(&del_ids, m.retry_of.ou(), &d.retry)), mark(dl(m.followup_of.ou()), first_in(&del_ids, m.followup_of.ou(), &d.followup))].join("^"));
                }
                format!("{}|{}", out_t.join(";"), out_d.join(";"))
            };
            let texts_of = |local: &str, texts: &[HText], included: &[String]| -> Vec<String> {
                let ids: Vec<String> = texts.iter().map(|t| t.id.clone()).collect();
                let rows_in = $conv::vec(texts.iter().map(|t| rec::TextRef { has_result: t.result.is_some(), has_partial: t.partial.is_some() }).collect());
                let inc: Vec<String> = included.to_vec();
                let out = $api::texts_rows(bb(&ids), bb(&rows_in), bb(&inc));
                out.as_slice().iter().map(|o| {
                    let t = &texts[o.at];
                    format!("{}^{}^{}^{}^{}", hex(&derived(local, "delegation", &t.id)), o.record as u8, optx(&t.result), optx(&t.partial), optx(&t.task))
                }).collect()
            };
            // applySessions (sessions.ts l440-478) over the entries; the host stubs are the planned outcomes
            let apply = |a: &AIn, sessions_only: bool| -> Result<ApplyRes, String> {
                let t = $api::project_check(&a.target, bb(&a.projects));
                if !t.ok { return Err("transfer-missing-target".to_string()); }
                let project = if t.none { "-".to_string() } else { a.projects[t.at].clone() };
                let mut res = ApplyRes { items: Vec::new(), counts: [0; 4], undo: false, changed: Vec::new(), calls: Vec::new() };
                let mut done_ids: Vec<String> = Vec::new();
                let mut done_local: Vec<String> = Vec::new();
                let mut next = 0usize;
                for item in a.items.iter().filter(|i| !sessions_only || !i.key.starts_with("paneSet:")) {
                    let sel = a.items.iter().rev().find(|i| i.key == item.key && i.sel.is_some()).and_then(|i| i.sel.clone());
                    let choice = sel.clone().unwrap_or_else(|| item.def.clone());
                    let sid = item.key.get(8..).unwrap_or("");
                    let src = a.sources.iter().rev().find(|x| x.0 == sid);
                    let route = $api::route(choice_of(&item.def), sel.as_ref().map(|x| choice_of(x)), src.is_some());
                    let r = $disc!(route);
                    if r == 0 {
                        res.counts[0] += 1;
                        res.items.push(ItemRes { key: item.key.clone(), choice: "skip".into(), local: None, err: None });
                        continue;
                    }
                    let source = src.unwrap();
                    let fail = |res: &mut ApplyRes, code: &str| {
                        let c = $api::error_code(code);
                        res.items.push(ItemRes { key: item.key.clone(), choice: choice.clone(), local: None, err: Some(ERRS[$disc!(c)]) });
                    };
                    if r == 4 { fail(&mut res, "transfer-invalid-choice"); continue; }
                    let o = &a.outcomes[next];
                    next += 1;
                    let local_id;
                    let mut recorded = true;
                    if r == 1 {
                        res.calls.push(format!("a:{}", item.existing.clone().unwrap_or("-".into())));
                        if let Some(e) = &o.err { fail(&mut res, e); continue; }
                        local_id = item.existing.clone().unwrap_or_default();
                        recorded = o.rec;
                    } else {
                        let parent_at = $api::parent_pos(bb(&done_ids), bb(&source.1)).ou();
                        let parent = parent_at.map_or("-".to_string(), |i| done_local[i].clone());
                        res.calls.push(format!("c:{parent}|{project}"));
                        if let Some(e) = &o.err { fail(&mut res, e); continue; }
                        local_id = o.id.clone();
                    }
                    done_ids.push(source.0.clone());
                    done_local.push(local_id.clone());
                    if recorded { res.undo = true; res.changed.push(local_id.clone()); }
                    res.counts[r] += 1;
                    res.items.push(ItemRes { key: item.key.clone(), choice, local: Some(local_id), err: None });
                }
                Ok(res)
            };
            // remapped (pane-sets.ts l81-93): name cut and layout text
            let remap = |set: &HSet, uniq: &[String], locals: &[Option<String>]| -> (String, String) {
                let c = $api::name_cut(&set.name, NAME_MAX);
                let name = units_hex(&cut_units(&set.name, c.start, c.end, c.split));
                if !set.flat { return (name, "{\"panes\":5}".to_string()); }
                let pv = $conv::vec(set.panes.iter().map(|q| rec::Pane { kind: pkind(q.0), session_id: $conv::option(q.1.clone().map(|x| $conv::text(x))) }).collect());
                let srcs: Vec<String> = uniq.to_vec();
                let outs = $api::remap_panes(bb(&pv), bb(&srcs));
                let parts: Vec<String> = set.panes.iter().zip(outs.as_slice().iter()).enumerate().map(|(k, (q, o))| {
                    let raw = q.2.clone();
                    let v = match $disc!(o.out) {
                        0 => raw,
                        1 => "{\"sessionId\":null}".to_string(),
                        2 => format!("{{{raw}\"extra\":1}}"),
                        _ => format!("{{\"sessionId\":{},\"extra\":1}}", locals[o.at].as_ref().map_or("null".to_string(), |x| jstr(x))),
                    };
                    format!("\"p{k}\":{v}")
                }).collect();
                (name, format!("{{\"panes\":{{{}}}}}", parts.join(",")))
            };
            match word(&mut p) {
                "T" => {
                    let local = s(&mut p);
                    let turns = read_turns(&mut p);
                    let dels = read_dels(&mut p);
                    let pt = ints(&mut p);
                    let pd = ints(&mut p);
                    (convert(&local, &turns, &dels, &pt, &pd), 0, 0, 0)
                }
                "X" => {
                    let local = s(&mut p);
                    let texts = read_texts(&mut p);
                    let included = rows(&mut p, |p| s(p));
                    (texts_of(&local, &texts, &included).join(";"), 0, 0, 0)
                }
                "G" => {
                    let throws = flag(&mut p);
                    let has = flag(&mut p);
                    let name = s(&mut p);
                    let color = opt(&mut p);
                    let out = if !has { "-".to_string() } else {
                        let c = $api::tag_name(&name, TAG_MAX);
                        if c.none || throws { "-".to_string() } else {
                            let col = if $disc!($api::tag_color(bb(&color))) == 0 { color.clone().unwrap() } else { "blue".to_string() };
                            let mut u: Vec<u16> = "T|".encode_utf16().collect();
                            u.extend(cut_units(&name, c.start, c.end, c.split));
                            u.extend(format!("|{col}").encode_utf16());
                            units_hex(&u)
                        }
                    };
                    (out, 0, 0, 0)
                }
                "D" => {
                    let local = s(&mut p);
                    let missing = flag(&mut p);
                    let busy = flag(&mut p);
                    let turns = read_turns(&mut p);
                    let dels = read_dels(&mut p);
                    let texts = read_texts(&mut p);
                    let local_dels = rows(&mut p, |p| s(p));
                    let new_idx = ints(&mut p);
                    let out = (|| -> String {
                        if missing { return "ERR:transfer-missing-target".to_string(); }
                        if busy { return "ERR:transfer-busy".to_string(); }
                        if new_idx.is_empty() { return "false".to_string(); }
                        let added: Vec<String> = new_idx.iter().map(|&i| turns[i].id.clone()).collect();
                        let referenced: Vec<String> = new_idx.iter().flat_map(|&i| turns[i].deliv.clone().unwrap_or_default()).collect();
                        let del_ids: Vec<String> = dels.iter().map(|d| d.id.clone()).collect();
                        let del_turns: Vec<String> = dels.iter().map(|d| d.turn.clone()).collect();
                        let present = $conv::vec(dels.iter().map(|d| local_dels.contains(&derived(&local, "delegation", &d.id))).collect());
                        let pd = $api::pick_delegations(bb(&del_ids), bb(&del_turns), bb(&added), bb(&referenced), bb(&present));
                        let pd: Vec<usize> = pd.as_slice().to_vec();
                        let conv = convert(&local, &turns, &dels, &new_idx, &pd);
                        let included: Vec<String> = pd.iter().map(|&i| del_ids[i].clone()).collect();
                        let rows_text = texts_of(&local, &texts, &included);
                        let text_ids: Vec<String> = rows_text.iter().map(|r| r.split('^').next().unwrap().to_string()).collect();
                        format!("true|{}|{}", conv, lst(text_ids))
                    })();
                    (out, 0, 0, 0)
                }
                "U" => {
                    let sess = rows(&mut p, |p| (s(p), flag(p), rows(p, |p| s(p))));
                    let urows = rows(&mut p, |p| { let k = word(p).chars().next().unwrap(); (k, s(p), rows(p, |p| s(p))) });
                    let out = (|| -> String {
                        let ids: Vec<String> = urows.iter().map(|r| r.1.clone()).collect();
                        let plan = $api::undo_groups(bb(&$conv::vec(urows.iter().map(|r| r.0 == 't').collect())), bb(&$conv::vec(urows.iter().map(|r| r.0 == 's').collect())), bb(&ids));
                        if plan.bad { return "ERR:transfer-invalid-undo".to_string(); }
                        let find = |id: &str| sess.iter().find(|x| x.0 == id);
                        let groups = plan.groups.as_slice();
                        let gl = $conv::vec(groups.iter().map(|g| { let f = find(&ids[g.row][..g.cut]); rec::Live { present: f.is_some(), busy: f.map_or(false, |x| x.1) } }).collect());
                        let srows: Vec<&(char, String, Vec<String>)> = urows.iter().filter(|r| r.0 == 's').collect();
                        let sl = $conv::vec(srows.iter().map(|r| { let f = find(&r.1); rec::Live { present: f.is_some(), busy: f.map_or(false, |x| x.1) } }).collect());
                        let mut live_row: Vec<usize> = Vec::new();
                        let mut live_ids: Vec<String> = Vec::new();
                        let mut created_row: Vec<usize> = Vec::new();
                        let mut created_ids: Vec<String> = Vec::new();
                        for (si, r) in srows.iter().enumerate() {
                            if let Some(f) = find(&r.1) { for t in &f.2 { live_row.push(si); live_ids.push(t.clone()); } }
                            for c in &r.2 { created_row.push(si); created_ids.push(c.clone()); }
                        }
                        let blocked = $api::undo_blocked(bb(&gl), bb(&sl), bb(&$conv::vec(live_row)), bb(&live_ids), bb(&$conv::vec(created_row)), bb(&created_ids));
                        if blocked { return "ERR:transfer-undo-blocked".to_string(); }
                        let mut ops: Vec<String> = Vec::new();
                        let mut changed: Vec<String> = Vec::new();
                        for (gi, g) in groups.iter().enumerate() {
                            let sid = &ids[g.row][..g.cut];
                            if let Some(f) = find(sid) {
                                let drop: Vec<&str> = plan.turns.as_slice().iter().filter(|t| t.group == gi).map(|t| &ids[t.row][t.cut + 1..]).collect();
                                let keep: Vec<String> = f.2.iter().filter(|t| !drop.contains(&t.as_str())).map(|t| hex(t)).collect();
                                ops.push(format!("commit:{}:{}:{}", hex(sid), lst(keep.clone()), lst(keep)));
                                changed.push(hex(sid));
                            }
                        }
                        for r in &srows {
                            if find(&r.1).is_some() { ops.push(format!("remove:{}", hex(&r.1))); changed.push(hex(&r.1)); }
                        }
                        format!("{}|{},{}|{}", ops.join(","), plan.restored, plan.sessions, lst(changed))
                    })();
                    (out, 0, 0, 0)
                }
                "A" => {
                    let a = read_apply(&mut p);
                    let out = match apply(&a, false) { Err(e) => format!("ERR:{e}"), Ok(r) => show_apply(&r) };
                    (out, 0, 0, 0)
                }
                "R" => {
                    let set = read_set(&mut p);
                    let locals = rows(&mut p, |p| (s(p), opt(p)));
                    // new Map(c.locals): first position of an id, last value (the host hands the distinct ids)
                    let mut uniq: Vec<String> = Vec::new();
                    let mut vals: Vec<Option<String>> = Vec::new();
                    for l in &locals {
                        match uniq.iter().position(|x| *x == l.0) { Some(i) => vals[i] = l.1.clone(), None => { uniq.push(l.0.clone()); vals.push(l.1.clone()); } }
                    }
                    let (name, layout) = remap(&set, &uniq, &vals);
                    (format!("{}|{}", name, hex(&layout)), 0, 0, 0)
                }
                "L" => {
                    let a = read_apply(&mut p);
                    let sets = rows(&mut p, |p| read_set(p));
                    let fail_import = flag(&mut p);
                    let overflow = ints(&mut p);
                    let undo_fail = ints(&mut p);
                    let out = (|| -> String {
                        let mut r = match apply(&a, true) { Err(e) => return format!("ERR:{e}"), Ok(r) => r };
                        let mut uniq: Vec<String> = Vec::new();
                        for x in &a.sources { if !uniq.contains(&x.0) { uniq.push(x.0.clone()); } }
                        let existing_of = |key: &str| a.items.iter().rev().find(|i| i.key == key && i.existing.is_some()).map(|i| i.existing.clone().unwrap());
                        let keys: Vec<String> = r.items.iter().map(|i| i.key.clone()).collect();
                        let has_local = $conv::vec(r.items.iter().map(|i| i.local.is_some()).collect());
                        let skipped = $conv::vec(r.items.iter().map(|i| i.choice == "skip").collect());
                        let has_existing = $conv::vec(keys.iter().map(|k| existing_of(k).is_some()).collect());
                        let srcs: Vec<String> = a.sources.iter().map(|x| x.0.clone()).collect();
                        let links = $api::link_local(bb(&srcs), bb(&keys), bb(&has_local), bb(&skipped), bb(&has_existing));
                        let vals: Vec<Option<String>> = links.as_slice().iter().map(|l| match $disc!(l.kind) {
                            1 => r.items[l.entry].local.clone(),
                            2 => existing_of(&keys[l.entry]),
                            _ => None,
                        }).collect();
                        let mut made: Vec<(String, String, String, String)> = Vec::new();
                        for item in a.items.iter().filter(|i| i.key.starts_with("paneSet:")) {
                            let sel = a.items.iter().rev().find(|i| i.key == item.key && i.sel.is_some()).and_then(|i| i.sel.clone());
                            let choice = sel.unwrap_or_else(|| item.def.clone());
                            let sid = item.key.get(8..).unwrap_or("");
                            let src = sets.iter().rev().find(|x| x.source == sid);
                            if !$api::pane_route(choice_of(&choice), src.is_some()) {
                                r.counts[0] += 1;
                                r.items.push(ItemRes { key: item.key.clone(), choice: "skip".into(), local: None, err: None });
                                continue;
                            }
                            let (name, layout) = remap(src.unwrap(), &uniq, &vals);
                            made.push((item.key.clone(), format!("u{}", made.len()), name, layout));
                        }
                        if made.is_empty() { return format!("{}|", show_apply(&r)); }
                        let mut put = 0usize;
                        for (i, m) in made.iter().enumerate() {
                            let code = $disc!($api::set_code(fail_import, overflow.contains(&i)));
                            if code != 0 {
                                r.items.push(ItemRes { key: m.0.clone(), choice: "create".into(), local: None, err: Some(if code == 1 { "write-failed" } else { "limit" }) });
                                continue;
                            }
                            let this = put;
                            put += 1;
                            if undo_fail.contains(&this) {
                                r.items.push(ItemRes { key: m.0.clone(), choice: "create".into(), local: None, err: Some("write-failed") });
                                continue;
                            }
                            r.undo = true;
                            r.counts[2] += 1;
                            r.items.push(ItemRes { key: m.0.clone(), choice: "create".into(), local: Some(m.1.clone()), err: None });
                        }
                        let imported: Vec<String> = if fail_import { Vec::new() } else { made.iter().map(|m| format!("{}/{}/{}", hex(&m.1), m.2, hex(&m.3))).collect() };
                        format!("{}|{}", show_apply(&r), imported.join(";"))
                    })();
                    (out, 0, 0, 0)
                }
                "S" => {
                    let present = rows(&mut p, |p| s(p));
                    let urows = rows(&mut p, |p| (word(p).to_string(), s(p)));
                    let is_set = $conv::vec(urows.iter().map(|r| r.0 == "set").collect());
                    let ids: Vec<String> = urows.iter().map(|r| r.1.clone()).collect();
                    let out = $api::undo_sets(bb(&is_set), bb(&ids), bb(&present));
                    let removed: Vec<String> = out.as_slice().iter().filter(|o| o.remove).map(|o| hex(&ids[o.row])).collect();
                    let all: Vec<String> = out.as_slice().iter().map(|o| hex(&ids[o.row])).collect();
                    (format!("{}|{}|{}", lst(removed), all.len(), lst(all)), 0, 0, 0)
                }
                "m" => {
                    let turns: Vec<HTurn> = rows(&mut p, |p| HTurn { id: s(p), plan: opt(p), revise: opt(p), auto: opt(p), deliv: None, child: None });
                    let picks = ints(&mut p);
                    let ids: Vec<String> = turns.iter().map(|t| t.id.clone()).collect();
                    let refs = $conv::vec(turns.iter().map(|t| tref(t)).collect());
                    let picked = $conv::vec(picks);
                    run!(n, $api::turn_maps(bb(&ids), bb(&refs), bb(&picked)), |v| {
                        let sum: usize = v.as_slice().iter().map(|m| m.plan_of.ou().map_or(0, |a| a + 1) + 3 * m.revise_of.ou().map_or(0, |a| a + 1) + 5 * m.auto_of.ou().map_or(0, |a| a + 1) + m.drop_auto as usize).sum();
                        format!("{} {}", v.as_slice().len(), sum)
                    })
                }
                "e" => {
                    let turn_ids = rows(&mut p, |p| s(p));
                    let dels = read_dels(&mut p);
                    let picks = ints(&mut p);
                    let del_ids: Vec<String> = dels.iter().map(|d| d.id.clone()).collect();
                    let drefs = $conv::vec(dels.iter().map(|d| dref(d)).collect());
                    let picked = $conv::vec(picks);
                    run!(n, $api::delegation_maps(bb(&turn_ids), bb(&del_ids), bb(&drefs), bb(&picked)), |v| {
                        let sum: usize = v.as_slice().iter().map(|m| m.at + m.delivered.ou().map_or(0, |a| a + 1) + 3 * m.corrected.ou().map_or(0, |a| a + 1)
                            + 5 * m.retry_of.ou().map_or(0, |a| a + 1) + 7 * m.followup_of.ou().map_or(0, |a| a + 1)).sum();
                        format!("{} {}", v.as_slice().len(), sum)
                    })
                }
                "a" => {
                    let items = rows(&mut p, |p| (s(p), opt(p), flag(p), opt(p)));
                    let ids: Vec<String> = Vec::new();
                    let _ = ids;
                    run!(n, {
                        let mut done: Vec<String> = Vec::new();
                        let mut sum = 0usize;
                        for (def, sel, has, parent) in &items {
                            let r = $api::route(choice_of(def), sel.as_ref().map(|x| choice_of(x)), *has);
                            let r = $disc!(r);
                            sum += r;
                            if r == 2 || r == 3 {
                                sum += $api::parent_pos(bb(&done), bb(parent)).ou().map_or(0, |a| a + 1);
                                done.push(format!("s{}", done.len() % 997));
                            }
                        }
                        sum
                    }, |v| format!("{v}"))
                }
                "u" => {
                    let urows = rows(&mut p, |p| (word(p).chars().next().unwrap(), s(p)));
                    let is_turn = $conv::vec(urows.iter().map(|r| r.0 == 't').collect());
                    let is_session = $conv::vec(urows.iter().map(|r| r.0 == 's').collect());
                    let ids: Vec<String> = urows.iter().map(|r| r.1.clone()).collect();
                    run!(n, $api::undo_groups(bb(&is_turn), bb(&is_session), bb(&ids)), |v| {
                        format!("{} {} {} {} {}", v.bad, v.restored, v.sessions, v.groups.as_slice().len(), v.turns.as_slice().iter().map(|t| t.group + t.row + t.cut).sum::<usize>())
                    })
                }
                "r" => {
                    let sets = rows(&mut p, |p| rows(p, |p| { let k = word(p).chars().next().unwrap(); (k, opt(p)) }));
                    let sources = rows(&mut p, |p| s(p));
                    let packed: Vec<_> = sets.iter().map(|set| $conv::vec(set.iter().map(|q| rec::Pane { kind: pkind(q.0), session_id: $conv::option(q.1.clone().map(|x| $conv::text(x))) }).collect())).collect();
                    run!(n, { let mut sum = 0usize; for v in &packed { for o in $api::remap_panes(bb(v), bb(&sources)).as_slice() { sum += $disc!(o.out) + o.at; } } sum }, |v| format!("{v}"))
                }
                other => panic!("unknown cell {other}"),
            }
        }
    }
}
lane!(hand_case, hand, crate::hand, crate::hand, native, disc_native, optd_native);
#[cfg(not(llvm))]
lane!(sol_case, sol, crate::sol, crate::sol, abi, disc_abi, optd_abi);
#[cfg(llvm)]
lane!(sol_case, sol, crate::sol::pruv_elements, crate::sol, abi, disc_abi, optd_abi);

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
