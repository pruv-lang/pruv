#![allow(dead_code)]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

// Host records (what the Lair caller has after webKey / webHost of each url). Each lane turns them into its own records
// once, outside the timed runs: hand Rust and rs/rust take the same Vec / Option<String> records (hand as slices),
// rs/llvm takes owned ABI records (pruv_elements).
#[derive(Clone)]
pub struct HRes { url: String, key: Option<String>, host: Option<String>, title: Option<String>, snippet: Option<String> }
#[derive(Clone)]
pub struct HEv {
    item_id: String, act: usize, query: Option<String>, url: Option<String>, url_key: Option<String>, url_host: Option<String>,
    final_url: Option<String>, final_key: Option<String>, results: Vec<HRes>, status: usize, code: Option<i64>, error: Option<String>,
}
#[derive(Clone)]
pub struct HSrc { key: Option<String>, alias: Vec<String> }

const STATUS: [&str; 4] = ["ok", "empty", "failed", "unknown"];

#[cfg(not(lane_llvm))]
mod ty {
    use super::*;
    use super::sol::{Act, Ev, Open, Res, Src, St, Web};
    pub type E = Vec<Ev>;
    pub type S = Vec<Src>;
    pub type W = Web;
    fn st(n: usize) -> St { [St::Done, St::Empty, St::Failed, St::Unknown][n] }
    fn st_name(s: St) -> &'static str { STATUS[s as usize] }
    pub fn prep_e(events: &[HEv]) -> E {
        events.iter().map(|e| Ev {
            item_id: e.item_id.clone(), act: [Act::Search, Act::Open, Act::Find][e.act], query: e.query.clone(), url: e.url.clone(),
            url_key: e.url_key.clone(), url_host: e.url_host.clone(), final_url: e.final_url.clone(), final_key: e.final_key.clone(),
            results: e.results.iter().map(|r| Res { url: r.url.clone(), key: r.key.clone(), host: r.host.clone(), title: r.title.clone(), snippet: r.snippet.clone() }).collect(),
            status: st(e.status), code: e.code, error: e.error.clone(),
        }).collect()
    }
    pub fn prep_s(sources: &[HSrc]) -> S { sources.iter().map(|s| Src { key: s.key.clone(), alias: s.alias.clone() }).collect() }
    pub fn collect(e: &E, sites: &Vec<String>) -> W { sol::collect_web_records(e, sites) }
    pub fn find(s: &S, key: &str) -> Option<usize> { sol::find_source_by_key(s, key) }
    fn opt(o: &Option<String>) -> String { o.as_deref().map_or("~".to_string(), hex) }
    pub fn show(w: &W) -> String {
        let searches: Vec<String> = w.searches.iter().map(|s| format!("{}:{}:{}:{}", s.i, hex(&s.q), st_name(s.status), opt(&s.error))).collect();
        let sources: Vec<String> = w.sources.iter().map(|s| {
            let from: Vec<String> = s.from.iter().map(|f| f.to_string()).collect();
            let open = match s.open { Some(Open::Done) => "ok", Some(Open::Failed) => "failed", Some(Open::Unknown) => "unknown", None => "~" };
            let code = s.code.map_or("~".to_string(), |c| c.to_string());
            let alias: Vec<String> = s.alias.iter().map(|a| hex(&a.url)).collect();
            format!("{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}", s.n, hex(&s.url), hex(&s.host), opt(&s.title), opt(&s.snippet),
                if from.is_empty() { "-".to_string() } else { from.join(".") }, open, code, opt(&s.error),
                if alias.is_empty() { "-".to_string() } else { alias.join(".") }, s.out_of_scope as u8)
        }).collect();
        format!("S={};R={};T={}", if searches.is_empty() { "-".to_string() } else { searches.join(",") },
            if sources.is_empty() { "-".to_string() } else { sources.join(",") }, w.trimmed as u8)
    }
    pub fn size(w: &W) -> usize {
        w.searches.len() * 7 + w.sources.iter().map(|s| s.n + s.from.len() + s.alias.len() * 3 + s.title.as_ref().map_or(0, |t| t.len()) + s.out_of_scope as usize).sum::<usize>() + w.trimmed as usize
    }
}

#[cfg(lane_llvm)]
mod ty {
    use super::*;
    use super::sol::pruv_elements::{Act, Ev, Open, PruvOption, Res, Src, St, Web};
    use super::sol::pruv_owned::{PruvElement, PruvOwned, PruvText};
    pub type E = PruvOwned<Ev>;
    pub type S = PruvOwned<Src>;
    pub type W = Web;
    fn owned<T: PruvElement>(xs: impl ExactSizeIterator<Item = T>) -> PruvOwned<T> {
        let mut out = PruvOwned::with_capacity(xs.len());
        for x in xs { out.push(x); }
        out
    }
    fn text(s: &str) -> PruvText { PruvText::from(s) }
    fn otext(o: &Option<String>) -> PruvOption<PruvText> { match o { Some(s) => PruvOption::Some(text(s)), None => PruvOption::None } }
    fn st(n: usize) -> St { [St::Done, St::Empty, St::Failed, St::Unknown][n] }
    fn st_name(s: St) -> &'static str { STATUS[s as usize] }
    pub fn prep_e(events: &[HEv]) -> E {
        owned(events.iter().map(|e| Ev {
            item_id: text(&e.item_id), act: [Act::Search, Act::Open, Act::Find][e.act], query: otext(&e.query), url: otext(&e.url),
            url_key: otext(&e.url_key), url_host: otext(&e.url_host), final_url: otext(&e.final_url), final_key: otext(&e.final_key),
            results: owned(e.results.iter().map(|r| Res { url: text(&r.url), key: otext(&r.key), host: otext(&r.host), title: otext(&r.title), snippet: otext(&r.snippet) })),
            status: st(e.status), code: match e.code { Some(c) => PruvOption::Some(c), None => PruvOption::None }, error: otext(&e.error),
        }))
    }
    pub fn prep_s(sources: &[HSrc]) -> S { owned(sources.iter().map(|s| Src { key: otext(&s.key), alias: owned(s.alias.iter().map(|a| text(a))) })) }
    pub fn collect(e: &E, sites: &Vec<String>) -> W { sol::collect_web_records(e, sites) }
    pub fn find(s: &S, key: &str) -> Option<usize> { match sol::find_source_by_key(s, key) { PruvOption::Some(i) => Some(i), PruvOption::None => None } }
    fn opt(o: &PruvOption<PruvText>) -> String { match o { PruvOption::Some(t) => hex(t.as_str()), PruvOption::None => "~".to_string() } }
    fn has(o: &PruvOption<PruvText>) -> usize { match o { PruvOption::Some(t) => t.len(), PruvOption::None => 0 } }
    pub fn show(w: &W) -> String {
        let searches: Vec<String> = w.searches.as_slice().iter().map(|s| format!("{}:{}:{}:{}", s.i, hex(s.q.as_str()), st_name(s.status), opt(&s.error))).collect();
        let sources: Vec<String> = w.sources.as_slice().iter().map(|s| {
            let from: Vec<String> = s.from.as_slice().iter().map(|f| f.to_string()).collect();
            let open = match s.open { PruvOption::Some(Open::Done) => "ok", PruvOption::Some(Open::Failed) => "failed", PruvOption::Some(Open::Unknown) => "unknown", PruvOption::None => "~" };
            let code = match s.code { PruvOption::Some(c) => c.to_string(), PruvOption::None => "~".to_string() };
            let alias: Vec<String> = s.alias.as_slice().iter().map(|a| hex(a.url.as_str())).collect();
            format!("{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}", s.n, hex(s.url.as_str()), hex(s.host.as_str()), opt(&s.title), opt(&s.snippet),
                if from.is_empty() { "-".to_string() } else { from.join(".") }, open, code, opt(&s.error),
                if alias.is_empty() { "-".to_string() } else { alias.join(".") }, s.out_of_scope as u8)
        }).collect();
        format!("S={};R={};T={}", if searches.is_empty() { "-".to_string() } else { searches.join(",") },
            if sources.is_empty() { "-".to_string() } else { sources.join(",") }, w.trimmed as u8)
    }
    pub fn size(w: &W) -> usize {
        w.searches.len() * 7 + w.sources.as_slice().iter().map(|s| s.n + s.from.len() + s.alias.len() * 3 + has(&s.title) + s.out_of_scope as usize).sum::<usize>() + w.trimmed as usize
    }
}

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl Tokens<'_> {
    fn token(&mut self) -> &str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.token().parse().unwrap() }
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
    fn opt_int(&mut self) -> Option<i64> { if self.absent() { None } else { Some(self.token().parse().unwrap()) } }
}

fn hex(text: &str) -> String {
    if text.is_empty() { return "-".to_string(); }
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() { write!(out, "{b:02x}").unwrap(); }
    out
}

fn read_events(t: &mut Tokens) -> Vec<HEv> {
    let n = t.number();
    (0..n).map(|_| {
        let (item_id, act) = (t.text(), t.number());
        let (query, url, url_key, url_host, final_url, final_key) = (t.opt(), t.opt(), t.opt(), t.opt(), t.opt(), t.opt());
        let nr = t.number();
        let results = (0..nr).map(|_| HRes { url: t.text(), key: t.opt(), host: t.opt(), title: t.opt(), snippet: t.opt() }).collect();
        HEv { item_id, act, query, url, url_key, url_host, final_url, final_key, results, status: t.number(), code: t.opt_int(), error: t.opt() }
    }).collect()
}

fn case(line: &str) -> String {
    let mut t = Tokens(line.split_whitespace());
    let op = t.token().to_string();
    let out = match op.as_str() {
        "C" => {
            let ns = t.number();
            let sites: Vec<String> = (0..ns).map(|_| t.text()).collect();
            let events = read_events(&mut t);
            ty::show(&ty::collect(&ty::prep_e(&events), &sites))
        }
        "F" => {
            let key = t.text();
            let n = t.number();
            let sources: Vec<HSrc> = (0..n).map(|_| {
                let key = t.opt();
                let na = t.number();
                HSrc { key, alias: (0..na).map(|_| t.text()).collect() }
            }).collect();
            ty::find(&ty::prep_s(&sources), &key).map_or("~".to_string(), |i| i.to_string())
        }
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

// One host url: key / host as the host's webKey / webHost give them.
fn url_of(page: usize, variant: usize) -> (String, String, String) {
    let host = format!("h{}.example{}.com", page % 37, page % 3);
    let base = format!("https://{host}/articles/{page}/index.html");
    let url = match variant { 0 => base.clone(), 1 => format!("{base}?utm_source=feed"), _ => format!("{base}#top") };
    (url, base, host)
}

// `events` web events; each search has `results` results over `pages` pages; every third-ish event is an open / find
// whose url redirects (final url) to another page.
fn events_of(events: usize, results: usize, pages: usize, ids: usize) -> Vec<HEv> {
    (0..events).map(|e| {
        let open = e % 10 < 3;
        let res: Vec<HRes> = (0..results).map(|r| {
            let (url, key, host) = url_of((e * 7 + r * 13) % pages, (e + r) % 3);
            HRes { url, key: Some(key), host: Some(host), title: if r % 3 == 0 { None } else { Some(format!("Result title {r} 제목 {}", "t".repeat((e + r) % 60))) },
                snippet: if r % 4 == 0 { None } else { Some(format!("snippet {e} {r} {}", "s".repeat((e * r) % 230))) } }
        }).collect();
        if open {
            let (url, key, host) = url_of((e * 11) % pages, e % 3);
            let (fin, fkey, _) = url_of((e * 17 + 5) % pages, 0);
            HEv { item_id: format!("item-{}", e % ids), act: 1 + e % 2, query: None, url: Some(url), url_key: Some(key), url_host: Some(host),
                final_url: Some(fin), final_key: Some(fkey), results: res.into_iter().take(2).collect(), status: e % 4, code: Some(200 + (e % 3) as i64),
                error: if e % 4 == 2 { Some(format!("failed {e}")) } else { None } }
        } else {
            HEv { item_id: format!("item-{}", e % ids), act: 0, query: Some(format!("query {e} about 한국어 {}", "w".repeat(e % 40))), url: None, url_key: None,
                url_host: None, final_url: None, final_key: None, results: res, status: e % 4, code: None, error: None }
        }
    }).collect()
}

// Inputs are built once outside the timed run; each sample times the calls and drops their results.
fn smoke(rounds: usize) {
    let sites = vec!["example0.com".to_string(), "h3.example1.com".to_string()];
    // collect M: 200 events (10 results each, 30% opens with redirects), 190 item ids, 1e4 calls.
    let m = ty::prep_e(&events_of(200, 10, 400, 190));
    cell("collect M", rounds, || {
        let mut sum = 0usize;
        for _ in 0..10_000usize { sum += ty::size(&black_box(ty::collect(black_box(&m), &sites))); }
        sum
    });
    // collect L: 2000 events (10 results each over 3000 pages) hitting the 200-search and 500-source caps, 200 calls.
    let l = ty::prep_e(&events_of(2000, 10, 3000, 1900));
    cell("collect L", rounds, || {
        let mut sum = 0usize;
        for _ in 0..200usize { sum += ty::size(&black_box(ty::collect(black_box(&l), &sites))); }
        sum
    });
    // find M: 500 stored sources with 2 aliases each, 1e6 lookups over own keys, alias keys and misses.
    let stored: Vec<HSrc> = (0..500).map(|i| HSrc { key: if i % 50 == 7 { None } else { Some(url_of(i, 0).1) },
        alias: vec![url_of(1000 + i, 0).1, url_of(2000 + i, 0).1] }).collect();
    let keys: Vec<String> = (0..997).map(|j| match j % 3 { 0 => url_of(j % 500, 0).1, 1 => url_of(2000 + (j * 7) % 500, 0).1, _ => url_of(5000 + j, 0).1 }).collect();
    let s = ty::prep_s(&stored);
    cell("find M", rounds, || {
        let mut sum = 0usize;
        for i in 0..1_000_000usize { sum += ty::find(black_box(&s), black_box(&keys[i % 997])).map_or(1, |x| x + 2); }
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
