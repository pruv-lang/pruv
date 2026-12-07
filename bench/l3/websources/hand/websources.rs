#![allow(dead_code)]
fn is_space(b: u8) -> bool { b == 32 || (b >= 9 && b <= 13) }
fn is_upper(b: u8) -> bool { b >= 65 && b <= 90 }
fn is_digit(b: u8) -> bool { b >= 48 && b <= 57 }
fn lower(b: u8) -> u8 { if is_upper(b) { b + 32 } else { b } }
fn lower_is(a: u8, b: u8) -> bool { (is_upper(a) && b as u16 == a as u16 + 32) || (!is_upper(a) && b == a) }

// ---------------------------------------------------------------- hostWithin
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

pub fn host_within(host: &str, sites: &Vec<String>) -> bool {
    let mut i: i64 = 0;
    while i < sites.len() as i64 {
        if site_hit(host, &sites[i as usize]) {
            return true;
        }
        i += 1;
    }
    false
}



#[derive(Debug)]
pub enum SiteCheck { Good(String), NotText, Empty, TooLong, NotHost, BadName, Ip }
#[derive(Debug)]
pub enum SiteErr { Good, Absent, NotList, Bad, TooMany }
pub struct SitesOut { pub error: SiteErr, pub bad: Option<usize>, pub sites: Vec<String> }

enum SiteVerdict { Valid, Empty, TooLong, NotHost, BadName, Ip }

fn validate_site(input: &str) -> (SiteVerdict, usize, usize) {
    let bytes = input.as_bytes();
    let mut lo = 0;
    let mut hi = bytes.len();
    while lo < hi && is_space(bytes[lo]) { lo += 1; }
    while hi > lo && is_space(bytes[hi - 1]) { hi -= 1; }
    if hi == lo { return (SiteVerdict::Empty, lo, hi); }
    if hi - lo > 253 { return (SiteVerdict::TooLong, lo, hi); }
    let mut i = lo;
    while i < hi {
        let b = bytes[i];
        if is_space(b) || matches!(b, b'/' | b':' | b'?' | b'#' | b'@' | b'*') { return (SiteVerdict::NotHost, lo, hi); }
        i += 1;
    }
    let mut start = lo;
    let mut numeric = true;
    i = lo;
    while i < hi {
        let b = lower(bytes[i]);
        if b == b'.' {
            if i == start || bytes[i - 1] == b'-' { return (SiteVerdict::BadName, lo, hi); }
            start = i + 1;
        } else {
            if i - start >= 63 || !(is_digit(b) || (b >= b'a' && b <= b'z') || (b == b'-' && i > start)) {
                return (SiteVerdict::BadName, lo, hi);
            }
            numeric = numeric && is_digit(b);
        }
        i += 1;
    }
    if i == start || bytes[i - 1] == b'-' { return (SiteVerdict::BadName, lo, hi); }
    if numeric { return (SiteVerdict::Ip, lo, hi); }
    (SiteVerdict::Valid, lo, hi)
}

fn site_text(input: &str, lo: usize, hi: usize) -> String {
    let bytes = input.as_bytes();
    let mut site = String::new();
    let mut i = lo;
    while i < hi {
        site.push(char::from(lower(bytes[i])));
        i += 1;
    }
    site
}

pub fn check_site(input: &str) -> SiteCheck {
    let (verdict, lo, hi) = validate_site(input);
    match verdict {
        SiteVerdict::Valid => SiteCheck::Good(site_text(input, lo, hi)),
        SiteVerdict::Empty => SiteCheck::Empty,
        SiteVerdict::TooLong => SiteCheck::TooLong,
        SiteVerdict::NotHost => SiteCheck::NotHost,
        SiteVerdict::BadName => SiteCheck::BadName,
        SiteVerdict::Ip => SiteCheck::Ip,
    }
}

pub fn parse_sites(items: &[String]) -> SitesOut {
    let mut sites = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let input = &items[i];
        let (verdict, lo, hi) = validate_site(input);
        if !matches!(verdict, SiteVerdict::Valid) {
            return SitesOut { error: SiteErr::Bad, bad: Some(i), sites: Vec::new() };
        }
        let site = site_text(input, lo, hi);
        let mut j = 0;
        while j < sites.len() && sites[j] != site { j += 1; }
        if j == sites.len() { sites.push(site); }
        i += 1;
    }
    if sites.len() > 10 { return SitesOut { error: SiteErr::TooMany, bad: None, sites: Vec::new() }; }
    let error = if sites.is_empty() { SiteErr::Absent } else { SiteErr::Good };
    SitesOut { error, bad: None, sites }
}

pub fn is_local_host(host: &str) -> bool {
    let bytes = host.as_bytes();
    let size = bytes.len();
    if site_hit(host, "localhost") || (site_hit(host, "local") && size > 5) || host == "[::1]" || host == "0.0.0.0" {
        return true;
    }
    if size > 2 && bytes[0] == b'[' && bytes[size - 1] == b']' {
        let mut first = 0_u32;
        let mut prefix = true;
        let mut i = 1;
        while i < size - 1 {
            let b = lower(bytes[i]);
            if b == b':' || b == b'.' {
                prefix = false;
            } else {
                let digit = if is_digit(b) { b - b'0' } else if b >= b'a' && b <= b'f' { b - b'a' + 10 } else { return false; };
                if prefix { first = (first * 16 + u32::from(digit)) % 65536; }
            }
            i += 1;
        }
        return first / 512 == 126 || first / 64 == 1018;
    }
    let mut group = 0;
    let mut digits = 0;
    let mut value = 0_u32;
    let mut a = 0;
    let mut b = 0;
    let mut i = 0;
    while i < size {
        let byte = bytes[i];
        if byte == b'.' {
            if digits == 0 || group == 3 { return false; }
            if group == 0 { a = value; }
            if group == 1 { b = value; }
            group += 1;
            digits = 0;
            value = 0;
        } else {
            if !is_digit(byte) || digits == 3 { return false; }
            digits += 1;
            value = value * 10 + u32::from(byte - b'0');
        }
        i += 1;
    }
    group == 3 && digits > 0 && (a == 127 || a == 10 || (a == 172 && b >= 16 && b <= 31)
        || (a == 192 && b == 168) || (a == 169 && b == 254))
}

fn tracking(search: &str, lo: usize, hi: usize) -> bool {
    let bytes = search.as_bytes();
    let mut end = lo;
    while end < hi && bytes[end] != b'=' { end += 1; }
    (end - lo >= 4 && eq_lower(bytes, lo as i64, b"utm_", 0, 4))
        || (end - lo == 6 && search.get(lo..end).is_some_and(|key| key.eq_ignore_ascii_case("fbclid")))
        || (end - lo == 5 && search.get(lo..end).is_some_and(|key| key.eq_ignore_ascii_case("gclid")))
}

pub fn web_key_tail(search: &str, hash: &str) -> String {
    let mut out = String::new();
    let bytes = search.as_bytes();
    let mut lo = 1;
    let mut i = 1;
    if !bytes.is_empty() && bytes[0] == b'?' {
        while i <= bytes.len() {
            if i == bytes.len() || bytes[i] == b'&' {
                if i > lo && !tracking(search, lo, i) {
                    out.push(if out.is_empty() { '?' } else { '&' });
                    out.push_str(&search[lo..i]);
                }
                lo = i + 1;
            }
            i += 1;
        }
    }
    let h = hash.as_bytes();
    if h.len() >= 2 && h[0] == b'#' && (h[1] == b'/' || h[1] == b'!') { out.push_str(hash); }
    out
}

#[derive(Clone, Copy, Debug)]
pub enum Open { Listed, Opened, Failed, Unknown }
#[derive(Debug)]
pub enum CiteState { Opened, OpenFailed, OpenUnknown, Listed, SameHost, Trimmed, Unknown }

pub struct Src {
    pub n: usize, pub key: String, pub alias_a: Option<String>, pub alias_b: Option<String>,
    pub host: String, pub open: Open,
}
pub struct PriorSrc {
    pub turn: usize, pub n: usize, pub key: String, pub alias_a: Option<String>, pub alias_b: Option<String>,
    pub host: String, pub open: Open,
}
pub struct CiteIn { pub key: String, pub host: String }
pub struct Cite { pub state: CiteState, pub reference: Option<(Option<usize>, usize)>, pub out_of_scope: bool }

fn state_of(open: Open) -> CiteState {
    match open {
        Open::Opened => CiteState::Opened,
        Open::Failed => CiteState::OpenFailed,
        Open::Unknown => CiteState::OpenUnknown,
        Open::Listed => CiteState::Listed,
    }
}

fn source_hit(key: &str, own: &str, alias_a: &Option<String>, alias_b: &Option<String>) -> bool {
    key == own || alias_a.as_deref() == Some(key) || alias_b.as_deref() == Some(key)
}

fn cite_one(url: &CiteIn, current: &[Src], prior: &[PriorSrc], any_trimmed: bool, out_of_scope: bool) -> Cite {
    let mut by_host = false;
    loop {
        let mut i = 0;
        while i < current.len() {
            let row = &current[i];
            if (by_host && url.host == row.host) || (!by_host && source_hit(&url.key, &row.key, &row.alias_a, &row.alias_b)) {
                let state = if by_host { CiteState::SameHost } else { state_of(row.open) };
                return Cite { state, reference: Some((None, row.n)), out_of_scope };
            }
            i += 1;
        }
        i = 0;
        while i < prior.len() {
            let row = &prior[i];
            if (by_host && url.host == row.host) || (!by_host && source_hit(&url.key, &row.key, &row.alias_a, &row.alias_b)) {
                let state = if by_host { CiteState::SameHost } else { state_of(row.open) };
                return Cite { state, reference: Some((Some(row.turn), row.n)), out_of_scope };
            }
            i += 1;
        }
        if by_host { break; }
        by_host = true;
    }
    let state = if any_trimmed { CiteState::Trimmed } else { CiteState::Unknown };
    Cite { state, reference: None, out_of_scope }
}

pub fn judge_citations(urls: &[CiteIn], current: &[Src], prior: &[PriorSrc], any_trimmed: bool, sites: &Vec<String>) -> Vec<Cite> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < urls.len() {
        let url = &urls[i];
        let outside = !sites.is_empty() && !host_within(&url.host, sites);
        out.push(cite_one(url, current, prior, any_trimmed, outside));
        i += 1;
    }
    out
}

pub struct FitSrc { pub open: Open, pub cited: bool, pub url_len: usize, pub has_snippet: bool }
struct Ranked { at: usize, rank: usize }

fn fit_rank(source: &FitSrc) -> usize {
    if source.cited { return 3; }
    match source.open {
        Open::Listed => 0,
        Open::Failed => 2,
        Open::Opened | Open::Unknown => 1,
    }
}

fn rank_cmp(a: &Ranked, b: &Ranked) -> std::cmp::Ordering { a.rank.cmp(&b.rank) }

pub fn fit_pick(sources: &[FitSrc], max_rank: usize) -> Option<usize> {
    let mut ranked = Vec::with_capacity(sources.len());
    let mut i = sources.len();
    while i > 0 {
        i -= 1;
        ranked.push(Ranked { at: i, rank: fit_rank(&sources[i]) });
    }
    ranked.sort_by(rank_cmp);
    ranked.first().filter(|row| row.rank <= max_rank).map(|row| row.at)
}

pub struct FitCounts { pub searches: usize, pub sources: usize, pub cited: usize }

pub fn fit_counts(searches: usize, sources: &[FitSrc], cited: usize) -> FitCounts {
    let mut valid = 0;
    let mut i = 0;
    while i < sources.len() {
        if sources[i].url_len <= 2048 { valid += 1; }
        i += 1;
    }
    FitCounts { searches: searches.min(20), sources: valid.min(60), cited: cited.min(30) }
}

pub enum FitAction { Keep, DropSnippet(usize), DropSource(usize), DropCite, DropSearch }

pub fn fit_next(sources: &[FitSrc], citations: usize, searches: usize, bytes: usize, allow_snippets: bool) -> FitAction {
    if sources.len() > 60 {
        if let Some(at) = fit_pick(sources, 3) { return FitAction::DropSource(at); }
    }
    if bytes <= 32768 { return FitAction::Keep; }
    if allow_snippets {
        let mut i = sources.len();
        while i > 0 {
            i -= 1;
            if !sources[i].cited && sources[i].has_snippet { return FitAction::DropSnippet(i); }
        }
    }
    if let Some(at) = fit_pick(sources, 2) { return FitAction::DropSource(at); }
    if citations > 0 { return FitAction::DropCite; }
    if let Some(at) = fit_pick(sources, 3) { return FitAction::DropSource(at); }
    if searches > 0 { return FitAction::DropSearch; }
    FitAction::Keep
}
