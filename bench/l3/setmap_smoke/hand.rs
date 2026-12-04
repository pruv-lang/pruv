// Hand Rust for the LG-MAP-L perf smoke: std HashSet / HashMap (default SipHash 1-3), read through `&` params.
use std::collections::{HashMap, HashSet};

fn count_set(s: &HashSet<i64>, n: i64) -> i64 { (0..n).filter(|i| s.contains(i)).count() as i64 }

fn count_map(m: &HashMap<String, i64>, keys: &[String]) -> i64 { keys.iter().filter(|k| m.contains_key(k.as_str())).count() as i64 }

pub fn probe(keys: &[String]) -> i64 {
    let n = keys.len() as i64;
    let mut s = HashSet::new();
    let mut m = HashMap::new();
    for i in (0..n).step_by(2) {
        s.insert(i);
        m.insert(keys[i as usize].clone(), i);
    }
    count_set(&s, n) * 1000000 + count_map(&m, keys)
}
