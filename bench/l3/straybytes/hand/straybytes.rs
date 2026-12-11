/// Sum nonnegative sizes whose total fits in an exact JavaScript integer.
pub fn stray_bytes(sizes: &[i64]) -> i64 {
    sizes.iter().sum()
}
