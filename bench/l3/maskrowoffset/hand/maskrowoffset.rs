pub fn byte_offset(y: usize, width: usize, edge: usize) -> usize {
    (y * width + edge) * 4
}
