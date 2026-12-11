pub fn chunk_len(total: usize, offset: usize) -> usize {
    let remaining = total - offset;
    if remaining <= 1_048_576 {
        remaining
    } else {
        1_048_576
    }
}
