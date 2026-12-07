// LMAP-CF hand Rust: Lair src/backend/memory-similarity.ts (cabeafa5) `bigrams` + `findSimilarMemory`, written first.
// The flat text (normalizeMemoryText, NFC, toLowerCase, keep only \p{L}\p{N}) is made by the host; both functions take
// it as `&str`. A code-point pair is one i64 key `a * 2097152 + b`. Pruv sets cannot be iterated (R-6e-27), so the
// candidate's grams are a Vec of distinct keys in first-seen order (a local set dedupes), the same in the port.
#![allow(dead_code)]
use std::collections::HashSet;

pub fn min_shared() -> i64 { 4 }
pub fn min_containment_num() -> i64 { 2 }
pub fn min_containment_den() -> i64 { 5 }

/// The set of code-point bigrams of a flat text.
fn bigrams(flat: &str) -> HashSet<i64> {
    let mut grams: HashSet<i64> = HashSet::new();
    let mut prev: i64 = -1;
    for c in flat.chars() {
        let x = c as i64;
        if prev >= 0 {
            grams.insert(prev * 2097152 + x);
        }
        prev = x;
    }
    grams
}

/// The distinct code-point bigrams of a flat text, in first-seen order.
fn distinct_bigrams(flat: &str) -> Vec<i64> {
    let mut seen: HashSet<i64> = HashSet::new();
    let mut out: Vec<i64> = Vec::new();
    let mut prev: i64 = -1;
    for c in flat.chars() {
        let x = c as i64;
        if prev >= 0 {
            let g = prev * 2097152 + x;
            if seen.insert(g) {
                out.push(g);
            }
        }
        prev = x;
    }
    out
}

/// Index of the item whose bigrams hold the largest share of the candidate's (at least 4 shared and 2/5 of them),
/// the first one on ties; -1 if none.
pub fn find_similar_memory(candidate: &str, texts: &[String]) -> i64 {
    let need = min_shared();
    let num = min_containment_num();
    let den = min_containment_den();
    let wanted = distinct_bigrams(candidate);
    let size = wanted.len() as i64;
    if size < need {
        return -1;
    }
    let mut best: i64 = -1;
    let mut best_shared: i64 = 0;
    let mut i: usize = 0;
    while i < texts.len() {
        let have = bigrams(&texts[i]);
        let mut shared: i64 = 0;
        let mut k: usize = 0;
        while k < wanted.len() {
            if have.contains(&wanted[k]) {
                shared += 1;
            }
            k += 1;
        }
        if shared >= need && shared * den >= size * num && shared > best_shared {
            best = i as i64;
            best_shared = shared;
        }
        i += 1;
    }
    best
}
