pub fn frame_limit(count: usize) -> usize {
    if count < 20 {
        return count;
    }
    20
}
