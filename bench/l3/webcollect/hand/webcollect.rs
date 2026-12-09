// LMAP-VK: web search / source records from engine web events and the source lookup by key, from Lair afb593333
// src/shared/web-sources.ts (COLLECT_MAX + clip 140-145, collectWebRecords 154-225, findSourceByKey 229-231).
// Hand Rust first, same shape as root.pruv: enums for action / status / open state, Vec<Struct>, Option instead of
// flags, sources found by index (`by_key: HashMap<&str, usize>` borrowing the event keys).
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Search, Open, Find }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum St { Done, Empty, Failed, Unknown }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Open { Done, Failed, Unknown }

// One search result; `key` / `host` are the host's webKey / webHost of `url` (None when it does not parse).
pub struct Res { pub url: String, pub key: Option<String>, pub host: Option<String>, pub title: Option<String>, pub snippet: Option<String> }
// One engine web event (WebEngineEvent) with the host's webKey / webHost of url and webKey of finalUrl.
pub struct Ev {
    pub item_id: String, pub act: Act, pub query: Option<String>, pub url: Option<String>, pub url_key: Option<String>,
    pub url_host: Option<String>, pub final_url: Option<String>, pub final_key: Option<String>, pub results: Vec<Res>,
    pub status: St, pub code: Option<i64>, pub error: Option<String>,
}
pub struct Search { pub i: usize, pub q: String, pub status: St, pub error: Option<String> }
// An alias url with its key (the keys of known urls are always defined).
pub struct Alias { pub url: String, pub key: String }
// WebSourceRecord; `key` is webKey(url) (the TS `ownKey`), not part of the record.
pub struct Source {
    pub n: usize, pub url: String, pub host: String, pub key: String, pub title: Option<String>, pub snippet: Option<String>,
    pub from: Vec<usize>, pub open: Option<Open>, pub code: Option<i64>, pub error: Option<String>, pub alias: Vec<Alias>,
    pub out_of_scope: bool,
}
pub struct Web { pub searches: Vec<Search>, pub sources: Vec<Source>, pub trimmed: bool }
// A stored source for the lookup: webKey(url) (None when it does not parse) and the defined webKeys of its aliases.
pub struct Src { pub key: Option<String>, pub alias: Vec<String> }

// COLLECT_MAX (:140) and WEB_EVIDENCE_LIMITS (src/shared/evidence-types.ts:55) as fns.
fn searches_max() -> usize { 200 }
fn sources_max() -> usize { 500 }
fn title_max() -> usize { 200 }
fn snippet_max() -> usize { 200 }
fn query_max() -> usize { 300 }
fn error_max() -> usize { 200 }

// ---------------------------------------------------------------- hostWithin (copied from bench/l3/langhint, LMAP-S;
// only the `sites` param is a slice here)
fn is_upper(b: u8) -> bool { b >= 65 && b <= 90 }
fn lower_is(a: u8, b: u8) -> bool { (is_upper(a) && b as u16 == a as u16 + 32) || (!is_upper(a) && b == a) }

// lower(h[i + k]) == s[j + k] for k < n
fn eq_lower(h: &[u8], i: i64, s: &[u8], j: i64, n: i64) -> bool {
    let mut k: i64 = 0;
    while k < n {
        if !lower_is(h[(i + k) as usize], s[(j + k) as usize]) {
            return false;
        }
        k += 1;
    }
    true
}

// h === site || h.endsWith(`.${site}`) with h = host.toLowerCase()
fn site_hit(host: &str, site: &str) -> bool {
    let h = host.as_bytes();
    let s = site.as_bytes();
    let n = h.len() as i64;
    let m = s.len() as i64;
    if n == m && eq_lower(h, 0, s, 0, m) {
        return true;
    }
    n > m && h[(n - m - 1) as usize] == 46 && eq_lower(h, n - m, s, 0, m)
}

pub fn host_within(host: &str, sites: &[String]) -> bool {
    let mut i: i64 = 0;
    while i < sites.len() as i64 {
        if site_hit(host, &sites[i as usize]) {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------- clip (:141-145)
// UTF-16 units of text[lo..hi] exceed cap (copied from bench/l3/actgate, which copied actionpick).
fn units_over(text: &str, lo: usize, hi: usize, cap: usize) -> bool {
    let b: &[u8] = text.as_bytes();
    let mut units: usize = 0;
    let mut i: usize = lo;
    while i < hi {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if c >= 240 { units += 2; } else { units += 1; }
            if units > cap { return true; }
        }
        i += 1;
    }
    false
}

// UTF-16 prefix cut (copied from bench/l3/actgate). KD-clip: when `cap` falls inside an astral pair JS keeps the lone
// high surrogate, this drops the char.
fn units_prefix(text: &str, cap: usize) -> usize {
    let b: &[u8] = text.as_bytes();
    let n: usize = b.len();
    let mut cut: usize = 0;
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < n {
        let c: u8 = b[i];
        if c < 128 || c >= 192 {
            if text.is_char_boundary(i) { cut = i; }
            let w: usize = if c >= 240 { 2 } else { 1 };
            if units + w > cap { return cut; }
            units += w;
        }
        i += 1;
    }
    n
}

// t.length > max ? t.slice(0, max) : t
fn clip(text: &str, max: usize) -> String {
    let n: usize = text.len();
    if units_over(text, 0, n, max) {
        return text[..units_prefix(text, max)].to_string();
    }
    text.to_string()
}

// clip(..) when it is truthy (`if (error) record.error = error`; an empty text stays empty).
fn clip_set(text: &Option<String>, max: usize) -> Option<String> {
    match text {
        Some(t) => if t.is_empty() { None } else { Some(clip(t, max)) },
        None => None,
    }
}

// ---------------------------------------------------------------- collectWebRecords (:154-225)
// add (:166-184) after the caller's byKey lookup (`found`): a new source takes the next number unless the 500 cap is
// hit (then trimmed), and is out of scope when sites are given and the host is not within them.
fn add_source(sources: &mut Vec<Source>, trimmed: &mut bool, found: Option<usize>, url: &str, host: &str, key: &str, sites: &[String]) -> Option<usize> {
    if let Some(s) = found {
        return Some(s);
    }
    if sources.len() >= sources_max() {
        *trimmed = true;
        return None;
    }
    let n: usize = sources.len();
    sources.push(Source {
        n: n + 1, url: url.to_string(), host: host.to_string(), key: key.to_string(), title: None, snippet: None,
        from: Vec::new(), open: None, code: None, error: None, alias: Vec::new(),
        out_of_scope: !sites.is_empty() && !host_within(host, sites),
    });
    Some(n)
}

// title: first truthy clip wins.
fn fill_title(source: &mut Source, title: &Option<String>) {
    match title {
        Some(t) => if !t.is_empty() && source.title.is_none() { source.title = Some(clip(t, title_max())); },
        None => {}
    }
}

// The rest of add (:178-182): title / snippet first wins, `from` once.
fn fill(source: &mut Source, r: &Res, from: Option<usize>) {
    fill_title(source, &r.title);
    match &r.snippet {
        Some(t) => if !t.is_empty() && source.snippet.is_none() { source.snippet = Some(clip(t, snippet_max())); },
        None => {}
    }
    match from {
        Some(i) => if !source.from.contains(&i) { source.from.push(i); },
        None => {}
    }
}

// A known url of an open (:207-213) becomes an alias unless it is the source's own key, two aliases exist already, or
// an alias has that key.
fn alias_add(source: &mut Source, known: &str, known_key: &str) {
    if known_key == source.key || source.alias.len() >= 2 {
        return;
    }
    let mut i: usize = 0;
    while i < source.alias.len() {
        if source.alias[i].key == known_key { return; }
        i += 1;
    }
    source.alias.push(Alias { url: known.to_string(), key: known_key.to_string() });
}

fn open_of(status: St) -> Open {
    match status { St::Done => Open::Done, St::Failed => Open::Failed, St::Empty | St::Unknown => Open::Unknown }
}

// Some(nonempty url) (`if (!event.url)`, `event.finalUrl ? ..`).
fn given(url: &Option<String>) -> bool {
    match url { Some(u) => !u.is_empty(), None => false }
}

// An open sets the open state, code and error (:200-203), then each known url (url, then finalUrl) becomes an alias
// (:205-213); the caller points their keys at the source.
fn mark_open(source: &mut Source, ev: &Ev) {
    source.open = Some(open_of(ev.status));
    source.code = ev.code;
    source.error = clip_set(&ev.error, error_max());
    if let (Some(u), Some(k)) = (&ev.url, &ev.url_key) {
        alias_add(source, u, k);
    }
    if given(&ev.final_url) {
        if let (Some(f), Some(k)) = (&ev.final_url, &ev.final_key) {
            alias_add(source, f, k);
        }
    }
}

pub fn collect_web_records(events: &[Ev], sites: &[String]) -> Web {
    // latest (:155-156): one slot per item id in first-seen order holding the last event (Map.set keeps the place).
    let mut slot_of: HashMap<&str, usize> = HashMap::new();
    let mut order: Vec<usize> = Vec::new();
    let mut e: usize = 0;
    while e < events.len() {
        match slot_of.get(events[e].item_id.as_str()) {
            Some(&s) => order[s] = e,
            None => {
                slot_of.insert(events[e].item_id.as_str(), order.len());
                order.push(e);
            }
        }
        e += 1;
    }
    let mut searches: Vec<Search> = Vec::new();
    let mut sources: Vec<Source> = Vec::new();
    let mut by_key: HashMap<&str, usize> = HashMap::new();
    let mut trimmed: bool = false;
    let mut o: usize = 0;
    while o < order.len() {
        let ev: &Ev = &events[order[o]];
        o += 1;
        if ev.act == Act::Search {
            if searches.len() >= searches_max() {
                trimmed = true;
                continue;
            }
            let i: usize = searches.len() + 1;
            let q: String = match &ev.query { Some(t) => clip(t, query_max()), None => String::new() };
            searches.push(Search { i, q, status: ev.status, error: clip_set(&ev.error, error_max()) });
            let mut r: usize = 0;
            while r < ev.results.len() {
                let res: &Res = &ev.results[r];
                r += 1;
                if let (Some(k), Some(h)) = (&res.key, &res.host) {
                    let found: Option<usize> = by_key.get(k.as_str()).copied();
                    if let Some(s) = add_source(&mut sources, &mut trimmed, found, &res.url, h, k, sites) {
                        if found.is_none() { by_key.insert(k.as_str(), s); }
                        fill(&mut sources[s], res, Some(i));
                    }
                }
            }
            continue;
        }
        // open / find: find(url) ?? (finalUrl ? find(finalUrl)) ?? add(url, {})
        if !given(&ev.url) {
            continue;
        }
        let url: &str = ev.url.as_deref().unwrap_or("");
        let mut at: Option<usize> = match &ev.url_key { Some(k) => by_key.get(k.as_str()).copied(), None => None };
        if at.is_none() && given(&ev.final_url) {
            at = match &ev.final_key { Some(k) => by_key.get(k.as_str()).copied(), None => None };
        }
        if at.is_none() {
            if let (Some(k), Some(h)) = (&ev.url_key, &ev.url_host) {
                at = add_source(&mut sources, &mut trimmed, None, url, h, k, sites);
                if let Some(s) = at { by_key.insert(k.as_str(), s); }
            }
        }
        let s: usize = match at { Some(s) => s, None => continue };
        mark_open(&mut sources[s], ev);
        // known urls (:205-213): each key now points at this source.
        if let Some(k) = &ev.url_key {
            by_key.insert(k.as_str(), s);
        }
        if given(&ev.final_url) {
            if let Some(k) = &ev.final_key {
                by_key.insert(k.as_str(), s);
            }
        }
        // results (:216-223): the same source fills its title, another url is added like a search result (no from).
        let mut r: usize = 0;
        while r < ev.results.len() {
            let res: &Res = &ev.results[r];
            r += 1;
            let same: bool = match &res.key { Some(k) => by_key.get(k.as_str()) == Some(&s), None => false };
            if same {
                fill_title(&mut sources[s], &res.title);
            } else if let (Some(k), Some(h)) = (&res.key, &res.host) {
                let found: Option<usize> = by_key.get(k.as_str()).copied();
                if let Some(t) = add_source(&mut sources, &mut trimmed, found, &res.url, h, k, sites) {
                    if found.is_none() { by_key.insert(k.as_str(), t); }
                    fill(&mut sources[t], res, None);
                }
            }
        }
    }
    Web { searches, sources, trimmed }
}

// ---------------------------------------------------------------- findSourceByKey (:229-231)
pub fn find_source_by_key(sources: &[Src], key: &str) -> Option<usize> {
    let mut i: usize = 0;
    while i < sources.len() {
        let s: &Src = &sources[i];
        if s.key.as_deref() == Some(key) {
            return Some(i);
        }
        let mut a: usize = 0;
        while a < s.alias.len() {
            if s.alias[a] == key { return Some(i); }
            a += 1;
        }
        i += 1;
    }
    None
}
