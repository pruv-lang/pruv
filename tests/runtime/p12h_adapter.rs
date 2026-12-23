pub fn flip(((a, b), flag): ((u16, u16), bool)) -> ((u16, u16), bool) {
    ((b, a), !flag)
}
pub fn first_unit(s: &[u16]) -> u16 { s.first().copied().unwrap_or(0) }

pub fn numbers(n: i64) -> Vec<i64> {
    if n == 0 { return Vec::new(); }
    let mut v = Vec::with_capacity(if n == 1 { 1 } else { 32 });
    v.push(n);
    v
}
pub fn left(pair: (u16, u16)) -> u16 { pair.0 }

pub fn text(n: i64) -> String {
    if n == 0 { return String::new(); }
    let mut s = String::with_capacity(if n == 1 { 1 } else { 32 });
    s.push('x');
    s
}
