// The host supplies two UTF-16 counts whose sum is representable.
pub fn span_end(start: usize, fragment_units: usize) -> usize {
    start + fragment_units
}
