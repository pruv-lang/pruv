use std::collections::HashSet;

#[derive(Clone, Copy)]
pub enum CandKind { Detected, Ports, Recent }
pub struct CandList { pub kind: CandKind, pub urls: Vec<String> }
pub struct GroupOut { pub kind: CandKind, pub urls: Vec<String> }
pub struct TabFacts { pub shown: bool, pub title: String, pub url: String }
pub struct Mark { pub title: String, pub url: String }
pub enum SuggestKind { Tab, Bookmark, History, Local }
pub struct SuggestOut { pub kind: SuggestKind, pub source: u32 }

fn lower(byte: u8) -> u8 {
    if b'A' <= byte && byte <= b'Z' { byte + 32 } else { byte }
}

pub fn contains_ci(text: &str, typed: &str) -> bool {
    let bytes = text.as_bytes();
    let needle = typed.as_bytes();
    if needle.is_empty() { return true; }
    if needle.len() > bytes.len() { return false; }
    for start in 0..=bytes.len() - needle.len() {
        let mut i = 0;
        while i < needle.len() && lower(bytes[start + i]) == needle[i] {
            i += 1;
        }
        if i == needle.len() { return true; }
    }
    false
}

fn keep_local(url: &str, typed: &str) -> bool {
    typed.is_empty() || (url.len() != typed.len() && contains_ci(url, typed))
}

pub fn candidate_groups(groups: &[CandList], typed: &str) -> Vec<GroupOut> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for group in groups {
        let mut urls = Vec::new();
        for url in &group.urls {
            if (seen.len() as u64) < (1 << 40) && keep_local(url, typed) && seen.insert(url.as_str()) {
                urls.push(url.clone());
            }
        }
        if !urls.is_empty() {
            out.push(GroupOut { kind: group.kind, urls });
        }
    }
    out
}

const GROUP_MAX: usize = 5;
const TOTAL_MAX: usize = 12;

pub fn suggest_groups(
    typed: &str, tabs: &[TabFacts], marks: &[Mark], history: &[Mark], local: &[CandList],
) -> Vec<SuggestOut> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    if !typed.is_empty() {
        for (source, tab) in tabs.iter().enumerate() {
            if out.len() >= GROUP_MAX { break; }
            if !tab.shown && !tab.url.is_empty() && tab.url != "about:blank"
                && (contains_ci(&tab.title, typed) || contains_ci(&tab.url, typed))
                && seen.insert(tab.url.as_str())
            {
                out.push(SuggestOut { kind: SuggestKind::Tab, source: source as u32 });
            }
        }
    }
    let start = out.len();
    for (source, mark) in marks.iter().enumerate() {
        if out.len() - start >= GROUP_MAX || (typed.is_empty() && source >= GROUP_MAX) { break; }
        if (contains_ci(&mark.title, typed) || contains_ci(&mark.url, typed))
            && seen.insert(mark.url.as_str())
        {
            out.push(SuggestOut { kind: SuggestKind::Bookmark, source: source as u32 });
        }
    }
    let start = out.len();
    if !typed.is_empty() {
        for (source, hit) in history.iter().enumerate() {
            if out.len() - start >= GROUP_MAX || out.len() >= TOTAL_MAX { break; }
            if seen.insert(hit.url.as_str()) {
                out.push(SuggestOut { kind: SuggestKind::History, source: source as u32 });
            }
        }
    }
    let mut local_seen = HashSet::new();
    let mut offset = 0;
    for group in local {
        if out.len() >= TOTAL_MAX { break; }
        let start = out.len();
        for (index, url) in group.urls.iter().enumerate() {
            if out.len() >= TOTAL_MAX || offset + index > u32::MAX as usize { return out; }
            // A candidate beyond its cap still owns its URL within the local lists.
            if keep_local(url, typed) && local_seen.insert(url.as_str())
                && out.len() - start < GROUP_MAX && seen.insert(url.as_str())
            {
                out.push(SuggestOut { kind: SuggestKind::Local, source: (offset + index) as u32 });
            }
        }
        offset += group.urls.len();
    }
    out
}
