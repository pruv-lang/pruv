#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn allocated(ptr: *mut u8, old: usize, new: usize) {
    if !ptr.is_null() {
        ALLOCS.fetch_add(1, Relaxed);
        LIVE.fetch_sub(old, Relaxed);
        let previous = LIVE.fetch_add(new, Relaxed);
        PEAK.fetch_max(previous + new, Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, 0, layout.size());
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(ptr, layout, size) };
        allocated(ptr, layout.size(), size);
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

// ---------------------------------------------------------------- packet (neutral, lane independent)
fn decode(field: &str) -> String {
    let hex = field.strip_prefix('x').expect("hex text");
    assert_eq!(hex.len() % 2, 0);
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

type It<'a> = std::str::SplitAsciiWhitespace<'a>;
fn take<'a>(f: &mut It<'a>) -> &'a str { f.next().expect("missing packet field") }
fn option(field: &str) -> Option<String> { (field != "-").then(|| decode(field)) }
fn flag(field: &str) -> bool { match field { "1" => true, "0" => false, _ => panic!("bad flag {field}") } }
fn texts(f: &mut It) -> Vec<String> { let n: usize = take(f).parse().unwrap(); (0..n).map(|_| decode(take(f))).collect() }

fn encode(value: &str) -> String {
    let mut out = String::with_capacity(1 + 2 * value.len());
    out.push('x');
    for b in value.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

type Vv = Vec<(String, u64)>;
#[derive(Clone)]
struct PRow { kind: usize, id: String, live: bool, synced: bool, vault_has: bool, present: bool, cur: Option<(String, Vv)>, hash: Option<String> }
struct PushCase { me: String, name: String, excluded: Vec<String>, reconciling: bool, settings: bool, records: bool, attachments: bool, stale: bool,
    mine: Option<(String, Vec<String>)>, rows: Vec<PRow> }
struct Dev { id: String, is_self: bool, excluded: bool, manifest: Option<Vec<(String, bool)>> }
#[derive(Clone)]
struct FolderIn { id: String, name: String, auto: bool }

enum Case {
    Push(PushCase),
    Pull { settings: bool, records: bool, devs: Vec<Dev> },
    Folders(Vec<FolderIn>),
    Acts(Vec<PRow>),
    Bump { vv: Vv, me: String },
    Order { keys: Vec<String>, settings: bool, records: bool },
    Due { bumped: usize, stale: bool, has_mine: bool, name_same: bool, excl_same: bool },
}

fn vv_in(f: &mut It) -> Vv { let n: usize = take(f).parse().unwrap(); (0..n).map(|_| { let d = decode(take(f)); (d, take(f).parse().unwrap()) }).collect() }
fn prow(f: &mut It) -> PRow {
    let kind = take(f).parse().unwrap();
    let id = decode(take(f));
    let live = flag(take(f));
    let synced = flag(take(f));
    let vault_has = flag(take(f));
    let present = flag(take(f));
    let cur = match take(f) { "-" => None, h => { let h = decode(h); Some((h, vv_in(f))) } };
    PRow { kind, id, live, synced, vault_has, present, cur, hash: option(take(f)) }
}

impl Case {
    fn read(line: &str) -> Self {
        let mut fields = line.split_ascii_whitespace();
        let f = &mut fields;
        let kind = take(f);
        let case = match kind {
            "push" => {
                let me = decode(take(f));
                let name = decode(take(f));
                let excluded = texts(f);
                let reconciling = flag(take(f));
                let settings = flag(take(f));
                let records = flag(take(f));
                let attachments = flag(take(f));
                let stale = flag(take(f));
                let mine = match take(f) { "-" => None, n => { let n = decode(n); Some((n, texts(f))) } };
                let count: usize = take(f).parse().unwrap();
                let rows = (0..count).map(|_| prow(f)).collect();
                Self::Push(PushCase { me, name, excluded, reconciling, settings, records, attachments, stale, mine, rows })
            }
            "pull" => {
                let settings = flag(take(f));
                let records = flag(take(f));
                let n: usize = take(f).parse().unwrap();
                let devs = (0..n).map(|_| {
                    let id = decode(take(f));
                    let is_self = flag(take(f));
                    let excluded = flag(take(f));
                    let manifest = match take(f) { "-" => None, c => { let c: usize = c.parse().unwrap(); Some((0..c).map(|_| { let k = decode(take(f)); (k, flag(take(f))) }).collect()) } };
                    Dev { id, is_self, excluded, manifest }
                }).collect();
                Self::Pull { settings, records, devs }
            }
            "folders" => {
                let n: usize = take(f).parse().unwrap();
                Self::Folders((0..n).map(|_| { let id = decode(take(f)); let name = decode(take(f)); FolderIn { id, name, auto: flag(take(f)) } }).collect())
            }
            _ => panic!("unknown case kind {kind}"),
        };
        assert!(fields.next().is_none(), "surplus packet fields");
        case
    }
}

fn done<T>(render: bool, v: T, f: impl FnOnce(&T) -> String) -> String {
    if render { f(&v) } else { black_box(&v); String::new() }
}
fn vv_text(vv: &[(String, u64)]) -> String { vv.iter().map(|(d, n)| format!("{}:{n}", encode(d))).collect::<Vec<_>>().join(",") }
const KIND_NAMES: [&str; 3] = ["setting", "folder", "session"];

// the push loop of Lair (host glue) driven by one entry set; `$m` is the module, `$conv` makes lane values
macro_rules! push_loop {
    ($c:expr, $m:ident, $kind:expr, $row:expr, $vv:expr, $ver_out:expr, $excl:expr) => {{
        let c: &PushCase = $c;
        let mut ev: Vec<String> = Vec::new();
        for r in &c.rows {
            if $m::needs_stamp($kind(r.kind), c.records, r.live, r.synced) { ev.push(format!("st:{}", encode(&r.id))); }
        }
        let mut bumped = 0usize;
        let mut cleared: Vec<String> = Vec::new();
        for r in &c.rows {
            if !$m::wanted($kind(r.kind), c.settings, c.records) { continue; }
            let row = $row(r, c.reconciling);
            let blobs = $m::push_blobs($kind(r.kind), c.attachments, r.live);
            match $m::push_act(&row) {
                $m::Act::Skip => {}
                $m::Act::Done => cleared.push(encode(&r.id)),
                $m::Act::Same => { if blobs { ev.push(format!("b:{}", encode(&r.id))); } cleared.push(encode(&r.id)); }
                $m::Act::Bump => {
                    let next = $ver_out($m::vv_bump(&$vv(r), &c.me));
                    if blobs { ev.push(format!("b:{}", encode(&r.id))); }
                    ev.push(format!("P:{}:{}", encode(&r.id), vv_text(&next)));
                    bumped += 1;
                    cleared.push(encode(&r.id));
                }
            }
        }
        let (has_mine, name_same, excl_ok) = match &c.mine {
            None => (false, true, true),
            Some((n, e)) => (true, *n == c.name, $excl(e, &c.excluded)),
        };
        ev.push(format!("m:{}", $m::manifest_due(bumped, c.stale, has_mine, name_same, excl_ok) as u8));
        ev.push(format!("clear:{}", cleared.join(",")));
        ev.push(format!("L:{}", $m::last_push_due(bumped, cleared.len()) as u8));
        ev.push(format!("n:{bumped}"));
        ev.join(" ")
    }};
}

fn gather(devs: &[Dev]) -> (Vec<String>, HashMap<String, Vec<String>>) {
    let mut keys: Vec<String> = Vec::new();
    let mut cands: HashMap<String, Vec<String>> = HashMap::new();
    for d in devs {
        if d.is_self || d.excluded { continue; }
        let Some(entries) = &d.manifest else { continue };
        for (key, valid) in entries {
            if !*valid { continue; }
            if !cands.contains_key(key) { keys.push(key.clone()); }
            cands.entry(key.clone()).or_default().push(d.id.clone());
        }
    }
    (keys, cands)
}

// ---------------------------------------------------------------- lane adapters (hand Rust and rs/rust share one body)
macro_rules! adapter_rs {
    ($ad:ident, $m:ident) => {
        mod $ad {
            use super::*;
            use super::$m as m;

            thread_local! {
                static ROWS: RefCell<Option<(usize, Vec<m::Row>)>> = RefCell::new(None);
                static FOLDERS: RefCell<Option<(usize, Vec<m::Folder>)>> = RefCell::new(None);
                static BUMP: RefCell<Option<(usize, Vec<m::Ver>)>> = RefCell::new(None);
            }
            fn kind(k: usize) -> m::Kind { [m::Kind::Setting, m::Kind::Folder, m::Kind::Session][k] }
            fn mrow(r: &PRow, reconciling: bool) -> m::Row {
                m::Row { kind: kind(r.kind), reconciling, vault_has: r.vault_has, present: r.present, current: r.cur.as_ref().map(|c| c.0.clone()), hash: r.hash.clone() }
            }
            fn vers(v: &Vv) -> Vec<m::Ver> { v.iter().map(|(d, n)| m::Ver { device: d.clone(), n: *n }).collect() }
            fn vv_of(v: Vec<m::Ver>) -> Vv { v.into_iter().map(|x| (x.device, x.n)).collect() }

            pub fn push(c: &PushCase, render: bool) -> String {
                let s = push_loop!(c, m, kind, mrow, |r: &PRow| vers(&r.cur.as_ref().map(|x| x.1.clone()).unwrap_or_default()), vv_of, |a: &Vec<String>, b: &Vec<String>| m::excluded_same(a, b));
                if render { s } else { black_box(&s); String::new() }
            }
            pub fn acts(rows: &Vec<PRow>, render: bool) -> String {
                ROWS.with(|cell| {
                    let mut cell = cell.borrow_mut();
                    if render || cell.as_ref().map(|c| c.0) != Some(rows.as_ptr() as usize) {
                        *cell = Some((rows.as_ptr() as usize, rows.iter().map(|r| mrow(r, true)).collect()));
                    }
                    let prepared = &cell.as_ref().unwrap().1;
                    let mut count = [0usize; 4];
                    for row in prepared { count[m::push_act(row) as usize] += 1; }
                    done(render, count, |c| format!("{} {} {} {}", c[0], c[1], c[2], c[3]))
                })
            }
            pub fn bump(vv: &Vv, me: &str, render: bool) -> String {
                BUMP.with(|cell| {
                    let mut cell = cell.borrow_mut();
                    if render || cell.as_ref().map(|c| c.0) != Some(vv.as_ptr() as usize) { *cell = Some((vv.as_ptr() as usize, vers(vv))); }
                    let v = m::vv_bump(&cell.as_ref().unwrap().1, me);
                    done(render, v, |v| vv_text(&v.iter().map(|x| (x.device.clone(), x.n)).collect::<Vec<_>>()))
                })
            }
            pub fn pull(settings: bool, records: bool, devs: &Vec<Dev>, render: bool) -> String {
                let (keys, cands) = gather(devs);
                let order = m::pull_order(&keys, settings, records);
                let mut ev: Vec<String> = Vec::new();
                for k in &order {
                    let key = format!("{}:{}", KIND_NAMES[k.kind as usize], k.id);
                    let list: Vec<m::Cand> = cands.get(&key).map(|v| v.as_slice()).unwrap_or(&[]).iter().map(|d| m::Cand { device: d.clone(), name: "n".to_string() }).collect();
                    for cand in m::sort_devices(list) { ev.push(format!("c:{}:{}@{}", KIND_NAMES[k.kind as usize], encode(&k.id), encode(&cand.device))); }
                }
                done(render, ev, |e| e.join(" "))
            }
            pub fn order(keys: &Vec<String>, settings: bool, records: bool, render: bool) -> String {
                let v = m::pull_order(keys, settings, records);
                done(render, v, |v| v.iter().map(|k| format!("{}:{}", KIND_NAMES[k.kind as usize], encode(&k.id))).collect::<Vec<_>>().join(" "))
            }
            pub fn folders(f: &Vec<FolderIn>, render: bool) -> String {
                FOLDERS.with(|cell| {
                    let mut cell = cell.borrow_mut();
                    if render || cell.as_ref().map(|c| c.0) != Some(f.as_ptr() as usize) {
                        *cell = Some((f.as_ptr() as usize, f.iter().map(|x| m::Folder { id: x.id.clone(), name: x.name.clone(), auto: x.auto }).collect()));
                    }
                    let v = m::fix_folder_names(&cell.as_ref().unwrap().1);
                    done(render, v, |v| v.iter().map(|r| format!("{}={}", encode(&r.id), encode(&r.name))).collect::<Vec<_>>().join(" "))
                })
            }
            pub fn due(bumped: usize, stale: bool, has_mine: bool, name_same: bool, excl_same: bool, render: bool) -> String {
                let v = m::manifest_due(bumped, stale, has_mine, name_same, excl_same);
                done(render, v, |v| (*v as u8).to_string())
            }
        }
    };
}

adapter_rs!(ad_hand, hand);
#[cfg(not(llvm))]
adapter_rs!(ad_sol, sol);

#[cfg(llvm)]
mod ad_ll {
    use super::*;
    use super::sol as m;
    use super::sol::pruv_elements as e;
    use super::sol::pruv_elements::PruvOption as O;
    use super::sol::pruv_owned::{PruvOwned, PruvText};

    thread_local! {
        static ROWS: RefCell<Option<(usize, Vec<e::Row>)>> = RefCell::new(None);
        static FOLDERS: RefCell<Option<(usize, PruvOwned<e::Folder>)>> = RefCell::new(None);
        static BUMP: RefCell<Option<(usize, PruvOwned<e::Ver>)>> = RefCell::new(None);
    }
    fn txt(s: &PruvText) -> String { String::from_utf8(s.as_slice().to_vec()).unwrap() }
    fn s(x: &str) -> PruvText { PruvOwned::from_str(x) }
    fn os(x: &Option<String>) -> O<PruvText> { match x { Some(v) => O::Some(s(v)), None => O::None } }
    fn skind(k: usize) -> m::Kind { [m::Kind::Setting, m::Kind::Folder, m::Kind::Session][k] }
    fn kind(k: usize) -> e::Kind { [e::Kind::Setting, e::Kind::Folder, e::Kind::Session].into_iter().nth(k).unwrap() }
    fn mrow(r: &PRow, reconciling: bool) -> e::Row {
        e::Row { kind: kind(r.kind), reconciling, vault_has: r.vault_has, present: r.present, current: os(&r.cur.as_ref().map(|c| c.0.clone())), hash: os(&r.hash) }
    }
    fn vers(v: &Vv) -> PruvOwned<e::Ver> {
        let mut o = PruvOwned::with_capacity(v.len().max(1));
        for (d, n) in v { o.push(e::Ver { device: s(d), n: *n }); }
        o
    }
    fn vv_of(v: PruvOwned<e::Ver>) -> Vv { v.as_slice().iter().map(|x| (txt(&x.device), x.n)).collect() }

    pub fn push(c: &PushCase, render: bool) -> String {
        let out = push_loop!(c, m, skind, mrow, |r: &PRow| vers(&r.cur.as_ref().map(|x| x.1.clone()).unwrap_or_default()), vv_of, |a: &Vec<String>, b: &Vec<String>| m::excluded_same(a, b));
        if render { out } else { black_box(&out); String::new() }
    }
    pub fn acts(rows: &Vec<PRow>, render: bool) -> String {
        ROWS.with(|cell| {
            let mut cell = cell.borrow_mut();
            if render || cell.as_ref().map(|c| c.0) != Some(rows.as_ptr() as usize) {
                *cell = Some((rows.as_ptr() as usize, rows.iter().map(|r| mrow(r, true)).collect()));
            }
            let prepared = &cell.as_ref().unwrap().1;
            let mut count = [0usize; 4];
            for row in prepared { count[m::push_act(row) as usize] += 1; }
            done(render, count, |c| format!("{} {} {} {}", c[0], c[1], c[2], c[3]))
        })
    }
    pub fn bump(vv: &Vv, me: &str, render: bool) -> String {
        BUMP.with(|cell| {
            let mut cell = cell.borrow_mut();
            if render || cell.as_ref().map(|c| c.0) != Some(vv.as_ptr() as usize) { *cell = Some((vv.as_ptr() as usize, vers(vv))); }
            let v = m::vv_bump(&cell.as_ref().unwrap().1, me);
            done(render, v, |v| vv_text(&vv_of_ref(v)))
        })
    }
    fn vv_of_ref(v: &PruvOwned<e::Ver>) -> Vv { v.as_slice().iter().map(|x| (txt(&x.device), x.n)).collect() }
    pub fn pull(settings: bool, records: bool, devs: &Vec<Dev>, render: bool) -> String {
        let (keys, cands) = gather(devs);
        let order = m::pull_order(&keys, settings, records);
        let mut ev: Vec<String> = Vec::new();
        for k in order.as_slice() {
            let id = txt(&k.id);
            let ki = match k.kind { e::Kind::Setting => 0, e::Kind::Folder => 1, e::Kind::Session => 2 };
            let key = format!("{}:{}", KIND_NAMES[ki], id);
            let mut list = PruvOwned::with_capacity(cands.get(&key).map_or(0, |v| v.len()).max(1));
            for d in cands.get(&key).map(|v| v.as_slice()).unwrap_or(&[]) { list.push(e::Cand { device: s(d), name: s("n") }); }
            let sorted = m::sort_devices(list);
            for cand in sorted.as_slice() { ev.push(format!("c:{}:{}@{}", KIND_NAMES[ki], encode(&id), encode(&txt(&cand.device)))); }
        }
        done(render, ev, |e| e.join(" "))
    }
    pub fn order(keys: &Vec<String>, settings: bool, records: bool, render: bool) -> String {
        let v = m::pull_order(keys, settings, records);
        done(render, v, |v| v.as_slice().iter().map(|k| format!("{}:{}", KIND_NAMES[match k.kind { e::Kind::Setting => 0, e::Kind::Folder => 1, e::Kind::Session => 2 }], encode(&txt(&k.id)))).collect::<Vec<_>>().join(" "))
    }
    pub fn folders(f: &Vec<FolderIn>, render: bool) -> String {
        FOLDERS.with(|cell| {
            let mut cell = cell.borrow_mut();
            if render || cell.as_ref().map(|c| c.0) != Some(f.as_ptr() as usize) {
                let mut o = PruvOwned::with_capacity(f.len().max(1));
                for x in f { o.push(e::Folder { id: s(&x.id), name: s(&x.name), auto: x.auto }); }
                *cell = Some((f.as_ptr() as usize, o));
            }
            let v = m::fix_folder_names(&cell.as_ref().unwrap().1);
            done(render, v, |v| v.as_slice().iter().map(|r| format!("{}={}", encode(&txt(&r.id)), encode(&txt(&r.name)))).collect::<Vec<_>>().join(" "))
        })
    }
    pub fn due(bumped: usize, stale: bool, has_mine: bool, name_same: bool, excl_same: bool, render: bool) -> String {
        let v = m::manifest_due(bumped, stale, has_mine, name_same, excl_same);
        done(render, v, |v| (*v as u8).to_string())
    }
}

// ---------------------------------------------------------------- glue, one copy per lane
macro_rules! lane {
    ($lane:ident, $ad:ident) => {
        mod $lane {
            use super::*;
            use super::$ad as ad;

            pub fn exec(case: &Case, render: bool) -> String {
                match case {
                    Case::Push(c) => ad::push(c, render),
                    Case::Pull { settings, records, devs } => ad::pull(*settings, *records, devs, render),
                    Case::Folders(f) => ad::folders(f, render),
                    Case::Acts(rows) => ad::acts(rows, render),
                    Case::Bump { vv, me } => ad::bump(vv, me, render),
                    Case::Order { keys, settings, records } => ad::order(keys, *settings, *records, render),
                    Case::Due { bumped, stale, has_mine, name_same, excl_same } => ad::due(*bumped, *stale, *has_mine, *name_same, *excl_same, render),
                }
            }
        }
    };
}

lane!(hand_lane, ad_hand);
#[cfg(not(llvm))]
lane!(sol_lane, ad_sol);
#[cfg(llvm)]
lane!(sol_lane, ad_ll);

// ---------------------------------------------------------------- perf cells (smoke)
fn hash(i: usize) -> String { let a = (i as u64).wrapping_mul(0x9e3779b97f4a7c15); format!("{a:016x}{:016x}{:08x}", a.rotate_left(17), (a >> 7) as u32) }
fn uuid(i: usize) -> String { let h = hash(i); format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]) }

fn act_row(i: usize) -> PRow {
    PRow { kind: i % 3, id: uuid(i), live: i % 5 != 0, synced: i % 2 == 0, vault_has: i % 4 == 0, present: i % 11 != 0,
        cur: if i % 3 == 0 { None } else { Some((hash(i), vec![("dev-a".to_string(), i as u64)])) },
        hash: if i % 7 == 0 { Some(hash(i + 1)) } else { Some(hash(i)) } }
}

fn pull_keys(n: usize) -> Vec<String> {
    (0..n).map(|i| {
        let kind = KIND_NAMES[(i * 7 + i / 3) % 3];
        format!("{kind}:{}", if i % 13 == 0 { format!("bad id {i}") } else { uuid(i * 31 % 1000003) })
    }).collect()
}

fn folder_pool(n: usize, len: usize) -> Vec<FolderIn> {
    (0..n).map(|i| {
        let base = if i % 10 == 9 { i - 1 } else { i };
        let mut name = format!("Project {base} ");
        while name.len() < len { name.push_str(&hash(base)); }
        name.truncate(len);
        FolderIn { id: uuid(i), name: if i % 20 == 9 { name.to_uppercase() } else { name }, auto: i % 17 == 0 }
    }).collect()
}

fn cell(name: &str) -> Case {
    match name {
        "push_act_M" => Case::Acts((0..10000).map(act_row).collect()),
        "bump_M" => Case::Bump { vv: (0..8).map(|i| (format!("device-{i}"), 1000 + i as u64)).collect(), me: "device-5".into() },
        "order_M" => Case::Order { keys: pull_keys(20000), settings: true, records: true },
        "order_L" => Case::Order { keys: pull_keys(200000), settings: true, records: true },
        "folders_M" => Case::Folders(folder_pool(2000, 200)),
        "due_tiny" => Case::Due { bumped: 0, stale: false, has_mine: true, name_same: true, excl_same: true },
        other => panic!("unknown cell {other}"),
    }
}

fn bench(lane: &str, cell_name: &str, rounds: usize, calls: usize, mut run: impl FnMut(&Case)) {
    let pool = cell(cell_name);
    run(black_box(&pool));
    let mut times = Vec::with_capacity(rounds);
    let baseline = LIVE.load(Relaxed);
    PEAK.store(baseline, Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    for _ in 0..rounds {
        let start = Instant::now();
        for _ in 0..calls { run(black_box(&pool)); }
        times.push(start.elapsed().as_nanos());
    }
    let allocs = ALLOCS.load(Relaxed) - allocs;
    let peak = PEAK.load(Relaxed).saturating_sub(baseline);
    times.sort_unstable();
    println!(r#"{{"lane":"{lane}","cell":"{cell_name}","median_ns":{},"allocs_per_round":{},"peak_heap_bytes":{peak}}}"#,
             times[rounds / 2], allocs as f64 / rounds as f64);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("cases") => {
            let packet = std::fs::read_to_string(&args[2]).unwrap();
            for line in packet.lines() {
                let case = Case::read(line);
                println!("{}|{}", encode(&hand_lane::exec(&case, true)), encode(&sol_lane::exec(&case, true)));
            }
        }
        Some("perf") => {
            let cell = args[2].as_str();
            let rounds: usize = args[3].parse().unwrap();
            let calls: usize = args[4].parse().unwrap();
            assert!(rounds > 0 && calls > 0);
            let selected = args.get(5).map(String::as_str);
            if selected.is_none() || selected == Some("hand") {
                bench("hand", cell, rounds, calls, |case| { black_box(hand_lane::exec(case, false)); });
            }
            if selected.is_none() || selected == Some("pruv") {
                bench("pruv", cell, rounds, calls, |case| { black_box(sol_lane::exec(case, false)); });
            }
        }
        _ => panic!("usage: runner cases <file> | perf <cell> <rounds> <calls> [hand|pruv]"),
    }
}
