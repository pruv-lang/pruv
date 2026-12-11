pub fn compare(left: &[u8], right: &[u8], count: usize) -> i32 {
    let mut i = 0;
    while i < count {
        let a = left[i];
        let b = right[i];
        if a != b {
            return i32::from(a) - i32::from(b);
        }
        i += 1;
    }
    0
}
