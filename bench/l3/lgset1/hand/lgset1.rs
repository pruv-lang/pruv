// Hand Rust for bench/l3/lgset1/root.pruv: the same three fns over std HashSet / HashMap.
use std::collections::{HashMap, HashSet};

pub fn dedupe_i64(n: i64, m: i64) -> i64 {
    let mut s: HashSet<i64> = HashSet::new();
    for i in 0..n { s.insert((i % m) * 7919 % m); }
    s.len() as i64
}

pub fn dedupe_words(words: &[String]) -> i64 {
    let mut s: HashSet<String> = HashSet::new();
    for w in words { s.insert(w.to_owned()); }
    s.len() as i64
}

pub fn keyword_hits(keywords: &[String], tokens: &[String]) -> i64 {
    let mut t: HashMap<String, i64> = HashMap::new();
    for (i, k) in keywords.iter().enumerate() { t.insert(k.clone(), i as i64); }
    tokens.iter().filter(|w| t.contains_key(w.as_str())).count() as i64
}
