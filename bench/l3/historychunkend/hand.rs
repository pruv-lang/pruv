// The host supplies the native UTF-16 length, a validated offset and one attempt's size.
pub fn history_chunk_end(length: usize, offset: usize, size: usize) -> usize {
    let proposed = offset + size;
    if length < proposed {
        length
    } else {
        proposed
    }
}
