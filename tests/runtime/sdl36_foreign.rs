pub fn pair(t: (f64, bool), b: &[u8]) -> (bool, f64) {
    (t.1 && b == [42], t.0)
}
