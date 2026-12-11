const CHUNK: usize = 1_048_576;

pub fn read_size(total: usize, done: usize) -> usize {
    let remaining = total - done;
    if remaining < CHUNK {
        remaining
    } else {
        CHUNK
    }
}
