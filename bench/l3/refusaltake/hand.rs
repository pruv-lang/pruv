pub fn initial_take(length: usize) -> usize {
    if length < 30 { length } else { 30 }
}

pub fn retry_take(take: usize) -> usize {
    take / 2
}
