#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use sol::{Act, Chain, Deny, Instruct, Key, Origin, Problem, Relation};

// Host records (what the Lair caller has after the schema / args / host.session lookups). Each lane turns them into its
// own records once, outside the timed runs: hand Rust takes slices and Option<&str>, rs/rust takes &Vec and
// &Option<String> (K07), rs/llvm takes owned ABI records (pruv_elements) for the Vec<Struct> entries.
#[derive(Clone)]
pub struct HProp { field: String, types: Vec<String>, declared: String, values: String }
#[derive(Clone)]
pub struct HVariant { matches: bool, required: Vec<String> }
#[derive(Clone)]
pub struct HArg { key: String, label: Option<String>, val: usize, text: String, ids: Vec<(String, Option<String>)>, expiry: Option<String> }
pub struct PIn { required: Vec<String>, variants: Vec<HVariant>, props: Vec<HProp>, args: Vec<(String, usize)>, skip: Vec<String>, ko: bool }

fn kind_name(k: Key) -> &'static str {
    match k { Key::RequiredArgsField => "requiredArgsField", Key::RequiredArgsFieldValues => "requiredArgsFieldValues", Key::FieldType => "fieldType" }
}
fn show_problem(p: &Option<Problem>) -> String {
    match p {
        Some(p) => format!("{}|{}|{}|{}|{}", hex(&p.field), hex(&p.expected), hex(&p.message), kind_name(p.key), hex(&p.values)),
        None => "~".to_string(),
    }
}
fn problem_len(p: &Option<Problem>) -> usize { p.as_ref().map_or(0, |p| p.message.len() + p.field.len() + p.expected.len() + 1) }
fn act_of(n: usize) -> Act { [Act::CreateSession, Act::SetParent, Act::DetachParent, Act::Children, Act::Other][n] }
fn show_relation(r: &Relation) -> String {
    let deny = match r.deny {
        Some(Deny::ParentOnlyThis) => "parentOnlyThis", Some(Deny::AttachOnlyFree) => "attachOnlyFree",
        Some(Deny::DetachOnlyOwn) => "detachOnlyOwn", Some(Deny::ChildrenOnlyOwn) => "childrenOnlyOwn", None => "~",
    };
    format!("{}|{}", deny, r.parent_by_ai as u8)
}
fn origin_of(n: usize) -> Origin { [Origin::Unknown, Origin::User, Origin::Ai][n] }
fn show_instruct(i: Instruct) -> &'static str {
    match i {
        Instruct::Skip => "skip", Instruct::NotFound => "receiverNotFoundDetail", Instruct::Closed => "closedTemporary",
        Instruct::OriginUnknown => "originUnknown", Instruct::SendAi => "send-ai", Instruct::SendTurn => "send-turn",
    }
}
fn chain_code(c: &Chain) -> usize { match *c { Chain::Go(n) => 2 * n, Chain::Ask(n, l) => 3 * n + l + 1, Chain::Refuse(l) => 5 * l + 3 } }

#[cfg(lane_hand)]
mod ty {
    use super::*;
    use super::sol::{Arg, ArgKind, Id, Kind, Line, Prop, Val, Variant};
    pub struct P { required: Vec<String>, variants: Vec<Variant>, props: Vec<Prop>, args: Vec<ArgKind>, skip: Vec<String>, ko: bool }
    pub type D = Vec<Arg>;
    pub fn kind(n: usize) -> Kind { [Kind::Null, Kind::Array, Kind::Integer, Kind::Number, Kind::Text, Kind::Boolean, Kind::Object, Kind::Absent][n] }
    pub fn prep_p(p: &PIn) -> P {
        P { required: p.required.clone(), variants: p.variants.iter().map(|v| Variant { matches: v.matches, required: v.required.clone() }).collect(),
            props: p.props.iter().map(|q| Prop { field: q.field.clone(), types: q.types.clone(), declared: q.declared.clone(), values: q.values.clone() }).collect(),
            args: p.args.iter().map(|(f, k)| ArgKind { field: f.clone(), kind: kind(*k) }).collect(), skip: p.skip.clone(), ko: p.ko }
    }
    pub fn param(p: &P) -> Option<Problem> { sol::param_problem(&p.required, &p.variants, &p.props, &p.args, &p.skip, p.ko) }
    pub fn relation(act: Act, me: &str, given: bool, parent: &Option<String>, session: &Option<String>, owner: &Option<String>) -> Relation {
        sol::child_relation(act, me, given, parent.as_deref(), session.as_deref(), owner.as_deref())
    }
    pub fn step(stored: Option<usize>, ai: bool, n: usize, limit: Option<usize>, auto: bool, target: bool, after: bool) -> Chain {
        sol::chain_step(stored, ai, n, limit, auto, target, after)
    }
    fn val(n: usize) -> Val { [Val::Absent, Val::Text, Val::Array, Val::Other][n] }
    pub fn prep_d(args: &[HArg]) -> D {
        args.iter().map(|a| Arg { key: a.key.clone(), label_key: a.label.clone(), val: val(a.val), text: a.text.clone(),
            ids: a.ids.iter().map(|(id, title)| Id { id: id.clone(), title: title.clone() }).collect(), expiry: a.expiry.clone() }).collect()
    }
    pub fn describe(d: &D, me: &str, skip: &Vec<String>) -> Vec<Line> { sol::describe_args(d, me, skip) }
    pub fn show_lines(lines: &Vec<Line>) -> String {
        if lines.is_empty() { return "~".to_string(); }
        lines.iter().map(|l| {
            let label = if l.label_is_key { format!("k:{}", l.label) } else { hex(&l.label) };
            let parts: Vec<String> = l.parts.iter().map(|p| if p.this_chat { "@".to_string() } else { hex(&p.text) }).collect();
            format!("{}={}", label, parts.join(","))
        }).collect::<Vec<_>>().join(";")
    }
    pub fn lines_len(lines: &Vec<Line>) -> usize { lines.iter().map(|l| l.label.len() + l.parts.iter().map(|p| p.text.len() + 1).sum::<usize>()).sum() }
}

#[cfg(all(not(lane_hand), not(lane_llvm)))]
mod ty {
    use super::*;
    use super::sol::{Arg, ArgKind, Id, Kind, Line, Prop, Val, Variant};
    pub struct P { required: Vec<String>, variants: Vec<Variant>, props: Vec<Prop>, args: Vec<ArgKind>, skip: Vec<String>, ko: bool }
    pub type D = Vec<Arg>;
    pub fn kind(n: usize) -> Kind { [Kind::Null, Kind::Array, Kind::Integer, Kind::Number, Kind::Text, Kind::Boolean, Kind::Object, Kind::Absent][n] }
    pub fn prep_p(p: &PIn) -> P {
        P { required: p.required.clone(), variants: p.variants.iter().map(|v| Variant { matches: v.matches, required: v.required.clone() }).collect(),
            props: p.props.iter().map(|q| Prop { field: q.field.clone(), types: q.types.clone(), declared: q.declared.clone(), values: q.values.clone() }).collect(),
            args: p.args.iter().map(|(f, k)| ArgKind { field: f.clone(), kind: kind(*k) }).collect(), skip: p.skip.clone(), ko: p.ko }
    }
    pub fn param(p: &P) -> Option<Problem> { sol::param_problem(&p.required, &p.variants, &p.props, &p.args, &p.skip, p.ko) }
    pub fn relation(act: Act, me: &str, given: bool, parent: &Option<String>, session: &Option<String>, owner: &Option<String>) -> Relation {
        sol::child_relation(act, me, given, parent, session, owner)
    }
    pub fn step(stored: Option<usize>, ai: bool, n: usize, limit: Option<usize>, auto: bool, target: bool, after: bool) -> Chain {
        sol::chain_step(stored, ai, n, limit, auto, target, after)
    }
    fn val(n: usize) -> Val { [Val::Absent, Val::Text, Val::Array, Val::Other][n] }
    pub fn prep_d(args: &[HArg]) -> D {
        args.iter().map(|a| Arg { key: a.key.clone(), label_key: a.label.clone(), val: val(a.val), text: a.text.clone(),
            ids: a.ids.iter().map(|(id, title)| Id { id: id.clone(), title: title.clone() }).collect(), expiry: a.expiry.clone() }).collect()
    }
    pub fn describe(d: &D, me: &str, skip: &Vec<String>) -> Vec<Line> { sol::describe_args(d, me, skip) }
    pub fn show_lines(lines: &Vec<Line>) -> String {
        if lines.is_empty() { return "~".to_string(); }
        lines.iter().map(|l| {
            let label = if l.label_is_key { format!("k:{}", l.label) } else { hex(&l.label) };
            let parts: Vec<String> = l.parts.iter().map(|p| if p.this_chat { "@".to_string() } else { hex(&p.text) }).collect();
            format!("{}={}", label, parts.join(","))
        }).collect::<Vec<_>>().join(";")
    }
    pub fn lines_len(lines: &Vec<Line>) -> usize { lines.iter().map(|l| l.label.len() + l.parts.iter().map(|p| p.text.len() + 1).sum::<usize>()).sum() }
}

#[cfg(lane_llvm)]
mod ty {
    use super::*;
    use super::sol::pruv_elements::{Arg, ArgKind, Id, Kind, Line, Prop, PruvOption, Val, Variant};
    use super::sol::pruv_owned::{PruvElement, PruvOwned, PruvText};
    pub struct P { required: Vec<String>, variants: PruvOwned<Variant>, props: PruvOwned<Prop>, args: PruvOwned<ArgKind>, skip: Vec<String>, ko: bool }
    pub type D = PruvOwned<Arg>;
    fn owned<T: PruvElement>(xs: impl ExactSizeIterator<Item = T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(xs.len());
        for x in xs { out.push(x); }
        out
    }
    fn text(s: &str) -> PruvText { PruvText::from(s) }
    fn texts(v: &[String]) -> PruvOwned<PruvText> { owned(v.iter().map(|s| text(s))) }
    fn otext(o: &Option<String>) -> PruvOption<PruvText> { match o { Some(s) => PruvOption::Some(text(s)), None => PruvOption::None } }
    fn onum(o: Option<usize>) -> PruvOption<usize> { match o { Some(v) => PruvOption::Some(v), None => PruvOption::None } }
    pub fn kind(n: usize) -> Kind { [Kind::Null, Kind::Array, Kind::Integer, Kind::Number, Kind::Text, Kind::Boolean, Kind::Object, Kind::Absent][n] }
    pub fn prep_p(p: &PIn) -> P {
        P { required: p.required.clone(), variants: owned(p.variants.iter().map(|v| Variant { matches: v.matches, required: texts(&v.required) })),
            props: owned(p.props.iter().map(|q| Prop { field: text(&q.field), types: texts(&q.types), declared: text(&q.declared), values: text(&q.values) })),
            args: owned(p.args.iter().map(|(f, k)| ArgKind { field: text(f), kind: kind(*k) })), skip: p.skip.clone(), ko: p.ko }
    }
    pub fn param(p: &P) -> Option<Problem> { sol::param_problem(&p.required, &p.variants, &p.props, &p.args, &p.skip, p.ko) }
    pub fn relation(act: Act, me: &str, given: bool, parent: &Option<String>, session: &Option<String>, owner: &Option<String>) -> Relation {
        sol::child_relation(act, me, given, parent, session, owner)
    }
    pub fn step(stored: Option<usize>, ai: bool, n: usize, limit: Option<usize>, auto: bool, target: bool, after: bool) -> Chain {
        sol::chain_step(&onum(stored), ai, n, &onum(limit), auto, target, after)
    }
    fn val(n: usize) -> Val { [Val::Absent, Val::Text, Val::Array, Val::Other][n] }
    pub fn prep_d(args: &[HArg]) -> D {
        owned(args.iter().map(|a| Arg { key: text(&a.key), label_key: otext(&a.label), val: val(a.val), text: text(&a.text),
            ids: owned(a.ids.iter().map(|(id, title)| Id { id: text(id), title: otext(title) })), expiry: otext(&a.expiry) }))
    }
    pub fn describe(d: &D, me: &str, skip: &Vec<String>) -> PruvOwned<Line> { sol::describe_args(d, me, skip) }
    pub fn show_lines(lines: &PruvOwned<Line>) -> String {
        if lines.len() == 0 { return "~".to_string(); }
        lines.as_slice().iter().map(|l| {
            let label = if l.label_is_key { format!("k:{}", l.label.as_str()) } else { hex(l.label.as_str()) };
            let parts: Vec<String> = l.parts.as_slice().iter().map(|p| if p.this_chat { "@".to_string() } else { hex(p.text.as_str()) }).collect();
            format!("{}={}", label, parts.join(","))
        }).collect::<Vec<_>>().join(";")
    }
    pub fn lines_len(lines: &PruvOwned<Line>) -> usize {
        lines.as_slice().iter().map(|l| l.label.len() + l.parts.as_slice().iter().map(|p| p.text.len() + 1).sum::<usize>()).sum()
    }
}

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
    fn absent(&mut self) -> bool {
        if self.0.clone().next() == Some("~") { self.token(); true } else { false }
    }
    fn opt(&mut self) -> Option<String> { if self.absent() { None } else { Some(self.text()) } }
    fn opt_num(&mut self) -> Option<usize> { if self.absent() { None } else { Some(self.number()) } }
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

// The host side of the chain step: one call; after an Ask the host waits for the card and, when accepted and still open,
// calls again with the stored count / limit it reads then (`?? limit`) and `after_ask`.
fn chain_run(t: &[Option<usize>; 4], ai: bool, n: usize, auto: bool, target: bool, accepted: bool, closed: bool) -> String {
    let first = ty::step(t[0], ai, n, t[1], auto, target, false);
    match first {
        Chain::Go(c) => format!("go:{c}"),
        Chain::Refuse(l) => format!("refuse:{l}"),
        Chain::Ask(c, l) => {
            if !accepted || closed { return format!("ask:{c}:{l}|refuse:{l}"); }
            let again = ty::step(t[2], ai, n, Some(t[3].unwrap_or(l)), auto, target, true);
            match again {
                Chain::Go(g) => format!("ask:{c}:{l}|go:{g}"),
                Chain::Refuse(r) => format!("ask:{c}:{l}|refuse:{r}"),
                Chain::Ask(..) => panic!("ask after ask"),
            }
        }
    }
}

fn read_p(t: &mut Tokens) -> PIn {
    let ko = t.flag();
    let required = t.strings();
    let nv = t.number();
    let variants = (0..nv).map(|_| HVariant { matches: t.flag(), required: t.strings() }).collect();
    let np = t.number();
    let props = (0..np).map(|_| HProp { field: t.text(), types: t.strings(), declared: t.text(), values: t.text() }).collect();
    let na = t.number();
    let args = (0..na).map(|_| (t.text(), t.number())).collect();
    PIn { required, variants, props, args, skip: t.strings(), ko }
}

fn read_d(t: &mut Tokens) -> (String, Vec<String>, Vec<HArg>) {
    let me = t.text();
    let skip = t.strings();
    let n = t.number();
    let args = (0..n).map(|_| {
        let key = t.text();
        let label = t.opt();
        let val = t.number();
        let text = t.text();
        let ni = t.number();
        let ids = (0..ni).map(|_| (t.text(), t.opt())).collect();
        HArg { key, label, val, text, ids, expiry: t.opt() }
    }).collect();
    (me, skip, args)
}

fn case(line: &str) -> String {
    let mut t_ = Tokens(line.split_whitespace());
    let op = t_.token().to_string();
    let out = match op.as_str() {
        "P" => show_problem(&ty::param(&ty::prep_p(&read_p(&mut t_)))),
        "R" => {
            let act = act_of(t_.number());
            let me = t_.text();
            let given = t_.flag();
            let (parent, session, owner) = (t_.opt(), t_.opt(), t_.opt());
            show_relation(&ty::relation(act, &me, given, &parent, &session, &owner))
        }
        "I" => {
            let name = t_.text();
            let f = [t_.flag(), t_.flag(), t_.flag(), t_.flag(), t_.flag(), t_.flag()];
            show_instruct(sol::instruct_refusal(&name, f[0], f[1], f[2], f[3], f[4], f[5], origin_of(t_.number()))).to_string()
        }
        "C" => {
            let stored = t_.opt_num();
            let ai = t_.flag();
            let n = t_.number();
            let limit = t_.opt_num();
            let (auto, target, accepted, closed) = (t_.flag(), t_.flag(), t_.flag(), t_.flag());
            let (stored2, limit2) = (t_.opt_num(), t_.opt_num());
            chain_run(&[stored, limit, stored2, limit2], ai, n, auto, target, accepted, closed)
        }
        "D" => {
            let (me, skip, args) = read_d(&mut t_);
            ty::show_lines(&ty::describe(&ty::prep_d(&args), &me, &skip))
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
    // param_problem M: a schema of 40 properties, 12 args, 3 variants; 1e6 calls whose first hit is spread over a
    // missing required field, a missing variant field, a wrong type, and no problem.
    let fields: Vec<String> = (0..40).map(|i| format!("field{i}")).collect();
    let types = ["string", "number", "integer", "boolean", "array", "object"];
    let props: Vec<HProp> = (0..40).map(|i| HProp { field: fields[i].clone(), types: vec![types[i % 6].to_string(), if i % 5 == 0 { "null".to_string() } else { types[(i + 1) % 6].to_string() }],
        declared: format!("{}|x", types[i % 6]), values: if i % 7 == 0 { "a·b·c".to_string() } else { String::new() } }).collect();
    let kinds = [4usize, 3, 2, 5, 1, 6];
    let inputs: Vec<ty::P> = (0..4).map(|shape| {
        let required: Vec<String> = (0..4).map(|i| fields[i * 3].clone()).collect();
        let mut args: Vec<(String, usize)> = (0..12).map(|i| (fields[i * 3].clone(), kinds[(i * 3) % 6])).collect();
        if shape == 0 { args[3].1 = 7; }
        if shape == 2 { args[10].1 = 0; }
        let variants = vec![HVariant { matches: false, required: vec![fields[1].clone()] }, HVariant { matches: true, required: vec![fields[3].clone(), if shape == 1 { fields[39].clone() } else { fields[6].clone() }] },
            HVariant { matches: true, required: vec![fields[2].clone()] }];
        ty::prep_p(&PIn { required, variants, props: props.clone(), args, skip: vec!["requestId".to_string()], ko: shape % 2 == 0 })
    }).collect();
    cell("param_problem M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += problem_len(&black_box(ty::param(black_box(&inputs[i % 4])))); }
        sum
    });
    // describe_args M: 16 args (4 of them chat ids, with titles) per call, 2e5 calls.
    let sets: Vec<ty::D> = (0..8).map(|s| {
        let args: Vec<HArg> = (0..16).map(|i| {
            let ids: Vec<(String, Option<String>)> = if i % 4 == 0 {
                (0..3).map(|k| (if k == 1 && s % 2 == 0 { "self".to_string() } else { format!("chat-{s}-{i}-{k}") },
                    if k == 2 { None } else { Some(format!("  Chat title {k} 제목 {}  ", "t".repeat(s * 10))) })).collect()
            } else { Vec::new() };
            let key = match i % 4 { 0 => if i == 0 { "sessionId".to_string() } else { "sessionIds".to_string() }, 1 => format!("apiKey{i}"), 2 => format!("text{i}"), _ => format!("count{i}") };
            HArg { key, label: if i % 3 == 0 { Some(format!("wire.label.{i}")) } else { None }, val: if i % 4 == 0 { 2 } else if i % 4 == 3 { 3 } else { 1 },
                text: format!("value {i} with 한국어 and 😀 {}", "x".repeat((i * 37 + s * 11) % 360)), ids, expiry: None }
        }).collect();
        ty::prep_d(&args)
    }).collect();
    let skip = vec!["requestId".to_string()];
    cell("describe_args M", rounds, || {
        let mut sum = 0usize;
        for i in 0..200_000usize { sum += ty::lines_len(&black_box(ty::describe(black_box(&sets[i % 8]), "self", &skip))); }
        sum
    });
    // chain_step M: a 1e6 grid over stored / from / limit / auto / target / after_ask.
    let opts = [None, Some(0usize), Some(1), Some(99), Some(100), Some(101), Some(250)];
    cell("chain_step M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let c = ty::step(black_box(opts[i % 7]), i % 2 == 0, black_box(i % 203), black_box(opts[(i / 7) % 7]), i % 11 == 0, i % 5 != 0, i % 13 == 0);
            sum += chain_code(&c);
        }
        sum
    });
    // child_relation M: a 1e6 grid over act / parent / session / owner.
    let ids: Vec<Option<String>> = vec![None, Some("self".to_string()), Some("chat-a".to_string()), Some("chat-b".to_string())];
    cell("child_relation M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize {
            let r = ty::relation(act_of(i % 5), "self", i % 3 != 0, black_box(&ids[(i / 5) % 4]), black_box(&ids[(i / 20) % 4]), black_box(&ids[(i / 80) % 4]));
            sum += r.deny.map_or(0, |d| d as usize + 1) + 7 * r.parent_by_ai as usize;
        }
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
