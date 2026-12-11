pub fn charged_bytes(used: usize, row_bytes: usize) -> usize {
    used + row_bytes + 1
}
