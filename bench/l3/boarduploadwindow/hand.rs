pub fn chunk_bytes(requested: usize) -> usize {
    if requested < 65_536 {
        65_536
    } else if requested > 8_388_608 {
        8_388_608
    } else {
        requested
    }
}

pub fn slice_end(offset: usize, chunk: usize) -> usize {
    offset + chunk
}
