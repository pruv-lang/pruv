pub fn scan_len(size: usize) -> usize {
    if size <= 1024 {
        size
    } else {
        1024
    }
}
