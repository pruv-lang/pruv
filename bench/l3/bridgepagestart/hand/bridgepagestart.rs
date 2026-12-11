pub fn page_start(offset: usize, count: usize) -> usize {
    if offset < count {
        offset
    } else {
        count
    }
}
