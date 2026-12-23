pub fn stats(s: &[u16]) -> (i64, i64) {
    (s.len() as i64, s.iter().map(|&unit| i64::from(unit)).sum())
}
