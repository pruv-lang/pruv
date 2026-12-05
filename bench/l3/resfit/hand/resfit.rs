use std::collections::HashMap;
use std::fmt::Write;

fn warn_percent() -> i64 { 70 }
fn danger_percent() -> i64 { 90 }

pub fn level_of(has: bool, percent: i64) -> i64
{
    if !has { return 0; }
    if percent >= danger_percent() { return 2; }
    if percent >= warn_percent() { return 1; }
    return 0;
}

pub struct Fit {
    pub kind: i64,
    pub percent: i64,
}

pub fn model_fit(has_gpu: bool, gpu: i64, has_size: bool, size: i64) -> Fit
{
    if !has_gpu || !has_size || size <= 0 { return Fit { kind: 0, percent: 0 }; }
    if gpu >= size { return Fit { kind: 1, percent: 0 }; }
    return Fit { kind: 2, percent: (200 * gpu + size) / (2 * size) };
}

fn own(text: &str) -> String { text.to_owned() }

fn base_key(prefix: &str, first: &str, sep1: &str, second: &str, sep2: &str, third: &str) -> String {
    let bytes = prefix.len() + first.len() + sep1.len() + second.len() + sep2.len() + third.len();
    // Leave room for '#' and the verifier's conservative 20-byte integer append.
    if bytes > (1usize << 40) - 21 {
        return String::new();
    }
    let mut key = String::with_capacity(bytes);
    key.push_str(prefix);
    key.push_str(first);
    key.push_str(sep1);
    key.push_str(second);
    key.push_str(sep2);
    key.push_str(third);
    key
}

pub fn row_keys(kinds: &Vec<i64>, session: &Vec<String>, delegation: &Vec<String>,
                provider: &Vec<String>, base_url: &Vec<String>, title: &Vec<String>) -> Vec<String> {
    let n = kinds.len();
    let mut seen: HashMap<String, i64> = HashMap::new();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let kind = kinds[i];
        let mut key = if kind == 0 {
            base_key("session:", &session[i], "", "", "", "")
        } else if kind == 1 {
            base_key("delegation:", &session[i], ":", &delegation[i], "", "")
        } else if kind == 2 {
            base_key("local-model:", &provider[i], ":", &base_url[i], ":", &title[i])
        } else if kind == 3 {
            base_key("app", "", "", "", "", "")
        } else {
            base_key("external:", &title[i], "", "", "", "")
        };
        if key.len() == 0 {
            out.push(key);
            i += 1;
            continue;
        }
        let count = seen.get(key.as_str()).copied().unwrap_or(0);
        if 0 <= count && count < i64::MAX {
            seen.insert(own(&key), count + 1);
        }
        if count > 0 {
            key.push_str("#");
            write!(&mut key, "{count}").unwrap();
        }
        out.push(key);
        i += 1;
    }
    out
}
