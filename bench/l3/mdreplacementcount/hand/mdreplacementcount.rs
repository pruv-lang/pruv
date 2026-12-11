pub fn replacement_count(decoded: &str) -> usize {
    decoded.matches('\u{fffd}').count()
}
