pub fn request_length(length: usize, done: usize) -> usize {
    let remaining = length - done;
    if remaining < 1_048_576 {
        remaining
    } else {
        1_048_576
    }
}
