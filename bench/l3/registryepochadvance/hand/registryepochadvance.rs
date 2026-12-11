pub fn advance_epoch(current: usize, stale: usize) -> usize {
    let next = stale + 1;
    if current > next {
        current
    } else {
        next
    }
}
