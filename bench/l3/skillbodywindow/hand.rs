pub fn read_left(capacity: usize, total: usize) -> usize {
    capacity - total
}

pub fn visible(total: usize) -> usize {
    if total > 262144 {
        return 262144;
    }
    total
}
