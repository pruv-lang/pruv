pub fn projected_bytes(used: usize, line_bytes: usize) -> usize {
    used + line_bytes + 1
}
