#![allow(dead_code, unused_imports)]
// LMAP-EK harness: `cases <file>` prints `<hand>\t<pruv>` per case line; `perf <rounds>` times both lanes on the smoke
// cells (provider_entries_code L 100,000 calls over lists of 8, base_url_ok L 100,000 raw URLs up to 200 bytes,
// model_info_index M 1,000 / L 10,000 calls over 8 views x 32 models). The compiled Pruv module and the hand Rust are
// the two `#[path]` mods. `norm!` / `check!` are the host of README "Entries": they read the case line (the JSON reads
// and URL parse run.py / judge.mjs did as the TS host does), walk the requests in the TS order and call the module's
// fns for every decision; building the result objects and the output text is the host's.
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
}
#[global_allocator]
static A: Counting = Counting;

fn unhex(t: &str) -> String {
    if t == "-" { return String::new(); }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(b).unwrap()
}
fn hex(s: &str) -> String { if s.is_empty() { "-".into() } else { s.bytes().map(|b| format!("{b:02x}")).collect() } }
/// A text or list result: `String` / `Vec<i64>` (hand, rs/rust) or `PruvOwned<..>` (rs/llvm, run.py fills OUTIMPL).
trait Text { fn s(self) -> String; }
impl Text for String { fn s(self) -> String { self } }
trait Ints { fn v(self) -> Vec<i64>; }
impl Ints for Vec<i64> { fn v(self) -> Vec<i64> { self } }
@OUTIMPL@
fn num(v: i64) -> String { if v > 0 { v.to_string() } else { "-".into() } }

struct Toks<'a> { t: Vec<&'a str>, k: usize }
impl<'a> Toks<'a> {
    fn next(&mut self) -> &'a str { self.k += 1; self.t[self.k - 1] }
    fn int(&mut self) -> i64 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool { self.int() != 0 }
    fn text(&mut self) -> String { unhex(self.next()) }
    fn texts(&mut self) -> Vec<String> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(unhex).collect() } }
    fn ints(&mut self) -> Vec<i64> { let t = self.next(); if t == "_" { vec![] } else { t.split(',').map(|x| x.parse().unwrap()).collect() } }
}

// ---------------------------------------------------------------- norm cases
struct Entry { id: String, kind_is_str: bool, kind: String, enabled_is_bool: bool, enabled: bool, has_url: bool,
               protocol: String, parts_empty: bool, pathname: String, origin: String, raw: String }
struct Norm { is_null: bool, is_array: bool, n: i64, entries: Vec<Entry> }
fn parse_norm(t: &mut Toks) -> Norm {
    let is_null = t.flag();
    let is_array = t.flag();
    let n = t.int();
    let mut entries = Vec::new();
    if is_array {
        for _ in 0..n {
            entries.push(Entry { id: t.text(), kind_is_str: t.flag(), kind: t.text(), enabled_is_bool: t.flag(),
                enabled: t.flag(), has_url: t.flag(), protocol: t.text(), parts_empty: t.flag(), pathname: t.text(),
                origin: t.text(), raw: t.text() });
        }
    }
    Norm { is_null, is_array, n, entries }
}

const KINDS: [&str; 3] = ["ollama", "lmstudio", "llamacpp"];
const ENTRY_KEYS: [&str; 5] = ["", "idRule", "kindEnabled", "addressHttp", "addressParts"];

macro_rules! norm {
    ($m:ident, $c:expr) => {{
        let c: &Norm = $c;
        match $m::provider_list_code(c.is_null, c.is_array, c.n) {
            1 => "NULL".to_string(),
            2 => "E:wireEngine.local.settingsList".to_string(),
            3 => "E:wireEngine.local.max8".to_string(),
            _ => {
                let ids: Vec<String> = c.entries.iter().map(|e| e.id.clone()).collect();
                let kinds: Vec<i64> = c.entries.iter().map(|e| if e.kind_is_str { $m::kind_code(&e.kind) } else { -1 }).collect();
                let enabled: Vec<i64> = c.entries.iter().map(|e| e.enabled_is_bool as i64).collect();
                let has_url: Vec<i64> = c.entries.iter().map(|e| e.has_url as i64).collect();
                let mut parts: Vec<i64> = Vec::new();
                for e in &c.entries {
                    parts.push($m::protocol_code(&e.protocol));
                    parts.push(e.parts_empty as i64);
                    parts.push($m::path_ok(&e.pathname) as i64);
                }
                let raws: Vec<String> = c.entries.iter().map(|e| e.raw.clone()).collect();
                let code = $m::provider_entries_code(&ids, &kinds, &enabled, &has_url, &parts, &raws);
                if code != 0 {
                    format!("E:wireEngine.local.{}", ENTRY_KEYS[(code % 8) as usize])
                } else {
                    let v: Vec<String> = c.entries.iter().zip(&kinds).map(|(e, k)|
                        format!("{}:{}:{}:{}", hex(&e.id), KINDS[*k as usize], hex(&e.origin), e.enabled as i64)).collect();
                    format!("L:{}", v.join(","))
                }
            }
        }
    }};
}

// ---------------------------------------------------------------- check cases
// a request outcome: 0 ok, -1 unreachable, -2 other error, N > 0 HTTP status
struct Show { o: i64, caps_is_array: bool, caps: Vec<String>, max: i64, set: i64 }
struct Tag { name_is_str: bool, name: String, model_is_str: bool, model: String, show_name: Show, show_model: Show }
struct LmItem { item_type: String, key_present: bool, key_is_str: bool, key: String, id_is_str: bool, id: String,
                max_safe: bool, max: i64, ctx_safe: Vec<i64>, ctx: Vec<i64> }
struct LmBody { is_array: bool, items: Vec<LmItem> }
struct LcItem { id_is_str: bool, id: String, meta_safe: bool, meta: i64 }
struct View {
    id: String, kind: i64, enabled: bool, base: String,
    // ollama
    o_version: i64, o_tags: i64, tags_is_array: bool, tags: Vec<Tag>, o_ps: i64, ps_names: Vec<String>,
    ps_models: Vec<String>, ps_safe: Vec<i64>, ps_ctx: Vec<i64>,
    // lmstudio
    o_v1: i64, v1: LmBody, o_v0: i64, v0: LmBody,
    // llamacpp
    o_models: i64, data_is_array: bool, lc: Vec<LcItem>, o_props: i64, props_safe: bool, props: i64,
}
struct Check { views: Vec<View>, asked: Vec<String> }

fn parse_show(t: &mut Toks) -> Show {
    Show { o: t.int(), caps_is_array: t.flag(), caps: t.texts(), max: t.int(), set: t.int() }
}
fn parse_lm(t: &mut Toks) -> LmBody {
    let is_array = t.flag();
    let n = t.int();
    let items = (0..n).map(|_| LmItem { item_type: t.text(), key_present: t.flag(), key_is_str: t.flag(), key: t.text(),
        id_is_str: t.flag(), id: t.text(), max_safe: t.flag(), max: t.int(), ctx_safe: t.ints(), ctx: t.ints() }).collect();
    LmBody { is_array, items }
}
fn empty_lm() -> LmBody { LmBody { is_array: false, items: vec![] } }
fn parse_check(t: &mut Toks) -> Check {
    let n = t.int();
    let mut views = Vec::new();
    for _ in 0..n {
        let mut v = View { id: t.text(), kind: t.int(), enabled: t.flag(), base: t.text(), o_version: 0, o_tags: 0,
            tags_is_array: false, tags: vec![], o_ps: 0, ps_names: vec![], ps_models: vec![], ps_safe: vec![], ps_ctx: vec![],
            o_v1: 0, v1: empty_lm(), o_v0: 0, v0: empty_lm(), o_models: 0, data_is_array: false, lc: vec![], o_props: 0,
            props_safe: false, props: 0 };
        if v.kind == 0 {
            v.o_version = t.int();
            v.o_tags = t.int();
            v.tags_is_array = t.flag();
            let nt = t.int();
            for _ in 0..nt {
                v.tags.push(Tag { name_is_str: t.flag(), name: t.text(), model_is_str: t.flag(), model: t.text(),
                    show_name: parse_show(t), show_model: parse_show(t) });
            }
            v.o_ps = t.int();
            v.ps_names = t.texts();
            v.ps_models = t.texts();
            v.ps_safe = t.ints();
            v.ps_ctx = t.ints();
        } else if v.kind == 1 {
            v.o_v1 = t.int();
            v.v1 = parse_lm(t);
            v.o_v0 = t.int();
            v.v0 = parse_lm(t);
        } else {
            v.o_models = t.int();
            v.data_is_array = t.flag();
            let nl = t.int();
            v.lc = (0..nl).map(|_| LcItem { id_is_str: t.flag(), id: t.text(), meta_safe: t.flag(), meta: t.int() }).collect();
            v.o_props = t.int();
            v.props_safe = t.flag();
            v.props = t.int();
        }
        views.push(v);
    }
    let na = t.int();
    let asked = (0..na).map(|_| t.text()).collect();
    Check { views, asked }
}

struct Model { name: String, engine_model: String, source: i64, context: i64, max: i64, observed: i64, tools: i64 }
const SOURCES: [&str; 4] = ["unknown", "model", "loaded", "server"];
const STATES: [&str; 3] = ["ok", "unreachable", "error"];

// the object building of `opencodeProviderConfig` (`Object.fromEntries`: a repeated key keeps its first position and
// takes the last value)
fn put(v: &mut Vec<(String, String)>, k: String, x: String) {
    if let Some(p) = v.iter_mut().find(|p| p.0 == k) { p.1 = x; } else { v.push((k, x)); }
}

macro_rules! check {
    ($m:ident, $c:expr) => {{
        let c: &Check = $c;
        let mut states: Vec<i64> = Vec::new();
        let mut all: Vec<Vec<Model>> = Vec::new();
        for v in &c.views {
            let mut models: Vec<Model> = Vec::new();
            let mut fail: Option<i64> = None;
            if v.enabled {
                if v.kind == 0 {
                    if v.o_version != 0 { fail = Some(v.o_version); }
                    else if v.o_tags != 0 { fail = Some(v.o_tags); }
                    else if !v.tags_is_array { fail = Some(-2); }
                    else if v.o_ps != 0 { fail = Some(v.o_ps); }
                    else {
                        for tag in &v.tags {
                            let pick = $m::model_name_pick(0, true, tag.name_is_str, &tag.name, tag.model_is_str, &tag.model);
                            if pick < 0 { continue; }
                            let (name, show) = if pick == 0 { (&tag.name, &tag.show_name) } else { (&tag.model, &tag.show_model) };
                            if show.o != 0 { fail = Some(show.o); break; }
                            let r = $m::running_index(&v.ps_names, &v.ps_models, name);
                            let observed = if r >= 0 { $m::positive(v.ps_safe[r as usize] != 0, v.ps_ctx[r as usize]) } else { $m::positive(false, 0) };
                            models.push(Model { name: name.clone(), engine_model: $m::engine_model(&v.id, name).s(),
                                source: $m::context_source(0, show.set), context: show.set, max: show.max, observed,
                                tools: $m::tools_code(show.caps_is_array, &show.caps) });
                        }
                    }
                } else if v.kind == 1 {
                    let mut v1 = true;
                    let mut body = &v.v1;
                    if v.o_v1 != 0 {
                        if $m::lmstudio_fallback(v.o_v1) {
                            v1 = false;
                            if v.o_v0 != 0 { fail = Some(v.o_v0); } else { body = &v.v0; }
                        } else { fail = Some(v.o_v1); }
                    }
                    if fail.is_none() {
                        if !body.is_array { fail = Some(-2); }
                        else {
                            for item in &body.items {
                                if $m::lmstudio_skip(&item.item_type) { continue; }
                                let pick = $m::model_name_pick(1, item.key_present, item.key_is_str, &item.key, item.id_is_str, &item.id);
                                if pick < 0 { continue; }
                                let name = if pick == 0 { &item.key } else { &item.id };
                                let contexts: Vec<i64> = item.ctx_safe.iter().zip(&item.ctx).map(|(s, x)| $m::positive(*s != 0, *x)).collect();
                                let context = $m::lmstudio_context(v1, &contexts);
                                models.push(Model { name: name.clone(), engine_model: $m::engine_model(&v.id, name).s(),
                                    source: $m::context_source(1, context), context, max: $m::positive(item.max_safe, item.max),
                                    observed: 0, tools: -1 });
                            }
                        }
                    }
                } else {
                    if v.o_models != 0 { fail = Some(v.o_models); }
                    else if !v.data_is_array { fail = Some(-2); }
                    else if v.o_props != 0 { fail = Some(v.o_props); }
                    else {
                        let context = $m::positive(v.props_safe, v.props);
                        for item in &v.lc {
                            if $m::model_name_pick(2, true, item.id_is_str, &item.id, false, "") < 0 { continue; }
                            models.push(Model { name: item.id.clone(), engine_model: $m::engine_model(&v.id, &item.id).s(),
                                source: $m::context_source(2, context), context, max: $m::positive(item.meta_safe, item.meta),
                                observed: 0, tools: -1 });
                        }
                    }
                }
            }
            let state = $m::view_state(v.enabled, fail.is_some(), fail == Some(-1));
            if state != 0 { models.clear(); }
            states.push(state);
            all.push(models);
        }
        let vs: Vec<String> = all.iter().zip(&states).map(|(ms, s)| format!("{}:{}", STATES[*s as usize], ms.iter().map(|x|
            format!("{}/{}/{}/{}/{}/{}/{}", hex(&x.name), hex(&x.engine_model), SOURCES[x.source as usize], num(x.context),
                num(x.max), num(x.observed), match x.tools { -1 => "-", 0 => "f", _ => "t" })).collect::<Vec<_>>().join(","))).collect();
        let enabled: Vec<i64> = c.views.iter().map(|v| v.enabled as i64).collect();
        let kept = $m::opencode_views(&enabled, &states).v();
        let mut providers: Vec<(String, String)> = Vec::new();
        for i in kept.iter() {
            let v = &c.views[*i as usize];
            let mut ms: Vec<(String, String)> = Vec::new();
            for x in &all[*i as usize] {
                let val = if x.context > 0 { format!("{}/{}", x.context, $m::opencode_output(x.context)) } else { "-".into() };
                put(&mut ms, x.name.clone(), val);
            }
            let models = ms.iter().map(|(n, val)| format!("{}={}", hex(n), val)).collect::<Vec<_>>().join(",");
            put(&mut providers, $m::provider_key(&v.id).s(), format!("{}:{}:{}", hex(&$m::provider_name(v.kind).s()),
                hex(&$m::opencode_base_url(&v.base).s()), models));
        }
        let oc: Vec<String> = providers.iter().map(|(k, x)| format!("{}:{}", hex(k), x)).collect();
        let mut flat: Vec<String> = Vec::new();
        let mut owner: Vec<(usize, usize)> = Vec::new();
        for (vi, ms) in all.iter().enumerate() {
            for (mi, x) in ms.iter().enumerate() { flat.push(x.engine_model.clone()); owner.push((vi, mi)); }
        }
        let info: Vec<String> = c.asked.iter().map(|a| {
            let k = $m::model_info_index(&flat, a);
            if k < 0 { "-".to_string() } else {
                let (vi, mi) = owner[k as usize];
                format!("{}:{}:{}", hex(&c.views[vi].id), KINDS[c.views[vi].kind as usize], num(all[vi][mi].context))
            }
        }).collect();
        format!("{}|{}|{}", vs.join(";"), if oc.is_empty() { "_".to_string() } else { oc.join(";") }, info.join(","))
    }};
}

// ---------------------------------------------------------------- perf (smoke)
fn median(mut v: Vec<u128>) -> u128 { v.sort(); v[v.len() / 2] }

// 16 lists of 8 kept entries (the walk reaches the end: every id rule, dedup compare and address check runs)
fn perf_entries() -> Vec<(Vec<String>, Vec<i64>, Vec<i64>, Vec<i64>, Vec<i64>, Vec<String>)> {
    (0..16).map(|k| {
        let ids: Vec<String> = (0..8).map(|i| format!("prov-{k}-{i}-{}", "x".repeat((i + k) % 9))).collect();
        let raws: Vec<String> = (0..8).map(|i| format!("http{}://host-{k}-{i}.example.test:{}", if i % 2 == 1 { "s" } else { "" }, 11000 + i)).collect();
        let parts: Vec<i64> = (0..8).flat_map(|i| [1 + (i % 2) as i64, 1, 1]).collect();
        (ids, vec![(k % 3) as i64; 8], vec![1; 8], vec![1; 8], parts, raws)
    }).collect()
}
// 64 raw URLs from 10 to 200 bytes: kept ones, query / fragment refusals and userinfo `@` ones
fn perf_urls() -> Vec<String> {
    (0..64).map(|i| {
        let host = format!("h{}.{}", i, "sub-domain.".repeat(i % 17));
        let mut s = format!("{}://{}", if i % 3 == 0 { "HTTPS" } else { "http" }, host);
        match i % 4 { 1 => s.push_str(":8080"), 2 => s.insert_str(s.find("//").unwrap() + 2, "user@"), 3 => s.push('/'), _ => {} }
        s.truncate(200);
        s
    }).collect()
}
fn perf_models() -> (Vec<String>, Vec<String>) {
    let flat: Vec<String> = (0..8).flat_map(|v| (0..32).map(move |m| format!("lair-prov-{v}/model-{m}:{}b", m * 3 + 1))).collect();
    let asked: Vec<String> = (0..16).map(|i| if i % 4 == 3 { format!("lair-prov-9/model-{i}") } else { flat[(i * 37) % flat.len()].clone() }).collect();
    (flat, asked)
}

macro_rules! lanes {
    ($m:ident, $tag:literal) => {{
        let entries: &'static Vec<_> = Box::leak(Box::new(perf_entries()));
        let urls: &'static Vec<String> = Box::leak(Box::new(perf_urls()));
        let (flat, asked) = perf_models();
        let flat: &'static Vec<String> = Box::leak(Box::new(flat));
        let asked: &'static Vec<String> = Box::leak(Box::new(asked));
        let v: Vec<(String, &'static str, Box<dyn Fn(usize) -> u64>)> = vec![
            (format!("provider_entries_code_{}", $tag), "L", Box::new(move |calls: usize| {
                let mut sum = 0u64;
                for k in 0..calls {
                    let (ids, kinds, en, hu, parts, raws) = &entries[k % entries.len()];
                    sum += 1 + $m::provider_entries_code(black_box(ids), black_box(kinds), en, hu, parts, black_box(raws)) as u64;
                }
                sum
            })),
            (format!("base_url_ok_{}", $tag), "L", Box::new(move |calls: usize| {
                let mut sum = 0u64;
                for k in 0..calls {
                    let raw = &urls[k % urls.len()];
                    sum += $m::base_url_ok(black_box(raw), 1 + (k % 2) as i64, true, true) as u64;
                }
                sum
            })),
            (format!("model_info_index_{}", $tag), "M,L", Box::new(move |calls: usize| {
                let mut sum = 0u64;
                for k in 0..calls { sum += (2 + $m::model_info_index(black_box(flat), black_box(&asked[k % asked.len()]))) as u64; }
                sum
            })),
        ];
        v
    }};
}

fn perf(rounds: usize) {
    // hand and Pruv alternate per lane
    let all: Vec<_> = lanes!(hand, "hand").into_iter().zip(lanes!(sol, "pruv")).flat_map(|(h, p)| [h, p]).collect();
    for (name, cells, f) in all.iter() {
        for cell in cells.split(',') {
            let calls = match (name.starts_with("model_info"), cell) { (true, "M") => 1_000, (true, _) => 10_000, _ => 100_000 };
            black_box(f(calls));
            let mut times = Vec::new();
            let a0 = ALLOCS.load(Ordering::Relaxed);
            let mut sum = 0;
            for _ in 0..rounds {
                let t = Instant::now();
                sum = black_box(f(calls));
                times.push(t.elapsed().as_nanos());
            }
            let allocs = (ALLOCS.load(Ordering::Relaxed) - a0) / rounds as u64;
            let m = median(times);
            println!("{{\"lane\":\"{name}\",\"n\":\"{cell}\",\"median_ns\":{m},\"per_call_ns\":{:.1},\"calls\":{calls},\"allocs_per_round\":{allocs},\"check\":{sum}}}",
                m as f64 / calls as f64);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            for line in text.lines() {
                let mut t = Toks { t: line.split(' ').collect(), k: 0 };
                if t.next() == "N" {
                    let c = parse_norm(&mut t);
                    println!("{}\t{}", norm!(hand, &c), norm!(sol, &c));
                } else {
                    let c = parse_check(&mut t);
                    println!("{}\t{}", check!(hand, &c), check!(sol, &c));
                }
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds>"),
    }
}
